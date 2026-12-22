//! The HP Saturn core (Clarke and Yorke chips).
//! Opcode behaviour follows Emu48 (GPL-2.0+), Copyright S. Carlier and C. Giesselink.
//! Cycle counts are estimates: two per opcode nibble plus one per nibble worked on.

pub const XM: u8 = 1;
pub const SB: u8 = 2;

/// What the core needs from the board.
pub trait Bus {
    /// One opcode nibble.
    fn fetch(&mut self, address: u32) -> u8;
    /// `n` data nibbles, the first in the low bits.
    fn read(&mut self, address: u32, n: u32) -> u64;
    fn write(&mut self, address: u32, value: u64, n: u32);
    fn control(&mut self, cpu: &mut Cpu, op: Control);
}

/// Instructions that the chip's bus controller and I/O carry out.
#[derive(Clone, Copy)]
pub enum Control {
    Out,
    /// Reads the keyboard lines into the low four nibbles of this register.
    In(usize),
    Uncnfg,
    Config,
    Id,
    Shutdn,
    IntOn,
    IntOff,
    Rsi,
    Reset,
    Rti,
}

const A: usize = 0;
const C: usize = 2;
const ADDRESS: u32 = 0xfffff;
const A_FIELD: (u32, u32) = (0, 5);
/// Register pairs AB, BC, CA and DC, in opcode order.
const PAIRS: [(usize, usize); 4] = [(0, 1), (1, 2), (2, 0), (3, 2)];

#[derive(Default)]
pub struct Cpu {
    /// Working registers A, B, C and D.
    pub r: [u64; 4],
    /// Scratch registers R0 to R4.
    pub s: [u64; 5],
    pub d: [u32; 2],
    pub pc: u32,
    stack: [u32; 8],
    pub p: u32,
    pub st: u16,
    pub hst: u8,
    pub carry: bool,
    pub decimal: bool,
    pub out: u16,
    cycles: u32,
}

fn mask(n: u32) -> u64 {
    if n >= 16 {
        u64::MAX
    } else {
        (1 << (4 * n)) - 1
    }
}

pub fn get(reg: u64, (start, n): (u32, u32)) -> u64 {
    reg >> (4 * start) & mask(n)
}

pub fn set(reg: &mut u64, (start, n): (u32, u32), value: u64) {
    let m = mask(n) << (4 * start);
    *reg = *reg & !m | (value << (4 * start) & m);
}

/// Sum and carry of two field values, in BCD or binary.
pub fn add(x: u64, y: u64, carry: bool, n: u32, decimal: bool) -> (u64, bool) {
    if !decimal {
        let sum = u128::from(x) + u128::from(y) + u128::from(carry);
        return (sum as u64 & mask(n), sum > u128::from(mask(n)));
    }
    let (mut out, mut carry) = (0, u64::from(carry));
    for i in 0..n {
        let mut digit = (x >> (4 * i) & 15) + (y >> (4 * i) & 15) + carry;
        carry = u64::from(digit >= 10);
        if carry != 0 {
            digit -= 10;
        }
        out |= (digit & 15) << (4 * i);
    }
    (out, carry != 0)
}

pub fn sub(x: u64, y: u64, borrow: bool, n: u32, decimal: bool) -> (u64, bool) {
    let base = if decimal { 10 } else { 16 };
    let (mut out, mut borrow) = (0, i64::from(borrow));
    for i in 0..n {
        let mut digit = (x >> (4 * i) & 15) as i64 - (y >> (4 * i) & 15) as i64 - borrow;
        borrow = i64::from(digit < 0);
        if borrow != 0 {
            digit += base;
        }
        out |= (digit as u64 & 15) << (4 * i);
    }
    (out, borrow != 0)
}

impl Cpu {
    pub fn push(&mut self, value: u32) {
        self.stack.copy_within(0..7, 1);
        self.stack[0] = value;
    }

