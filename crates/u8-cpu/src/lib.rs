// Ported from SimU8's nX-U8/100 core (GPL-3.0-or-later).
// Original source: SimU8, src/core.c.

#![forbid(unsafe_code)]

/// Memory interface used by the CPU core. Addresses are linear 20-bit values.
pub trait Bus {
    fn read_code(&mut self, addr: u32) -> u8;
    fn read_data(&mut self, addr: u32) -> u8;
    fn write_data(&mut self, addr: u32, value: u8);
}

/// nX-U8 processor state. `r[0]` is the low byte of ER0, etc.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cpu {
    pub r: [u8; 16],
    pub pc: u16,
    pub csr: u8,
    pub dsr: u8,
    pub ea: u16,
    pub sp: u16,
    pub psw: u8,
    pub lr: u16,
    pub lcsr: u8,
    pub elr: [u16; 4],
    pub ecsr: [u8; 4],
    pub epsw: [u8; 4],
    ea_inc_delay: bool,
    next_data_dsr: bool,
}

const C: u8 = 0x80;
const Z: u8 = 0x40;
const S: u8 = 0x20;
const OV: u8 = 0x10;
const MIE: u8 = 0x08;
const HC: u8 = 0x04;

impl Cpu {
    pub fn pc(&self) -> u32 {
        ((self.csr as u32) << 16) | self.pc as u32
    }

    pub fn mie(&self) -> bool {
        self.psw & MIE != 0
    }

    pub fn elevel(&self) -> u8 {
        self.psw & 3
    }

    pub fn reset(&mut self, bus: &mut impl Bus) {
        self.sp = self.code_word(bus, 0, 0);
        self.pc = self.code_word(bus, 0, 2);
        self.csr = 0;
        self.dsr = 0;
        self.psw = 0;
        self.ea_inc_delay = false;
        self.next_data_dsr = false;
    }

    /// Accept an exception at the given level and code-word vector index.
    pub fn raise(&mut self, bus: &mut impl Bus, level: u8, vector_index: u8) {
        let level = level.min(3);
        self.elr[level as usize] = self.pc;
        self.ecsr[level as usize] = self.csr;
        self.epsw[level as usize] = self.psw;
        self.psw = (self.psw & !3) | level;
        if level == 1 {
            self.psw &= !MIE;
        }
        self.csr = 0;
        self.pc = self.code_word(bus, 0, (vector_index as u16).wrapping_mul(2));
    }

