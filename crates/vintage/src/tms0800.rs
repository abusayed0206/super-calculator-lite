//! TI Datamath and Sinclair Scientific: one TMS0800 chip, 320 instructions and three registers.

use crate::{MINUS, POINT};

/// Eleven digits in display order, most significant first.
type Reg = [u8; 11];

/// Constant digits of the sixteen fields. A space is outside the field.
const TI: [&[u8; 11]; 16] = [
    b"          7",
    b"         4 ",
    b"        1  ",
    b"       0   ",
    b"      0    ",
    b"     0     ",
    b"    0      ",
    b" 0         ",
    b"1          ",
    b"        000",
    b"01         ",
    b"000000001  ",
    b"000000000  ",
    b"         01",
    b"         00",
    b"00000000000",
];
const SINCLAIR: [&[u8; 11]; 16] = [
    b"00000000000",
    b"5          ",
    b"  00       ",
    b"    1      ",
    b"    0000000",
    b"          1",
    b"  01       ",
    b" 5         ",
    b"000000     ",
    b"0001       ",
    b"    0000001",
    b"     1     ",
    b"    00005  ",
    b"    00001  ",
    b"    4      ",
    b"    0      ",
];
/// The clear key resets the program counter instead of joining the key matrix.
const CLEAR: u16 = 0x21;

#[derive(Default)]
pub struct Tms0800 {
    sinclair: bool,
    a: Reg,
    b: Reg,
    c: Reg,
    fa: Reg,
    fb: Reg,
    cond: bool,
    pc: u16,
    /// Digit line being scanned, 0 to 9.
    digit: u16,
    pub key: Option<u16>,
    dark: bool,
}

impl Tms0800 {
    pub fn new(sinclair: bool) -> Self {
        Self {
            sinclair,
            ..Self::default()
        }
    }

    pub fn step(&mut self, rom: &[u16]) {
        // Key codes hold the input line (KN, KO, KP) and the digit line, both from one.
        let line = match self.key {
            Some(CLEAR) => {
                self.pc = 0;
                0
            }
            Some(key) if key & 15 == self.digit + 1 => key >> 4,
            _ => 0,
        };
        let op = rom.get(usize::from(self.pc)).copied().unwrap_or(0);
        let target = op & 0x1ff;
        let mut next = self.pc + 1;
        let last = self.digit == 9;
        match op >> 9 {
            0 | 1 => {
                if self.cond == (op >> 9 == 1) {
                    next = target;
                }
                self.cond = false;
            }
            2 if op & 0x100 == 0 => {
                if line == 2 + (op >> 7 & 1) {
                    next = target;
                }
                self.cond = false;
            }
            2 => {
                let mask = self.mask(op);
                let field = (0..11).filter(|&i| mask[i] != b' ');
                match op >> 4 & 15 {
                    1 => {
                        self.dark = true;
                        next = self.pc;
                    }
                    2 => next = if line != 0 { target } else { self.pc },
                    3 => field.for_each(|i| self.fb[i] = 1),
                    4 => field.for_each(|i| self.fa[i] = 1),
                    5 => {
                        if !last {
                            next = self.pc;
                        }
                        self.cond = false;
                    }
                    6 => {
                        self.dark = false;
                        self.cond = line != 0;
                        if line == 0 && !last {
                            next = self.pc;
                        }
                    }
                    7 => field.for_each(|i| self.fb[i] = 0),
                    8 => field.for_each(|i| self.fa[i] = 0),
                    9 => self.cond |= field.into_iter().any(|i| self.fb[i] != 0),
                    10 => self.cond |= field.into_iter().any(|i| self.fa[i] != 0),
                    11 => field.for_each(|i| self.fb[i] ^= 1),
                    12 => field.for_each(|i| self.fa[i] ^= 1),
                    13 => self.cond |= field.into_iter().any(|i| self.fa[i] != self.fb[i]),
                    15 => field.for_each(|i| std::mem::swap(&mut self.fa[i], &mut self.fb[i])),
                    _ => {}
                }
            }
            _ => {
                self.arithmetic(op);
                if op >> 4 & 31 == 26 && line != 1 && !last {
                    next = self.pc;
                }
            }
        }
        self.pc = next & 0x1ff;
        self.digit = (self.digit + 1) % 10;
    }

