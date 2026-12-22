//! Zilog Z80 core. Decoding follows the x/y/z fields of the opcode.

pub trait Bus {
    /// Opcode fetch, apart from data reads because the TI ASIC watches M1 cycles.
    fn fetch(&mut self, address: u16) -> u8 {
        self.read(address)
    }
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
    fn input(&mut self, port: u16) -> u8;
    fn output(&mut self, port: u16, value: u8);
}

pub const CF: u8 = 0x01;
pub const NF: u8 = 0x02;
pub const PF: u8 = 0x04;
pub const XF: u8 = 0x08;
pub const HF: u8 = 0x10;
pub const YF: u8 = 0x20;
pub const ZF: u8 = 0x40;
pub const SF: u8 = 0x80;

const B: usize = 0;
const C: usize = 1;
const D: usize = 2;
const E: usize = 3;
const H: usize = 4;
const L: usize = 5;
const F: usize = 6;
const A: usize = 7;

#[derive(Default, Clone)]
pub struct Z80 {
    /// B C D E H L F A, so that opcode register fields index it directly (6 is (HL)).
    pub r: [u8; 8],
    alt: [u8; 8],
    ix: u16,
    iy: u16,
    pub sp: u16,
    pub pc: u16,
    i: u8,
    refresh: u8,
    iff1: bool,
    iff2: bool,
    im: u8,
    pub halted: bool,
    /// Set by EI: no interrupt before the next instruction.
    delay: bool,
}

fn szxy(v: u8) -> u8 {
    v & (SF | YF | XF) | if v == 0 { ZF } else { 0 }
}

fn parity(v: u8) -> u8 {
    if v.count_ones() & 1 == 0 {
        PF
    } else {
        0
    }
}

fn flag(on: bool, f: u8) -> u8 {
    if on {
        f
    } else {
        0
    }
}

impl Z80 {
    pub fn pair(&self, p: usize) -> u16 {
        u16::from_be_bytes([self.r[2 * p], self.r[2 * p + 1]])
    }

    pub fn set_pair(&mut self, p: usize, v: u16) {
        [self.r[2 * p], self.r[2 * p + 1]] = v.to_be_bytes();
    }

    fn af(&self) -> u16 {
        u16::from_be_bytes([self.r[A], self.r[F]])
    }

    /// HL, IX or IY.
    fn hl(&self, idx: u8) -> u16 {
        match idx {
            0 => self.pair(2),
            1 => self.ix,
            _ => self.iy,
        }
    }

    fn set_hl(&mut self, idx: u8, v: u16) {
        match idx {
            0 => self.set_pair(2, v),
            1 => self.ix = v,
            _ => self.iy = v,
        }
    }

    /// Register pair table with SP in the fourth place.
    fn rp(&self, p: usize, idx: u8) -> u16 {
        match p {
            2 => self.hl(idx),
            3 => self.sp,
            _ => self.pair(p),
        }
    }

    fn set_rp(&mut self, p: usize, idx: u8, v: u16) {
        match p {
            2 => self.set_hl(idx, v),
            3 => self.sp = v,
            _ => self.set_pair(p, v),
        }
    }

    /// 8-bit register, with IXH and IXL in place of H and L under a prefix.
    fn reg(&self, n: usize, idx: u8) -> u8 {
        match (n, idx) {
            (H, 1..) => (self.hl(idx) >> 8) as u8,
            (L, 1..) => self.hl(idx) as u8,
            _ => self.r[n],
        }
    }

    fn set_reg(&mut self, n: usize, idx: u8, v: u8) {
        match (n, idx) {
            (H, 1..) => self.set_hl(idx, self.hl(idx) & 0x00ff | u16::from(v) << 8),
            (L, 1..) => self.set_hl(idx, self.hl(idx) & 0xff00 | u16::from(v)),
            _ => self.r[n] = v,
        }
    }

    fn opcode(&mut self, bus: &mut impl Bus) -> u8 {
        let op = bus.fetch(self.pc);
        self.pc = self.pc.wrapping_add(1);
        self.refresh = self.refresh & 0x80 | self.refresh.wrapping_add(1) & 0x7f;
        op
    }

