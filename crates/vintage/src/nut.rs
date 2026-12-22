//! Nut processor of the Voyager and HP-41 families, with their LCD drivers and
//! the HP-41CX timer.

use crate::digits::*;
use std::ops::Range;

/// Operand numbering of the pointer and status instructions.
const ORDER: [usize; 16] = [3, 4, 5, 10, 8, 6, 11, 15, 2, 9, 7, 13, 1, 12, 0, 15];
const DEBOUNCE: u8 = 32;
const LCD: u8 = 0xfd;
const TIMER: u8 = 0xfb;
/// The Voyager LCD driver appears as two data registers.
const VOYAGER_LCD: Range<usize> = 9..11;
/// Timer ticks run at 100 Hz, every 67 words of the HP-41 clock.
const TICK: u8 = 67;

#[derive(Default, Clone, Copy, PartialEq)]
enum State {
    #[default]
    Normal,
    LongBranch(u16),
    Constant,
    ReadRom(u16),
    Peripheral,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Keyboard {
    #[default]
    Idle,
    Pressed,
    Released,
    WaitCheck,
    WaitWords,
}

#[derive(Default)]
struct Timer {
    second: bool,
    status: u16,
    clock: [u64; 2],
    alarm: [u64; 2],
    scratch: [Reg; 2],
    interval: u64,
    terminal: u64,
    accuracy: [u8; 4],
    selected: bool,
    words: u8,
}

/// LCD driver registers of the HP-41, digit 0 at the right.
#[derive(Default)]
struct Lcd {
    rows: [[u8; 12]; 3],
    annunciators: u16,
}

pub struct Nut {
    a: Reg,
    b: Reg,
    c: Reg,
    m: Reg,
    n: Reg,
    g: [u8; 2],
    p: usize,
    q: usize,
    use_q: bool,
    hex: bool,
    carry: bool,
    s: [bool; 14],
    flag_out: u8,
    pc: u16,
    stack: [u16; 4],
    state: State,
    /// HP-41CX page 5 shows its second bank.
    bank5: bool,
    awake: bool,
    pub ram: Vec<Option<Reg>>,
    ram_addr: usize,
    peripheral: u8,
    pub enabled: bool,
    blink: bool,
    words: u32,
    keyboard: Keyboard,
    debounce: u8,
    pub key: Option<u16>,
    key_code: u8,
    held: bool,
    /// Present on the HP-41 family, where the display is a peripheral.
    lcd: Option<Lcd>,
    timer: Option<Timer>,
}

fn number(digits: &[u8]) -> u64 {
    digits.iter().rev().fold(0, |n, &d| n * 10 + u64::from(d))
}

fn decimal(mut n: u64) -> Reg {
    std::array::from_fn(|_| {
        let digit = n % 10;
        n /= 10;
        digit as u8
    })
}

impl Timer {
    const DEFAULT_STATUS: u16 = 1 << 5;

    fn read(&mut self, n: usize) -> Reg {
        let i = usize::from(self.second);
        match n {
            0 | 1 => decimal(self.clock[i]),
            2 => decimal(self.alarm[i]),
            3 if self.second => {
                let mut r = [0; WIDTH];
                r[1..5].copy_from_slice(&self.accuracy);
                r
            }
            3 => std::array::from_fn(|d| {
                if d < 4 {
                    (self.status >> (4 * d) & 15) as u8
                } else {
                    0
                }
            }),
            4 => self.scratch[i],
            5 => decimal(self.interval),
            _ => [0; WIDTH],
        }
    }

    fn write(&mut self, n: usize, c: &Reg) {
        let i = usize::from(self.second);
        match n {
            0 | 1 => self.clock[i] = number(c),
            2 => self.alarm[i] = number(c),
            3 if self.second => self.accuracy.copy_from_slice(&c[1..5]),
            // Software can only clear the six event bits.
            3 => self.status &= !0x3f | u16::from(c[1]) << 4 | u16::from(c[0]),
            4 => self.scratch[i] = *c,
            5 => {
                (self.terminal, self.interval) = (number(&c[..5]), 0);
                self.status |= 1 << 10;
            }
            7 => self.status &= !(1 << 10),
            8 => self.status &= !(1 << (11 + i)),
            9 => self.status |= 1 << (11 + i),
            10 => self.status &= !(1 << (8 + i)),
            11 => self.status |= 1 << (8 + i),
            12 => self.status &= !(1 << (6 + i)),
            13 => self.status |= 1 << (6 + i),
            14 => self.second = true,
            15 => self.second = false,
            _ => {}
        }
    }

