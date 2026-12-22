//! TI SR-50 to TI-59: TMC0501 arithmetic chip with its ROM, constant, register and memory chips.
//!
//! One step is one instruction cycle on the shared bus. An instruction is fetched in one cycle and
//! executed in the next, while the peripheral chips watch the fetches and answer on the data lines.

use crate::{MINUS, POINT};

type Reg = [u8; 16];
/// First and last digit, then the digit position and value of the constant.
type Mask = (usize, usize, usize, u8);

/// Guest layout in words: ROM, constants, the kind of each constant chip, then the library module.
const CONSTANTS: usize = 0x1800;
const CHIPS: usize = CONSTANTS + 64 * 4;
pub const LIBRARY: usize = CHIPS + 4;
const LIBRARY_BYTES: usize = 5000;

const MASKS: [Mask; 16] = [
    (16, 0, 0, 0),
    (0, 15, 0, 0),
    (0, 0, 0, 0),
    (0, 0, 0, 1),
    (0, 0, 0, 12),
    (3, 3, 3, 1),
    (1, 2, 1, 0),
    (1, 2, 1, 1),
    (16, 0, 0, 0),
    (3, 15, 3, 0),
    (16, 0, 0, 0),
    (3, 15, 3, 5),
    (1, 15, 1, 0),
    (1, 15, 3, 1),
    (1, 15, 15, 1),
    (1, 15, 1, 1),
];

/// A register access waits one cycle between its instruction and its data.
#[derive(Clone, Copy, Default)]
enum Access {
    #[default]
    None,
    Read(usize),
    Write(usize),
    /// Clear this many registers.
    Clear(usize, usize),
}

/// A constant chip also holds two (narrow) or eight (wide) registers.
#[derive(Default, Clone)]
struct Scom {
    wide: bool,
    first: usize,
    regs: Vec<Reg>,
    next: Access,
    now: Access,
}

#[derive(Default)]
pub struct Tms0500 {
    a: Reg,
    b: Reg,
    c: Reg,
    d: Reg,
    e: Reg,
    kr: u16,
    sr: u16,
    fa: u16,
    fb: u16,
    r5: u8,
    cond: bool,
    jumped: bool,
    hold: bool,
    idle: bool,
    digit: usize,
    op: u16,
    pc: usize,
    ext: u16,
    constant: Option<usize>,
    scoms: Vec<Scom>,
    ram: Vec<Reg>,
    /// TI-58C memory: one chip addressed in the instruction cycle itself.
    cmos: bool,
    ram_wait: u8,
    ram_next: Access,
    ram_now: Access,
    library_pc: usize,
    library: (u16, u16),
    pub key: Option<u16>,
    /// Contacts closed by the case: key codes as for `key`.
    pub wired: Vec<u16>,
    pub radians: bool,
    zero_suppressed: bool,
    /// Sign and digit drive for the frame being scanned, by digit position.
    lit: [u32; 16],
    busy: bool,
    scanned: bool,
    /// The TI-58, TI-59 and SR-51-II show twelve digits with the sign in the first.
    compact: bool,
}

impl Tms0500 {
    pub fn new(rom: &[u16], ram: usize, cmos: bool, compact: bool) -> Self {
        let mut scoms = Vec::new();
        for (block, kind) in rom[CHIPS..LIBRARY].iter().enumerate() {
            let (first, count) = match kind {
                1 => (block * 2, 2),
                2 => (block * 4, 8),
                _ => continue,
            };
            scoms.push(Scom {
                wide: count == 8,
                first,
                regs: vec![[12; 16]; count],
                next: Access::None,
                now: Access::None,
            });
        }
        Self {
            op: rom[0],
            cond: true,
            digit: 15,
            scoms,
            ram: vec![[if cmos { 14 } else { 0 }; 16]; ram],
            cmos,
            compact,
            library_pc: 0xde,
            ..Self::default()
        }
    }

