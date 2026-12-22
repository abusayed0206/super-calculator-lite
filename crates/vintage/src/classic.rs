//! HP-35 family processor: 10-bit opcodes, 256-word ROMs, one return address.

use crate::digits::*;

#[derive(Default)]
pub struct Classic {
    a: Reg,
    b: Reg,
    c: Reg,
    d: Reg,
    e: Reg,
    f: Reg,
    m: Reg,
    p: usize,
    s: [bool; 12],
    carry: bool,
    pc: u8,
    /// Group in bit 3, ROM in bits 0 to 2.
    rom: u8,
    delayed_rom: Option<u8>,
    delayed_group: Option<u8>,
    ret: u8,
    ram: Vec<Reg>,
    /// HP-55: two-digit RAM addresses when C[0] is set.
    wide_ram: bool,
    ram_addr: usize,
    enabled: bool,
    pub key: Option<u16>,
    key_code: u8,
    /// Slide switch inputs F1 and F2.
    pub flags: u8,
    scan: usize,
}

impl Classic {
    pub fn new(ram: Vec<Reg>) -> Self {
        Self {
            wide_ram: ram.len() > 16,
            ram,
            ..Self::default()
        }
    }

    pub fn step(&mut self, rom: &[u16]) {
        let op = rom[usize::from(self.rom) << 8 | usize::from(self.pc)] & 1023;
        let carry = std::mem::take(&mut self.carry);
        let rom_select = self.delayed_rom.take();
        let group_select = self.delayed_group.take();
        if let Some(code) = self.key {
            self.key_code = code as u8;
            self.s[0] = true;
        }
        self.s[3] |= self.flags & 1 != 0;
        self.s[11] |= self.flags & 2 != 0;
        self.pc = self.pc.wrapping_add(1);
        match op & 3 {
            1 => {
                self.ret = self.pc;
                self.pc = (op >> 2) as u8;
            }
            3 if !carry => self.pc = (op >> 2) as u8,
            2 => self.arithmetic(op >> 5, op >> 2 & 7),
            0 => self.misc(op),
            _ => {}
        }
        if let Some(group) = group_select {
            self.rom = self.rom & 7 | group << 3;
        }
        if let Some(rom) = rom_select {
            self.rom = self.rom & 8 | rom;
        }
        self.scan = (self.scan + 1) % WIDTH;
    }

    /// True once per 14-word display scan, when a real display is refreshed.
    pub fn scanned(&self) -> bool {
        self.scan == 0
    }

    fn arithmetic(&mut self, op: u16, field: u16) {
        let p = self.p;
        let f = match field {
            0 if p < WIDTH => p..=p,
            1 => 3..=12,
            2 => 0..=2,
            3 => 0..=13,
            4 => 0..=p.min(13),
            5 => 3..=13,
            6 => 2..=2,
            7 => 13..=13,
            _ => return,
        };
        const ZERO: Reg = [0; WIDTH];
        let (a, b, c) = (self.a, self.b, self.c);
        let field = f.clone();
        let mut carry = false;
        let mut math = |sub, x: &Reg, y: &Reg, extra: bool| {
            carry = extra;
            sum(sub, x, y, field.clone(), &mut carry, 10)
        };
        match op {
            0x00 => return self.carry = !is_zero(&b, f),
            0x01 => copy(&mut self.b, &ZERO, f),
            0x02 => _ = math(true, &a, &c, false),
            0x03 => return self.carry = is_zero(&c, f),
            0x04 => copy(&mut self.c, &b, f),
            0x05 | 0x07 => {
                let r = math(true, &ZERO, &c, op == 7);
                copy(&mut self.c, &r, f);
            }
            0x06 => copy(&mut self.c, &ZERO, f),
            0x08 => shift_left(&mut self.a, f),
            0x09 => copy(&mut self.b, &a, f),
            0x0a => {
                let r = math(true, &a, &c, false);
                copy(&mut self.c, &r, f);
            }
            0x0b => self.c = math(true, &c, &ZERO, true),
            0x0c => copy(&mut self.a, &c, f),
            0x0d => return self.carry = !is_zero(&c, f),
            0x0e => {
                let r = math(false, &a, &c, false);
                copy(&mut self.c, &r, f);
            }
            0x0f => self.c = math(false, &c, &ZERO, true),
            0x10 => _ = math(true, &a, &b, false),
            0x11 => swap(&mut self.b, &mut self.c, f),
            0x12 => shift_right(&mut self.c, f),
            0x13 => return self.carry = is_zero(&a, f),
            0x14 => shift_right(&mut self.b, f),
            0x15 => self.c = math(false, &c, &c, false),
            0x16 => shift_right(&mut self.a, f),
            0x17 => copy(&mut self.a, &ZERO, f),
            0x18 => self.a = math(true, &a, &b, false),
            0x19 => swap(&mut self.a, &mut self.b, f),
            0x1a => self.a = math(true, &a, &c, false),
            0x1b => self.a = math(true, &a, &ZERO, true),
            0x1c => self.a = math(false, &a, &b, false),
            0x1d => swap(&mut self.a, &mut self.c, f),
            0x1e => self.a = math(false, &a, &c, false),
            _ => self.a = math(false, &a, &ZERO, true),
        }
        self.carry = carry;
    }

