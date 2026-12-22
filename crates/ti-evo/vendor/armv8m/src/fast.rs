//! Compact lowering for common instructions outside IT blocks. Every destination is an
//! unbanked r0-r12 register; unusual operands retain the full interpreter path.

use crate::bits::{SRType, add_with_carry, condition_holds, shift_c};
use crate::bus::Bus;
use crate::cpu::Cpu;
use crate::exec::{self, Flow};
use crate::instr::{AluOp, Instr, MemSize, Shift};

#[derive(Clone, Copy, Debug)]
enum Op {
    Mov {
        rd: u8,
        imm: u32,
        flags: bool,
        carry: Option<bool>,
    },
    MoveReg {
        rd: u8,
        rm: u8,
        flags: bool,
    },
    Add {
        rd: u8,
        rn: u8,
        imm: u32,
        flags: bool,
    },
    Sub {
        rd: u8,
        rn: u8,
        imm: u32,
        flags: bool,
    },
    AddReg {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    SubReg {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Shift {
        rd: u8,
        rm: u8,
        ty: SRType,
        amount: u32,
        flags: bool,
    },
    Lsl {
        rd: u8,
        rm: u8,
        amount: u32,
        flags: bool,
    },
    And {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Eor {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Orr {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Orn {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Bic {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Adc {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Sbc {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Compare {
        rn: u8,
        imm: u32,
    },
    CompareReg {
        rn: u8,
        rm: u8,
    },
    Mul {
        rd: u8,
        rn: u8,
        rm: u8,
        flags: bool,
    },
    Load {
        rt: u8,
        rn: u8,
        imm: u32,
        size: MemSize,
        signed: bool,
    },
    Store {
        rt: u8,
        rn: u8,
        imm: u32,
        size: MemSize,
    },
    AddShifted {
        rd: u8,
        rn: u8,
        rm: u8,
        amount: u32,
        flags: bool,
    },
    Extend {
        rd: u8,
        rm: u8,
        rotate: u8,
        signed: bool,
        half: bool,
    },
    LoadIndexed {
        rt: u8,
        rn: u8,
        rm: u8,
        shift: u8,
        size: MemSize,
        signed: bool,
    },
    StoreIndexed {
        rt: u8,
        rn: u8,
        rm: u8,
        shift: u8,
        size: MemSize,
    },
    /// The stack pointer is banked, so these two look it up.
    LoadStack {
        rt: u8,
        imm: u32,
        size: MemSize,
        signed: bool,
    },
    StoreStack {
        rt: u8,
        imm: u32,
        size: MemSize,
    },
    LoadLiteral {
        rt: u8,
        addr: u32,
    },
    Call {
        target: u32,
    },
    BranchZero {
        rn: u8,
        target: u32,
        nonzero: bool,
    },
    Jump {
        target: u32,
    },
    Branch {
        target: u32,
        cond: u8,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    next: u32,
    op: Op,
}

/// Every register operand in private Op is admitted only by Entry::lower's r0-r12
/// checks. Keep this one unchecked access behind that invariant; malformed/other operands
/// are never lowered and continue through the normal architectural register accessors.
#[inline(always)]
fn reg(r: &mut [u32; 13], index: u8) -> &mut u32 {
    debug_assert!(index < 13);
    // SAFETY: Op cannot be constructed outside this module, and lower checks every operand.
    unsafe { r.get_unchecked_mut(index as usize) }
}

#[inline]
fn add_sub(a: u32, b: u32, subtract: bool) -> (u32, bool, bool) {
    if subtract {
        let (value, overflow) = (a as i32).overflowing_sub(b as i32);
        (value as u32, a >= b, overflow)
    } else {
        let (value, overflow) = (a as i32).overflowing_add(b as i32);
        (value as u32, (value as u32) < a, overflow)
    }
}

impl Entry {
    pub fn lower(instr: Instr, pc: u32, len: u8) -> Option<Self> {
        let op = match instr {
            Instr::MovImm {
                rd,
                imm,
                setflags,
                carry,
            } if rd < 13 => Op::Mov {
                rd,
                imm,
                flags: setflags,
                carry,
            },
            Instr::Movw { rd, imm } if rd < 13 => Op::Mov {
                rd,
                imm: u32::from(imm),
                flags: false,
                carry: None,
            },
            Instr::MovReg { rd, rm, setflags } if rd < 13 && rm < 13 => Op::MoveReg {
                rd,
                rm,
                flags: setflags,
            },
            Instr::AddImm {
                rd,
                rn,
                imm,
                setflags,
                ..
            } if rd < 13 && rn < 13 => Op::Add {
                rd,
                rn,
                imm,
                flags: setflags,
            },
            Instr::SubImm {
                rd,
                rn,
                imm,
                setflags,
                ..
            } if rd < 13 && rn < 13 => Op::Sub {
                rd,
                rn,
                imm,
                flags: setflags,
            },
            Instr::AddReg {
                rd,
                rn,
                rm,
                shift,
                setflags,
            } if rd < 13 && rn < 13 && rm < 13 && shift == Shift::NONE => Op::AddReg {
                rd,
                rn,
                rm,
                flags: setflags,
            },
            Instr::SubReg {
                rd,
                rn,
                rm,
                shift,
                setflags,
            } if rd < 13 && rn < 13 && rm < 13 && shift == Shift::NONE => Op::SubReg {
                rd,
                rn,
                rm,
                flags: setflags,
            },
            Instr::ShiftImm {
                rd,
                rm,
                ty,
                amount,
                setflags,
            } if rd < 13 && rm < 13 && ty == SRType::Lsl && (1..32).contains(&amount) => Op::Lsl {
                rd,
                rm,
                amount,
                flags: setflags,
            },
            Instr::ShiftImm {
                rd,
                rm,
                ty,
                amount,
                setflags,
            } if rd < 13 && rm < 13 => Op::Shift {
                rd,
                rm,
                ty,
                amount,
                flags: setflags,
            },
            Instr::AluReg {
                rd,
                rn,
                rm,
                op,
                shift,
                setflags,
            } if rd < 13 && rn < 13 && rm < 13 && shift == Shift::NONE => match op {
                AluOp::And => Op::And {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
                AluOp::Eor => Op::Eor {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
                AluOp::Orr => Op::Orr {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
                AluOp::Orn => Op::Orn {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
                AluOp::Bic => Op::Bic {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
                AluOp::Adc => Op::Adc {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
                AluOp::Sbc => Op::Sbc {
                    rd,
                    rn,
                    rm,
                    flags: setflags,
                },
            },
            Instr::CmpImm { rn, imm } if rn < 13 => Op::Compare { rn, imm },
            Instr::CmpReg { rn, rm, shift } if rn < 13 && rm < 13 && shift == Shift::NONE => {
                Op::CompareReg { rn, rm }
            }
            Instr::Mul {
                rd,
                rn,
                rm,
                setflags,
            } if rd < 13 && rn < 13 && rm < 13 => Op::Mul {
                rd,
                rn,
                rm,
                flags: setflags,
            },
            Instr::LoadImm {
                rt,
                rn,
                imm,
                size,
                signed,
                index: true,
                add,
                wback: false,
            } if rt < 13 && rn < 13 => Op::Load {
                rt,
                rn,
                imm: if add { imm } else { imm.wrapping_neg() },
                size,
                signed,
            },
            Instr::StoreImm {
                rt,
                rn,
                imm,
                size,
                index: true,
                add,
                wback: false,
            } if rt < 13 && rn < 13 => Op::Store {
                rt,
                rn,
                imm: if add { imm } else { imm.wrapping_neg() },
                size,
            },
            Instr::AddReg {
                rd,
                rn,
                rm,
                shift:
                    Shift {
                        ty: SRType::Lsl,
                        amount: amount @ 1..=31,
                    },
                setflags,
            } if rd < 13 && rn < 13 && rm < 13 => Op::AddShifted {
                rd,
                rn,
                rm,
                amount,
                flags: setflags,
            },
            Instr::Extend {
                rd,
                rm,
                rotate,
                signed,
                half,
            } if rd < 13 && rm < 13 => Op::Extend {
                rd,
                rm,
                rotate,
                signed,
                half,
            },
            Instr::LoadReg {
                rt,
                rn,
                rm,
                shift,
                size,
                signed,
            } if rt < 13 && rn < 13 && rm < 13 => Op::LoadIndexed {
                rt,
                rn,
                rm,
                shift,
                size,
                signed,
            },
            Instr::StoreReg {
                rt,
                rn,
                rm,
                shift,
                size,
            } if rt < 13 && rn < 13 && rm < 13 => Op::StoreIndexed {
                rt,
                rn,
                rm,
                shift,
                size,
            },
            Instr::LoadImm {
                rt,
                rn: 13,
                imm,
                size,
                signed,
                index: true,
                add,
                wback: false,
            } if rt < 13 => Op::LoadStack {
                rt,
                imm: if add { imm } else { imm.wrapping_neg() },
                size,
                signed,
            },
            Instr::StoreImm {
                rt,
                rn: 13,
                imm,
                size,
                index: true,
                add,
                wback: false,
            } if rt < 13 => Op::StoreStack {
                rt,
                imm: if add { imm } else { imm.wrapping_neg() },
                size,
            },
            Instr::LdrLit { rt, imm, add } if rt < 13 => {
                let base = pc.wrapping_add(4) & !3;
                Op::LoadLiteral {
                    rt,
                    addr: if add {
                        base.wrapping_add(imm)
                    } else {
                        base.wrapping_sub(imm)
                    },
                }
            }
            Instr::Bl { imm } => Op::Call {
                target: pc.wrapping_add(4).wrapping_add(imm as u32) & !1,
            },
            Instr::Cbz { rn, imm, nonzero } if rn < 13 => Op::BranchZero {
                rn,
                target: pc.wrapping_add(4).wrapping_add(imm) & !1,
                nonzero,
            },
            Instr::B { imm } => Op::Jump {
                target: pc.wrapping_add(4).wrapping_add(imm as u32) & !1,
            },
            Instr::BCond { imm, cond } => Op::Branch {
                target: pc.wrapping_add(4).wrapping_add(imm as u32) & !1,
                cond,
            },
            _ => return None,
        };
        Some(Self {
            next: pc.wrapping_add(u32::from(len)),
            op,
        })
    }

    /// The caller guarantees Thumb state, no IT block and valid cached fetch attribution.
    /// Memory still passes through the ordinary access checks and bus implementation.
    #[inline(always)]
    pub fn execute(self, cpu: &mut Cpu, bus: &mut impl Bus) -> Flow {
        use Op::*;
        let r = &mut cpu.regs.r;
        let x = &mut cpu.regs.xpsr;
        let nz = |x: &mut crate::regs::Xpsr, value: u32| {
            x.n = value >> 31 != 0;
            x.z = value == 0;
        };
        let arith = |x: &mut crate::regs::Xpsr,
                     (value, carry, overflow): (u32, bool, bool),
                     flags: bool| {
            if flags {
                nz(x, value);
                x.c = carry;
                x.v = overflow;
            }
            value
        };
        match self.op {
            Mov {
                rd,
                imm,
                flags,
                carry,
            } => {
                *reg(r, rd) = imm;
                if flags {
                    nz(x, imm);
                    if let Some(c) = carry {
                        x.c = c;
                    }
                }
            }
            MoveReg { rd, rm, flags } => {
                let value = *reg(r, rm);
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Add { rd, rn, imm, flags } => {
                let value = add_sub(*reg(r, rn), imm, false);
                *reg(r, rd) = arith(x, value, flags);
            }
            Sub { rd, rn, imm, flags } => {
                let value = add_sub(*reg(r, rn), imm, true);
                *reg(r, rd) = arith(x, value, flags);
            }
            AddReg { rd, rn, rm, flags } => {
                let value = add_sub(*reg(r, rn), *reg(r, rm), false);
                *reg(r, rd) = arith(x, value, flags);
            }
            SubReg { rd, rn, rm, flags } => {
                let value = add_sub(*reg(r, rn), *reg(r, rm), true);
                *reg(r, rd) = arith(x, value, flags);
            }
            Shift {
                rd,
                rm,
                ty,
                amount,
                flags,
            } => {
                let (value, carry) = shift_c(*reg(r, rm), ty, amount, x.c);
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                    x.c = carry;
                }
            }
            Lsl {
                rd,
                rm,
                amount,
                flags,
            } => {
                let source = *reg(r, rm);
                let value = source << amount;
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                    x.c = source >> (32 - amount) & 1 != 0;
                }
            }
            And { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = a & b;
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Eor { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = a ^ b;
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Orr { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = a | b;
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Orn { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = a | !b;
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Bic { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = a & !b;
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Adc { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = arith(x, add_with_carry(a, b, x.c), flags);
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Sbc { rd, rn, rm, flags } => {
                let (a, b) = (*reg(r, rn), *reg(r, rm));
                let value = arith(x, add_with_carry(a, !b, x.c), flags);
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Compare { rn, imm } => {
                arith(x, add_sub(*reg(r, rn), imm, true), true);
            }
            CompareReg { rn, rm } => {
                arith(x, add_sub(*reg(r, rn), *reg(r, rm), true), true);
            }
            Mul { rd, rn, rm, flags } => {
                let value = (*reg(r, rn)).wrapping_mul(*reg(r, rm));
                *reg(r, rd) = value;
                if flags {
                    nz(x, value);
                }
            }
            Load {
                rt,
                rn,
                imm,
                size,
                signed,
            } => {
                let addr = (*reg(r, rn)).wrapping_add(imm);
                match exec::simple_read(cpu, bus, addr, size, signed) {
                    Ok(value) => *reg(&mut cpu.regs.r, rt) = value,
                    Err(flow) => return flow,
                }
            }
            Store { rt, rn, imm, size } => {
                let addr = (*reg(r, rn)).wrapping_add(imm);
                let value = *reg(r, rt);
                if let Err(flow) = exec::simple_write(cpu, bus, addr, value, size) {
                    return flow;
                }
            }
            AddShifted {
                rd,
                rn,
                rm,
                amount,
                flags,
            } => {
                let value = add_sub(*reg(r, rn), *reg(r, rm) << amount, false);
                *reg(r, rd) = arith(x, value, flags);
            }
            Extend {
                rd,
                rm,
                rotate,
                signed,
                half,
            } => {
                let v = (*reg(r, rm)).rotate_right(u32::from(rotate));
                *reg(r, rd) = match (half, signed) {
                    (true, true) => v as u16 as i16 as i32 as u32,
                    (true, false) => v & 0xFFFF,
                    (false, true) => v as u8 as i8 as i32 as u32,
                    (false, false) => v & 0xFF,
                };
            }
            LoadIndexed {
                rt,
                rn,
                rm,
                shift,
                size,
                signed,
            } => {
                let addr = (*reg(r, rn)).wrapping_add(*reg(r, rm) << shift);
                match exec::simple_read(cpu, bus, addr, size, signed) {
                    Ok(value) => *reg(&mut cpu.regs.r, rt) = value,
                    Err(flow) => return flow,
                }
            }
            StoreIndexed {
                rt,
                rn,
                rm,
                shift,
                size,
            } => {
                let addr = (*reg(r, rn)).wrapping_add(*reg(r, rm) << shift);
                let value = *reg(r, rt);
                if let Err(flow) = exec::simple_write(cpu, bus, addr, value, size) {
                    return flow;
                }
            }
            LoadStack {
                rt,
                imm,
                size,
                signed,
            } => {
                let addr = cpu.regs.sp().wrapping_add(imm);
                match exec::simple_read(cpu, bus, addr, size, signed) {
                    Ok(value) => *reg(&mut cpu.regs.r, rt) = value,
                    Err(flow) => return flow,
                }
            }
            StoreStack { rt, imm, size } => {
                let value = *reg(r, rt);
                let addr = cpu.regs.sp().wrapping_add(imm);
                if let Err(flow) = exec::simple_write(cpu, bus, addr, value, size) {
                    return flow;
                }
            }
            LoadLiteral { rt, addr } => {
                match exec::simple_read(cpu, bus, addr, MemSize::Word, false) {
                    Ok(value) => *reg(&mut cpu.regs.r, rt) = value,
                    Err(flow) => return flow,
                }
            }
            Call { target } => {
                cpu.regs.lr = self.next | 1;
                cpu.regs.pc = target;
                return Flow::Branched;
            }
            BranchZero {
                rn,
                target,
                nonzero,
            } => {
                if (*reg(r, rn) == 0) != nonzero {
                    cpu.regs.pc = target;
                    return Flow::Branched;
                }
            }
            Jump { target } => {
                cpu.regs.pc = target;
                return Flow::Branched;
            }
            Branch { target, cond } => {
                if condition_holds(cond, x) {
                    cpu.regs.pc = target;
                    return Flow::Branched;
                }
            }
        }
        cpu.regs.pc = self.next;
        Flow::Next
    }
}
