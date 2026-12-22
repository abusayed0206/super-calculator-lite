//! Memory controllers, I/O registers, timers and keyboard of the HP 48, 38G, 39/40G and 49G.
//! Register behaviour follows Emu48 (GPL-2.0+), Copyright S. Carlier and C. Giesselink.

use crate::cpu::{self, Control, Cpu};

/// I/O register offsets and bits.
const CARDCTL: usize = 0x0e;
const LPE: usize = 0x09;
const SRQ1: usize = 0x18;
const SRQ2: usize = 0x19;
const IR_CTRL: usize = 0x1a;
const LCR: usize = 0x1c;
const T1CTL: usize = 0x2e;
const T2CTL: usize = 0x2f;
const DON: u8 = 8;
const DA19: u8 = 8;
const SRQ: u8 = 8;
const WKE: u8 = 4;
const INTR: u8 = 2;
const RUN: u8 = 1;
const ON: u16 = 0x8000;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// HP 48SX: two card ports on CE1 and CE2.
    Sx,
    /// HP 48G and GX, and the 38G: bank latch on CE1.
    Gx,
    /// HP 39G and 40G: banked ROM and internal port 2 RAM.
    E39,
    /// HP 49G: banked flash ROM and two internal RAM ports.
    X49,
}

#[derive(Clone, Copy, Default)]
struct Module {
    sized: bool,
    placed: bool,
    mask: u8,
    base: u8,
}

pub struct Board {
    pub kind: Kind,
    /// ROM, one nibble per byte.
    rom: Vec<u8>,
    /// Port 0 RAM, then the RAM on CE2 (port 1) and NCE3 (port 2) where built in.
    ram: [Vec<u8>; 3],
    /// Base of the I/O page once configured.
    hdw: Option<u32>,
    /// RAM, CE1, CE2 and NCE3, configured in that order.
    modules: [Module; 4],
    io: [u8; 64],
    bank: u32,
    crc: u16,
    lines: u8,
    t1: u8,
    t2: u32,
    /// 8192 Hz ticks since reset.
    ticks: u64,
    phase: u64,
    hz: u64,
    /// The 40G ROM tells itself from the 39G ROM by this infrared input.
    ir_input: bool,

    pub rows: [u16; 9],
    pub on: bool,
    out: u16,
    input: u16,
    /// An interrupt is waiting to be taken.
    soft: bool,
    /// Cleared while an interrupt is being served.
    enabled: bool,
    scan_keys: bool,
    deferred: bool,
    pub shutdown: bool,
    /// The ROM asked for a hardware reset.
    restart: bool,
}

impl Board {
    pub fn new(kind: Kind, rom: &[u8], ram_kb: usize, hz: u64, ir_input: bool) -> Self {
        let ports = match kind {
            Kind::Sx | Kind::Gx => [0, 0],
            Kind::E39 => [0, 128],
            Kind::X49 => [128, 128],
        };
        Self {
            kind,
            rom: rom.iter().flat_map(|b| [b & 15, b >> 4]).collect(),
            ram: [ram_kb, ports[0], ports[1]].map(|kb| vec![0; kb * 2048]),
            hdw: None,
            modules: Default::default(),
            io: [0; 64],
            bank: 0,
            crc: 0,
            lines: 0,
            t1: 0,
            t2: 0,
            ticks: 0,
            phase: 0,
            hz,
            ir_input,
            rows: [0; 9],
            on: false,
            out: 0,
            input: 0,
            soft: false,
            enabled: true,
            scan_keys: true,
            deferred: false,
            shutdown: false,
            restart: false,
        }
    }

    /// Cold start with cleared memory.
    pub fn reset(&mut self) {
        for ram in &mut self.ram {
            ram.fill(0);
        }
        self.reset_chip();
    }

    /// The hardware reset line, which keeps RAM.
    fn reset_chip(&mut self) {
        self.unconfigure_all();
        self.io = [0; 64];
        self.io[LPE] = 1;
        self.io[SRQ2] = 2;
        (self.bank, self.crc, self.lines, self.t1, self.t2) = (0, 0, 0, 0, 0);
        (self.ticks, self.phase) = (0, 0);
        (self.rows, self.on, self.out, self.input) = ([0; 9], false, 0, 0);
        (self.soft, self.enabled, self.scan_keys) = (false, true, true);
        (self.deferred, self.shutdown, self.restart) = (false, false, false);
    }

