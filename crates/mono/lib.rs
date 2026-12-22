use sha2::{Digest, Sha256};

/// Restricted execution of the two identified PE display subroutines.
/// Only authenticated, fixed control flow and in-range coordinates are accepted.
pub struct Display<'a> {
    code: &'a [u8],
    frame: [u8; 1024],
}

impl<'a> Display<'a> {
    pub fn load(code: &'a [u8]) -> Option<Self> {
        match format!("{:x}", Sha256::digest(code)).as_str() {
            "7ac7ef2212149cb36f858ca3cfedb709b9982e2917f97dc148dd8b35a756122f"
            | "f519e5efe9e9a06673d31db0230f737d6e929a5e6437bcffa287829f478350a4" => Some(Self {
                code,
                frame: [0; 1024],
            }),
            _ => None,
        }
    }

    pub fn frame(&self) -> &[u8; 1024] {
        &self.frame
    }

    pub fn clear(&mut self) {
        self.run(0, 0, 0, false);
    }

    pub fn pixel(&mut self, x: u8, y: u8, on: bool) -> bool {
        if x >= 128 || y >= 64 {
            return false;
        }
        self.run(80, x, y, on);
        true
    }

    // Only the reachable instructions for nonnegative x and y. The stack
    // arguments are immutable and the mask call is the only nested call.
    fn run(&mut self, mut pc: usize, x: u8, y: u8, on: bool) {
        let word = |i: usize| u32::from_le_bytes(self.code[i..i + 4].try_into().unwrap()) as usize;
        let base = word(9);
        let (mut a, mut c, mut d, mut si, mut di) = (0usize, 0u8, 0usize, 0usize, 0usize);
        let mut count = 0;
        let mut ret = None;
        let mut zero = false;
        loop {
            let ins = &self.code[pc..];
            pc += match ins {
                [0x56 | 0x57 | 0x5e | 0x5f, ..] => 1,
                [0xb9, ..] => {
                    count = word(pc + 1);
                    5
                }
                [0x33, 0xc0, ..] => {
                    a = 0;
                    2
                }
                [0xbf, ..] => {
                    di = word(pc + 1);
                    5
                }
                [0xf3, 0xab, ..] => {
                    self.frame[di - base..di - base + count * 4].fill(a as u8);
                    2
                }
                [0x8b, 0x74, 0x24, 8, ..] => {
                    si = x as usize;
                    4
                }
                [0xe8, ..] => {
                    ret = Some(pc + 5);
                    pc = (pc + 5).wrapping_add_signed(word(pc + 1) as i32 as isize);
                    continue;
                }
                [0x8b, 0x44, 0x24, 4, ..] => {
                    a = si;
                    4
                }
                [0x25, ..] => {
                    a &= word(pc + 1);
                    5
                }
                [0x79, n, ..] => 2 + *n as usize,
                [0x8a, 0x80, ..] => {
                    a = self.code[161 + a] as usize;
                    6
                }
                [0xc3, ..] => {
                    if let Some(next) = ret.take() {
                        pc = next;
                        continue;
                    } else {
                        return;
                    }
                }
                [0x8a, 0xc8, ..] => {
                    c = a as u8;
                    2
                }
                [0x8a, 0x44, 0x24, 0x14, ..] => {
                    a = on as usize;
                    4
                }
                [0x83, 0xc4, 4, ..] => 3,
                [0x84, 0xc0, ..] => {
                    zero = a == 0;
                    2
                }
                [0x8b, 0xc6, ..] => {
                    a = si;
                    2
                }
                [0x99, ..] => {
                    d = 0;
                    1
                }
                [0x74, n, ..] => 2 + if zero { *n as usize } else { 0 },
                [0x83, 0xe2, n, ..] => {
                    d &= *n as usize;
                    3
                }
                [0x03, 0xc2, ..] => {
                    a += d;
                    2
                }
                [0x8b, 0x54, 0x24, 8, ..] => {
                    d = y as usize;
                    4
                }
                [0xc1, 0xf8, n, ..] => {
                    a >>= *n;
                    3
                }
                [0xc1, 0xe2, n, ..] => {
                    d <<= *n;
                    3
                }
                [0xf6, 0xd1, ..] => {
                    c = !c;
                    2
                }
                [0x8d, 0x84, 0x10, ..] => {
                    a += d + word(pc + 3);
                    7
                }
                [0x08, 8, ..] => {
                    self.frame[a - base] |= c;
                    2
                }
                [0x20, 8, ..] => {
                    self.frame[a - base] &= c;
                    2
                }
                _ => unreachable!("unexpected instruction at {pc}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unknown() {
        assert!(Display::load(&[0; 169]).is_none());
    }
}

#[cfg(feature = "unicorn-engine")]
pub mod guest;
