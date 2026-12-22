//! MC68000 core. Cycle counts are approximate: four per bus word plus the slow instructions.

pub trait Bus {
    fn read8(&mut self, address: u32) -> u8;
    fn read16(&mut self, address: u32) -> u16;
    fn write8(&mut self, address: u32, value: u8);
    fn write16(&mut self, address: u32, value: u16);
}

/// An operand: register, memory or immediate.
#[derive(Clone, Copy)]
enum Ea {
    D(usize),
    A(usize),
    M(u32),
    I(u32),
}

fn mask(size: u32) -> u32 {
    u32::MAX >> (32 - 8 * size)
}

fn msb(size: u32) -> u32 {
    1 << (8 * size - 1)
}

fn extend(value: u32, size: u32) -> u32 {
    match size {
        1 => value as i8 as u32,
        2 => value as i16 as u32,
        _ => value,
    }
}

/// Size field of most opcodes: 0 byte, 1 word, 2 long.
fn width(op: u16) -> u32 {
    1 << ((op >> 6) & 3)
}

#[derive(Default)]
pub struct Cpu {
    pub d: [u32; 8],
    pub a: [u32; 8],
    pub pc: u32,
    /// The stack pointer of the other privilege level.
    pub other_sp: u32,
    pub x: bool,
    pub n: bool,
    pub z: bool,
    pub v: bool,
    pub c: bool,
    pub s: bool,
    pub t: bool,
    pub level: u8,
    pub stopped: bool,
    pub cycles: u32,
    /// Odd address of a word access, and whether it was a read.
    fault: Option<(u32, bool)>,
    opcode: u16,
    start: u32,
}

impl Cpu {
    pub fn reset(&mut self, ssp: u32, pc: u32) {
        *self = Self::default();
        self.s = true;
        self.level = 7;
        self.a[7] = ssp;
        self.pc = pc;
    }

    pub fn sr(&self) -> u16 {
        u16::from(self.t) << 15
            | u16::from(self.s) << 13
            | u16::from(self.level) << 8
            | u16::from(self.x) << 4
            | u16::from(self.n) << 3
            | u16::from(self.z) << 2
            | u16::from(self.v) << 1
            | u16::from(self.c)
    }

    fn set_ccr(&mut self, value: u16) {
        self.x = value & 16 != 0;
        self.n = value & 8 != 0;
        self.z = value & 4 != 0;
        self.v = value & 2 != 0;
        self.c = value & 1 != 0;
    }

    pub fn set_sr(&mut self, value: u16) {
        self.set_ccr(value);
        let s = value & 0x2000 != 0;
        if s != self.s {
            std::mem::swap(&mut self.a[7], &mut self.other_sp);
        }
        self.s = s;
        self.t = value & 0x8000 != 0;
        self.level = ((value >> 8) & 7) as u8;
    }

    fn read(&mut self, bus: &mut impl Bus, address: u32, size: u32) -> u32 {
        let address = address & 0xff_ffff;
        if size > 1 && address & 1 != 0 {
            self.fault.get_or_insert((address, true));
            return 0;
        }
        self.cycles += if size == 4 { 8 } else { 4 };
        match size {
            1 => bus.read8(address).into(),
            2 => bus.read16(address).into(),
            _ => {
                u32::from(bus.read16(address)) << 16
                    | u32::from(bus.read16((address + 2) & 0xff_ffff))
            }
        }
    }

    fn write(&mut self, bus: &mut impl Bus, address: u32, size: u32, value: u32) {
        let address = address & 0xff_ffff;
        if size > 1 && address & 1 != 0 {
            self.fault.get_or_insert((address, false));
            return;
        }
        self.cycles += if size == 4 { 8 } else { 4 };
        match size {
            1 => bus.write8(address, value as u8),
            2 => bus.write16(address, value as u16),
            _ => {
                bus.write16(address, (value >> 16) as u16);
                bus.write16((address + 2) & 0xff_ffff, value as u16);
            }
        }
    }