    fn imm(&mut self, bus: &mut impl Bus) -> u8 {
        let v = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    fn imm16(&mut self, bus: &mut impl Bus) -> u16 {
        u16::from_le_bytes([self.imm(bus), self.imm(bus)])
    }

    fn read16(bus: &mut impl Bus, a: u16) -> u16 {
        u16::from_le_bytes([bus.read(a), bus.read(a.wrapping_add(1))])
    }

    fn write16(bus: &mut impl Bus, a: u16, v: u16) {
        bus.write(a, v as u8);
        bus.write(a.wrapping_add(1), (v >> 8) as u8);
    }

    fn push(&mut self, bus: &mut impl Bus, v: u16) {
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, (v >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, v as u8);
    }

    fn pop(&mut self, bus: &mut impl Bus) -> u16 {
        let v = Self::read16(bus, self.sp);
        self.sp = self.sp.wrapping_add(2);
        v
    }

    fn condition(&self, y: usize) -> bool {
        let f = [ZF, CF, PF, SF][y >> 1];
        (self.r[F] & f != 0) == (y & 1 == 1)
    }

    fn add(&mut self, v: u8, carry: u8) {
        let a = self.r[A];
        let sum = u16::from(a) + u16::from(v) + u16::from(carry);
        let res = sum as u8;
        self.r[F] = szxy(res)
            | (a ^ v ^ res) & HF
            | flag((a ^ res) & (v ^ res) & 0x80 != 0, PF)
            | flag(sum > 0xff, CF);
        self.r[A] = res;
    }

    /// A - v - carry; returns the result and leaves A alone.
    fn sub(&mut self, v: u8, carry: u8) -> u8 {
        let a = self.r[A];
        let res = a.wrapping_sub(v).wrapping_sub(carry);
        self.r[F] = szxy(res)
            | NF
            | (a ^ v ^ res) & HF
            | flag((a ^ v) & (a ^ res) & 0x80 != 0, PF)
            | flag(u16::from(a) < u16::from(v) + u16::from(carry), CF);
        res
    }

    fn alu(&mut self, op: usize, v: u8) {
        let carry = self.r[F] & CF;
        match op {
            0 => self.add(v, 0),
            1 => self.add(v, carry),
            2 => self.r[A] = self.sub(v, 0),
            3 => self.r[A] = self.sub(v, carry),
            7 => {
                self.sub(v, 0);
                // CP takes the undocumented bits from the operand.
                self.r[F] = self.r[F] & !(XF | YF) | v & (XF | YF);
            }
            _ => {
                self.r[A] = match op {
                    4 => self.r[A] & v,
                    5 => self.r[A] ^ v,
                    _ => self.r[A] | v,
                };
                self.r[F] = szxy(self.r[A]) | parity(self.r[A]) | flag(op == 4, HF);
            }
        }
    }

    fn inc(&mut self, v: u8) -> u8 {
        let res = v.wrapping_add(1);
        self.r[F] = self.r[F] & CF | szxy(res) | flag(res & 0x0f == 0, HF) | flag(res == 0x80, PF);
        res
    }

    fn dec(&mut self, v: u8) -> u8 {
        let res = v.wrapping_sub(1);
        self.r[F] = self.r[F] & CF | NF | szxy(res) | flag(v & 0x0f == 0, HF) | flag(v == 0x80, PF);
        res
    }

    /// RLC RRC RL RR SLA SRA SLL SRL.
    fn rotate(&mut self, kind: usize, v: u8) -> u8 {
        let old = self.r[F] & CF;
        let (res, carry) = match kind {
            0 => (v.rotate_left(1), v >> 7),
            1 => (v.rotate_right(1), v & 1),
            2 => (v << 1 | old, v >> 7),
            3 => (v >> 1 | old << 7, v & 1),
            4 => (v << 1, v >> 7),
            5 => (v >> 1 | v & 0x80, v & 1),
            6 => (v << 1 | 1, v >> 7),
            _ => (v >> 1, v & 1),
        };
        self.r[F] = szxy(res) | parity(res) | carry;
        res
    }

    /// RLCA RRCA RLA RRA DAA CPL SCF CCF.
    fn accumulator(&mut self, y: usize) {
        let (a, f) = (self.r[A], self.r[F]);
        match y {
            0..=3 => {
                self.r[A] = self.rotate(y, a);
                self.r[F] = f & (SF | ZF | PF) | self.r[F] & CF | self.r[A] & (XF | YF);
            }
            4 => {
                let mut fix = 0;
                let mut carry = f & CF;
                if f & HF != 0 || a & 0x0f > 9 {
                    fix |= 0x06;
                }
                if carry != 0 || a > 0x99 {
                    fix |= 0x60;
                    carry = CF;
                }
                let res = if f & NF != 0 {
                    a.wrapping_sub(fix)
                } else {
                    a.wrapping_add(fix)
                };
                self.r[F] = f & NF | carry | (a ^ res) & HF | szxy(res) | parity(res);
                self.r[A] = res;
            }
            5 => {
                self.r[A] = !a;
                self.r[F] = f & (SF | ZF | PF | CF) | HF | NF | !a & (XF | YF);
            }
            _ => {
                let carry = if y == 6 {
                    CF
                } else {
                    flag(f & CF != 0, HF) | (f & CF ^ CF)
                };
                self.r[F] = f & (SF | ZF | PF) | carry | a & (XF | YF);
            }
        }
    }

    fn add16(&mut self, a: u16, b: u16) -> u16 {
        let sum = u32::from(a) + u32::from(b);
        let res = sum as u16;
        self.r[F] = self.r[F] & (SF | ZF | PF)
            | ((a ^ b ^ res) >> 8) as u8 & HF
            | (res >> 8) as u8 & (XF | YF)
            | flag(sum > 0xffff, CF);
        res
    }

    /// ADC HL or SBC HL.
    fn carry16(&mut self, b: u16, subtract: bool) {
        let a = self.pair(2);
        let c = u32::from(self.r[F] & CF);
        let (a32, b32) = (u32::from(a), u32::from(b));
        let wide = if subtract {
            a32.wrapping_sub(b32).wrapping_sub(c)
        } else {
            a32 + b32 + c
        };
        let res = wide as u16;
        let same = if subtract { a ^ b } else { !(a ^ b) };
        self.r[F] = (res >> 8) as u8 & (SF | XF | YF)
            | flag(res == 0, ZF)
            | ((a ^ b ^ res) >> 8) as u8 & HF
            | flag(same & (a ^ res) & 0x8000 != 0, PF)
            | flag(wide > 0xffff, CF)
            | flag(subtract, NF);
        self.set_pair(2, res);
    }

    /// Accepts a maskable interrupt if enabled; returns its T-states.
    pub fn interrupt(&mut self, bus: &mut impl Bus) -> u32 {
        if !self.iff1 || self.delay {
            return 0;
        }
        self.halted = false;
        self.iff1 = false;
        self.iff2 = false;
        self.push(bus, self.pc);
        if self.im == 2 {
            // The TI ASIC leaves the data bus floating high.
            self.pc = Self::read16(bus, u16::from_be_bytes([self.i, 0xff]));
            19
        } else {
            self.pc = 0x38;
            13
        }
    }

    /// Runs one instruction and returns its T-states.
    pub fn step(&mut self, bus: &mut impl Bus) -> u32 {
        self.delay = false;
        if self.halted {
            return 4;
        }
        let mut idx = 0;
        let mut t = 0;
        let mut op = self.opcode(bus);
        while op == 0xdd || op == 0xfd {
            idx = if op == 0xdd { 1 } else { 2 };
            t += 4;
            op = self.opcode(bus);
        }
        t + match op {
            0xcb => self.bits(bus, idx),
            0xed => self.extended(bus),
            _ => self.main(bus, op, idx),
        }
    }

    /// Address of the (HL) operand, reading the displacement under a prefix.
    fn indirect(&mut self, bus: &mut impl Bus, idx: u8, t: &mut u32) -> u16 {
        if idx == 0 {
            return self.pair(2);
        }
        let d = self.imm(bus) as i8;
        *t += 8;
        self.hl(idx).wrapping_add(d as u16)
    }

    fn main(&mut self, bus: &mut impl Bus, op: u8, idx: u8) -> u32 {
        let (x, y, z) = (op >> 6, usize::from(op >> 3 & 7), usize::from(op & 7));
        let (p, q) = (y >> 1, y & 1);
        let mut t = 0;
        match (x, z) {
            (0, 0) => match y {
                0 => 4,
                1 => {
                    for n in [A, F] {
                        std::mem::swap(&mut self.r[n], &mut self.alt[n]);
                    }
                    4
                }
                _ => {
                    let d = self.imm(bus) as i8 as u16;
                    let (taken, extra) = match y {
                        2 => {
                            self.r[B] = self.r[B].wrapping_sub(1);
                            (self.r[B] != 0, 1)
                        }
                        3 => (true, 0),
                        _ => (self.condition(y - 4), 0),
                    };
                    if taken {
                        self.pc = self.pc.wrapping_add(d);
                        12 + extra
                    } else {
                        7 + extra
                    }
                }
            },
            (0, 1) if q == 0 => {
                let v = self.imm16(bus);
                self.set_rp(p, idx, v);
                10
            }
            (0, 1) => {
                let v = self.add16(self.hl(idx), self.rp(p, idx));
                self.set_hl(idx, v);
                11
            }
            (0, 2) => match p {
                0 | 1 => {
                    if q == 0 {
                        bus.write(self.pair(p), self.r[A]);
                    } else {
                        self.r[A] = bus.read(self.pair(p));
                    }
                    7
                }
                2 => {
                    let a = self.imm16(bus);
                    if q == 0 {
                        Self::write16(bus, a, self.hl(idx));
                    } else {
                        let v = Self::read16(bus, a);
                        self.set_hl(idx, v);
                    }
                    16
                }
                _ => {
                    let a = self.imm16(bus);
                    if q == 0 {
                        bus.write(a, self.r[A]);
                    } else {
                        self.r[A] = bus.read(a);
                    }
                    13
                }
            },
            (0, 3) => {
                let v = self.rp(p, idx);
                let v = v.wrapping_add(if q == 0 { 1 } else { 0xffff });
                self.set_rp(p, idx, v);
                6
            }
            (0, 4) | (0, 5) => {
                let (v, a) = if y == 6 {
                    let a = self.indirect(bus, idx, &mut t);
                    (bus.read(a), Some(a))
                } else {
                    (self.reg(y, idx), None)
                };
                let v = if z == 4 { self.inc(v) } else { self.dec(v) };
                match a {
                    Some(a) => {
                        bus.write(a, v);
                        t + 11
                    }
                    None => {
                        self.set_reg(y, idx, v);
                        4
                    }
                }
            }
            (0, 6) => {
                if y == 6 {
                    let a = self.indirect(bus, idx, &mut t);
                    let v = self.imm(bus);
                    bus.write(a, v);
                    // The immediate overlaps the address calculation.
                    if idx == 0 {
                        10
                    } else {
                        15
                    }
                } else {
                    let v = self.imm(bus);
                    self.set_reg(y, idx, v);
                    7
                }
            }
            (0, _) => {
                self.accumulator(y);
                4
            }
            (1, _) if op == 0x76 => {
                self.halted = true;
                4
            }
            // With a memory operand, H and L are the plain registers.
            (1, _) if y == 6 => {
                let a = self.indirect(bus, idx, &mut t);
                bus.write(a, self.r[z]);
                t + 7
            }
            (1, _) if z == 6 => {
                let a = self.indirect(bus, idx, &mut t);
                self.r[y] = bus.read(a);
                t + 7
            }
            (1, _) => {
                let v = self.reg(z, idx);
                self.set_reg(y, idx, v);
                4
            }
            (2, 6) => {
                let a = self.indirect(bus, idx, &mut t);
                let v = bus.read(a);
                self.alu(y, v);
                t + 7
            }
            (2, _) => {
                self.alu(y, self.reg(z, idx));
                4
            }
            (_, 0) => {
                if self.condition(y) {
                    self.pc = self.pop(bus);
                    11
                } else {
                    5
                }
            }
            (_, 1) if q == 0 => {
                let v = self.pop(bus);
                match p {
                    3 => [self.r[A], self.r[F]] = v.to_be_bytes(),
                    _ => self.set_rp(p, idx, v),
                }
                10
            }
            (_, 1) => match p {
                0 => {
                    self.pc = self.pop(bus);
                    10
                }
                1 => {
                    for n in [B, C, D, E, H, L] {
                        std::mem::swap(&mut self.r[n], &mut self.alt[n]);
                    }
                    4
                }
                2 => {
                    self.pc = self.hl(idx);
                    4
                }
                _ => {
                    self.sp = self.hl(idx);
                    6
                }
            },
            (_, 2) => {
                let a = self.imm16(bus);
                if self.condition(y) {
                    self.pc = a;
                }
                10
            }
            (_, 3) => match y {
                0 => {
                    self.pc = self.imm16(bus);
                    10
                }
                2 => {
                    let port = u16::from_be_bytes([self.r[A], self.imm(bus)]);
                    bus.output(port, self.r[A]);
                    11
                }
                3 => {
                    let port = u16::from_be_bytes([self.r[A], self.imm(bus)]);
                    self.r[A] = bus.input(port);
                    11
                }
                4 => {
                    let v = Self::read16(bus, self.sp);
                    Self::write16(bus, self.sp, self.hl(idx));
                    self.set_hl(idx, v);
                    19
                }
                5 => {
                    // EX DE,HL ignores prefixes.
                    let de = self.pair(1);
                    self.set_pair(1, self.pair(2));
                    self.set_pair(2, de);
                    4
                }
                6 => {
                    self.iff1 = false;
                    self.iff2 = false;
                    4
                }
                _ => {
                    self.iff1 = true;
                    self.iff2 = true;
                    self.delay = true;
                    4
                }
            },
            (_, 4) => {
                let a = self.imm16(bus);
                if self.condition(y) {
                    self.push(bus, self.pc);
                    self.pc = a;
                    17
                } else {
                    10
                }
            }
            (_, 5) if q == 0 => {
                let v = if p == 3 { self.af() } else { self.rp(p, idx) };
                self.push(bus, v);
                11
            }
            (_, 5) => {
                // Only CALL nn remains; the prefixes were taken in step().
                let a = self.imm16(bus);
                self.push(bus, self.pc);
                self.pc = a;
                17
            }
            (_, 6) => {
                let v = self.imm(bus);
                self.alu(y, v);
                7
            }
            _ => {
                self.push(bus, self.pc);
                self.pc = y as u16 * 8;
                11
            }
        }
    }

    fn bits(&mut self, bus: &mut impl Bus, idx: u8) -> u32 {
        // Under a prefix the displacement comes before the last opcode byte.
        let address = match idx {
            0 => self.pair(2),
            _ => {
                let d = self.imm(bus) as i8;
                self.hl(idx).wrapping_add(d as u16)
            }
        };
        let op = if idx == 0 {
            self.opcode(bus)
        } else {
            self.imm(bus)
        };
        let (x, y, z) = (op >> 6, usize::from(op >> 3 & 7), usize::from(op & 7));
        let memory = idx != 0 || z == 6;
        let v = if memory { bus.read(address) } else { self.r[z] };
        let res = match x {
            0 => self.rotate(y, v),
            1 => {
                let bit = v & 1 << y;
                let other = if memory { (address >> 8) as u8 } else { v };
                self.r[F] =
                    self.r[F] & CF | HF | other & (XF | YF) | bit & SF | flag(bit == 0, ZF | PF);
                return match (idx, memory) {
                    (0, false) => 8,
                    (0, true) => 12,
                    _ => 16,
                };
            }
            2 => v & !(1 << y),
            _ => v | 1 << y,
        };
        if memory {
            bus.write(address, res);
        }
        // The indexed forms also copy the result into a register.
        if z != 6 {
            self.r[z] = res;
        }
        match (idx, memory) {
            (0, false) => 8,
            (0, true) => 15,
            _ => 19,
        }
    }

    fn extended(&mut self, bus: &mut impl Bus) -> u32 {
        let op = self.opcode(bus);
        let (x, y, z) = (op >> 6, usize::from(op >> 3 & 7), usize::from(op & 7));
        let (p, q) = (y >> 1, y & 1);
        if x == 2 && z <= 3 && y >= 4 {
            return self.block(bus, y, z);
        }
        if x != 1 {
            return 8;
        }
        match z {
            0 => {
                let v = bus.input(self.pair(0));
                if y != 6 {
                    self.r[y] = v;
                }
                self.r[F] = self.r[F] & CF | szxy(v) | parity(v);
                12
            }
            1 => {
                bus.output(self.pair(0), if y == 6 { 0 } else { self.r[y] });
                12
            }
            2 => {
                self.carry16(self.rp(p, 0), q == 0);
                15
            }
            3 => {
                let a = self.imm16(bus);
                if q == 0 {
                    Self::write16(bus, a, self.rp(p, 0));
                } else {
                    let v = Self::read16(bus, a);
                    self.set_rp(p, 0, v);
                }
                20
            }
            4 => {
                let v = self.r[A];
                self.r[A] = 0;
                self.r[A] = self.sub(v, 0);
                8
            }
            5 => {
                self.iff1 = self.iff2;
                self.pc = self.pop(bus);
                14
            }
            6 => {
                self.im = [0, 0, 1, 2][y & 3];
                8
            }
            _ => match y {
                0 => {
                    self.i = self.r[A];
                    9
                }
                1 => {
                    self.refresh = self.r[A];
                    9
                }
                2 | 3 => {
                    self.r[A] = if y == 2 { self.i } else { self.refresh };
                    self.r[F] = self.r[F] & CF | szxy(self.r[A]) | flag(self.iff2, PF);
                    9
                }
                4 | 5 => {
                    // RRD and RLD move nibbles between A and (HL).
                    let a = self.r[A];
                    let m = bus.read(self.pair(2));
                    let (m, a) = if y == 4 {
                        (a << 4 | m >> 4, a & 0xf0 | m & 0x0f)
                    } else {
                        (m << 4 | a & 0x0f, a & 0xf0 | m >> 4)
                    };
                    bus.write(self.pair(2), m);
                    self.r[A] = a;
                    self.r[F] = self.r[F] & CF | szxy(a) | parity(a);
                    18
                }
                _ => 8,
            },
        }
    }

    /// LDI CPI INI OUTI and their decrementing and repeating forms.
    fn block(&mut self, bus: &mut impl Bus, y: usize, z: usize) -> u32 {
        let step: u16 = if y & 1 == 0 { 1 } else { 0xffff };
        let hl = self.pair(2);
        let repeat = match z {
            0 => {
                let v = bus.read(hl);
                bus.write(self.pair(1), v);
                self.set_pair(1, self.pair(1).wrapping_add(step));
                self.set_pair(0, self.pair(0).wrapping_sub(1));
                let n = v.wrapping_add(self.r[A]);
                let more = self.pair(0) != 0;
                self.r[F] =
                    self.r[F] & (SF | ZF | CF) | flag(more, PF) | n & XF | flag(n & 2 != 0, YF);
                more
            }
            1 => {
                let v = bus.read(hl);
                let carry = self.r[F] & CF;
                let res = self.sub(v, 0);
                self.set_pair(0, self.pair(0).wrapping_sub(1));
                let n = res.wrapping_sub(flag(self.r[F] & HF != 0, 1));
                let more = self.pair(0) != 0;
                self.r[F] = self.r[F] & (SF | ZF | HF | NF)
                    | carry
                    | flag(more, PF)
                    | n & XF
                    | flag(n & 2 != 0, YF);
                more && res != 0
            }
            _ => {
                let v = if z == 2 {
                    let v = bus.input(self.pair(0));
                    bus.write(hl, v);
                    v
                } else {
                    bus.read(hl)
                };
                self.r[B] = self.r[B].wrapping_sub(1);
                if z == 3 {
                    bus.output(self.pair(0), v);
                }
                self.r[F] = szxy(self.r[B]) | flag(v & 0x80 != 0, NF);
                self.r[B] != 0
            }
        };
        self.set_pair(2, hl.wrapping_add(step));
        if y >= 6 && repeat {
            self.pc = self.pc.wrapping_sub(2);
            21
        } else {
            16
        }
    }
}

state::state!(Z80 {
    r, alt, ix, iy, sp, pc, i, refresh, iff1, iff2, im, halted, delay,
});

#[cfg(test)]
mod tests {
    use super::*;