    /// Runs one cycle and returns its length: digit scanning slows the clock to a quarter.
    pub fn step(&mut self, rom: &[u16]) -> u32 {
        let keys = self.key_lines();
        let op = self.op;
        let cond = self.cond;
        let mut io = [0; 16];
        self.hold = false;
        self.scan();
        let alu = op & 0x1000 == 0 && !matches!(op >> 8, 0 | 8 | 10);
        // The arithmetic unit drives the data lines only when it writes a whole register to them.
        let drives = alu && op & 0xf07 == 0x101;
        if drives {
            io = self.arithmetic(op, &[0; 16]);
        } else if !alu && op != 0xa0c {
            self.control(op, keys);
        }
        self.answer(rom, &mut io);

        let mut ext = if op == 0xa0c {
            0
        } else {
            self.kr.rotate_right(1) & 0xfff9
        };
        ext |= u16::from(cond) << 1 | u16::from(self.hold) << 2;
        if !self.hold {
            self.kr &= !2;
            self.pc = if self.ext & 1 != 0 {
                usize::from(self.ext >> 3)
            } else if op & 0x1000 != 0 && cond == (op >> 11 & 1 != 0) {
                let offset = usize::from(op >> 1 & 0x3ff);
                if op & 1 != 0 {
                    self.pc.wrapping_sub(offset)
                } else {
                    self.pc + offset
                }
            } else {
                self.pc + 1
            };
        }
        let missing = &crate::MISSING;
        let next = *rom[..CONSTANTS].get(self.pc).unwrap_or(missing) & 0x1fff;
        ext |= self.library.0 << 3;

        self.digit = (self.digit + 15) % 16;
        if op == 0xa0c {
            self.kr = ext << 1 & 0xfff0 | ext >> 15;
        } else if alu && !drives {
            self.arithmetic(op, &io);
        }
        self.watch(rom, next, ext, &io);
        self.op = next;
        self.ext = ext;
        if self.idle {
            4
        } else {
            1
        }
    }

    fn key_lines(&self) -> u8 {
        let radians = self.radians.then_some(0x5e);
        self.key
            .iter()
            .chain(&self.wired)
            .chain(&radians)
            .filter(|code| usize::from(*code & 15) == self.digit)
            .fold(0, |lines, code| lines | 1 << (code >> 4))
    }

    /// Flag, keyboard and timing instructions, and the end of a run of branches.
    fn control(&mut self, op: u16, keys: u8) {
        if op & 0x1000 != 0 {
            self.jumped = true;
            return;
        }
        self.end_branches();
        let n = op >> 4 & 15;
        let bit = 1 << n;
        let copy = |to: &mut u16, from: u16| *to = *to & !bit | from & bit;
        match (op >> 8, op & 15) {
            (0, 0) => self.cond &= self.fa & bit == 0,
            (0, 1) => self.fa |= bit,
            (0, 2) => self.fa &= !bit,
            (0, 3) => self.fa ^= bit,
            (0, 4) => {
                let (a, b) = (self.fa, self.fb);
                copy(&mut self.fa, b);
                copy(&mut self.fb, a);
            }
            (0, 5) => self.kr |= bit,
            (0, 6) => copy(&mut self.fa, self.fb),
            (0, 7) => self.fa = self.fa & !0x1e | u16::from(self.r5 & 15) << 1,
            (0, 8) => self.cond &= self.fb & bit == 0,
            (0, 9) => self.fb |= bit,
            (0, 10) => self.fb &= !bit,
            (0, 11) => self.fb ^= bit,
            (0, 12) => self.cond &= (self.fa ^ self.fb) & bit != 0,
            (0, 13) => self.kr &= !bit,
            (0, 14) => copy(&mut self.fb, self.fa),
            (0, _) => self.fb = self.fb & !0x1e | u16::from(self.r5 & 15) << 1,
            (8, _) => {
                let mut lines = !(op & 7 | op >> 1 & 0x78) as u8 & 0x7f & keys;
                // Two keys on one digit line read as none.
                if lines & lines.wrapping_sub(1) != 0 {
                    lines = 0;
                }
                if lines != 0 {
                    self.cond = false;
                    if op & 8 == 0 {
                        self.kr = (self.digit as u16) << 4 | (lines.trailing_zeros() as u16) << 8;
                    }
                } else if op & 8 == 0 && self.digit != 15 {
                    self.hold = true;
                }
            }
            (_, 0) => self.hold = self.digit != usize::from(n),
            (_, 1) => self.idle = false,
            (_, 2) => self.fa = 0,
            (_, 4) => {
                self.kr = self.kr.wrapping_add(16);
                if self.kr & 0xfff0 == 0 {
                    self.kr ^= 1;
                }
            }
            (_, 5) => self.cond &= self.kr & bit == 0,
            (_, 6) if n < 2 => self.r5 = ([self.fa, self.fb][usize::from(n)] >> 1 & 15) as u8,
            (_, 7) => self.r5 = n as u8,
            (_, 8) if n == 0 => self.r5 = (self.kr >> 4 & 15) as u8,
            (_, 8) if n == 1 => self.kr = self.kr & !0xf0 | u16::from(self.r5) << 4,
            (_, 9) => self.idle = true,
            (_, 10) => self.fb = 0,
            (_, 11) => self.cond &= keys & 16 == 0,
            (_, 13) => std::mem::swap(&mut self.kr, &mut self.sr),
            _ => {}
        }
    }