    fn fetch(&mut self, bus: &mut impl Bus) -> u16 {
        let word = self.read(bus, self.pc, 2) as u16;
        self.pc = self.pc.wrapping_add(2);
        word
    }

    fn immediate(&mut self, bus: &mut impl Bus, size: u32) -> u32 {
        if size == 4 {
            let high = u32::from(self.fetch(bus)) << 16;
            high | u32::from(self.fetch(bus))
        } else {
            u32::from(self.fetch(bus)) & mask(size)
        }
    }

    fn push(&mut self, bus: &mut impl Bus, size: u32, value: u32) {
        self.a[7] = self.a[7].wrapping_sub(size);
        self.write(bus, self.a[7], size, value);
    }

    fn pop(&mut self, bus: &mut impl Bus, size: u32) -> u32 {
        let value = self.read(bus, self.a[7], size);
        self.a[7] = self.a[7].wrapping_add(size);
        value
    }

    /// Base plus the index register and displacement of an extension word.
    fn indexed(&mut self, bus: &mut impl Bus, base: u32) -> u32 {
        let ext = self.fetch(bus);
        let n = usize::from(ext >> 12) & 7;
        let mut index = if ext & 0x8000 != 0 {
            self.a[n]
        } else {
            self.d[n]
        };
        if ext & 0x800 == 0 {
            index = extend(index, 2);
        }
        self.cycles += 2;
        base.wrapping_add(index).wrapping_add(extend(ext.into(), 1))
    }

    fn ea(&mut self, bus: &mut impl Bus, mode: u16, reg: usize, size: u32) -> Ea {
        let step = if reg == 7 && size == 1 { 2 } else { size };
        match mode {
            0 => Ea::D(reg),
            1 => Ea::A(reg),
            2 => Ea::M(self.a[reg]),
            3 => {
                let address = self.a[reg];
                self.a[reg] = address.wrapping_add(step);
                Ea::M(address)
            }
            4 => {
                self.a[reg] = self.a[reg].wrapping_sub(step);
                self.cycles += 2;
                Ea::M(self.a[reg])
            }
            5 => {
                let d = extend(self.fetch(bus).into(), 2);
                Ea::M(self.a[reg].wrapping_add(d))
            }
            6 => Ea::M(self.indexed(bus, self.a[reg])),
            _ => match reg {
                0 => Ea::M(extend(self.fetch(bus).into(), 2)),
                1 => Ea::M(self.immediate(bus, 4)),
                2 => {
                    let base = self.pc;
                    let d = extend(self.fetch(bus).into(), 2);
                    Ea::M(base.wrapping_add(d))
                }
                3 => {
                    let base = self.pc;
                    Ea::M(self.indexed(bus, base))
                }
                _ => Ea::I(self.immediate(bus, size)),
            },
        }
    }

    /// The operand named by the low six bits of the opcode.
    fn low(&mut self, bus: &mut impl Bus, op: u16, size: u32) -> Ea {
        self.ea(bus, (op >> 3) & 7, usize::from(op & 7), size)
    }

    fn load(&mut self, bus: &mut impl Bus, ea: Ea, size: u32) -> u32 {
        match ea {
            Ea::D(n) => self.d[n] & mask(size),
            Ea::A(n) => self.a[n] & mask(size),
            Ea::M(address) => self.read(bus, address, size),
            Ea::I(value) => value,
        }
    }

    fn store(&mut self, bus: &mut impl Bus, ea: Ea, size: u32, value: u32) {
        match ea {
            Ea::D(n) => self.d[n] = self.d[n] & !mask(size) | value & mask(size),
            Ea::A(n) => self.a[n] = extend(value, size),
            Ea::M(address) => self.write(bus, address, size, value),
            Ea::I(_) => {}
        }
    }