    struct Ram(Vec<u8>);

    impl Bus for Ram {
        fn read(&mut self, a: u16) -> u8 {
            self.0[usize::from(a)]
        }
        fn write(&mut self, a: u16, v: u8) {
            self.0[usize::from(a)] = v;
        }
        fn input(&mut self, _: u16) -> u8 {
            0
        }
        fn output(&mut self, _: u16, _: u8) {}
    }

    /// Runs a program at address 0 until HALT.
    fn run(code: &[u8]) -> (Z80, Ram) {
        let mut ram = Ram(vec![0; 0x10000]);
        ram.0[..code.len()].copy_from_slice(code);
        ram.0[code.len()] = 0x76;
        let mut cpu = Z80 {
            sp: 0xf000,
            ..Z80::default()
        };
        while !cpu.halted {
            cpu.step(&mut ram);
        }
        (cpu, ram)
    }

    #[test]
    fn arithmetic_flags() {
        // LD A,7Fh; ADD A,1
        let (cpu, _) = run(&[0x3e, 0x7f, 0xc6, 0x01]);
        assert_eq!((cpu.r[A], cpu.r[F]), (0x80, SF | HF | PF));
        // LD A,0; SUB 1
        let (cpu, _) = run(&[0x3e, 0x00, 0xd6, 0x01]);
        assert_eq!((cpu.r[A], cpu.r[F]), (0xff, SF | YF | HF | XF | NF | CF));
        // LD HL,7FFFh; LD BC,1; OR A; ADC HL,BC
        let (cpu, _) = run(&[0x21, 0xff, 0x7f, 0x01, 1, 0, 0xb7, 0xed, 0x4a]);
        assert_eq!((cpu.pair(2), cpu.r[F] & (PF | CF | ZF)), (0x8000, PF));
    }

