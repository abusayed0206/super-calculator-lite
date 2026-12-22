//! ACT processor of the Woodstock and Spice families: 4K of 10-bit words per
//! bank, two-level stack, and a branch word after every test.

use crate::digits::*;

const P_SET: [u8; 16] = [14, 4, 7, 8, 11, 2, 10, 12, 1, 3, 13, 6, 0, 9, 5, 14];
const P_TEST: [u8; 16] = [4, 8, 12, 2, 9, 1, 6, 3, 1, 13, 5, 0, 11, 10, 7, 4];
/// ROM CRC after a clean 1K self-test.
const GOOD_CRC: u16 = 0x078;

#[derive(Default, Clone, Copy, PartialEq)]
enum State {
    #[default]
    Normal,
    /// The next word is the target of a taken test.
    Branch,
    SelfTest,
}

#[derive(Default)]
pub struct Act {
    spice: bool,
    a: Reg,
    b: Reg,
    c: Reg,
    y: Reg,
    z: Reg,
    t: Reg,
    m1: Reg,
    m2: Reg,
    f: u8,
    p: u8,
    /// Pointer steps of this word and the two before it.
    steps: [i8; 3],
    binary: bool,
    carry: bool,
    s: [bool; 16],
    pc: u16,
    bank: bool,
    delayed_rom: Option<u16>,
    state: State,
    stack: [u16; 2],
    sp: usize,
    crc: u16,
    ram: Vec<Reg>,
    ram_addr: usize,
    enabled: bool,
    wide: bool,
    pub key: Option<u16>,
    key_code: u8,
    /// Slide switch input F2.
    pub flags: u8,
    scan: usize,
}

impl Act {
    pub fn new(spice: bool, ram: Vec<Reg>) -> Self {
        Self {
            spice,
            ram,
            ..Self::default()
        }
    }

    fn fetch(&self, rom: &[u16]) -> u16 {
        let pc = usize::from(self.pc);
        // Bank 1 only exists on some pages. The rest fall back to bank 0.
        let word = match rom.get(usize::from(self.bank) << 12 | pc) {
            Some(&w) if w != crate::MISSING => w,
            _ => rom[pc],
        };
        word & 1023
    }

    pub fn step(&mut self, rom: &[u16]) {
        self.steps = [0, self.steps[0], self.steps[1]];
        if !self.spice && self.pc < 0o2000 {
            self.bank = false;
        }
        let at = self.pc;
        let op = self.fetch(rom);
        let state = self.state;
        if state == State::Branch {
            self.state = State::Normal;
        }
        let carry = std::mem::take(&mut self.carry);
        let rom_select = self.delayed_rom.take();
        if let Some(code) = self.key {
            self.key_code = code as u8;
        }
        self.pc = (self.pc + 1) & 0o7777;
        match state {
            State::Normal => match op & 3 {
                1 => {
                    self.stack[self.sp] = self.pc;
                    self.sp ^= 1;
                    self.pc = self.pc & !0o377 | op >> 2;
                }
                3 if !carry => self.pc = self.pc & !0o377 | op >> 2,
                2 => self.arithmetic(op >> 5, op >> 2 & 7),
                0 => self.misc(op, at),
                _ => {}
            },
            State::Branch => {
                if !carry {
                    self.pc = self.pc & !0o1777 | op;
                }
            }
            State::SelfTest => {
                for bit in 0..10 {
                    let low = (self.crc ^ (op >> bit)) & 1;
                    self.crc = (self.crc >> 1) ^ (0x331 * low);
                }
                self.bank ^= op == 0o1060;
                if self.pc & 0o1777 == 0 {
                    self.s[5] |= self.crc != GOOD_CRC;
                    self.state = State::Normal;
                    self.ret();
                }
            }
        }
        if let Some(rom) = rom_select {
            self.pc = rom << 8 | self.pc & 0o377;
        }
        // F1 is the battery comparator on Woodstock and always reports a good battery.
        self.s[5] |= !self.spice;
        self.s[3] |= self.flags & 2 != 0;
        self.s[15] |= self.key.is_some();
        self.scan = (self.scan + 1) % WIDTH;
    }

    pub fn scanned(&self) -> bool {
        self.scan == 0
    }

    fn ret(&mut self) {
        self.sp ^= 1;
        self.pc = self.stack[self.sp];
    }