    /// N and Z from the result, V and C clear.
    fn logic(&mut self, result: u32, size: u32) -> u32 {
        self.n = result & msb(size) != 0;
        self.z = result & mask(size) == 0;
        self.v = false;
        self.c = false;
        result & mask(size)
    }

    fn add(&mut self, s: u32, d: u32, size: u32, carry: bool) -> u32 {
        let wide = u64::from(s & mask(size)) + u64::from(d & mask(size)) + u64::from(carry);
        let r = wide as u32 & mask(size);
        self.c = wide > u64::from(mask(size));
        self.v = !(s ^ d) & (r ^ d) & msb(size) != 0;
        self.n = r & msb(size) != 0;
        self.z = r == 0;
        r
    }

    /// d - s - borrow
    fn sub(&mut self, s: u32, d: u32, size: u32, borrow: bool) -> u32 {
        let (s, d) = (s & mask(size), d & mask(size));
        let r = d.wrapping_sub(s).wrapping_sub(borrow.into()) & mask(size);
        self.c = u64::from(s) + u64::from(borrow) > u64::from(d);
        self.v = (s ^ d) & (r ^ d) & msb(size) != 0;
        self.n = r & msb(size) != 0;
        self.z = r == 0;
        r
    }

    /// ADDX, SUBX, NEGX and BCD results only ever clear Z.
    fn sticky(&mut self, z: bool, r: u32) -> u32 {
        self.z = z && r == 0;
        r
    }

    fn abcd(&mut self, s: u32, d: u32) -> u32 {
        let mut low = (s & 15) + (d & 15) + u32::from(self.x);
        if low > 9 {
            low += 6;
        }
        let mut r = (s & 0xf0) + (d & 0xf0) + low;
        self.c = r > 0x99;
        if self.c {
            r += 0x60;
        }
        self.x = self.c;
        r &= 0xff;
        self.n = r & 0x80 != 0;
        self.z &= r == 0;
        r
    }

    fn sbcd(&mut self, s: u32, d: u32) -> u32 {
        let x = i32::from(self.x);
        let (s, d) = (s as i32, d as i32);
        let low = (d & 15) - (s & 15) - x;
        let mut r = d - s - x;
        self.c = r < 0;
        if low < 0 {
            r -= 6;
        }
        if self.c {
            r -= 0x60;
        }
        self.x = self.c;
        let r = r as u32 & 0xff;
        self.n = r & 0x80 != 0;
        self.z &= r == 0;
        r
    }

    fn condition(&self, code: u16) -> bool {
        match code & 15 {
            0 => true,
            1 => false,
            2 => !self.c && !self.z,
            3 => self.c || self.z,
            4 => !self.c,
            5 => self.c,
            6 => !self.z,
            7 => self.z,
            8 => !self.v,
            9 => self.v,
            10 => !self.n,
            11 => self.n,
            12 => self.n == self.v,
            13 => self.n != self.v,
            14 => !self.z && self.n == self.v,
            _ => self.z || self.n != self.v,
        }
    }

    /// kind: 0 arithmetic, 1 logical, 2 rotate through X, 3 rotate.
    fn shift(&mut self, kind: u16, left: bool, mut value: u32, count: u32, size: u32) -> u32 {
        value &= mask(size);
        self.v = false;
        self.c = kind == 2 && self.x;
        for _ in 0..count {
            let out = if left {
                value & msb(size) != 0
            } else {
                value & 1 != 0
            };
            let into = match kind {
                0 => !left && value & msb(size) != 0,
                1 => false,
                2 => self.x,
                _ => out,
            };
            let next = if left {
                (value << 1 | u32::from(into)) & mask(size)
            } else {
                value >> 1 | if into { msb(size) } else { 0 }
            };
            if kind == 0 && (next ^ value) & msb(size) != 0 {
                self.v = true;
            }
            value = next;
            self.c = out;
            if kind != 3 {
                self.x = out;
            }
        }
        self.n = value & msb(size) != 0;
        self.z = value == 0;
        self.cycles += 2 * count;
        value
    }