    fn end_branches(&mut self) {
        self.cond |= std::mem::take(&mut self.jumped);
    }

    /// Digit arithmetic. Returns what the unit puts on the data lines.
    fn arithmetic(&mut self, op: u16, io: &Reg) -> Reg {
        self.end_branches();
        let mask = MASKS[usize::from(op >> 8 & 15)];
        let (start, end, at, value) = mask;
        let zero = [0; 16];
        let source = usize::from(op >> 3 & 31);
        let (x, y) = match source {
            0 | 1 | 8 | 9 | 24 | 25 => (Some(self.a), zero),
            2 | 3 | 10 | 11 => (None, self.b),
            4 | 5 | 12 | 13 | 28 | 29 => (Some(self.c), zero),
            6 | 7 | 14 | 15 => (None, self.d),
            16 | 17 => (Some(self.a), self.b),
            18 | 19 => (Some(self.c), self.b),
            20 | 21 => (Some(self.c), self.d),
            22 | 23 => (Some(self.a), self.d),
            _ => (None, zero),
        };
        let subtract = source & 1 != 0;
        let shift = (8..16).contains(&source);
        let mut out = zero;
        let mut result = match op & 7 {
            0 => self.a,
            3 => self.b,
            4 => self.c,
            6 => self.d,
            _ => zero,
        };
        if source < 30 {
            let (mut carry, mut previous) = (0, 0);
            for i in 0..16 {
                if i == start {
                    (carry, previous) = (0, 0);
                }
                let mut y = y[i] | io[i];
                if i == at {
                    y |= value;
                }
                let x = x.map_or(0, |x| x[i]);
                let mut sum = y + carry;
                if subtract {
                    sum = sum.wrapping_neg();
                }
                sum = sum.wrapping_add(x);
                out[i] = sum & 15;
                // The decimal point digit counts in hexadecimal.
                let base = if i == 0 { 16 } else { 10 };
                carry = u8::from(sum >= base);
                if carry != 0 {
                    sum = match (i, subtract) {
                        (0, _) => sum & 15,
                        (_, false) => sum - 10,
                        (_, true) => sum.wrapping_add(10),
                    };
                }
                if (start..=end).contains(&i) {
                    if i == start {
                        self.r5 = sum;
                    }
                    if !shift {
                        result[i] = sum;
                        self.cond &= i != end || carry == 0;
                    } else if subtract {
                        if i > start {
                            result[i - 1] = x | y;
                        }
                        if i == end {
                            result[i] = 0;
                        }
                    } else {
                        result[i] = previous;
                    }
                    previous = sum;
                }
            }
        } else if matches!(op & 7, 0 | 3 | 4 | 6) {
            // R5 goes to the lowest digit of the field with a decimal correction.
            result[start..=end].fill(0);
            result[at] = value;
            result[start] = self.r5;
            let (mut carry, low) = (0, start);
            for (i, digit) in result.iter_mut().enumerate().take(end + 1).skip(low) {
                let mut sum = *digit + carry;
                if i == at {
                    sum = (*digit | value) + carry;
                }
                let base = if i == 0 { 16 } else { 10 };
                carry = u8::from(sum >= base);
                if carry != 0 {
                    sum -= base;
                }
                if i == start {
                    self.r5 = sum;
                }
                *digit = sum;
            }
            self.cond &= carry == 0;
        }
        match op & 7 {
            0 => self.a = result,
            3 => self.b = result,
            4 => self.c = result,
            6 => self.d = result,
            _ => {}
        }
        if start <= end {
            let field = start..end + 1;
            match op & 7 {
                2 => self.a[field.clone()].swap_with_slice(&mut self.b[field]),
                5 => self.c[field.clone()].swap_with_slice(&mut self.d[field]),
                7 => self.a[field.clone()].swap_with_slice(&mut self.e[field]),
                _ => {}
            }
        }
        out
    }