    fn arithmetic(&mut self, op: u16, field: u16) {
        let p = usize::from(self.p);
        let f = match field {
            0 if p < WIDTH => p..=p,
            1 => 0..=p.min(13),
            2 => 2..=2,
            3 => 0..=2,
            4 => 13..=13,
            5 => 3..=12,
            6 => 0..=13,
            7 => 3..=13,
            _ => return,
        };
        const ZERO: Reg = [0; WIDTH];
        let (a, b, c) = (self.a, self.b, self.c);
        let base = if self.binary { 16 } else { 10 };
        let field = f.clone();
        let mut carry = false;
        let mut math = |sub, x: &Reg, y: &Reg, extra: bool| {
            carry = extra;
            sum(sub, x, y, field.clone(), &mut carry, base)
        };
        if (0x16..=0x1b).contains(&op) {
            self.state = State::Branch;
        }
        match op {
            0x00 => copy(&mut self.a, &ZERO, f),
            0x01 => copy(&mut self.b, &ZERO, f),
            0x02 => swap(&mut self.a, &mut self.b, f),
            0x03 => copy(&mut self.b, &a, f),
            0x04 => swap(&mut self.a, &mut self.c, f),
            0x05 => copy(&mut self.a, &c, f),
            0x06 => copy(&mut self.c, &b, f),
            0x07 => swap(&mut self.b, &mut self.c, f),
            0x08 => copy(&mut self.c, &ZERO, f),
            0x09 => self.a = math(false, &a, &b, false),
            0x0a => self.a = math(false, &a, &c, false),
            0x0b => self.c = math(false, &c, &c, false),
            0x0c => {
                let r = math(false, &a, &c, false);
                copy(&mut self.c, &r, f);
            }
            0x0d => self.a = math(false, &a, &ZERO, true),
            0x0e => shift_left(&mut self.a, f),
            0x0f => self.c = math(false, &c, &ZERO, true),
            0x10 => self.a = math(true, &a, &b, false),
            0x11 => {
                let r = math(true, &a, &c, false);
                copy(&mut self.c, &r, f);
            }
            0x12 => self.a = math(true, &a, &ZERO, true),
            0x13 => self.c = math(true, &c, &ZERO, true),
            0x14 | 0x15 => {
                let r = math(true, &ZERO, &c, op == 0x15);
                copy(&mut self.c, &r, f);
            }
            0x16 => return self.carry = !is_zero(&b, f),
            0x17 => return self.carry = !is_zero(&c, f),
            0x18 => _ = math(true, &a, &c, false),
            0x19 => _ = math(true, &a, &b, false),
            0x1a => return self.carry = is_zero(&a, f),
            0x1b => return self.carry = is_zero(&c, f),
            0x1c => self.a = math(true, &a, &c, false),
            0x1d => shift_right(&mut self.a, f),
            0x1e => shift_right(&mut self.b, f),
            _ => shift_right(&mut self.c, f),
        }
        self.carry = carry;
    }

    fn test_p(&mut self, n: usize, at: u16) -> bool {
        let want = P_TEST[n];
        // The label searches step P twice and rely on 13 -> 0 lasting two words.
        let doubled = self.steps[1] == 1 && self.steps[2] == 1;
        if want == 0 && doubled && matches!(at, 0o6102 | 0o5217) {
            return self.p < 2;
        }
        self.p == want
    }