    fn unconfigure_all(&mut self) {
        self.hdw = None;
        self.modules = Default::default();
    }

    /// The module that answers this address, in chip priority order.
    fn module(&self, address: u32) -> Option<usize> {
        let page = (address >> 12) as u8;
        [0, 2, 1, 3].into_iter().find(|&i| {
            let m = self.modules[i];
            m.placed && (page ^ m.base) & !m.mask == 0
        })
    }

    fn io_register(&self, address: u32) -> Option<usize> {
        let base = self.hdw?;
        (address & 0xfffc0 == base).then_some((address & 0x3f) as usize)
    }

    /// RAM behind a module: its index in `ram`.
    fn ram_of(&self, module: usize) -> Option<usize> {
        let ram = match (self.kind, module) {
            (_, 0) => 0,
            (Kind::Sx, _) => return None,
            (_, 2) => 1,
            // The 49G turns the port 2 window into a view of the flash ROM.
            (Kind::X49, 3) if self.io[LCR] & 8 != 0 => return None,
            (_, 3) => 2,
            _ => return None,
        };
        (!self.ram[ram].is_empty()).then_some(ram)
    }

    fn rom_nibble(&self, address: u32) -> u8 {
        let a = address as usize;
        match self.kind {
            Kind::Sx | Kind::Gx => {
                let mut mask = self.rom.len() - 1;
                // With DA19 low the upper half of a 512 KB ROM is hidden.
                if self.rom.len() > 0x80000 && self.io[0x29] & DA19 == 0 {
                    mask >>= 1;
                }
                self.rom[a & mask]
            }
            Kind::E39 | Kind::X49 => {
                let latch = (self.bank >> 1 & 0x3f) as usize;
                let bank = if a & 0x40000 == 0 {
                    latch >> 4
                } else {
                    latch & 15
                };
                self.rom[((bank << 18) & (self.rom.len() - 1)) | (a & 0x3ffff)]
            }
        }
    }

    /// Memory outside the I/O page, without side effects.
    fn memory(&self, address: u32) -> u8 {
        let Some(module) = self.module(address) else {
            return self.rom_nibble(address);
        };
        if let Some(i) = self.ram_of(module) {
            return self.ram[i][address as usize & (self.ram[i].len() - 1)];
        }
        if self.kind == Kind::X49 && module == 3 && self.io[LCR] & 8 != 0 {
            return self.rom_nibble(address);
        }
        // Nothing drives the bus.
        if address & 1 == 0 {
            0xd
        } else {
            0xe
        }
    }

    /// CE1 of the G series and later latches its address to select a bank.
    fn is_latch(&self, address: u32) -> bool {
        self.kind != Kind::Sx && self.module(address) == Some(1)
    }

    fn update_crc(&mut self, nibble: u8) {
        self.crc = (self.crc >> 4) ^ (((self.crc ^ u16::from(nibble)) & 15) * 0x1081);
    }

    fn read_register(&mut self, r: usize) -> u8 {
        match r {
            0x04..=0x07 => (self.crc >> (4 * (r - 4))) as u8 & 15,
            0x08 => 0,
            LPE => {
                let v = self.io[LPE];
                self.io[LPE] &= !1;
                v
            }
            0x0a | 0x13 | 0x1b => 0,
            CARDCTL => {
                let smp = if self.io[SRQ2] & 2 == 0 { 2 } else { 0 };
                self.io[CARDCTL] & 0xc | smp
            }
            0x0f => {
                if self.io[CARDCTL] & 8 != 0 && matches!(self.kind, Kind::E39 | Kind::X49) {
                    0xf
                } else {
                    0
                }
            }
            0x11 => self.io[r] | 8,
            SRQ2 => {
                let kdn = if self.input != 0 { 8 } else { 0 };
                let nint2 = if self.io[SRQ1] == 0 && self.io[SRQ2] & 1 == 0 {
                    4
                } else {
                    0
                };
                self.io[SRQ2] = self.io[SRQ2] & 3 | kdn | nint2;
                self.io[SRQ2]
            }
            IR_CTRL if self.kind == Kind::E39 => self.io[r] & 7 | u8::from(self.ir_input) << 3,
            LCR => self.io[r] & 0xc,
            0x1d => self.io[r] & 1,
            0x20..=0x27 | 0x30..=0x34 => 3,
            0x28 | 0x29 => {
                if self.io[0] & DON != 0 {
                    // The LCD controller counts its 64 lines down 64 times a second.
                    let line = 63 - (self.ticks / 2 % 64) as u8;
                    self.io[0x28] = line & 15;
                    self.io[0x29] = self.io[0x29] & 0xc | line >> 4;
                }
                self.io[r]
            }
            0x2a..=0x2d => self.io[0x29],
            0x35 | 0x36 => 0,
            0x37 => self.t1,
            0x38..=0x3f => (self.t2 >> (4 * (r - 0x38))) as u8 & 15,
            _ => self.io[r],
        }
    }