    fn tick(&mut self) {
        for i in 0..2 {
            if self.status >> (6 + i) & 1 != 0 {
                self.clock[i] += 1;
                if self.clock[i] == 100_000_000_000_000 {
                    self.clock[i] = 0;
                    self.status |= 2 << (2 * i);
                }
                if self.status >> (8 + i) & 1 != 0 && self.clock[i] == self.alarm[i] {
                    self.status |= 1 << (2 * i);
                }
            }
        }
        if self.status >> 10 & 1 != 0 {
            self.interval += 1;
            if self.interval >= self.terminal {
                self.interval = 0;
                self.status |= 1 << 4;
            }
        }
    }

    fn service(&self) -> bool {
        self.status & 1 << 5 == 0 && self.status & 0x1f != 0
    }
}

impl Lcd {
    /// Rows moved by each display instruction, characters, and whether they
    /// enter or leave at the left end.
    const READ: [(u8, u8, bool); 16] = [
        (1, 12, true),
        (2, 12, true),
        (4, 12, true),
        (3, 6, true),
        (7, 4, true),
        (0, 0, true),
        (4, 1, true),
        (1, 1, false),
        (2, 1, false),
        (4, 1, false),
        (1, 1, true),
        (2, 1, true),
        (3, 1, false),
        (3, 1, true),
        (7, 1, false),
        (7, 1, true),
    ];
    const WRITE: [(u8, u8, bool); 16] = [
        (1, 12, true),
        (2, 12, true),
        (4, 12, true),
        (3, 6, true),
        (7, 4, true),
        (3, 6, false),
        (7, 4, false),
        (1, 1, true),
        (2, 1, true),
        (4, 1, true),
        (1, 1, false),
        (2, 1, false),
        (4, 1, false),
        (3, 1, false),
        (7, 1, true),
        (7, 1, false),
    ];

    fn read(&mut self, n: usize, c: &mut Reg) {
        if n == 5 {
            for (i, digit) in c.iter_mut().take(3).enumerate() {
                *digit = (self.annunciators >> (4 * i) & 15) as u8;
            }
            return;
        }
        let (rows, count, left) = Self::READ[n];
        let mut out = c.iter_mut();
        for _ in 0..count {
            for (i, row) in self.rows.iter_mut().enumerate() {
                if rows >> i & 1 != 0 {
                    let end = if left { 11 } else { 0 };
                    *out.next().unwrap() = row[end];
                    if left {
                        row.rotate_right(1);
                    } else {
                        row.rotate_left(1);
                    }
                }
            }
        }
    }

    fn write(&mut self, n: usize, c: &Reg) {
        let (rows, count, left) = Self::WRITE[n];
        let mut digits = c.iter();
        for _ in 0..count {
            for (i, row) in self.rows.iter_mut().enumerate() {
                if rows >> i & 1 != 0 {
                    if left {
                        row.rotate_left(1);
                    } else {
                        row.rotate_right(1);
                    }
                    let digit = digits.next().unwrap();
                    row[if left { 11 } else { 0 }] = if i == 2 { digit & 1 } else { *digit };
                }
            }
        }
    }
}

impl Nut {
    pub fn new(hp41: bool, timer: bool) -> Self {
        let zero = [0; WIDTH];
        Self {
            a: zero,
            b: zero,
            c: zero,
            m: zero,
            n: zero,
            g: [0; 2],
            p: 0,
            q: 0,
            use_q: false,
            hex: true,
            carry: true,
            s: [false; 14],
            flag_out: 0,
            pc: 0,
            stack: [0; 4],
            state: State::Normal,
            bank5: false,
            awake: true,
            ram: vec![None; 1024],
            ram_addr: 0,
            peripheral: 0,
            enabled: false,
            blink: false,
            words: 0,
            keyboard: Keyboard::Idle,
            debounce: 0,
            key: None,
            key_code: 0,
            held: false,
            lcd: hp41.then(Lcd::default),
            timer: timer.then(|| Timer {
                status: Timer::DEFAULT_STATUS,
                ..Timer::default()
            }),
        }
    }

