//! TI-57: one TMC1501 chip with 13-bit instructions, a three-level stack and 64-bit registers.

use crate::{MINUS, POINT};

type Reg = [u8; 16];

/// Cycles without a display instruction after which the digits go dark.
const DARK: u32 = 50;

#[derive(Default)]
pub struct Tms1500 {
    /// A, B, C and D.
    reg: [Reg; 4],
    x: [Reg; 8],
    y: [Reg; 8],
    page: usize,
    r5: u8,
    cond: bool,
    hex: bool,
    pc: u16,
    stack: [u16; 3],
    pub key: Option<u16>,
    shown: [Reg; 2],
    age: u32,
}

impl Tms1500 {
    /// Runs one instruction and returns its length. A display instruction scans all digits.
    pub fn step(&mut self, rom: &[u16]) -> u32 {
        let op = rom[usize::from(self.pc)];
        self.pc = (self.pc + 1) & 0x7ff;
        let mut cost = 1;
        if op & 0x1800 == 0x1800 {
            if self.cond == (op >> 10 & 1 != 0) {
                self.pc = self.pc & 0x400 | op & 0x3ff;
            }
            self.cond = false;
        } else if op & 0x1000 != 0 {
            self.stack = [self.pc, self.stack[0], self.stack[1]];
            self.pc = op & 0x7ff;
            self.cond = false;
        } else if op & 0xf00 == 0xe00 {
            match op & 15 {
                0 => self.reg[0] = self.y[self.page],
                1 => self.page = usize::from(op >> 4 & 7),
                2 => self.pc = self.r5.into(),
                3 => {
                    self.cond = false;
                    self.pc = self.stack[0];
                    self.stack = [self.stack[1], self.stack[2], self.stack[2]];
                }
                4 => self.x[self.page] = self.reg[0],
                5 => self.reg[0] = self.x[self.page],
                6 => self.y[self.page] = self.reg[0],
                7 => {
                    if let Some(code) = self.key {
                        self.r5 = code as u8;
                        self.cond = true;
                    }
                    self.shown = [self.reg[0], self.reg[1]];
                    self.age = 0;
                    cost = 32;
                }
                8 => self.hex = false,
                9 => self.hex = true,
                10 => self.page = usize::from(self.r5 & 7),
                _ => {}
            }
        } else if op & 0xf00 == 0xc00 {
            let digit = &mut self.reg[usize::from(op >> 6 & 3)][usize::from(op >> 4 & 3) + 12];
            let bit = 1 << (op >> 2 & 3);
            match op & 3 {
                0 => *digit |= bit,
                1 => *digit &= !bit,
                2 => self.cond |= *digit & bit != 0,
                _ => *digit ^= bit,
            }
        } else {
            self.arithmetic(op);
        }
        self.age = self.age.saturating_add(1);
        cost
    }

    fn arithmetic(&mut self, op: u16) {
        let (low, high) = match op >> 8 {
            0 => (12, 12),
            1 => (0, 15),
            2 => (2, 12),
            3 => (0, 12),
            4 => (2, 2),
            5 => (0, 1),
            7 => (0, 13),
            8 => (14, 14),
            9 => (13, 15),
            10 => (14, 15),
            13 => (13, 13),
            15 => (15, 15),
            _ => return,
        };
        let left = usize::from(op >> 6 & 3);
        let from = usize::from(op >> 3 & 7);
        let inverse = op & 1 != 0;
        let mut right = [0; 16];
        match from {
            0..=3 => right = self.reg[from],
            4 => right[low] = 1,
            6 | 7 => {
                right[low] = self.r5 & 15;
                if from == 7 && high > low {
                    right[low + 1] = self.r5 >> 4;
                }
            }
            _ => {}
        }
        let x = self.reg[left];
        let mut out = x;
        let mut to = Some(left);
        match (op >> 1 & 3, from) {
            (3, _) if inverse => out = right,
            (3, _) => {
                // A swaps with the right operand, and R5 follows the old A.
                out = self.reg[0];
                self.reg[0][low..=high].copy_from_slice(&right[low..=high]);
                to = (from < 4).then_some(from);
            }
            (_, 5) => {
                let field = &mut out[low..=high];
                if inverse {
                    field.rotate_left(1);
                    *field.last_mut().unwrap() = 0;
                } else {
                    field.rotate_right(1);
                    field[0] = 0;
                }
            }
            (target, _) => {
                to = match target {
                    0 => Some(left),
                    1 if from < 4 => Some(from),
                    _ => None,
                };
                let base = if self.hex || low >= 13 { 16 } else { 10 };
                let mut carry = 0;
                for i in low..=high {
                    let y = right[i] + carry;
                    let (value, over) = if !inverse {
                        let sum = x[i] + y;
                        (if sum >= base { sum - base } else { sum }, sum >= base)
                    } else if x[i] >= y {
                        (x[i] - y, false)
                    } else {
                        (base + x[i] - y, true)
                    };
                    out[i] = value;
                    carry = u8::from(over);
                }
                self.cond |= carry != 0;
            }
        }
        if let Some(to) = to {
            self.reg[to][low..=high].copy_from_slice(&out[low..=high]);
        }
        self.r5 = out[low];
        if high > low {
            self.r5 = self.r5.wrapping_add(out[low + 1] << 4);
        }
    }

    pub fn cells(&self) -> Vec<u32> {
        let [digits, marks] = &self.shown;
        (0..12)
            .rev()
            .map(|i| {
                if self.age > DARK || marks[i] & 8 != 0 && marks[i] & 2 == 0 {
                    return 0;
                }
                let shape = match marks[i] {
                    m if m & 8 != 0 => 0,
                    m if m & 1 != 0 => MINUS,
                    _ => crate::DIGITS[usize::from(digits[i] & 15)],
                };
                shape | if marks[i] & 2 != 0 { POINT } else { 0 }
            })
            .collect()
    }
}

state::state!(Tms1500 {
    reg, x, y, page, r5, cond, hex, pc, stack, key, shown, age,
});