    fn write_register(&mut self, r: usize, v: u8) {
        match r {
            0x04..=0x07 => {
                let shift = 4 * (r - 4);
                self.crc = self.crc & !(15 << shift) | u16::from(v) << shift;
            }
            // Read only.
            0x08 | 0x0a | 0x0f | 0x14 | 0x15 => {}
            LPE => {
                self.io[r] = v;
                self.restart |= v & 1 != 0;
            }
            CARDCTL => {
                if v & 1 != 0 {
                    self.soft = true;
                }
                if v & 2 == 0 {
                    self.io[SRQ2] |= 2;
                }
                self.io[r] = v & 0xe;
            }
            0x28 => self.lines = self.lines & 0x30 | v,
            0x29 => {
                self.lines = self.lines & 15 | (v & 3) << 4;
                self.io[r] = self.io[r] & !DA19 | v & DA19;
            }
            0x2a..=0x2d | 0x35 | 0x36 => {}
            T1CTL => {
                self.io[r] = v;
                self.check_timer(T1CTL);
            }
            T2CTL => {
                self.io[r] = v;
                self.check_timer(T2CTL);
            }
            0x37 => {
                self.t1 = v;
                self.check_timer(T1CTL);
            }
            0x38..=0x3f => {
                let shift = 4 * (r - 0x38);
                self.t2 = self.t2 & !(15 << shift) | u32::from(v) << shift;
                self.check_timer(T2CTL);
            }
            _ => self.io[r] = v,
        }
    }

    fn check_timer(&mut self, ctl: usize) {
        let msb = if ctl == T1CTL {
            self.t1 & 8 != 0
        } else {
            self.t2 & 0x8000_0000 != 0
        };
        let pending = |io: &[u8; 64], value_msb: bool, c: usize| value_msb && io[c] & INTR != 0;
        let tsrq = pending(&self.io, self.t1 & 8 != 0, T1CTL)
            || pending(&self.io, self.t2 & 0x8000_0000 != 0, T2CTL);
        self.io[SRQ1] = self.io[SRQ1] & !4 | u8::from(tsrq) << 2;
        if !msb {
            self.io[ctl] &= !SRQ;
            return;
        }
        let c = self.io[ctl];
        if c & (WKE | INTR) != 0 {
            self.io[ctl] |= SRQ;
        }
        if (!self.shutdown || c & WKE != 0) && c & INTR != 0 {
            self.soft = true;
        }
        if self.shutdown && c & WKE != 0 {
            self.io[ctl] &= !WKE;
            self.shutdown = false;
        }
    }

    fn tick(&mut self) {
        self.ticks += 1;
        if self.io[T2CTL] & RUN != 0 {
            self.t2 = self.t2.wrapping_sub(1);
            if self.t2 & 0x8000_0000 != 0 {
                self.check_timer(T2CTL);
            }
        }
        if self.ticks.is_multiple_of(512) {
            self.t1 = self.t1.wrapping_sub(1) & 15;
            self.check_timer(T1CTL);
        }
        // The keyboard is polled about every millisecond.
        if self.ticks.is_multiple_of(8) && (self.on || self.rows != [0; 9]) {
            self.scan(false, false);
        }
    }

    /// Advances the clock by CPU cycles.
    pub fn elapse(&mut self, cycles: u32) {
        self.phase += u64::from(cycles) * 8192;
        while self.phase >= self.hz {
            self.phase -= self.hz;
            self.tick();
        }
    }

    /// Cycles until the next timer tick.
    pub fn cycles_to_tick(&self) -> u32 {
        (self.hz - self.phase).div_ceil(8192) as u32
    }