    pub fn pop(&mut self) -> u32 {
        let value = self.stack[0];
        self.stack.copy_within(1.., 0);
        self.stack[7] = 0;
        value
    }

    fn field(&self, code: u8) -> (u32, u32) {
        match code {
            0 => (self.p, 1),
            1 => (0, self.p + 1),
            2 => (2, 1),
            3 => (0, 3),
            4 => (15, 1),
            5 => (3, 12),
            6 => (0, 2),
            7 => (0, 16),
            _ => A_FIELD,
        }
    }

    fn nibble<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let n = bus.fetch(self.pc);
        self.pc = (self.pc + 1) & ADDRESS;
        self.cycles += 2;
        n
    }

    /// An operand of `n` nibbles, low nibble first.
    fn immediate<B: Bus>(&mut self, bus: &mut B, n: u32) -> u64 {
        (0..n).fold(0, |v, i| v | u64::from(self.nibble(bus)) << (4 * i))
    }

    /// Target of a relative jump whose signed offset of `n` nibbles starts at `base`.
    fn relative(base: u32, offset: u64, n: u32) -> u32 {
        let shift = 64 - 4 * n;
        let signed = ((offset << shift) as i64) >> shift;
        base.wrapping_add(signed as u32) & ADDRESS
    }

    /// The jump or return that follows every test.
    fn test<B: Bus>(&mut self, bus: &mut B, result: bool) {
        let base = self.pc;
        let offset = self.immediate(bus, 2);
        self.carry = result;
        if result {
            self.pc = if offset == 0 {
                self.pop()
            } else {
                Self::relative(base, offset, 2)
            };
        }
    }

    /// Writes an arithmetic result and its carry.
    fn store(&mut self, to: usize, f: (u32, u32), (value, carry): (u64, bool)) {
        set(&mut self.r[to], f, value);
        self.carry = carry;
        self.cycles += f.1;
    }

    fn add_to(&mut self, to: usize, x: usize, y: usize, f: (u32, u32)) {
        let sum = add(
            get(self.r[x], f),
            get(self.r[y], f),
            false,
            f.1,
            self.decimal,
        );
        self.store(to, f, sum);
    }

    fn sub_to(&mut self, to: usize, x: usize, y: usize, f: (u32, u32)) {
        let diff = sub(
            get(self.r[x], f),
            get(self.r[y], f),
            false,
            f.1,
            self.decimal,
        );
        self.store(to, f, diff);
    }

    fn step_by_one(&mut self, to: usize, f: (u32, u32), down: bool) {
        let x = get(self.r[to], f);
        let out = if down {
            sub(x, 1, false, f.1, self.decimal)
        } else {
            add(x, 1, false, f.1, self.decimal)
        };
        self.store(to, f, out);
    }

    /// The A and C opcode groups: add, double, add reversed, decrement.
    fn group_add(&mut self, code: u8, f: (u32, u32)) {
        let i = usize::from(code & 3);
        let (x, y) = PAIRS[i];
        match code >> 2 {
            0 => self.add_to(x, x, y, f),
            1 => self.add_to(i, i, i, f),
            2 => self.add_to(y, y, x, f),
            _ => self.step_by_one(i, f, true),
        }
    }

    /// Zero, copy, copy back and exchange.
    fn group_move(&mut self, code: u8, f: (u32, u32)) {
        let i = usize::from(code & 3);
        let (x, y) = PAIRS[i];
        let (a, b) = (get(self.r[x], f), get(self.r[y], f));
        match code >> 2 {
            0 => set(&mut self.r[i], f, 0),
            1 => set(&mut self.r[x], f, b),
            2 => set(&mut self.r[y], f, a),
            _ => {
                set(&mut self.r[x], f, b);
                set(&mut self.r[y], f, a);
            }
        }
        self.cycles += f.1;
    }

    /// Subtract, increment, subtract reversed, and reverse subtract into the first register.
    fn group_sub(&mut self, code: u8, f: (u32, u32)) {
        let i = usize::from(code & 3);
        let (x, y) = PAIRS[i];
        match code >> 2 {
            0 => self.sub_to(x, x, y, f),
            1 => self.step_by_one(i, f, false),
            2 => self.sub_to(y, y, x, f),
            _ => self.sub_to(x, y, x, f),
        }
    }

    /// Shifts by a nibble and negations.
    fn group_shift(&mut self, code: u8, f: (u32, u32)) {
        let i = usize::from(code & 3);
        let v = get(self.r[i], f);
        self.cycles += f.1;
        match code >> 2 {
            0 => set(&mut self.r[i], f, v << 4),
            1 => {
                if v & 15 != 0 {
                    self.hst |= SB;
                }
                set(&mut self.r[i], f, v >> 4);
            }
            2 => {
                let (out, _) = sub(0, v, false, f.1, self.decimal);
                set(&mut self.r[i], f, out);
                self.carry = v != 0;
            }
            _ => {
                let nines = if self.decimal { 9 } else { 15 };
                let (out, _) = sub(mask(f.1) / 15 * nines, v, false, f.1, self.decimal);
                set(&mut self.r[i], f, out);
                self.carry = false;
            }
        }
    }

    /// `code` 0 to 7 is =, #, =0, #0, >, <, >=, <=.
    fn compare<B: Bus>(&mut self, bus: &mut B, code: u8, pair: u8, f: (u32, u32)) {
        let i = usize::from(pair & 3);
        let (x, y) = PAIRS[i];
        let (a, b) = (get(self.r[x], f), get(self.r[y], f));
        let zero = get(self.r[i], f) == 0;
        let result = match code {
            0 => a == b,
            1 => a != b,
            2 => zero,
            3 => !zero,
            4 => a > b,
            5 => a < b,
            6 => a >= b,
            _ => a <= b,
        };
        self.cycles += f.1;
        self.test(bus, result);
    }

    fn jump<B: Bus>(&mut self, bus: &mut B, n: u32, call: bool, from_end: bool) {
        let start = self.pc;
        let offset = self.immediate(bus, n);
        let base = if from_end { self.pc } else { start };
        if call {
            self.push(self.pc);
        }
        self.pc = Self::relative(base, offset, n);
        self.cycles += 4;
    }

    fn load<B: Bus>(&mut self, bus: &mut B, to: usize) {
        let count = u32::from(self.nibble(bus)) + 1;
        for i in 0..count {
            let n = u64::from(self.nibble(bus));
            set(&mut self.r[to], ((self.p + i) & 15, 1), n);
        }
    }

    fn pointer(&mut self, which: usize, n: u32, down: bool) {
        let value = if down {
            self.d[which].wrapping_sub(n)
        } else {
            self.d[which] + n
        };
        self.carry = value > ADDRESS;
        self.d[which] = value & ADDRESS;
    }

    fn transfer<B: Bus>(&mut self, bus: &mut B, code: u8, f: (u32, u32)) {
        let reg = if code & 4 == 0 { A } else { C };
        let address = self.d[usize::from(code & 1)];
        if code & 2 == 0 {
            bus.write(address, get(self.r[reg], f), f.1);
        } else {
            let v = bus.read(address, f.1);
            set(&mut self.r[reg], f, v);
        }
        self.cycles += 8 + 2 * f.1;
    }

    /// Executes one instruction and returns its cycles.
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u32 {
        self.cycles = 0;
        match self.nibble(bus) {
            0 => self.op0(bus),
            1 => self.op1(bus),
            2 => self.p = u32::from(self.nibble(bus)),
            3 => self.load(bus, C),
            op @ (4 | 5) => {
                let base = self.pc;
                let offset = self.immediate(bus, 2);
                if self.carry == (op == 4) {
                    // Offset 00 returns, and 420 is a three-nibble no-op.
                    self.pc = if offset == 0 {
                        self.pop()
                    } else {
                        Self::relative(base, offset, 2)
                    };
                    self.cycles += 4;
                }
            }
            6 => self.jump(bus, 3, false, false),
            7 => self.jump(bus, 3, true, true),
            8 => self.op8(bus),
            9 => {
                let f = self.nibble(bus);
                let x = self.nibble(bus);
                let code = x >> 2 | (f & 8) >> 1;
                let f = self.field(f & 7);
                self.compare(bus, code, x, f);
            }
            op @ (0xa | 0xb) => {
                let f = self.nibble(bus);
                let x = self.nibble(bus);
                let field = self.field(f & 7);
                match (op, f < 8) {
                    (0xa, true) => self.group_add(x, field),
                    (0xa, false) => self.group_move(x, field),
                    (_, true) => self.group_sub(x, field),
                    _ => self.group_shift(x, field),
                }
            }
            op => {
                let x = self.nibble(bus);
                match op {
                    0xc => self.group_add(x, A_FIELD),
                    0xd => self.group_move(x, A_FIELD),
                    0xe => self.group_sub(x, A_FIELD),
                    _ => self.group_shift(x, A_FIELD),
                }
            }
        }
        self.cycles
    }

    fn op0<B: Bus>(&mut self, bus: &mut B) {
        match self.nibble(bus) {
            op @ 0..=3 => {
                self.pc = self.pop();
                match op {
                    0 => self.hst |= XM,
                    2 => self.carry = true,
                    3 => self.carry = false,
                    _ => {}
                }
                self.cycles += 5;
            }
            4 => self.decimal = false,
            5 => self.decimal = true,
            6 => {
                let v = get(self.r[C], A_FIELD) as u32;
                self.push(v);
            }
            7 => {
                let v = u64::from(self.pop());
                set(&mut self.r[C], A_FIELD, v);
            }
            8 => self.st &= 0xf000,
            9 => set(&mut self.r[C], (0, 3), u64::from(self.st & 0xfff)),
            0xa => self.st = self.st & 0xf000 | get(self.r[C], (0, 3)) as u16,
            0xb => {
                let v = get(self.r[C], (0, 3)) as u16;
                set(&mut self.r[C], (0, 3), u64::from(self.st & 0xfff));
                self.st = self.st & 0xf000 | v;
            }
            0xc => {
                self.carry = self.p == 15;
                self.p = (self.p + 1) & 15;
            }
            0xd => {
                self.carry = self.p == 0;
                self.p = (self.p + 15) & 15;
            }
            0xe => {
                let f = self.nibble(bus);
                let f = self.field(f);
                let op = self.nibble(bus);
                let (x, y) = PAIRS[usize::from(op & 3)];
                // The second four of each half write the other register of the pair.
                let (x, y) = if op & 4 == 0 { (x, y) } else { (y, x) };
                let (a, b) = (get(self.r[x], f), get(self.r[y], f));
                set(&mut self.r[x], f, if op < 8 { a & b } else { a | b });
                self.cycles += f.1;
            }
            _ => bus.control(self, Control::Rti),
        }
    }

    fn op1<B: Bus>(&mut self, bus: &mut B) {
        match self.nibble(bus) {
            group @ 0..=2 => {
                let x = self.nibble(bus);
                let reg = if x & 8 == 0 { A } else { C };
                let s = usize::from(x & 7).min(4);
                match group {
                    0 => self.s[s] = self.r[reg],
                    1 => self.r[reg] = self.s[s],
                    _ => std::mem::swap(&mut self.r[reg], &mut self.s[s]),
                }
                self.cycles += 16;
            }
            3 => {
                let x = self.nibble(bus);
                let which = usize::from(x & 1);
                let reg = if x & 4 == 0 { A } else { C };
                // The S forms move the low four nibbles only.
                let n = if x & 8 == 0 { 5 } else { 4 };
                let value = get(self.r[reg], (0, n)) as u32;
                let old = self.d[which];
                if x & 2 != 0 {
                    set(&mut self.r[reg], (0, n), u64::from(old));
                }
                self.d[which] = old & !(mask(n) as u32) | value;
                self.cycles += n;
            }
            4 => {
                let x = self.nibble(bus);
                let f = if x & 8 == 0 { A_FIELD } else { (0, 2) };
                self.transfer(bus, x & 7, f);
            }
            5 => {
                let x = self.nibble(bus);
                let y = self.nibble(bus);
                let f = if x & 8 == 0 {
                    self.field(y & 7)
                } else {
                    (0, u32::from(y) + 1)
                };
                self.transfer(bus, x & 7, f);
            }
            x @ (6 | 7 | 8 | 0xc) => {
                let n = u32::from(self.nibble(bus)) + 1;
                self.pointer(usize::from(x == 7 || x == 0xc), n, x == 8 || x == 0xc);
            }
            x => {
                let which = usize::from(x >= 0xd);
                let n = match x {
                    9 | 0xd => 2,
                    0xa | 0xe => 4,
                    _ => 5,
                };
                let v = self.immediate(bus, n) as u32;
                self.d[which] = self.d[which] & !(mask(n) as u32) | v;
            }
        }
    }

    fn op8<B: Bus>(&mut self, bus: &mut B) {
        match self.nibble(bus) {
            0 => self.op80(bus),
            1 => self.op81(bus),
            2 => {
                let m = self.nibble(bus);
                self.hst &= !m;
            }
            3 => {
                let m = self.nibble(bus);
                let clear = self.hst & m == 0;
                self.test(bus, clear);
            }
            op @ (4 | 5) => {
                let n = self.nibble(bus);
                self.st = self.st & !(1 << n) | u16::from(op == 5) << n;
            }
            op @ (6 | 7) => {
                let n = self.nibble(bus);
                let result = (self.st >> n & 1) == u16::from(op == 7);
                self.test(bus, result);
            }
            op @ (8 | 9) => {
                let n = u32::from(self.nibble(bus));
                let result = (self.p == n) == (op == 9);
                self.test(bus, result);
            }
            op @ (0xa | 0xb) => {
                let x = self.nibble(bus);
                self.compare(bus, x >> 2 | (op - 0xa) << 2, x, A_FIELD);
            }
            0xc => self.jump(bus, 4, false, false),
            0xe => self.jump(bus, 4, true, true),
            op => {
                let target = self.immediate(bus, 5) as u32;
                if op == 0xf {
                    self.push(self.pc);
                }
                self.pc = target;
                self.cycles += 4;
            }
        }
    }

    fn op80<B: Bus>(&mut self, bus: &mut B) {
        self.cycles += 2;
        match self.nibble(bus) {
            x @ (0 | 1) => {
                let n = if x == 0 { 1 } else { 3 };
                let mut out = u64::from(self.out);
                set(&mut out, (0, n), get(self.r[C], (0, n)));
                self.out = out as u16;
                bus.control(self, Control::Out);
            }
            x @ (2 | 3) => bus.control(self, Control::In(if x == 2 { A } else { C })),
            4 => bus.control(self, Control::Uncnfg),
            5 => bus.control(self, Control::Config),
            6 => bus.control(self, Control::Id),
            7 => bus.control(self, Control::Shutdn),
            8 => self.op808(bus),
            9 => {
                let v = add(
                    get(self.r[C], A_FIELD),
                    u64::from(self.p) + 1,
                    false,
                    5,
                    false,
                );
                self.store(C, A_FIELD, v);
            }
            0xa => bus.control(self, Control::Reset),
            x @ (0xc | 0xd | 0xf) => {
                let n = u32::from(self.nibble(bus));
                let nibble = get(self.r[C], (n, 1)) as u32;
                if x != 0xd {
                    set(&mut self.r[C], (n, 1), u64::from(self.p));
                }
                if x != 0xc {
                    self.p = nibble;
                }
            }
            // SREQ? finds no device. BUSCC does nothing.
            0xe => set(&mut self.r[C], (0, 1), 0),
            _ => {}
        }
    }

    fn op808<B: Bus>(&mut self, bus: &mut B) {
        match self.nibble(bus) {
            0 => bus.control(self, Control::IntOn),
            1 => {
                self.nibble(bus);
                bus.control(self, Control::Rsi);
            }
            2 => self.load(bus, A),
            x @ 4..=0xb => {
                let bit = u32::from(self.nibble(bus));
                let reg = if x < 8 { A } else { C };
                match x & 3 {
                    0 => self.r[reg] &= !(1 << bit),
                    1 => self.r[reg] |= 1 << bit,
                    test => {
                        let result = (self.r[reg] >> bit & 1) == u64::from(test == 3);
                        self.test(bus, result);
                    }
                }
            }
            x @ (0xc | 0xe) => {
                let at = get(self.r[if x == 0xc { A } else { C }], A_FIELD) as u32;
                self.pc = bus.read(at, 5) as u32;
                self.cycles += 12;
            }
            0xf => bus.control(self, Control::IntOff),
            // BUSCB and BUSCD.
            _ => {}
        }
    }

    fn op81<B: Bus>(&mut self, bus: &mut B) {
        match self.nibble(bus) {
            x @ 0..=3 => {
                let i = usize::from(x);
                self.r[i] = self.r[i].rotate_left(4);
                self.cycles += 16;
            }
            x @ 4..=7 => {
                let i = usize::from(x - 4);
                if self.r[i] & 15 != 0 {
                    self.hst |= SB;
                }
                self.r[i] = self.r[i].rotate_right(4);
                self.cycles += 16;
            }
            8 => {
                let f = self.nibble(bus);
                let f = self.field(f);
                let x = self.nibble(bus);
                let k = u64::from(self.nibble(bus)) + 1;
                let i = usize::from(x & 3);
                let v = get(self.r[i], f);
                // Adding a constant is always binary.
                let (small, over) = (k & mask(f.1), k > mask(f.1));
                let (out, carry) = if x < 8 {
                    add(v, small, false, f.1, false)
                } else {
                    sub(v, small, false, f.1, false)
                };
                self.store(i, f, (out, carry || over));
            }
            9 => {
                let f = self.nibble(bus);
                let f = self.field(f);
                let i = usize::from(self.nibble(bus) & 3);
                self.shift_bit(i, f);
            }
            0xa => {
                let f = self.nibble(bus);
                let f = self.field(f);
                let group = self.nibble(bus);
                let x = self.nibble(bus);
                let reg = if x & 8 == 0 { A } else { C };
                let s = usize::from(x & 7).min(4);
                let (a, b) = (get(self.r[reg], f), get(self.s[s], f));
                if group == 0 || group == 2 {
                    set(&mut self.s[s], f, a);
                }
                if group == 1 || group == 2 {
                    set(&mut self.r[reg], f, b);
                }
                self.cycles += f.1;
            }
            0xb => {
                let x = self.nibble(bus);
                let reg = if x & 1 == 0 { A } else { C };
                let value = get(self.r[reg], A_FIELD) as u32;
                match x {
                    2 | 3 => self.pc = value,
                    4 | 5 => set(&mut self.r[reg], A_FIELD, u64::from(self.pc)),
                    6 | 7 => {
                        set(&mut self.r[reg], A_FIELD, u64::from(self.pc));
                        self.pc = value;
                    }
                    _ => {}
                }
                self.cycles += 8;
            }
            x => self.shift_bit(usize::from(x - 0xc), (0, 16)),
        }
    }

    fn shift_bit(&mut self, i: usize, f: (u32, u32)) {
        let v = get(self.r[i], f);
        if v & 1 != 0 {
            self.hst |= SB;
        }
        set(&mut self.r[i], f, v >> 1);
        self.cycles += f.1;
    }
}

state::state!(Cpu {
    r, s, d, pc, stack, p, st, hst, carry, decimal, out, cycles,
});