    #[test]
    fn decimal_adjust() {
        // LD A,15h; ADD A,27h; DAA
        let (cpu, _) = run(&[0x3e, 0x15, 0xc6, 0x27, 0x27]);
        assert_eq!((cpu.r[A], cpu.r[F] & CF), (0x42, 0));
        // LD A,42h; SUB 15h; DAA
        let (cpu, _) = run(&[0x3e, 0x42, 0xd6, 0x15, 0x27]);
        assert_eq!(cpu.r[A], 0x27);
        // LD A,99h; ADD A,1; DAA
        let (cpu, _) = run(&[0x3e, 0x99, 0xc6, 0x01, 0x27]);
        assert_eq!((cpu.r[A], cpu.r[F] & (CF | ZF)), (0, CF | ZF));
    }

    #[test]
    fn rotates_and_indexed_bits() {
        // LD A,81h; RLCA
        let (cpu, _) = run(&[0x3e, 0x81, 0x07]);
        assert_eq!((cpu.r[A], cpu.r[F] & CF), (0x03, CF));
        // LD IX,4000h; LD (IX+2),81h; SRA (IX+2); SET 1,(IX+2),B
        let (cpu, ram) = run(&[
            0xdd, 0x21, 0x00, 0x40, 0xdd, 0x36, 0x02, 0x81, 0xdd, 0xcb, 0x02, 0x2e, 0xdd, 0xcb,
            0x02, 0xc8,
        ]);
        assert_eq!((ram.0[0x4002], cpu.r[B]), (0xc2, 0xc2));
        // LD HL,4000h; LD (HL),34h; LD A,12h; RLD
        let (cpu, ram) = run(&[0x21, 0x00, 0x40, 0x36, 0x34, 0x3e, 0x12, 0xed, 0x6f]);
        assert_eq!((cpu.r[A], ram.0[0x4000]), (0x13, 0x42));
    }