    fn mask(&self, op: u16) -> &'static [u8; 11] {
        [TI, SINCLAIR][usize::from(self.sinclair)][usize::from(op & 15)]
    }

    fn arithmetic(&mut self, op: u16) {
        let mask = self.mask(op);
        let k: Reg = mask.map(|c| c.saturating_sub(b'0'));
        let (a, b, c) = (self.a, self.b, self.c);
        let none = [0; 11];
        // Operands, then the destination and whether to subtract. Copies add zero.
        let (x, y, to, sub) = match (op >> 4 & 31, self.sinclair) {
            (0, _) => (a, b, 0, false),
            (1 | 26, _) => (a, k, 0, false),
            (2, _) => (a, k, 2, false),
            (3, true) => (c, b, 1, false),
            (3, false) => return self.copy(mask, b, 0),
            (4, _) => return self.copy(mask, b, 2),
            (5, _) => (c, k, 0, false),
            (6, _) => (c, k, 1, false),
            (7, _) => (a, b, 0, true),
            (8, _) => (a, b, 2, true),
            (9, _) => (a, k, 0, true),
            (10, _) => (c, b, 2, true),
            (11, _) => (c, k, 2, true),
            (12, _) => (a, b, 3, true),
            (13, _) => (a, k, 3, true),
            (14, _) => (c, b, 3, true),
            (15, _) => (c, k, 3, true),
            (n @ 16..=18, _) => return self.copy(mask, k, usize::from(n - 16)),
            (19, _) => {
                self.copy(mask, b, 0);
                return self.copy(mask, a, 1);
            }
            (n @ 20..=25, _) => {
                let to = usize::from((n - 20) % 3);
                let source = [a, b, c][to];
                let field: Vec<_> = (0..11).filter(|&i| mask[i] != b' ').collect();
                let mut out = none;
                for pair in field.windows(2) {
                    if n < 23 {
                        out[pair[0]] = source[pair[1]];
                    } else {
                        out[pair[1]] = source[pair[0]];
                    }
                }
                return self.copy(mask, out, to);
            }
            (27, true) => (c, b, 0, true),
            (28, true) => (c, k, 1, true),
            (n @ (27 | 28), false) => {
                // Hexadecimal, for the minus sign code, and without a condition.
                self.add(mask, a, k, 0, n == 28, 16);
                self.cond = false;
                return;
            }
            (29, _) => (c, k, 2, false),
            (30, _) => (a, b, 2, false),
            _ => (c, b, 2, false),
        };
        self.add(mask, x, y, to, sub, 10);
    }

    fn copy(&mut self, mask: &[u8; 11], from: Reg, to: usize) {
        let reg = [&mut self.a, &mut self.b, &mut self.c];
        for i in (0..11).filter(|&i| mask[i] != b' ') {
            reg[to][i] = from[i];
        }
    }

    fn add(&mut self, mask: &[u8; 11], x: Reg, y: Reg, to: usize, sub: bool, base: i8) {
        let (mut out, mut carry) = (x, false);
        for i in (0..11).rev().filter(|&i| mask[i] != b' ') {
            let (x, y) = (x[i] as i8, y[i] as i8 + i8::from(carry));
            let sum = if sub { x - y } else { x + y };
            carry = if sub { sum < 0 } else { sum >= base };
            out[i] = match (carry, sub) {
                (false, _) => sum,
                (_, true) => sum + base,
                (_, false) => sum - base,
            } as u8;
        }
        self.cond |= carry;
        if to < 3 {
            self.copy(mask, out, to);
        }
    }

    pub fn cells(&self) -> Vec<u32> {
        if self.dark {
            return vec![0; 9];
        }
        let shape = |digit: u8| crate::DIGITS[usize::from(digit & 15)];
        if self.sinclair {
            // Sign, five digits, then the exponent. The point is fixed after the first digit.
            let sign = |digit: u8| if digit == 0 { 0 } else { MINUS };
            let mut cells = vec![sign(self.a[0])];
            cells.extend(self.a[4..9].iter().map(|&d| shape(d)));
            cells[1] |= POINT;
            cells.extend([sign(self.a[1]), shape(self.a[2]), shape(self.a[3])]);
            return cells;
        }
        let mut leading = true;
        (0..9)
            .map(|i| {
                let digit = self.a[i];
                leading &= i != 8 && digit == 0;
                let cell = match digit {
                    0 if leading => 0,
                    14 => MINUS,
                    _ => shape(digit),
                };
                leading &= self.b[i + 1] != 2;
                cell | if self.b[i] == 2 { POINT } else { 0 }
            })
            .collect()
    }
}

state::state!(Tms0800 { a, b, c, fa, fb, cond, pc, digit, key, dark } skip { sinclair });