    /// Samples the input lines. A passive scan is the chip's own poll, not an instruction.
    pub fn scan(&mut self, active: bool, new_edge: bool) {
        let running = self.scan_keys && self.io[T2CTL] & RUN != 0;
        if !(active || self.shutdown || self.on || running) {
            self.input &= !ON;
            return;
        }
        let old = self.input;
        self.input = (0..9)
            .filter(|i| self.out >> i & 1 != 0)
            .fold(0, |v, i| v | self.rows[i]);
        if self.on {
            self.input |= ON;
        }
        let edge = (self.input != 0 && old & 0x1ff == 0) || self.on || new_edge;
        self.deferred |= edge && !self.scan_keys;
        let interrupt = ((edge && self.scan_keys) || self.on) && self.enabled;
        if self.input != 0 {
            self.soft |= interrupt;
            self.shutdown = false;
        } else {
            self.deferred = false;
        }
    }

    /// Enters the interrupt handler if one is waiting.
    pub fn interrupt(&mut self, cpu: &mut Cpu) {
        if self.restart {
            // Keys held across the reset stay held.
            let (rows, on, ticks) = (self.rows, self.on, self.ticks);
            self.reset_chip();
            (self.rows, self.on, self.ticks) = (rows, on, ticks);
            *cpu = Cpu::default();
        }
        if std::mem::take(&mut self.soft) && self.enabled {
            self.enabled = false;
            cpu.push(cpu.pc);
            cpu.pc = 0xf;
        }
    }

    /// Display pixels, 131 by 64, and the six annunciators from left to right.
    pub fn lcd(&self) -> (Vec<bool>, [bool; 6]) {
        let ann = self.io[0x0b] | self.io[0x0c] << 4;
        let annunciators = std::array::from_fn(|i| ann & 0x80 != 0 && ann >> i & 1 != 0);
        let mut pixels = vec![false; 131 * 64];
        if self.io[0] & DON == 0 {
            return (pixels, [false; 6]);
        }
        let field = |from: usize, n: usize| {
            (0..n).fold(0u32, |v, i| v | u32::from(self.io[from + i]) << (4 * i))
        };
        let shift = u32::from(self.io[0] & 7);
        let line_offset = (field(0x25, 3) as i32) << 20 >> 20;
        let width = (34 + line_offset + (shift as i32 / 4) * 2) & !1;
        let main = if self.lines == 0 {
            64
        } else {
            usize::from(self.lines) + 1
        };
        for (y, row) in pixels.chunks_mut(131).enumerate() {
            let (start, shift) = if y < main {
                let offset = width * y as i32;
                (field(0x20, 5).wrapping_add(offset as u32) & !1, shift)
            } else {
                ((field(0x30, 5) & !1) + 34 * (y - main) as u32, 0)
            };
            for (x, pixel) in row.iter_mut().enumerate() {
                let bit = x as u32 + shift;
                let address = start.wrapping_add(bit / 4) & 0xfffff;
                let nibble = match self.io_register(address) {
                    Some(_) => 0,
                    None => self.memory(address),
                };
                *pixel = nibble >> (bit % 4) & 1 != 0;
            }
        }
        (pixels, annunciators)
    }

    /// The five-bit LCD contrast.
    pub fn contrast(&self) -> u8 {
        self.io[1] | (self.io[2] & 1) << 4
    }
}

impl cpu::Bus for Board {
    fn fetch(&mut self, address: u32) -> u8 {
        match self.io_register(address) {
            Some(r) => self.read_register(r),
            None => self.memory(address),
        }
    }

    fn read(&mut self, address: u32, n: u32) -> u64 {
        let mut value = 0;
        let mut latch = None;
        for i in 0..n {
            let a = (address + i) & 0xfffff;
            let nibble = match self.io_register(a) {
                Some(r) => {
                    let v = self.read_register(r);
                    // Reading the top of timer 2 feeds the checksum.
                    if r == 0x3f {
                        self.update_crc(v);
                    }
                    v
                }
                None => {
                    let v = self.memory(a);
                    self.update_crc(v);
                    if self.is_latch(a) {
                        latch = Some((a & 0xfff) + 1);
                    }
                    v
                }
            };
            value |= u64::from(nibble) << (4 * i);
        }
        if let Some(latch) = latch {
            self.bank = latch;
        }
        value
    }