    #[test]
    fn block_instructions() {
        // LD HL,0; LD DE,4000h; LD BC,4; LDIR
        let (cpu, ram) = run(&[0x21, 0, 0, 0x11, 0, 0x40, 0x01, 4, 0, 0xed, 0xb0]);
        assert_eq!(ram.0[0x4000..0x4004], ram.0[..4]);
        assert_eq!((cpu.pair(0), cpu.pair(1), cpu.r[F] & PF), (0, 0x4004, 0));
        // LD HL,0; LD BC,100h; LD A,01h; CPIR. The first 01 is the LD BC opcode at 3.
        let (cpu, _) = run(&[0x21, 0, 0, 0x01, 0, 1, 0x3e, 0x01, 0xed, 0xb1]);
        assert_eq!((cpu.pair(2), cpu.r[F] & (ZF | PF)), (4, ZF | PF));
    }

    #[test]
    fn calls_and_interrupts() {
        // CALL 0006h; HALT; ...; LD A,5; RET
        let (cpu, _) = run(&[0xcd, 6, 0, 0x76, 0, 0, 0x3e, 5, 0xc9]);
        assert_eq!((cpu.r[A], cpu.sp), (5, 0xf000));
        let mut ram = Ram(vec![0; 0x10000]);
        ram.0[0] = 0xfb;
        let mut cpu = Z80 {
            sp: 0xf000,
            ..Z80::default()
        };
        cpu.step(&mut ram);
        // EI holds interrupts off for one more instruction.
        assert_eq!(cpu.interrupt(&mut ram), 0);
        cpu.step(&mut ram);
        assert_eq!((cpu.interrupt(&mut ram), cpu.pc), (13, 0x38));
    }
}