    fn fetch(&self, rom: &[u16], at: u16) -> u16 {
        let page = usize::from(at >> 12);
        // The image stores the second bank of HP-41CX page 5 as page 6. The machine
        // itself has nothing at page 6, and the ROM probes there for a printer.
        let base = match page {
            5 if self.bank5 => 6,
            6 => return 0,
            _ => page,
        };
        match rom.get(base << 12 | usize::from(at & 0xfff)) {
            Some(&w) if w != crate::MISSING => w & 1023,
            _ => 0,
        }
    }

    fn keys(&mut self) {
        let down = self.key.is_some();
        if let Some(code) = self.key.filter(|_| !self.held) {
            // With the display off only ON wakes the machine.
            if self.awake || self.enabled || code == crate::ON {
                self.key_code = code as u8;
                self.held = true;
                self.awake = true;
                if self.keyboard == Keyboard::Idle {
                    self.keyboard = Keyboard::Pressed;
                }
            }
        } else if self.held && !down {
            self.held = false;
            if self.keyboard == Keyboard::Pressed {
                self.keyboard = Keyboard::Released;
            }
        }
        if self.keyboard == Keyboard::WaitWords {
            self.debounce = self.debounce.saturating_sub(1);
            if self.debounce == 0 {
                self.settle();
            }
        }
    }

    fn settle(&mut self) {
        self.keyboard = Keyboard::Idle;
        if self.held {
            self.keyboard = Keyboard::Pressed;
            self.awake = true;
        }
    }

    pub fn step(&mut self, rom: &[u16]) {
        self.words = self.words.wrapping_add(1);
        self.keys();
        if let Some(timer) = &mut self.timer {
            timer.words += 1;
            if timer.words == TICK {
                timer.words = 0;
                timer.tick();
                self.awake |= timer.service();
            }
        }
        if !self.awake {
            return;
        }
        let at = match self.state {
            State::ReadRom(at) => at,
            _ => self.pc,
        };
        let op = self.fetch(rom, at);
        let carry = std::mem::take(&mut self.carry);
        let state = std::mem::take(&mut self.state);
        if !matches!(state, State::ReadRom(_)) {
            self.pc = self.pc.wrapping_add(1);
        }
        match state {
            State::Normal => match op & 3 {
                0 => self.misc(op, at, carry),
                1 => {
                    self.state = State::LongBranch(op);
                    self.carry = carry;
                }
                2 => self.arithmetic(op >> 5, op >> 2 & 7),
                _ => {
                    if (op >> 2 & 1 != 0) == carry {
                        // Seven-bit signed displacement from the branch itself.
                        let offset = (op >> 3 & 0x3f).wrapping_sub(op >> 3 & 0x40);
                        self.pc = at.wrapping_add(offset);
                    }
                }
            },
            State::LongBranch(first) => {
                let target = first >> 2 | (op & 0x3fc) << 6;
                if (op & 1 != 0) == carry {
                    if op & 2 != 0 {
                        self.pc = target;
                    } else if self.fetch(rom, target) != 0 {
                        // A call to an empty word returns at once.
                        self.push(self.pc);
                        self.pc = target;
                    }
                }
            }
            State::Constant | State::ReadRom(_) => {
                self.c[..3].copy_from_slice(&[
                    op as u8 & 15,
                    (op >> 4) as u8 & 15,
                    (op >> 8) as u8,
                ]);
            }
            State::Peripheral => {
                if op & 1 == 0 {
                    self.state = State::Peripheral;
                }
            }
        }
    }

    fn push(&mut self, at: u16) {
        self.stack.rotate_right(1);
        self.stack[0] = at;
    }

    fn pop(&mut self) -> u16 {
        let at = std::mem::take(&mut self.stack[0]);
        self.stack.rotate_left(1);
        at
    }

    fn pointer(&mut self) -> &mut usize {
        if self.use_q {
            &mut self.q
        } else {
            &mut self.p
        }
    }

    fn address(&self) -> u16 {
        (3..7).rev().fold(0, |n, i| n << 4 | u16::from(self.c[i]))
    }

    fn status(&self) -> u8 {
        (0..8).fold(0, |n, i| n | u8::from(self.s[i]) << i)
    }