    /// Chips that put data on the lines in this cycle.
    fn answer(&mut self, rom: &[u16], io: &mut Reg) {
        if let Some(n) = self.constant.take() {
            let words = &rom[CONSTANTS + n * 4..];
            *io = std::array::from_fn(|i| (words[i / 4] >> (i % 4 * 4) & 15) as u8);
        }
        for scom in &self.scoms {
            if let Access::Read(n) = scom.now {
                *io = scom.regs[n];
            }
        }
        match self.ram_now {
            Access::Read(n) => *io = self.ram[n],
            Access::Clear(n, count) => {
                let end = self.ram.len().min(n + count);
                self.ram[n..end].fill([0; 16]);
            }
            _ => {}
        }
    }

    /// Chips that store data at the end of this cycle, and those that decode the next instruction.
    fn watch(&mut self, rom: &[u16], next: u16, ext: u16, io: &Reg) {
        if next & 0x10d0 == 0xc0 && !matches!(next >> 8, 0 | 8 | 10) {
            let n = usize::from(ext >> 4 & 0x78 | ext >> 3 & 7);
            let stored = n < 64 && rom[CONSTANTS + n * 4] != crate::MISSING;
            self.constant = stored.then_some(n);
        }
        let read = next & 16 != 0;
        for scom in &mut self.scoms {
            if let Access::Write(n) = scom.now {
                scom.regs[n] = *io;
            }
            let reading = matches!(scom.now, Access::Read(_));
            scom.now = std::mem::take(&mut scom.next);
            let n = if !scom.wide && next & 0xff0f == 0xa0f {
                usize::from(next >> 5 & 7)
            } else if scom.wide && next & 0xffef == 0xa0f {
                // A chip busy sending a register sees address zero.
                if reading {
                    0
                } else {
                    usize::from(io[0])
                }
            } else {
                continue;
            };
            if (scom.first..scom.first + scom.regs.len()).contains(&n) {
                let n = n - scom.first;
                scom.next = if read {
                    Access::Read(n)
                } else {
                    Access::Write(n)
                };
            }
        }

        if let Access::Write(n) = self.ram_now {
            self.ram[n] = *io;
        }
        self.ram_now = std::mem::take(&mut self.ram_next);
        if self.cmos {
            let n = usize::from(io[1]) * 16 + usize::from(io[0]);
            if n < self.ram.len() {
                match next {
                    0xa76 => self.ram_next = Access::Write(n),
                    0xa86 => self.ram_next = Access::Read(n),
                    _ => {}
                }
            }
        } else {
            if self.ram_wait == 1 {
                let n = usize::from(io[3]) * 10 + usize::from(io[2]);
                if n < self.ram.len() {
                    self.ram_now = match io[0] {
                        0 => Access::Read(n),
                        1 => Access::Write(n),
                        2 => Access::Clear(n, 1),
                        4 => Access::Clear(n, 10),
                        _ => Access::None,
                    };
                }
            }
            self.ram_wait = self.ram_wait.saturating_sub(1);
            if next == 0xaf8 {
                self.ram_wait = 2;
            }
        }

        let byte = |n: usize| {
            rom.get(LIBRARY + n / 2)
                .map_or(0, |w| w.to_le_bytes()[n % 2])
        };
        // Data arrives one cycle after the request, together with the EXT to KR move.
        self.library.0 = self.library.1;
        self.library.1 = match next {
            0xa0e => {
                let data = byte(self.library_pc);
                self.library_pc = (self.library_pc + 1) % LIBRARY_BYTES;
                data.into()
            }
            0xa1e => {
                self.library_pc = self.library_pc / 10 + usize::from(ext >> 3 & 15) * 1000;
                0
            }
            0xa2e => {
                let digit = self.library_pc % 10;
                self.library_pc /= 10;
                digit as u16
            }
            0xa3e => (byte(self.library_pc) >> 4).into(),
            _ => 0,
        };
    }