    pub fn step(&mut self, bus: &mut impl Bus) -> Result<(), String> {
        let old_pc = self.pc();
        let word = self.code_word(bus, self.csr, self.pc);
        self.pc = self.pc.wrapping_add(2) & 0xfffe;
        let di = (((word >> 8) & 0xf0) | (word & 0x0f)) as u8;
        let dn = ((word >> 8) & 0x0f) as usize;
        let sn = ((word >> 4) & 0x0f) as usize;
        let imm = word as u8;
        let mut dsr_prefix = false;
        let mut ea_inc = false;

        match di {
            0x00..=0x7f => {
                let op = di >> 4;
                let v = match op {
                    0 => imm,
                    1 => self.add8(self.r[dn], imm, false),
                    2 => self.r[dn] & imm,
                    3 => self.r[dn] | imm,
                    4 => self.r[dn] ^ imm,
                    5 => {
                        self.sub8(self.r[dn], imm, true);
                        self.r[dn]
                    }
                    6 => self.add8(self.r[dn], imm, true),
                    _ => {
                        self.sub8(self.r[dn], imm, false);
                        self.r[dn]
                    }
                };
                if op <= 4 || op == 6 {
                    self.r[dn] = v;
                }
                if matches!(op, 0 | 2..=4) {
                    self.set_sz8(v);
                }
            }
            0x80..=0x8e => {
                let dst = self.r[dn];
                let src = self.r[sn];
                match di {
                    0x80 => {
                        self.r[dn] = src;
                        self.set_sz8(src);
                    }
                    0x81 => self.r[dn] = self.add8(dst, src, false),
                    0x82 => {
                        self.r[dn] = dst & src;
                        self.set_sz8(self.r[dn]);
                    }
                    0x83 => {
                        self.r[dn] = dst | src;
                        self.set_sz8(self.r[dn]);
                    }
                    0x84 => {
                        self.r[dn] = dst ^ src;
                        self.set_sz8(self.r[dn]);
                    }
                    0x85 => {
                        self.sub8(dst, src, true);
                    }
                    0x86 => self.r[dn] = self.add8(dst, src, true),
                    0x87 => {
                        self.sub8(dst, src, false);
                    }
                    0x88 => self.r[dn] = self.sub8(dst, src, false),
                    0x89 => self.r[dn] = self.sub8(dst, src, true),
                    0x8a => self.r[dn] = self.shl(dst, src),
                    0x8b => {
                        let n = src & 7;
                        if n != 0 {
                            let v = ((dst as u16) << 8) | self.r[(dn + 15) & 15] as u16;
                            let shifted = v >> (8 - n);
                            self.set_flag(C, shifted & 0x100 != 0);
                            self.r[dn] = shifted as u8;
                        }
                    }
                    0x8c => self.r[dn] = self.shr(dst, src),
                    0x8d => {
                        let n = src & 7;
                        if n != 0 {
                            let v = ((self.r[(dn + 1) & 15] as u16) << 9) | ((dst as u16) << 1);
                            let shifted = v >> n;
                            self.set_flag(C, shifted & 1 != 0);
                            self.r[dn] = (shifted >> 1) as u8;
                        }
                    }
                    0x8e => self.r[dn] = self.sar(dst, src),
                    _ => unreachable!(),
                }
            }
            0x8f => match word & 0xf0ff {
                0x801f => self.r[dn] = self.daa(self.r[dn]),
                0x803f => self.r[dn] = self.das(self.r[dn]),
                0x805f => self.r[dn] = self.neg(self.r[dn]),
                _ if word & 0xf11f == 0x810f => {
                    let v = self.r[sn];
                    self.set_sz8(v);
                    self.r[dn] = if v & 0x80 != 0 { 0xff } else { 0 };
                }
                _ => return Err(Self::bad_opcode(old_pc, word)),
            },
            0x90..=0x93 => {
                let is_word = di == 0x92 || di == 0x93;
                let store = di == 0x91 || di == 0x93;
                let mode = if word & (if is_word { 0x0110 } else { 0x0010 }) == 0 {
                    0
                } else {
                    match (word & if is_word { 0xf1ff } else { 0xf0ff }, di) {
                        (0x9010, 0x90) | (0x9011, 0x91) | (0x9012, 0x92) | (0x9013, 0x93) => 1,
                        (0x9030, 0x90) | (0x9031, 0x91) | (0x9032, 0x92) | (0x9033, 0x93) => 2,
                        (0x9050, 0x90) | (0x9051, 0x91) | (0x9052, 0x92) | (0x9053, 0x93) => 3,
                        _ => return Err(Self::bad_opcode(old_pc, word)),
                    }
                };
                let addr = match mode {
                    0 => self.er(sn >> 1),
                    1 => self.fetch_word(bus),
                    2 | 3 => self.ea,
                    _ => unreachable!(),
                };
                if store {
                    let value = if is_word {
                        self.er(dn >> 1) as u64
                    } else {
                        self.r[dn] as u64
                    };
                    self.write_data(bus, addr, if is_word { 2 } else { 1 }, value);
                } else {
                    let value = self.read_data(bus, addr, if is_word { 2 } else { 1 }) as u16;
                    if is_word {
                        self.set_er(dn >> 1, value);
                        self.set_sz16(value);
                    } else {
                        self.r[dn] = value as u8;
                        self.set_sz8(value as u8);
                    }
                }
                if mode == 3 {
                    self.ea = self.ea.wrapping_add(if is_word { 2 } else { 1 });
                    if is_word {
                        self.ea &= 0xfffe;
                    }
                    ea_inc = true;
                }
            }
            0x94..=0x97 => {
                let load = di == 0x94 || di == 0x96;
                let width = if di == 0x94 || di == 0x95 { 4 } else { 8 };
                let valid = match width {
                    4 => {
                        word & 0xf3ff == if load { 0x9034 } else { 0x9035 }
                            || word & 0xf3ff == if load { 0x9054 } else { 0x9055 }
                    }
                    _ => {
                        word & 0xf7ff == if load { 0x9036 } else { 0x9037 }
                            || word & 0xf7ff == if load { 0x9056 } else { 0x9057 }
                    }
                };
                if !valid {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let increment = word & 0x0040 != 0;
                let addr = self.ea;
                let val = if load {
                    self.read_data(bus, addr, width)
                } else {
                    self.xr_or_qr(dn, width)
                };
                if load {
                    self.set_xr_or_qr(dn, width, val);
                } else {
                    self.write_data(bus, addr, width, val);
                }
                if load {
                    self.set_sz_width(val, width);
                }
                if increment {
                    self.ea = self.ea.wrapping_add(width as u16) & 0xfffe;
                    ea_inc = true;
                }
            }
            0x98 | 0x99 => {
                if word & 0xf01f != if di == 0x98 { 0x9008 } else { 0x9009 } {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let addr = self.er(sn >> 1).wrapping_add(self.fetch_word(bus));
                if di == 0x98 {
                    let v = self.read_data(bus, addr, 1) as u8;
                    self.r[dn] = v;
                    self.set_sz8(v);
                } else {
                    self.write_data(bus, addr, 1, self.r[dn] as u64);
                }
            }
            0x9a..=0x9e => {
                if word & 0x0080 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let count = sn as u32;
                match di {
                    0x9a => self.r[dn] = self.shl(self.r[dn], count as u8),
                    0x9b => {
                        if count != 0 {
                            let v = ((self.r[dn] as u16) << 8) | self.r[(dn + 15) & 15] as u16;
                            let x = v >> (8 - count);
                            self.set_flag(C, x & 0x100 != 0);
                            self.r[dn] = x as u8;
                        }
                    }
                    0x9c => self.r[dn] = self.shr(self.r[dn], count as u8),
                    0x9d => {
                        if count != 0 {
                            let x = (((self.r[(dn + 1) & 15] as u16) << 9)
                                | ((self.r[dn] as u16) << 1))
                                >> count;
                            self.set_flag(C, x & 1 != 0);
                            self.r[dn] = (x >> 1) as u8;
                        }
                    }
                    _ => self.r[dn] = self.sar(self.r[dn], count as u8),
                }
            }
            0x9f => {
                if word & 0x0f00 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.dsr = self.r[sn];
                dsr_prefix = true;
            }
            0xa0..=0xa2 => {
                let bit = (sn & 7) as u8;
                let mem = word & 0x0080 != 0;
                if mem && word & 0x0f80 != 0x0080 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let addr = if mem { self.fetch_word(bus) } else { dn as u16 };
                let old = if mem {
                    self.read_data(bus, addr, 1) as u8
                } else {
                    self.r[dn]
                };
                match di {
                    0xa0 => {
                        let new = old | (1 << bit);
                        self.set_flag(Z, old & (1 << bit) == 0);
                        if mem {
                            self.write_data(bus, addr, 1, new as u64);
                        } else {
                            self.r[dn] = new;
                        }
                    }
                    0xa1 => self.set_flag(Z, old & (1 << bit) == 0),
                    _ => {
                        let new = old & !(1 << bit);
                        self.set_flag(Z, old & (1 << bit) == 0);
                        if mem {
                            self.write_data(bus, addr, 1, new as u64);
                        } else {
                            self.r[dn] = new;
                        }
                    }
                }
            }
            0xa3 => {
                if word & 0x00f0 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.r[dn] = self.psw;
            }
            0xa4 => {
                if word & 0x00f0 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                if self.elevel() != 0 {
                    self.r[dn] = self.epsw[self.elevel() as usize];
                }
            }
            0xa5 => {
                if word & 0x01f0 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.set_er(dn >> 1, self.saved_context().0);
            }
            0xa6 | 0xae | 0xfd => {
                return Err(format!(
                    "unimplemented opcode 0x{word:04x} at 0x{old_pc:05x}"
                ))
            }
            0xa7 => {
                if word & 0x00f0 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.r[dn] = self.saved_context().1;
            }
            0xa8 | 0xa9 => {
                if word & 0xf11f != if di == 0xa8 { 0xa008 } else { 0xa009 } {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let addr = self.er(sn >> 1).wrapping_add(self.fetch_word(bus));
                if di == 0xa8 {
                    let v = self.read_data(bus, addr, 2) as u16;
                    self.set_er(dn >> 1, v);
                    self.set_sz16(v);
                } else {
                    self.write_data(bus, addr, 2, self.er(dn >> 1) as u64);
                }
            }
            0xaa => {
                if word & 0x01f0 == 0x0010 {
                    self.set_er(dn >> 1, self.sp);
                } else if word & 0x0f10 == 0x0100 {
                    self.sp = self.er(sn >> 1);
                } else {
                    return Err(Self::bad_opcode(old_pc, word));
                }
            }
            0xab => {
                if word & 0x0f00 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.psw = self.r[sn];
            }
            0xac => {
                if word & 0x0f00 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let l = self.elevel() as usize;
                if l != 0 {
                    self.epsw[l] = self.r[sn];
                }
            }
            0xad => {
                if word & 0x01f0 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let value = self.er(dn >> 1);
                if self.elevel() == 0 {
                    self.lr = value;
                } else {
                    self.elr[self.elevel() as usize] = value;
                }
            }
            0xaf => {
                if word & 0x0f00 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let value = self.r[sn] & 0x0f;
                if self.elevel() == 0 {
                    self.lcsr = value;
                } else {
                    self.ecsr[self.elevel() as usize] = value;
                }
            }
            0xb0..=0xbf | 0xd0..=0xdf => {
                let width = if di >> 4 == 0xb { 2 } else { 1 };
                if width == 2 && dn & 1 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let operation = (word >> 6) & 3;
                let base_reg = if word & 0x40 == 0 { 12 } else { 14 };
                let addr = self
                    .er(base_reg / 2)
                    .wrapping_add(Self::sign_extend(word & 0x3f, 6));
                if operation < 2 {
                    let value = self.read_data(bus, addr, width) as u16;
                    if width == 2 {
                        self.set_er(dn >> 1, value);
                        self.set_sz16(value);
                    } else {
                        self.r[dn] = value as u8;
                        self.set_sz8(value as u8);
                    }
                } else {
                    let value = if width == 2 {
                        self.er(dn >> 1) as u64
                    } else {
                        self.r[dn] as u64
                    };
                    self.write_data(bus, addr, width, value);
                }
            }
            0xc0..=0xcf => {
                let c = self.psw & C != 0;
                let z = self.psw & Z != 0;
                let s = self.psw & S != 0;
                let o = self.psw & OV != 0;
                let condition = match (word >> 8) & 15 {
                    0 => !c,
                    1 => c,
                    2 => !c && !z,
                    3 => c || z,
                    4 => !(o ^ s),
                    5 => o ^ s,
                    6 => !(o ^ s) && !z,
                    7 => (o ^ s) || z,
                    8 => !z,
                    9 => z,
                    10 => !o,
                    11 => o,
                    12 => !s,
                    13 => s,
                    14 => true,
                    _ => return Err(Self::bad_opcode(old_pc, word)),
                };
                if condition {
                    self.pc = self
                        .pc
                        .wrapping_add(Self::sign_extend(imm as u16, 8).wrapping_mul(2))
                        & 0xfffe;
                }
            }
            0xe0..=0xef => {
                if word & 0x0180 == 0 {
                    let v = Self::sign_extend(word & 0x7f, 7);
                    self.set_er(dn >> 1, v);
                    self.set_sz16(v);
                } else if word & 0x0180 == 0x80 {
                    let v = self.add16(self.er(dn >> 1), Self::sign_extend(word & 0x7f, 7));
                    self.set_er(dn >> 1, v);
                } else {
                    match word & 0x0f00 {
                        0x0100 => self.sp = self.sp.wrapping_add(Self::sign_extend(imm as u16, 8)),
                        0x0300 => {
                            self.dsr = imm;
                            dsr_prefix = true;
                        }
                        0x0500 if imm < 64 => self.raise(bus, 1, 0x40 + imm),
                        0x0500 => {}
                        0x0900 => self.psw = imm,
                        0x0b00 if word == 0xeb7f => self.psw &= !C,
                        0x0b00 if word == 0xebf7 => self.psw &= !MIE,
                        0x0d00 if word == 0xed08 => self.psw |= MIE,
                        0x0d00 if word == 0xed80 => self.psw |= C,
                        _ => return Err(Self::bad_opcode(old_pc, word)),
                    }
                }
            }
            0xf0 | 0xf1 => {
                if word & 0x00f0 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                if di == 0xf1 {
                    self.lr = self.pc.wrapping_add(2) & 0xfffe;
                    self.lcsr = self.csr;
                }
                let target = self.fetch_word(bus);
                self.csr = dn as u8;
                self.pc = target & 0xfffe;
            }
            0xf2 | 0xf3 => {
                if word & 0x0f10 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                if di == 0xf3 {
                    self.lr = self.pc;
                    self.lcsr = self.csr;
                }
                self.pc = self.er(sn >> 1) & 0xfffe;
            }
            0xf4 => {
                if word & 0x0100 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let product = self.r[dn] as u16 * self.r[sn] as u16;
                self.set_er(dn >> 1, product);
                self.set_flag(Z, product == 0);
            }
            0xf5..=0xf7 => {
                if word & 0x0110 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let a = self.er(dn >> 1);
                let b = self.er(sn >> 1);
                match di {
                    0xf5 => {
                        self.set_er(dn >> 1, b);
                        self.set_sz16(b);
                    }
                    0xf6 => {
                        let value = self.add16(a, b);
                        self.set_er(dn >> 1, value);
                    }
                    _ => {
                        self.sub16(a, b);
                    }
                }
            }
            0xf9 => {
                if word & 0x0100 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                let dividend = self.er(dn >> 1);
                let divisor = self.r[sn] as u16;
                self.set_flag(Z, dividend < divisor);
                self.set_flag(C, divisor == 0);
                if divisor == 0 {
                    self.r[sn] = dividend as u8;
                    self.set_er(dn >> 1, 0xffff);
                } else {
                    self.r[sn] = (dividend % divisor) as u8;
                    self.set_er(dn >> 1, dividend / divisor);
                }
            }
            0xfa => {
                if word & 0x0010 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.ea = self.er(sn >> 1);
            }
            0xfb => {
                if word & 0x0010 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.ea = self.fetch_word(bus).wrapping_add(self.er(sn >> 1));
            }
            0xfc => {
                if word & 0x0010 != 0 {
                    return Err(Self::bad_opcode(old_pc, word));
                }
                self.ea = self.fetch_word(bus);
            }
            0xfe => self.push_pop(bus, word, dn, old_pc)?,
            0xff => match word {
                0xfe0f => self.return_from_interrupt(),
                0xfe1f => {
                    self.csr = self.lcsr;
                    self.pc = self.lr;
                }
                0xfe2f | 0xfe3f => {
                    let old_c = self.psw & C;
                    let old = self.read_data(bus, self.ea, 1) as u8;
                    let new = if word == 0xfe2f {
                        self.add8(old, 1, false)
                    } else {
                        self.sub8(old, 1, false)
                    };
                    self.set_flag(C, old_c != 0);
                    self.write_data(bus, self.ea, 1, new as u64);
                }
                0xfe8f => {}
                0xfe9f => dsr_prefix = true,
                0xfecf => self.psw ^= C,
                0xffff => {
                    if self.elevel() > 1 {
                        self.reset(bus);
                    } else {
                        self.raise(bus, 2, 2);
                    }
                }
                _ => return Err(Self::bad_opcode(old_pc, word)),
            },
            _ => return Err(Self::bad_opcode(old_pc, word)),
        }

        self.ea_inc_delay = ea_inc;
        self.next_data_dsr = dsr_prefix;
        Ok(())
    }

    fn bad_opcode(pc: u32, word: u16) -> String {
        format!("illegal opcode 0x{word:04x} at 0x{pc:05x}")
    }

    fn code_word(&self, bus: &mut impl Bus, csr: u8, pc: u16) -> u16 {
        let addr = ((csr as u32) << 16) | ((pc & 0xfffe) as u32);
        u16::from_le_bytes([bus.read_code(addr), bus.read_code(addr + 1)])
    }

    fn fetch_word(&mut self, bus: &mut impl Bus) -> u16 {
        let v = self.code_word(bus, self.csr, self.pc);
        self.pc = self.pc.wrapping_add(2) & 0xfffe;
        v
    }

    fn read_data(&mut self, bus: &mut impl Bus, offset: u16, width: usize) -> u64 {
        let segment = if self.next_data_dsr { self.dsr } else { 0 };
        self.read_data_segment(bus, offset, width, segment)
    }

    fn read_data_segment(
        &mut self,
        bus: &mut impl Bus,
        offset: u16,
        width: usize,
        segment: u8,
    ) -> u64 {
        let addr =
            ((segment as u32) << 16) | (offset & if width > 1 { 0xfffe } else { 0xffff }) as u32;
        let mut value = 0u64;
        for i in 0..width {
            let a = addr + i as u32;
            let byte = if a == 0xf000 {
                self.dsr
            } else {
                bus.read_data(a)
            };
            value |= (byte as u64) << (i * 8);
        }
        value
    }

    fn write_data(&mut self, bus: &mut impl Bus, offset: u16, width: usize, value: u64) {
        let segment = if self.next_data_dsr { self.dsr } else { 0 };
        self.write_data_segment(bus, offset, width, value, segment);
    }

    fn write_data_segment(
        &mut self,
        bus: &mut impl Bus,
        offset: u16,
        width: usize,
        value: u64,
        segment: u8,
    ) {
        let addr =
            ((segment as u32) << 16) | (offset & if width > 1 { 0xfffe } else { 0xffff }) as u32;
        for i in 0..width {
            let shift = i * 8;
            let a = addr + i as u32;
            let byte = (value >> shift) as u8;
            if a == 0xf000 {
                self.dsr = byte;
            } else {
                bus.write_data(a, byte);
            }
        }
    }

    fn set_flag(&mut self, flag: u8, set: bool) {
        if set {
            self.psw |= flag;
        } else {
            self.psw &= !flag;
        }
    }

    fn set_sz8(&mut self, v: u8) {
        self.set_flag(S, v & 0x80 != 0);
        self.set_flag(Z, v == 0);
    }

    fn set_sz16(&mut self, v: u16) {
        self.set_flag(S, v & 0x8000 != 0);
        self.set_flag(Z, v == 0);
    }

    fn set_sz_width(&mut self, v: u64, width: usize) {
        self.set_flag(S, v & (1u64 << (width * 8 - 1)) != 0);
        self.set_flag(Z, v == 0);
    }

    fn er(&self, index: usize) -> u16 {
        let index = (index & 7) * 2;
        u16::from_le_bytes([self.r[index], self.r[index + 1]])
    }

    fn set_er(&mut self, index: usize, value: u16) {
        let i = (index & 7) * 2;
        self.r[i] = value as u8;
        self.r[i + 1] = (value >> 8) as u8;
    }

    fn xr_or_qr(&self, index: usize, width: usize) -> u64 {
        let start = index & if width == 4 { 12 } else { 8 };
        let mut result = 0;
        for i in (0..width).rev() {
            result = (result << 8) | self.r[start + i] as u64;
        }
        result
    }

    fn set_xr_or_qr(&mut self, index: usize, width: usize, value: u64) {
        let start = index & if width == 4 { 12 } else { 8 };
        for i in 0..width {
            self.r[start + i] = (value >> (i * 8)) as u8;
        }
    }

    fn add8(&mut self, a: u8, b: u8, carry: bool) -> u8 {
        let cin = if carry && self.psw & C != 0 { 1u16 } else { 0 };
        let sum = a as u16 + b as u16 + cin;
        let result = sum as u8;
        self.set_flag(C, sum > 0xff);
        self.set_flag(
            Z,
            if carry {
                self.psw & Z != 0 && result == 0
            } else {
                result == 0
            },
        );
        self.set_flag(S, result & 0x80 != 0);
        self.set_flag(
            OV,
            (((a & 0x7f) as u16 + (b & 0x7f) as u16 + cin) >> 7 != 0) ^ (sum > 0xff),
        );
        self.set_flag(HC, (a & 0x0f) as u16 + (b & 0x0f) as u16 + cin > 0x0f);
        result
    }

    fn sub8(&mut self, a: u8, b: u8, carry: bool) -> u8 {
        let cin = if carry && self.psw & C != 0 { 1i16 } else { 0 };
        let diff = a as i16 - b as i16 - cin;
        let result = diff as u8;
        self.set_flag(C, diff < 0);
        self.set_flag(
            Z,
            if carry {
                self.psw & Z != 0 && result == 0
            } else {
                result == 0
            },
        );
        self.set_flag(S, result & 0x80 != 0);
        self.set_flag(
            OV,
            (((a & 0x7f) as i16 - (b & 0x7f) as i16 - cin) >> 7 != 0) ^ (diff < 0),
        );
        self.set_flag(HC, (a & 0x0f) as i16 - (b & 0x0f) as i16 - cin < 0);
        result
    }

    fn add16(&mut self, a: u16, b: u16) -> u16 {
        let sum = a as u32 + b as u32;
        let result = sum as u16;
        self.set_flag(C, sum > 0xffff);
        self.set_flag(Z, result == 0);
        self.set_flag(S, result & 0x8000 != 0);
        self.set_flag(
            OV,
            (((a & 0x7fff) as u32 + (b & 0x7fff) as u32) >> 15 != 0) ^ (sum > 0xffff),
        );
        self.set_flag(HC, (a & 0x0fff) as u32 + (b & 0x0fff) as u32 > 0x0fff);
        result
    }

    fn sub16(&mut self, a: u16, b: u16) {
        let diff = a as i32 - b as i32;
        let result = diff as u16;
        self.set_flag(C, diff < 0);
        self.set_flag(Z, result == 0);
        self.set_flag(S, result & 0x8000 != 0);
        self.set_flag(
            OV,
            (((a & 0x7fff) as i32 - (b & 0x7fff) as i32) >> 15 != 0) ^ (diff < 0),
        );
        self.set_flag(HC, (a & 0x0fff) < (b & 0x0fff));
    }

    fn shl(&mut self, v: u8, count: u8) -> u8 {
        let n = count & 7;
        if n == 0 {
            return v;
        }
        let wide = (v as u16) << n;
        self.set_flag(C, wide & 0x100 != 0);
        wide as u8
    }

    fn shr(&mut self, v: u8, count: u8) -> u8 {
        let n = count & 7;
        if n == 0 {
            return v;
        }
        let wide = ((v as u16) << 1) >> n;
        self.set_flag(C, wide & 1 != 0);
        (wide >> 1) as u8
    }

    fn sar(&mut self, v: u8, count: u8) -> u8 {
        let n = count & 7;
        if n == 0 {
            return v;
        }
        let wide = ((v as i16) << 8) >> (n + 7);
        self.set_flag(C, wide & 1 != 0);
        (wide >> 1) as u8
    }

    fn daa(&mut self, mut value: u8) -> u8 {
        let mut wide = value as u16;
        if wide & 0xf > 9 {
            wide += 6;
            self.set_flag(HC, true);
        } else if self.psw & HC != 0 {
            wide += 6;
            self.set_flag(HC, false);
        }
        if wide & 0xf0 > 0x90 || self.psw & C != 0 || wide & 0x100 != 0 {
            wide += 0x60;
        }
        self.set_flag(C, self.psw & C != 0 || wide & 0x100 != 0);
        value = wide as u8;
        self.set_sz8(value);
        value
    }

    fn das(&mut self, mut value: u8) -> u8 {
        let mut wide = value as i16;
        if wide & 0xf > 9 {
            wide -= 6;
            self.set_flag(HC, false);
        } else if self.psw & HC != 0 {
            wide -= 6;
            self.set_flag(HC, (wide & 0xf) > 9);
        }
        if wide & 0xf0 > 0x90 || self.psw & C != 0 {
            wide -= 0x60;
        }
        self.set_flag(C, self.psw & C != 0 || wide & 0x100 != 0);
        value = wide as u8;
        self.set_sz8(value);
        value
    }

    fn neg(&mut self, value: u8) -> u8 {
        self.set_flag(HC, value & 0x0f != 0);
        self.set_flag(C, value != 0);
        self.set_flag(OV, value == 0x80);
        let result = value.wrapping_neg();
        self.set_sz8(result);
        result
    }

    fn sign_extend(value: u16, bits: u32) -> u16 {
        (((value << (16 - bits)) as i16) >> (16 - bits)) as u16
    }

    fn push(&mut self, bus: &mut impl Bus, value: u64, bytes: usize) {
        if bytes & 1 != 0 {
            self.sp = self.sp.wrapping_sub(1);
        }
        self.sp = self.sp.wrapping_sub(bytes as u16);
        for i in 0..bytes {
            self.write_data_segment(
                bus,
                self.sp.wrapping_add(i as u16),
                1,
                (value >> (i * 8)) & 0xff,
                0,
            );
        }
    }

    fn pop(&mut self, bus: &mut impl Bus, bytes: usize) -> u64 {
        let mut result = 0;
        for i in (0..bytes).rev() {
            result =
                (result << 8) | self.read_data_segment(bus, self.sp.wrapping_add(i as u16), 1, 0);
        }
        self.sp = self.sp.wrapping_add(((bytes + 1) & !1) as u16);
        result
    }

    fn push_pop(
        &mut self,
        bus: &mut impl Bus,
        word: u16,
        dn: usize,
        pc: u32,
    ) -> Result<(), String> {
        match word & 0x00f0 {
            0x0000 => self.r[dn] = self.pop(bus, 1) as u8,
            0x0010 if dn & 1 == 0 => {
                let v = self.pop(bus, 2) as u16;
                self.set_er(dn >> 1, v);
            }
            0x0020 if dn & 3 == 0 => {
                let value = self.pop(bus, 4);
                self.set_xr_or_qr(dn, 4, value);
            }
            0x0030 if dn & 7 == 0 => {
                let value = self.pop(bus, 8);
                self.set_xr_or_qr(dn, 8, value);
            }
            0x0040 => self.push(bus, self.r[dn] as u64, 1),
            0x0050 if dn & 1 == 0 => self.push(bus, self.er(dn >> 1) as u64, 2),
            0x0060 if dn & 3 == 0 => self.push(bus, self.xr_or_qr(dn, 4), 4),
            0x0070 if dn & 7 == 0 => self.push(bus, self.xr_or_qr(dn, 8), 8),
            0x0080 => {
                if dn & 1 != 0 {
                    self.ea = self.pop(bus, 2) as u16;
                }
                if dn & 8 != 0 {
                    self.lr = self.pop(bus, 2) as u16;
                    self.lcsr = self.pop(bus, 1) as u8 & 15;
                }
                if dn & 4 != 0 {
                    self.psw = self.pop(bus, 1) as u8;
                }
                if dn & 2 != 0 {
                    self.pc = self.pop(bus, 2) as u16 & 0xfffe;
                    self.csr = self.pop(bus, 1) as u8 & 15;
                }
            }
            0x00c0 => {
                if dn & 2 != 0 {
                    self.push(bus, self.saved_context().1 as u64, 1);
                    self.push(bus, self.saved_context().0 as u64, 2);
                }
                if dn & 4 != 0 {
                    self.push(bus, self.saved_context().2 as u64, 1);
                }
                if dn & 8 != 0 {
                    self.push(bus, self.lcsr as u64, 1);
                    self.push(bus, self.lr as u64, 2);
                }
                if dn & 1 != 0 {
                    self.push(bus, self.ea as u64, 2);
                }
            }
            _ => return Err(Self::bad_opcode(pc, word)),
        }
        Ok(())
    }

    fn saved_context(&self) -> (u16, u8, u8) {
        let level = self.elevel() as usize;
        if level == 0 {
            (self.lr, self.lcsr, self.psw)
        } else {
            (self.elr[level], self.ecsr[level], self.epsw[level])
        }
    }

    fn return_from_interrupt(&mut self) {
        (self.pc, self.csr, self.psw) = self.saved_context();
    }
}

state::state!(Cpu {
    r, pc, csr, dsr, ea, sp, psw, lr, lcsr, elr, ecsr, epsw, ea_inc_delay, next_data_dsr,
});

#[cfg(test)]
mod tests {
    use super::*;

    struct Ram(Vec<u8>);

    impl Default for Ram {
        fn default() -> Self {
            Self(vec![0; 1 << 20])
        }
    }

    impl Bus for Ram {
        fn read_code(&mut self, addr: u32) -> u8 {
            self.0[addr as usize & 0xfffff]
        }
        fn read_data(&mut self, addr: u32) -> u8 {
            self.0[addr as usize & 0xfffff]
        }
        fn write_data(&mut self, addr: u32, value: u8) {
            self.0[addr as usize & 0xfffff] = value;
        }
    }

    fn put(ram: &mut Ram, addr: usize, word: u16) {
        ram.0[addr] = word as u8;
        ram.0[addr + 1] = (word >> 8) as u8;
    }

    fn sha256(bytes: &[u8]) -> [u8; 32] {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h = [
            0x6a09e667u32,
            0xbb67ae85,
            0x3c6ef372,
            0xa54ff53a,
            0x510e527f,
            0x9b05688c,
            0x1f83d9ab,
            0x5be0cd19,
        ];
        let bit_len = (bytes.len() as u64).wrapping_mul(8);
        let padded_len = (bytes.len() + 9).div_ceil(64) * 64;
        let mut padded = vec![0; padded_len];
        padded[..bytes.len()].copy_from_slice(bytes);
        padded[bytes.len()] = 0x80;
        padded[padded_len - 8..].copy_from_slice(&bit_len.to_be_bytes());
        for chunk in padded.as_chunks::<64>().0 {
            let mut w = [0u32; 64];
            for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
                w[i] = u32::from_be_bytes(*word);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut x] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ (!e & g);
                let t1 = x
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                [a, b, c, d, e, f, g, x] =
                    [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
            }
            for (dst, src) in h.iter_mut().zip([a, b, c, d, e, f, g, x]) {
                *dst = dst.wrapping_add(src);
            }
        }
        let mut digest = [0; 32];
        for (i, word) in h.iter().enumerate() {
            digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        digest
    }

    #[test]
    fn reset_fetch_and_immediate_arithmetic() {
        let mut ram = Ram::default();
        put(&mut ram, 0, 0xf000);
        put(&mut ram, 2, 0x2000);
        put(&mut ram, 0x2000, 0x0005); // MOV R0,#5
        put(&mut ram, 0x2002, 0x1003); // ADD R0,#3
        let mut cpu = Cpu::default();
        cpu.reset(&mut ram);
        assert_eq!((cpu.pc(), cpu.sp), (0x2000, 0xf000));
        cpu.step(&mut ram).unwrap();
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[0], 8);
    }

    #[test]
    fn immediate_flags() {
        let mut ram = Ram::default();
        for (word, input, flags) in [
            (0x200f, 0xf0, C | Z),
            (0x3080, 0, C | S),
            (0x4080, 0x81, C),
            (0xe081, 0x7fff, S | OV | HC),
            (0xe0ff, 1, C | Z | HC),
        ] {
            let mut cpu = Cpu {
                psw: C | Z | S,
                ..Cpu::default()
            };

            cpu.set_er(0, input);
            put(&mut ram, 0, word);
            cpu.step(&mut ram).unwrap();
            assert_eq!(cpu.psw, flags, "{word:04x}");
        }
    }

    #[test]
    fn level_zero_control_registers() {
        let mut ram = Ram::default();
        let mut cpu = Cpu {
            sp: 0x8000,
            psw: MIE,
            ..Cpu::default()
        };

        cpu.set_er(0, 0x1234);
        cpu.r[2] = 5;
        for word in [
            0xa00d, 0xa02f, 0xa405, 0xa607, 0xa00c, 0xa204, 0xf6ce, 0xfe0f,
        ] {
            put(&mut ram, cpu.pc as usize, word);
            cpu.step(&mut ram).unwrap();
        }
        assert_eq!((cpu.er(2), cpu.r[6], cpu.r[2]), (0x1234, 5, 5));
        assert_eq!((cpu.pc(), cpu.psw, cpu.epsw[0]), (0x51234, MIE, 0));
        assert_eq!(ram.0[0x7ffa], MIE);
    }

    #[test]
    fn word_alignment_and_segment_zero_dsr() {
        let mut ram = Ram::default();
        let mut cpu = Cpu::default();
        cpu.write_data_segment(&mut ram, 0xf001, 2, 0x1234, 0);
        assert_eq!((cpu.dsr, ram.0[0xf001]), (0x34, 0x12));
        assert_eq!(cpu.read_data_segment(&mut ram, 0xf001, 2, 0), 0x1234);
        cpu.write_data_segment(&mut ram, 0xf000, 1, 7, 1);
        assert_eq!((cpu.dsr, ram.0[0x1f000]), (0x34, 7));
        for word in [0xb100, 0xb1c0] {
            put(&mut ram, cpu.pc as usize, word);
            assert!(cpu.step(&mut ram).is_err());
        }
    }

    #[test]
    fn branch_stack_and_returns() {
        let mut ram = Ram::default();
        put(&mut ram, 0x100, 0xf04e); // PUSH R0
        put(&mut ram, 0x102, 0xf00e); // POP R0
        put(&mut ram, 0x104, 0xfe0f); // RTI
        let mut cpu = Cpu {
            pc: 0x100,
            sp: 0x8000,
            ..Cpu::default()
        };

        cpu.r[0] = 0xa5;
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.sp, 0x7ffe);
        assert_eq!(ram.0[0x7ffe], 0xa5);
        cpu.r[0] = 0;
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[0], 0xa5);
        assert_eq!(cpu.sp, 0x8000);
        cpu.elr[1] = 0x1234;
        cpu.ecsr[1] = 2;
        cpu.epsw[1] = 0x40;
        cpu.psw = 1;
        cpu.step(&mut ram).unwrap();
        assert_eq!((cpu.pc(), cpu.psw), (0x21234, 0x40));
    }