    fn enter(&mut self, bus: &mut impl Bus, vector: u32, saved_pc: u32) {
        let sr = self.sr();
        self.set_sr(sr & !0x8000 | 0x2000);
        self.push(bus, 4, saved_pc);
        self.push(bus, 2, sr.into());
        self.pc = self.read(bus, vector * 4, 4);
        self.cycles += 14;
    }

    /// Takes an autovector interrupt if the mask allows it.
    pub fn interrupt(&mut self, bus: &mut impl Bus, level: u8) -> bool {
        if level <= self.level && level != 7 {
            return false;
        }
        self.stopped = false;
        self.enter(bus, 24 + u32::from(level), self.pc);
        self.level = level;
        true
    }

    pub fn step(&mut self, bus: &mut impl Bus) {
        if self.stopped {
            self.cycles += 4;
            return;
        }
        let trace = self.t;
        self.start = self.pc;
        self.opcode = self.fetch(bus);
        if self.fault.is_none() {
            self.execute(bus, self.opcode);
        }
        if let Some((address, read)) = self.fault.take() {
            self.address_error(bus, address, read);
        } else if trace {
            self.enter(bus, 9, self.pc);
        }
    }

    fn address_error(&mut self, bus: &mut impl Bus, address: u32, read: bool) {
        let status = u32::from(read) << 4 | if self.s { 5 } else { 1 };
        self.enter(bus, 3, self.pc);
        self.push(bus, 2, self.opcode.into());
        self.push(bus, 4, address);
        self.push(bus, 2, status);
        // A second fault here would halt a real 68000.
        self.stopped |= self.fault.take().is_some();
    }

    fn illegal(&mut self, bus: &mut impl Bus, vector: u32) {
        self.enter(bus, vector, self.start);
    }

    fn privileged(&mut self, bus: &mut impl Bus) -> bool {
        if !self.s {
            self.illegal(bus, 8);
        }
        self.s
    }

    fn execute(&mut self, bus: &mut impl Bus, op: u16) {
        let reg = usize::from((op >> 9) & 7);
        match op >> 12 {
            0 => self.line0(bus, op),
            1..=3 => {
                let size = [0, 1, 4, 2][usize::from(op >> 12)];
                let source = self.low(bus, op, size);
                let value = self.load(bus, source, size);
                let mode = (op >> 6) & 7;
                if mode == 1 {
                    self.a[reg] = extend(value, size);
                } else {
                    let target = self.ea(bus, mode, reg, size);
                    self.logic(value, size);
                    self.store(bus, target, size, value);
                }
            }
            4 => self.line4(bus, op),
            5 => {
                if op & 0xc0 == 0xc0 {
                    let test = self.condition(op >> 8);
                    if op & 0x38 == 8 {
                        let base = self.pc;
                        let d = extend(self.fetch(bus).into(), 2);
                        if !test {
                            let n = usize::from(op & 7);
                            let count = (self.d[n] as u16).wrapping_sub(1);
                            self.store(bus, Ea::D(n), 2, count.into());
                            if count != 0xffff {
                                self.pc = base.wrapping_add(d);
                            }
                        }
                    } else {
                        let ea = self.low(bus, op, 1);
                        self.store(bus, ea, 1, if test { 0xff } else { 0 });
                    }
                } else {
                    let mut size = width(op);
                    let value = if reg == 0 { 8 } else { reg as u32 };
                    let address = op & 0x38 == 8;
                    if address {
                        size = 4;
                    }
                    let ea = self.low(bus, op, size);
                    let old = self.load(bus, ea, size);
                    let new = if address {
                        if op & 0x100 != 0 {
                            old.wrapping_sub(value)
                        } else {
                            old.wrapping_add(value)
                        }
                    } else {
                        let r = if op & 0x100 != 0 {
                            self.sub(value, old, size, false)
                        } else {
                            self.add(value, old, size, false)
                        };
                        self.x = self.c;
                        r
                    };
                    self.store(bus, ea, size, new);
                }
            }
            6 => {
                let base = self.pc;
                let mut d = extend(op.into(), 1);
                if d == 0 {
                    d = extend(self.fetch(bus).into(), 2);
                }
                let code = (op >> 8) & 15;
                if code == 1 {
                    self.push(bus, 4, self.pc);
                    self.pc = base.wrapping_add(d);
                } else if code == 0 || self.condition(code) {
                    self.pc = base.wrapping_add(d);
                    self.cycles += 2;
                }
            }
            7 if op & 0x100 == 0 => {
                self.d[reg] = extend(op.into(), 1);
                self.logic(self.d[reg], 4);
            }
            8 | 9 | 11 | 12 | 13 => self.arithmetic(bus, op),
            10 => self.illegal(bus, 10),
            14 => {
                if op & 0xc0 == 0xc0 {
                    let ea = self.low(bus, op, 2);
                    let value = self.load(bus, ea, 2);
                    let r = self.shift((op >> 9) & 3, op & 0x100 != 0, value, 1, 2);
                    self.store(bus, ea, 2, r);
                } else {
                    let size = width(op);
                    let count = if op & 0x20 != 0 {
                        self.d[reg] & 63
                    } else if reg == 0 {
                        8
                    } else {
                        reg as u32
                    };
                    let n = usize::from(op & 7);
                    let r = self.shift((op >> 3) & 3, op & 0x100 != 0, self.d[n], count, size);
                    self.store(bus, Ea::D(n), size, r);
                }
            }
            15 => self.illegal(bus, 11),
            _ => self.illegal(bus, 4),
        }
    }