    fn write(&mut self, address: u32, value: u64, n: u32) {
        for i in 0..n {
            let a = (address + i) & 0xfffff;
            let nibble = (value >> (4 * i)) as u8 & 15;
            if let Some(r) = self.io_register(a) {
                self.write_register(r, nibble);
                continue;
            }
            let Some(module) = self.module(a) else {
                continue;
            };
            if let Some(ram) = self.ram_of(module) {
                let size = self.ram[ram].len();
                self.ram[ram][a as usize & (size - 1)] = nibble;
            } else if self.is_latch(a) && (self.kind != Kind::Gx || a & 1 != 0) {
                self.bank = a & 0xfff;
            }
        }
    }

    fn control(&mut self, cpu: &mut Cpu, op: Control) {
        match op {
            Control::Out => {
                self.out = cpu.out;
                self.scan(false, false);
            }
            Control::In(reg) => {
                self.scan(true, false);
                cpu::set(&mut cpu.r[reg], (0, 4), u64::from(self.input));
            }
            Control::Config => {
                let value = cpu::get(cpu.r[2], (0, 5)) as u32;
                let page = (value >> 12) as u8;
                if self.hdw.is_none() {
                    self.hdw = Some(value & 0xfffc0);
                } else if let Some(m) = self.modules.iter_mut().find(|m| !m.placed) {
                    if m.sized {
                        (m.placed, m.base) = (true, page);
                    } else {
                        (m.sized, m.mask) = (true, !page);
                    }
                }
            }
            Control::Uncnfg => {
                let value = cpu::get(cpu.r[2], (0, 5)) as u32;
                let page = (value >> 12) as u8;
                if self.hdw == Some(value & 0xfffc0) {
                    self.hdw = None;
                    return;
                }
                for i in [0, 2, 1, 3] {
                    let m = &mut self.modules[i];
                    if m.placed && (page & !m.mask) == (m.base & !m.mask) {
                        *m = Module::default();
                        return;
                    }
                }
            }
            Control::Id => {
                // Size and address identification of the first module not yet configured.
                const IDS: [(u32, u32); 4] = [
                    (0xff003, 0x000f4),
                    (0xff005, 0x000f6),
                    (0xff007, 0x000f8),
                    (0xff001, 0x000f2),
                ];
                let id = match self.hdw {
                    None => 0x19,
                    Some(_) => self
                        .modules
                        .iter()
                        .zip(IDS)
                        .find(|(m, _)| !m.placed)
                        .map_or(0, |(m, (size, place))| if m.sized { place } else { size }),
                };
                cpu::set(&mut cpu.r[2], (0, 5), u64::from(id));
            }
            Control::Shutdn => {
                let mut sleep = true;
                if self.io[T1CTL] & WKE != 0 && self.t1 & 8 != 0 {
                    self.io[T1CTL] &= !WKE;
                    sleep = false;
                }
                if self.io[T2CTL] & WKE != 0 && self.t2 & 0x8000_0000 != 0 {
                    self.io[T2CTL] &= !WKE;
                    sleep = false;
                }
                self.scan(true, false);
                if self.input & !ON == 0 && sleep {
                    self.shutdown = true;
                    // Deep sleep with the display off resets the bank latch.
                    if self.kind != Kind::Sx
                        && self.io[0] & DON == 0
                        && self.io[CARDCTL] & 0xc != 0xc
                        && (self.kind != Kind::Gx
                            || (self.io[0x29] & DA19 != 0 && cpu.pc & 0x80000 != 0))
                    {
                        self.bank = 0;
                    }
                }
            }
            Control::IntOn => {
                self.scan_keys = true;
                self.scan(false, false);
                if self.deferred || self.on {
                    self.deferred = false;
                    self.soft = true;
                }
            }
            Control::IntOff => self.scan_keys = false,
            Control::Rsi => {
                self.scan(true, true);
                if self.input != 0 && !self.enabled {
                    self.deferred = true;
                }
            }
            Control::Reset => self.unconfigure_all(),
            Control::Rti => {
                cpu.pc = cpu.pop();
                self.enabled = true;
                if (self.deferred && self.scan_keys) || self.on {
                    self.deferred = false;
                    self.soft = true;
                }
                if self.io[T1CTL] & INTR != 0 {
                    self.check_timer(T1CTL);
                }
                if self.io[T2CTL] & INTR != 0 {
                    self.check_timer(T2CTL);
                }
            }
        }
    }
}

state::state!(Module { sized, placed, mask, base });
state::state!(Board {
    ram, hdw, modules, io, bank, crc, lines, t1, t2, ticks, phase, ir_input, rows, on, out, input,
    soft, enabled, scan_keys, deferred, shutdown, restart,
} skip { kind, rom, hz });