    fn misc(&mut self, op: u16) {
        let n = usize::from(op >> 6);
        match op {
            0x028 => self.enabled = !self.enabled,
            0x228 => self.enabled = false,
            0x0a8 => std::mem::swap(&mut self.c, &mut self.m),
            0x128 => (self.f, self.e, self.d) = (self.e, self.d, self.c),
            0x1a8 => (self.a, self.d, self.e) = (self.d, self.e, self.f),
            0x2a8 => self.c = self.m,
            0x328 => (self.c, self.d, self.e, self.f) = (self.d, self.e, self.f, self.c),
            0x3a8 => {
                let zero = [0; WIDTH];
                (self.a, self.b, self.c, self.d) = (zero, zero, zero, zero);
                (self.e, self.f, self.m) = (zero, zero, zero);
            }
            0x030 => self.pc = self.ret,
            0x034 => self.s = [false; 12],
            0x0d0 => self.pc = self.key_code,
            0x234 | 0x2b4 => self.delayed_group = Some((op >> 7 & 1) as u8),
            0x270 | 0x370 => {
                let (high, low) = (usize::from(self.c[12]), usize::from(self.c[11]));
                self.ram_addr = if self.wide_ram && self.c[0] != 0 {
                    high * 16 + low
                } else {
                    high
                };
            }
            0x2f0 => {
                if let Some(cell) = self.ram.get_mut(self.ram_addr) {
                    *cell = self.c;
                }
            }
            _ if op & 0xef == 0xe8 => {
                self.c = self.ram.get(self.ram_addr).copied().unwrap_or_default();
            }
            _ if op & 0x7f == 0x74 => self.delayed_rom = Some((op >> 7) as u8),
            _ if op & 0x7f == 0x10 => self.rom = self.rom & 8 | (op >> 7) as u8,
            _ => match op & 0x3f {
                0x04 if n < 12 => self.s[n] = true,
                0x14 if n < 12 => self.carry = self.s[n],
                0x24 if n < 12 => self.s[n] = false,
                0x0c => self.p = n,
                0x2c => self.carry = self.p == n,
                0x1c => self.p = self.p.wrapping_sub(1) & 15,
                0x3c => self.p = (self.p + 1) & 15,
                0x18 => {
                    if self.p < WIDTH {
                        self.c[self.p] = n as u8;
                    }
                    self.p = self.p.wrapping_sub(1) & 15;
                }
                _ => {}
            },
        }
    }

    pub fn cells(&self, glyphs: &[u32]) -> Vec<u32> {
        let mut out = Vec::new();
        for i in (0..WIDTH).rev() {
            let (a, b) = (self.a[i], self.b[i]);
            let lit = self.enabled && b <= 7;
            out.push(match (lit, i) {
                (false, _) => 0,
                (_, 2 | 13) => u32::from(a >= 8) * crate::MINUS,
                _ => glyphs.get(usize::from(a)).copied().unwrap_or(0),
            });
            if lit && b == 2 {
                out.push(crate::POINT);
            }
        }
        out
    }
}

state::state!(Classic {
    a, b, c, d, e, f, m, p, s, carry, pc, rom, delayed_rom, delayed_group, ret, ram, ram_addr,
    enabled, key, key_code, flags, scan,
} skip { wide_ram });