    /// Immediate operations, bit operations and MOVEP.
    fn line0(&mut self, bus: &mut impl Bus, op: u16) {
        let reg = usize::from((op >> 9) & 7);
        let dynamic = op & 0x100 != 0;
        if dynamic && op & 0x38 == 8 {
            let d = extend(self.fetch(bus).into(), 2);
            let mut address = self.a[usize::from(op & 7)].wrapping_add(d);
            let size = if op & 0x40 != 0 { 4 } else { 2 };
            let mut value = if op & 0x80 != 0 { self.d[reg] } else { 0 };
            for i in (0..size).rev() {
                if op & 0x80 != 0 {
                    self.write(bus, address, 1, value >> (8 * i));
                } else {
                    value |= self.read(bus, address, 1) << (8 * i);
                }
                address = address.wrapping_add(2);
            }
            if op & 0x80 == 0 {
                self.store(bus, Ea::D(reg), size, value);
            }
        } else if dynamic || op & 0xf00 == 0x800 {
            let number = if dynamic {
                self.d[reg]
            } else {
                self.fetch(bus).into()
            };
            let size = if op & 0x38 == 0 { 4 } else { 1 };
            let bit = 1 << (number & (8 * size - 1));
            let ea = self.low(bus, op, size);
            let value = self.load(bus, ea, size);
            self.z = value & bit == 0;
            match (op >> 6) & 3 {
                1 => self.store(bus, ea, size, value ^ bit),
                2 => self.store(bus, ea, size, value & !bit),
                3 => self.store(bus, ea, size, value | bit),
                _ => {}
            }
        } else if reg == 7 || op & 0xc0 == 0xc0 {
            self.illegal(bus, 4);
        } else {
            let size = width(op);
            let value = self.immediate(bus, size);
            if op & 0x3f == 0x3c && matches!(reg, 0 | 1 | 5) {
                if size == 2 && !self.privileged(bus) {
                    return;
                }
                let old = self.sr();
                let new = match reg {
                    0 => old | value as u16,
                    1 => old & value as u16,
                    _ => old ^ value as u16,
                };
                if size == 2 {
                    self.set_sr(new);
                } else {
                    let new = if reg == 1 {
                        old & (value as u16 | 0xff00)
                    } else {
                        new
                    };
                    self.set_ccr(new);
                }
                return;
            }
            let ea = self.low(bus, op, size);
            let old = self.load(bus, ea, size);
            let new = match reg {
                0 => self.logic(old | value, size),
                1 => self.logic(old & value, size),
                2 => {
                    let r = self.sub(value, old, size, false);
                    self.x = self.c;
                    r
                }
                3 => {
                    let r = self.add(value, old, size, false);
                    self.x = self.c;
                    r
                }
                5 => self.logic(old ^ value, size),
                _ => {
                    self.sub(value, old, size, false);
                    return;
                }
            };
            self.store(bus, ea, size, new);
        }
    }