    fn set_status(&mut self, bits: u8) {
        for (i, s) in self.s.iter_mut().enumerate().take(8) {
            *s = (bits >> i) & 1 != 0;
        }
    }

    fn arithmetic(&mut self, op: u16, field: u16) {
        let pt = *self.pointer();
        let f = match field {
            0 => pt..=pt,
            1 => 0..=2,
            2 => 0..=pt,
            3 => 0..=13,
            4 if self.p > self.q => self.p..=13,
            4 => self.p..=self.q,
            5 => 2..=2,
            6 => 3..=12,
            _ => 13..=13,
        };
        const ZERO: Reg = [0; WIDTH];
        let (a, b, c) = (self.a, self.b, self.c);
        let base = if self.hex { 16 } else { 10 };
        let field = f.clone();
        let mut carry = false;
        let mut math = |sub, x: &Reg, y: &Reg, extra: bool| {
            carry = extra;
            sum(sub, x, y, field.clone(), &mut carry, base)
        };
        match op {
            0x00 => copy(&mut self.a, &ZERO, f),
            0x01 => copy(&mut self.b, &ZERO, f),
            0x02 => copy(&mut self.c, &ZERO, f),
            0x03 => swap(&mut self.a, &mut self.b, f),
            0x04 => copy(&mut self.b, &a, f),
            0x05 => swap(&mut self.a, &mut self.c, f),
            0x06 => copy(&mut self.c, &b, f),
            0x07 => swap(&mut self.b, &mut self.c, f),
            0x08 => copy(&mut self.a, &c, f),
            0x09 => self.a = math(false, &a, &b, false),
            0x0a => self.a = math(false, &a, &c, false),
            0x0b => self.a = math(false, &a, &ZERO, true),
            0x0c => self.a = math(true, &a, &b, false),
            0x0d => self.a = math(true, &a, &ZERO, true),
            0x0e => self.a = math(true, &a, &c, false),
            0x0f => self.c = math(false, &c, &c, false),
            0x10 | 0x12 => {
                let r = math(op == 0x12, &a, &c, false);
                copy(&mut self.c, &r, f);
            }
            0x11 => self.c = math(false, &c, &ZERO, true),
            0x13 => self.c = math(true, &c, &ZERO, true),
            0x14 | 0x15 => {
                let r = math(true, &ZERO, &c, op == 0x15);
                copy(&mut self.c, &r, f);
            }
            0x16 => return self.carry = !is_zero(&b, f),
            0x17 => return self.carry = !is_zero(&c, f),
            0x18 => _ = math(true, &a, &c, false),
            0x19 => _ = math(true, &a, &b, false),
            0x1a => return self.carry = !is_zero(&a, f),
            0x1b => return self.carry = a[f.clone()] != c[f],
            0x1c => shift_right(&mut self.a, f),
            0x1d => shift_right(&mut self.b, f),
            0x1e => shift_right(&mut self.c, f),
            _ => shift_left(&mut self.a, f),
        }
        self.carry = carry;
    }