    fn misc(&mut self, op: u16, at: u16) {
        let n = usize::from(op >> 6);
        let zero = [0; WIDTH];
        match op {
            0o0070 => self.c = self.load(),
            0o0010 => {
                (self.a, self.b, self.c) = (zero, zero, zero);
                (self.y, self.z, self.t) = (zero, zero, zero);
            }
            0o0110 => {
                for i in (0..16).filter(|i| ![1, 2, 5, 15].contains(i)) {
                    self.s[i] = false;
                }
            }
            0o0210 => self.enabled = !self.enabled,
            0o0310 => self.enabled = false,
            0o0410 => std::mem::swap(&mut self.c, &mut self.m1),
            0o0510 => self.c = self.m1,
            0o0610 => std::mem::swap(&mut self.c, &mut self.m2),
            0o0710 => self.c = self.m2,
            0o1010 => (self.a, self.y, self.z) = (self.y, self.z, self.t),
            0o1110 => (self.c, self.y, self.z, self.t) = (self.y, self.z, self.t, self.c),
            0o1210 => self.a = self.y,
            0o1310 => (self.t, self.z, self.y) = (self.z, self.y, self.c),
            0o1410 => self.binary = false,
            0o1610 => self.a[0] = self.f,
            0o1710 => std::mem::swap(&mut self.a[0], &mut self.f),
            0o0020 => self.pc = self.pc & !0o377 | u16::from(self.key_code),
            0o0120 => (self.a[2], self.a[1]) = (self.key_code >> 4, self.key_code & 15),
            0o0220 => {
                self.pc = self.pc & !0o377 | u16::from(self.a[2]) << 4 | u16::from(self.a[1]);
            }
            0o0320 => self.wide = true,
            0o0420 => self.binary = true,
            0o0520 => self.a.rotate_right(1),
            0o0620 => {
                self.steps[0] = -1;
                self.p = self.p.checked_sub(1).unwrap_or(13);
            }
            0o0720 => {
                self.steps[0] = 1;
                self.p = if self.p >= 13 { 0 } else { self.p + 1 };
            }
            0o1020 => self.ret(),
            0o1060 => self.bank ^= true,
            0o1160 => self.ram_addr = usize::from(self.c[1]) << 4 | usize::from(self.c[0]),
            0o1260 => {
                let base = self.ram_addr & !15;
                self.ram
                    .iter_mut()
                    .skip(base)
                    .take(16)
                    .for_each(|r| *r = zero);
            }
            0o1360 => self.store(),
            0o1460 => {
                self.crc = 0o1777;
                self.state = State::SelfTest;
                self.pc &= !0o1777;
            }
            _ => match op & 0o77 {
                0o04 => self.s[n] = true,
                0o14 => self.s[n] = false,
                0o24 | 0o34 => {
                    self.state = State::Branch;
                    self.carry = self.s[n] != (op & 0o10 == 0);
                }
                0o30 => {
                    if let Some(digit) = self.c.get_mut(usize::from(self.p)) {
                        *digit = n as u8;
                    }
                    self.p = self.p.checked_sub(1).unwrap_or(13);
                }
                0o40 => self.pc = (op >> 6) << 8 | self.pc & 0o377,
                0o44 | 0o54 => {
                    self.state = State::Branch;
                    self.carry = self.test_p(n, at) != (op & 0o10 == 0);
                }
                0o50 => {
                    self.ram_addr = self.ram_addr & !15 | n;
                    self.store();
                }
                0o64 => self.delayed_rom = Some(op >> 6),
                0o70 => {
                    self.ram_addr = self.ram_addr & !15 | n;
                    self.c = self.load();
                }
                0o74 => self.p = P_SET[n],
                _ => {}
            },
        }
    }

    fn load(&self) -> Reg {
        self.ram.get(self.ram_addr).copied().unwrap_or_default()
    }

    fn store(&mut self) {
        if let Some(cell) = self.ram.get_mut(self.ram_addr) {
            *cell = self.c;
        }
    }

    pub fn cells(&self, glyphs: &[u32]) -> Vec<u32> {
        if !self.enabled {
            return Vec::new();
        }
        let glyph = |a: u8| glyphs.get(usize::from(a)).copied().unwrap_or(0);
        let mut out = Vec::new();
        if self.spice {
            let (a, b) = (self.a[12], self.b[12]);
            out.push(u32::from(b & 4 != 0 || b == 2 && a == 8) * crate::MINUS);
            for i in (3..=12).rev() {
                let (a, b) = (self.a[i], self.b[i]);
                out.push(if b == 6 {
                    u32::from(a == 9) * crate::MINUS
                } else {
                    glyph(a)
                        | (u32::from(b & 3 != 0) * crate::POINT)
                        | (u32::from(b & 2 != 0) * crate::TAIL)
                });
            }
            return out;
        }
        if self.wide {
            out.push(0);
        }
        for i in (if self.wide { 0 } else { 2 }..WIDTH).rev() {
            let (a, b) = (self.a[i], self.b[i]);
            let mut cell = if b & 2 == 0 {
                glyph(a)
            } else {
                u32::from(a >= 2 && a & 7 != 7) * crate::MINUS
            };
            if self.wide && out.len() == 12 {
                // Segment e of the exponent sign position drives the mantissa sign.
                out[0] = (cell >> 4 & 1) * crate::MINUS;
                cell &= crate::MINUS;
            }
            out.push(cell | (u32::from(b & 1) * crate::POINT));
        }
        out
    }
}

state::state!(enum State { Normal, Branch, SelfTest });
state::state!(Act {
    a, b, c, y, z, t, m1, m2, f, p, steps, binary, carry, s, pc, bank, delayed_rom, state, stack,
    sp, crc, ram, ram_addr, enabled, key, key_code, flags, scan,
} skip { spice, wide });