    fn line4(&mut self, bus: &mut impl Bus, op: u16) {
        let reg = usize::from((op >> 9) & 7);
        let n = usize::from(op & 7);
        match op {
            0x4afc => return self.illegal(bus, 4),
            0x4e40..=0x4e4f => return self.enter(bus, 32 + u32::from(op & 15), self.pc),
            0x4e50..=0x4e57 => {
                let d = extend(self.fetch(bus).into(), 2);
                self.push(bus, 4, self.a[n]);
                self.a[n] = self.a[7];
                self.a[7] = self.a[7].wrapping_add(d);
                return;
            }
            0x4e58..=0x4e5f => {
                self.a[7] = self.a[n];
                self.a[n] = self.pop(bus, 4);
                return;
            }
            0x4e60..=0x4e6f => {
                if self.privileged(bus) {
                    if op & 8 == 0 {
                        self.other_sp = self.a[n];
                    } else {
                        self.a[n] = self.other_sp;
                    }
                }
                return;
            }
            0x4e70 => {
                self.privileged(bus);
                return;
            }
            0x4e71 => return,
            0x4e72 => {
                if self.privileged(bus) {
                    let sr = self.fetch(bus);
                    self.set_sr(sr);
                    self.stopped = true;
                }
                return;
            }
            0x4e73 => {
                if self.privileged(bus) {
                    let sr = self.pop(bus, 2) as u16;
                    self.pc = self.pop(bus, 4);
                    self.set_sr(sr);
                }
                return;
            }
            0x4e75 => {
                self.pc = self.pop(bus, 4);
                return;
            }
            0x4e76 => {
                if self.v {
                    self.enter(bus, 7, self.pc);
                }
                return;
            }
            0x4e77 => {
                let ccr = self.pop(bus, 2) as u16;
                self.set_ccr(ccr);
                self.pc = self.pop(bus, 4);
                return;
            }
            _ => {}
        }
        if op & 0x1c0 == 0x1c0 {
            // LEA
            if let Ea::M(address) = self.low(bus, op, 4) {
                self.a[reg] = address;
            }
        } else if op & 0x1c0 == 0x180 {
            // CHK
            let ea = self.low(bus, op, 2);
            let bound = self.load(bus, ea, 2) as i16;
            let value = self.d[reg] as i16;
            if value < 0 || value > bound {
                self.n = value < 0;
                self.enter(bus, 6, self.pc);
            }
        } else if op & 0xff80 == 0x4e80 {
            // JSR, JMP
            if let Ea::M(address) = self.low(bus, op, 4) {
                if op & 0x40 == 0 {
                    self.push(bus, 4, self.pc);
                }
                self.pc = address;
            }
        } else if op & 0xfb80 == 0x4880 {
            if op & 0x38 == 0 {
                // EXT
                let size = if op & 0x40 != 0 { 4 } else { 2 };
                let value = extend(self.d[n], size / 2);
                self.store(bus, Ea::D(n), size, value);
                self.logic(value, size);
            } else {
                self.movem(bus, op);
            }
        } else if op & 0xffc0 == 0x4840 {
            if op & 0x38 == 0 {
                self.d[n] = self.d[n].rotate_left(16);
                self.logic(self.d[n], 4);
            } else if let Ea::M(address) = self.low(bus, op, 4) {
                self.push(bus, 4, address);
            }
        } else if op & 0xffc0 == 0x4800 {
            // NBCD
            let ea = self.low(bus, op, 1);
            let value = self.load(bus, ea, 1);
            let r = self.sbcd(value, 0);
            self.store(bus, ea, 1, r);
        } else if op & 0xffc0 == 0x40c0 {
            let ea = self.low(bus, op, 2);
            self.store(bus, ea, 2, self.sr().into());
        } else if op & 0xffc0 == 0x44c0 {
            let ea = self.low(bus, op, 2);
            let value = self.load(bus, ea, 2);
            self.set_ccr(value as u16);
        } else if op & 0xffc0 == 0x46c0 {
            if self.privileged(bus) {
                let ea = self.low(bus, op, 2);
                let value = self.load(bus, ea, 2);
                self.set_sr(value as u16);
            }
        } else if op & 0xffc0 == 0x4ac0 {
            // TAS
            let ea = self.low(bus, op, 1);
            let value = self.load(bus, ea, 1);
            self.logic(value, 1);
            self.store(bus, ea, 1, value | 0x80);
        } else if op & 0xc0 != 0xc0 && matches!(op >> 8, 0x40 | 0x42 | 0x44 | 0x46 | 0x4a) {
            let size = width(op);
            let ea = self.low(bus, op, size);
            let value = self.load(bus, ea, size);
            let r = match op >> 8 {
                0x40 => {
                    let z = self.z;
                    let r = self.sub(value, 0, size, self.x);
                    self.x = self.c;
                    self.sticky(z, r)
                }
                0x42 => self.logic(0, size),
                0x44 => {
                    let r = self.sub(value, 0, size, false);
                    self.x = self.c;
                    r
                }
                0x46 => self.logic(!value, size),
                _ => {
                    self.logic(value, size);
                    return;
                }
            };
            self.store(bus, ea, size, r);
        } else {
            self.illegal(bus, 4);
        }
    }