    fn misc(&mut self, op: u16, at: u16, carry: bool) {
        let n = usize::from(op >> 6);
        let pt = *self.pointer();
        // G holds the two C digits at the pointer, wrapping from 13 to 0.
        let (low, high) = if pt < 13 { (pt, pt + 1) } else { (0, 13) };
        match op {
            0x3c4 => self.set_status(0),
            0x3c8 => {
                if self.keyboard == Keyboard::Released {
                    self.keyboard = Keyboard::WaitCheck;
                }
            }
            0x3cc => {
                self.carry = matches!(self.keyboard, Keyboard::Pressed | Keyboard::Released);
                if self.keyboard == Keyboard::WaitCheck {
                    self.keyboard = Keyboard::WaitWords;
                    self.debounce = DEBOUNCE;
                }
            }
            0x3d4 => *self.pointer() = if pt == 0 { 13 } else { pt - 1 },
            0x3dc => *self.pointer() = if pt >= 13 { 0 } else { pt + 1 },
            0x100 | 0x180 => {
                let page = usize::from(at >> 12);
                // Pages 3 and 5 share a chip in the HP-41CX, and only page 5 has two banks.
                if self.timer.is_some() && matches!(page, 3 | 5) {
                    self.bank5 = op == 0x180;
                }
            }
            0x058 => self.g = [self.c[low], self.c[high]],
            0x098 => [self.c[low], self.c[high]] = self.g,
            0x0d8 => {
                std::mem::swap(&mut self.g[0], &mut self.c[low]);
                std::mem::swap(&mut self.g[1], &mut self.c[high]);
            }
            0x158 => self.m = self.c,
            0x198 => self.c = self.m,
            0x1d8 => std::mem::swap(&mut self.c, &mut self.m),
            0x258 => self.flag_out = self.status(),
            0x298 => self.set_status(self.flag_out),
            0x2d8 => {
                let bits = self.status();
                self.set_status(self.flag_out);
                self.flag_out = bits;
            }
            0x358 => self.set_status(self.c[1] << 4 | self.c[0]),
            0x398 | 0x3d8 => {
                let bits = self.status();
                if op == 0x3d8 {
                    self.set_status(self.c[1] << 4 | self.c[0]);
                }
                (self.c[1], self.c[0]) = (bits >> 4, bits & 15);
            }
            0x020 => _ = self.pop(),
            0x060 => self.sleep(),
            0x0a0 => self.use_q = false,
            0x0e0 => self.use_q = true,
            0x120 => self.carry = self.p == self.q,
            0x1a0 => (self.a, self.b, self.c) = ([0; WIDTH], [0; WIDTH], [0; WIDTH]),
            0x1e0 => self.pc = self.address(),
            0x220 => (self.c[4], self.c[3]) = (self.key_code >> 4, self.key_code & 15),
            0x260 => self.hex = true,
            0x2a0 => self.hex = false,
            0x2e0 => (self.enabled, self.blink) = (false, false),
            0x320 => self.enabled = !self.enabled,
            0x030 if self.lcd.is_none() => (self.enabled, self.blink, self.words) = (true, true, 0),
            0x360 if carry => self.pc = self.pop(),
            0x3a0 if !carry => self.pc = self.pop(),
            0x3e0 => self.pc = self.pop(),
            0x070 => self.n = self.c,
            0x0b0 => self.c = self.n,
            0x0f0 => std::mem::swap(&mut self.c, &mut self.n),
            0x130 => self.state = State::Constant,
            0x170 => self.push(self.address()),
            0x1b0 => {
                let at = self.pop();
                for i in 0..4 {
                    self.c[3 + i] = (at >> (4 * i) & 15) as u8;
                }
            }
            0x230 => self.pc = self.pc & 0xff00 | u16::from(self.key_code),
            0x270 => {
                let c = self.c.map(usize::from);
                self.ram_addr = (c[2] << 8 | c[1] << 4 | c[0]) & 0x3ff;
                if let Some(timer) = &mut self.timer {
                    timer.selected = false;
                }
            }
            0x2f0 => {
                self.store();
                if let (Some(lcd), LCD) = (&mut self.lcd, self.peripheral) {
                    let c = self.c.map(u16::from);
                    lcd.annunciators = c[2] << 8 | c[1] << 4 | c[0];
                }
            }
            0x330 => self.state = State::ReadRom(self.address()),
            0x370 => (0..WIDTH).for_each(|i| self.c[i] |= self.a[i]),
            0x3b0 => (0..WIDTH).for_each(|i| self.c[i] &= self.a[i]),
            0x3f0 => {
                self.peripheral = self.c[1] << 4 | self.c[0];
                if let Some(timer) = &mut self.timer {
                    timer.selected = self.peripheral == TIMER;
                }
            }
            _ => self.indexed(op, n),
        }
    }