    #[test]
    fn dsr_prefix_and_brk_vector() {
        let mut ram = Ram::default();
        put(&mut ram, 0, 0x0000);
        put(&mut ram, 2, 0x8000);
        put(&mut ram, 4, 0x1234);
        put(&mut ram, 0x100, 0xffff);
        let mut cpu = Cpu {
            pc: 0x100,
            psw: MIE,
            ..Cpu::default()
        };

        cpu.step(&mut ram).unwrap();
        assert!(cpu.mie());
        assert_eq!((cpu.pc, cpu.csr, cpu.elevel()), (0x1234, 0, 2));
    }

    #[test]
    fn segmented_word_load_store_and_dsr_sfr() {
        let mut ram = Ram::default();
        put(&mut ram, 0x100, 0xe301); // LDSR #1
        put(&mut ram, 0x102, 0x9202); // L ER1, [ER0]
        put(&mut ram, 0x104, 0xe301); // LDSR #1
        put(&mut ram, 0x106, 0x9203); // ST ER1, [ER0]
        put(&mut ram, 0x108, 0xfe8f); // NOP, read DSR in segment zero
        put(&mut ram, 0x10a, 0x9200); // L R2, [ER0]
        ram.0[0x10200] = 0x34;
        ram.0[0x10201] = 0x12;
        let mut cpu = Cpu {
            pc: 0x100,
            ..Cpu::default()
        };

        cpu.r[0] = 0;
        cpu.r[1] = 2;
        for _ in 0..4 {
            cpu.step(&mut ram).unwrap();
        }
        assert_eq!(cpu.er(1), 0x1234);
        assert_eq!(&ram.0[0x10200..0x10202], &[0x34, 0x12]);

        cpu.set_er(0, 0xf000);
        cpu.step(&mut ram).unwrap();
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[2], 1);
    }

    #[test]
    fn relative_branch_swi_and_interrupt_entry() {
        let mut ram = Ram::default();
        put(&mut ram, 0x100, 0xc002); // GE +2 words
        put(&mut ram, 0x106, 0xe500); // SWI #0
        put(&mut ram, 0x80, 0x3456); // SWI vector 0
        let mut cpu = Cpu {
            pc: 0x100,
            ..Cpu::default()
        };

        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.pc, 0x106);
        cpu.step(&mut ram).unwrap();
        assert_eq!((cpu.pc, cpu.elevel()), (0x3456, 1));
        assert_eq!(cpu.elr[1], 0x108);

        put(&mut ram, 0x20, 0x5678);
        cpu.raise(&mut ram, 1, 0x10);
        assert_eq!(cpu.pc, 0x5678);
    }

    #[test]
    fn shifts_bits_displacements_ea_and_mul_div() {
        let mut ram = Ram::default();
        let program = [
            0x801a, // SLL R0, R1
            0xa020, // SB R0.2
            0xa021, // TB R0.2
            0xa022, // RB R0.2
            0xd040, // L R0, 0[FP]
            0xb040, // L ER0, 0[FP]
            0xf00a, // LEA [ER0]
            0xf014, // MUL ER0, R1
            0xf219, // DIV ER1, R1
            0x901a, // SLL R0, #1
        ];
        for (i, word) in program.into_iter().enumerate() {
            put(&mut ram, 0x200 + i * 2, word);
        }
        ram.0[0x400] = 0x34;
        ram.0[0x401] = 0x12;
        let mut cpu = Cpu {
            pc: 0x200,
            ..Cpu::default()
        };

        cpu.r[0] = 0x81;
        cpu.r[1] = 1;
        cpu.set_er(7, 0x0400);
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[0], 0x02);
        assert_ne!(cpu.psw & C, 0);
        cpu.step(&mut ram).unwrap();
        cpu.step(&mut ram).unwrap();
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[0], 0x02);
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[0], 0x34);
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.er(0), 0x1234);
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.ea, 0x1234);
        cpu.r[1] = 4;
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.er(0), 0x00d0);
        cpu.r[1] = 4;
        cpu.set_er(1, 0x00d0);
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.er(1), 0x0034);
        assert_eq!(cpu.r[1], 0);
        cpu.r[0] = 0x34;
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.r[0], 0x68);
    }

    #[test]
    fn boots_firmware_for_one_million_steps() {
        let path = std::env::var_os("U8_FIRMWARE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "../../roms/fx-991ex/guest.bin".into());
        let bytes = std::fs::read(path).expect("read firmware");
        assert_eq!(bytes.len(), 256 * 1024);
        assert_eq!(
            sha256(&bytes),
            [
                0xa3, 0xb9, 0x7e, 0x62, 0x5f, 0xeb, 0x4a, 0xd7, 0x2d, 0x19, 0x23, 0xa8, 0x0b, 0xf7,
                0x91, 0x8d, 0xe9, 0xc2, 0x58, 0x83, 0x00, 0xe1, 0xc7, 0x7c, 0x6d, 0xbc, 0xc5, 0xdb,
                0xcd, 0xc7, 0xeb, 0x8c,
            ]
        );
        let mut ram = Ram::default();
        ram.0[..bytes.len()].copy_from_slice(&bytes);
        let mut cpu = Cpu::default();
        cpu.reset(&mut ram);
        assert_eq!(cpu.pc(), 0x9980);
        assert_eq!(cpu.sp, 0xf000);
        for _ in 0..1_000_000 {
            if let Err(error) = cpu.step(&mut ram) {
                panic!("{error}");
            }
        }
    }
}