    fn movem(&mut self, bus: &mut impl Bus, op: u16) {
        let list = self.fetch(bus);
        let size = if op & 0x40 != 0 { 4 } else { 2 };
        let mode = (op >> 3) & 7;
        let n = usize::from(op & 7);
        let load = op & 0x400 != 0;
        let mut address = match mode {
            3 | 4 => self.a[n],
            _ => match self.low(bus, op, size) {
                Ea::M(address) => address,
                _ => return self.illegal(bus, 4),
            },
        };
        for i in 0..16 {
            if list & 1 << i == 0 {
                continue;
            }
            // Predecrement lists run from A7 down to D0.
            let r = if mode == 4 { 15 - i } else { i };
            let ea = if r < 8 { Ea::D(r) } else { Ea::A(r - 8) };
            if mode == 4 {
                address = address.wrapping_sub(size);
            }
            if load {
                let value = extend(self.read(bus, address, size), size);
                self.store(bus, ea, 4, value);
            } else {
                let value = self.load(bus, ea, size);
                self.write(bus, address, size, value);
            }
            if mode != 4 {
                address = address.wrapping_add(size);
            }
        }
        if mode == 3 || mode == 4 {
            self.a[n] = address;
        }
    }

    /// Lines 8, 9, B, C and D: OR, SUB, CMP and EOR, AND, ADD and their relatives.
    fn arithmetic(&mut self, bus: &mut impl Bus, op: u16) {
        let line = op >> 12;
        let reg = usize::from((op >> 9) & 7);
        let n = usize::from(op & 7);
        let opmode = (op >> 6) & 7;
        if opmode == 3 || opmode == 7 {
            let size = if matches!(line, 9 | 11 | 13) && opmode == 7 {
                4
            } else {
                2
            };
            let ea = self.low(bus, op, size);
            let s = self.load(bus, ea, size);
            match line {
                8 => self.divide(bus, reg, s, opmode == 7),
                12 => {
                    let r = if opmode == 7 {
                        (i32::from(s as i16) * i32::from(self.d[reg] as i16)) as u32
                    } else {
                        s * (self.d[reg] & 0xffff)
                    };
                    self.d[reg] = r;
                    self.logic(r, 4);
                    self.cycles += 50;
                }
                9 => self.a[reg] = self.a[reg].wrapping_sub(extend(s, size)),
                13 => self.a[reg] = self.a[reg].wrapping_add(extend(s, size)),
                _ => {
                    self.sub(extend(s, size), self.a[reg], 4, false);
                }
            }
            return;
        }
        let size = width(op);
        let to_ea = op & 0x100 != 0;
        // Register pairs: ADDX, SUBX, ABCD, SBCD, CMPM and EXG.
        if to_ea && op & 0x30 == 0 {
            let bcd = matches!(line, 8 | 12) && size == 1;
            if bcd || matches!(line, 9 | 13) {
                let mode = if op & 8 != 0 { 4 } else { 0 };
                let source = self.ea(bus, mode, n, size);
                let s = self.load(bus, source, size);
                let target = self.ea(bus, mode, reg, size);
                let d = self.load(bus, target, size);
                let z = self.z;
                let r = match line {
                    8 => self.sbcd(s, d),
                    12 => self.abcd(s, d),
                    9 => {
                        let r = self.sub(s, d, size, self.x);
                        self.x = self.c;
                        self.sticky(z, r)
                    }
                    _ => {
                        let r = self.add(s, d, size, self.x);
                        self.x = self.c;
                        self.sticky(z, r)
                    }
                };
                self.store(bus, target, size, r);
                return;
            }
            if line == 11 && op & 8 != 0 {
                let source = self.ea(bus, 3, n, size);
                let s = self.load(bus, source, size);
                let target = self.ea(bus, 3, reg, size);
                let d = self.load(bus, target, size);
                self.sub(s, d, size, false);
                return;
            }
            if line == 12 {
                match (op >> 3) & 0x1f {
                    8 => self.d.swap(reg, n),
                    9 => self.a.swap(reg, n),
                    17 => std::mem::swap(&mut self.d[reg], &mut self.a[n]),
                    _ => self.illegal(bus, 4),
                }
                return;
            }
        }
        let ea = self.low(bus, op, size);
        let value = self.load(bus, ea, size);
        let (s, d, target) = if to_ea {
            (self.d[reg], value, ea)
        } else {
            (value, self.d[reg], Ea::D(reg))
        };
        let r = match line {
            8 => self.logic(s | d, size),
            12 => self.logic(s & d, size),
            9 => {
                let r = self.sub(s, d, size, false);
                self.x = self.c;
                r
            }
            13 => {
                let r = self.add(s, d, size, false);
                self.x = self.c;
                r
            }
            _ if to_ea => self.logic(s ^ d, size),
            _ => {
                self.sub(s, d, size, false);
                return;
            }
        };
        self.store(bus, target, size, r);
    }

    fn divide(&mut self, bus: &mut impl Bus, reg: usize, s: u32, signed: bool) {
        self.c = false;
        if s == 0 {
            return self.enter(bus, 5, self.pc);
        }
        self.cycles += 130;
        let dividend = self.d[reg];
        let (quotient, remainder, fits) = if signed {
            let (d, s) = (i64::from(dividend as i32), i64::from(s as i16));
            let q = d / s;
            (q as u32, (d % s) as u32, i16::try_from(q).is_ok())
        } else {
            let q = dividend / s;
            (q, dividend % s, q <= 0xffff)
        };
        self.v = !fits;
        if fits {
            self.d[reg] = remainder << 16 | quotient & 0xffff;
            self.n = quotient & 0x8000 != 0;
            self.z = quotient & 0xffff == 0;
        }
    }
}

state::state!(Cpu {
    d, a, pc, other_sp, x, n, z, v, c, s, t, level, stopped, cycles, fault, opcode, start,
});