    fn indexed(&mut self, op: u16, n: usize) {
        let i = ORDER[n];
        match op & 0x3f {
            0x04 if i < 14 => self.s[i] = false,
            0x08 if i < 14 => self.s[i] = true,
            0x0c if i < 14 => self.carry = self.s[i],
            0x14 if i < 14 => self.carry = *self.pointer() == i,
            0x1c if i < 14 => *self.pointer() = i,
            0x2c => {
                if let Some(timer) = &self.timer {
                    self.carry = timer.service() && (i == 13 || i == 12 && timer.selected);
                }
            }
            0x3c if i < 14 => self.c.rotate_left(i),
            0x10 => {
                let pt = *self.pointer();
                self.c[pt] = n as u8;
                *self.pointer() = if pt == 0 { 13 } else { pt - 1 };
            }
            0x24 => self.state = State::Peripheral,
            0x28 => {
                self.ram_addr = self.ram_addr & !15 | n;
                self.store();
                match (self.peripheral, &mut self.lcd, &mut self.timer) {
                    (LCD, Some(lcd), _) => lcd.write(n, &self.c),
                    (TIMER, _, Some(timer)) if timer.selected => timer.write(n, &self.c),
                    _ => {}
                }
            }
            0x38 => {
                self.c = [0; WIDTH];
                match (self.peripheral, &mut self.lcd, &mut self.timer) {
                    (LCD, Some(lcd), _) => lcd.read(n, &mut self.c),
                    (TIMER, _, Some(timer)) if timer.selected => self.c = timer.read(n),
                    _ => {}
                }
                if n != 0 {
                    self.ram_addr = self.ram_addr & !15 | n;
                }
                if let Some(mut cell) = self.ram[self.ram_addr] {
                    if self.lcd.is_none() && VOYAGER_LCD.contains(&(self.ram_addr & !16)) {
                        // The driver has no storage for the low six bits.
                        (cell[1], cell[0]) = (cell[1] & 12, 0);
                    }
                    self.c = cell;
                }
            }
            _ => {}
        }
    }

    fn store(&mut self) {
        if let Some(cell) = &mut self.ram[self.ram_addr] {
            *cell = self.c;
        }
    }

    fn sleep(&mut self) {
        self.bank5 = false;
        self.awake = false;
        self.pc = 0;
        if matches!(self.keyboard, Keyboard::Pressed | Keyboard::WaitWords) {
            self.settle();
        }
        // Carry tells the wake-up code that the display was off.
        self.carry = !self.enabled;
    }

    pub fn cells(&self, glyphs: &[u32]) -> Vec<u32> {
        if !self.enabled || self.blink && self.words / 2400 % 2 == 1 {
            return Vec::new();
        }
        let Some(lcd) = &self.lcd else {
            // Ten segments per digit: a to g, point, comma tail, annunciator.
            let bits = [0, 1, 2, 3, 4, 5, 6, 14, 15, 17];
            return glyphs
                .chunks(10)
                .map(|digit| {
                    digit.iter().zip(bits).fold(0, |cell, (&at, bit)| {
                        let (reg, line) = ((at >> 8) as usize, at as usize & 0xff);
                        let on = at != 0
                            && self.ram[reg].is_some_and(|r| r[line / 4] >> (line % 4) & 1 != 0);
                        cell | u32::from(on) << bit
                    })
                })
                .collect();
        };
        let [a, b, c] = &lcd.rows;
        (0..12)
            .rev()
            .map(|i| {
                let glyph = usize::from(c[i]) << 6 | usize::from(b[i] & 3) << 4 | usize::from(a[i]);
                let mark = [
                    0,
                    crate::POINT,
                    crate::POINT | crate::UPPER,
                    crate::POINT | crate::TAIL,
                ];
                glyphs.get(glyph).copied().unwrap_or(0)
                    | mark[usize::from(b[i] >> 2)]
                    | (u32::from((lcd.annunciators >> i) & 1) * crate::ANNUNCIATOR)
            })
            .collect()
    }
}

impl state::State for State {
    fn sync(&mut self, s: &mut state::Stream) {
        let mut parts = match *self {
            Self::Normal => (0u8, 0u16),
            Self::LongBranch(word) => (1, word),
            Self::Constant => (2, 0),
            Self::ReadRom(word) => (3, word),
            Self::Peripheral => (4, 0),
        };
        state::State::sync(&mut parts, s);
        *self = match parts {
            (1, word) => Self::LongBranch(word),
            (2, _) => Self::Constant,
            (3, word) => Self::ReadRom(word),
            (4, _) => Self::Peripheral,
            _ => Self::Normal,
        };
    }
}
state::state!(enum Keyboard { Idle, Pressed, Released, WaitCheck, WaitWords });
state::state!(Timer {
    second, status, clock, alarm, scratch, interval, terminal, accuracy, selected, words,
});
state::state!(Lcd { rows, annunciators });
state::state!(Nut {
    a, b, c, m, n, g, p, q, use_q, hex, carry, s, flag_out, pc, stack, state, bank5, awake, ram,
    ram_addr, peripheral, enabled, blink, words, keyboard, debounce, key, key_code, held, lcd,
    timer,
});