    /// Segment drive for the digit being scanned.
    fn scan(&mut self) {
        let i = self.digit;
        self.scanned = i == 0;
        if i == 15 {
            self.lit = [0; 16];
            self.busy = false;
        }
        self.busy |= !self.idle;
        let (a, b) = (self.a[i], self.b[i]);
        if i == 15 {
            self.zero_suppressed = true;
        }
        if i == 3 || usize::from(self.r5) == i && i != 15 || b >= 8 {
            self.zero_suppressed = false;
        }
        if i == 2 {
            self.zero_suppressed = true;
        }
        let shape = if b == 7 || b == 3 || b <= 4 && self.zero_suppressed && a == 0 {
            0
        } else if b == 6 || b == 5 && a == 0 {
            MINUS
        } else if b == 5 {
            0x5c
        } else if b == 4 {
            0x20
        } else if self.b[3] == 2 {
            0x22
        } else {
            self.zero_suppressed &= a == 0;
            crate::DIGITS[usize::from(a)]
        };
        let point = if usize::from(self.r5) == i { POINT } else { 0 };
        let sign = if self.fa >> ((i + 1) % 16) & 1 != 0 {
            SIGN
        } else {
            0
        };
        self.lit[i] = shape | point | sign;
    }

    /// True after a full scan of the display.
    pub fn scanned(&self) -> bool {
        self.scanned
    }

    pub fn cells(&self) -> Vec<u32> {
        const C: u32 = 0x39;
        let digit = |i: usize| self.lit[i] & !SIGN;
        let signed = |i: usize| self.lit[i] & SIGN != 0;
        if self.compact {
            let mut cells: Vec<_> = if self.busy {
                vec![0; 12]
            } else {
                (2..14).rev().map(digit).collect()
            };
            cells[0] &= MINUS | POINT;
            if self.busy || signed(13) {
                cells[0] |= C;
            }
            return cells;
        }
        if self.busy {
            return vec![0; 14];
        }
        let sign = |on: bool| if on { MINUS } else { 0 };
        let mut cells = vec![sign(signed(1) || signed(13)) | digit(13) & POINT];
        cells.extend((3..13).rev().map(digit));
        cells.push(sign(signed(2)));
        cells.extend([digit(2), digit(1)]);
        cells
    }
}

const SIGN: u32 = 1 << 31;

impl state::State for Access {
    fn sync(&mut self, s: &mut state::Stream) {
        let mut parts = match *self {
            Self::None => (0u8, (0, 0)),
            Self::Read(at) => (1, (at, 0)),
            Self::Write(at) => (2, (at, 0)),
            Self::Clear(first, last) => (3, (first, last)),
        };
        state::State::sync(&mut parts, s);
        *self = match parts {
            (1, (at, _)) => Self::Read(at),
            (2, (at, _)) => Self::Write(at),
            (3, (first, last)) => Self::Clear(first, last),
            _ => Self::None,
        };
    }
}
state::state!(Scom { regs, next, now } skip { wide, first });
state::state!(Tms0500 {
    a, b, c, d, e, kr, sr, fa, fb, r5, cond, jumped, hold, idle, digit, op, pc, ext, constant,
    scoms, ram, ram_wait, ram_next, ram_now, library_pc, library, key, wired, radians,
    zero_suppressed, lit, busy, scanned,
} skip { cmos, compact });
