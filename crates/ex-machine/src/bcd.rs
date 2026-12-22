//! CW packed decimal unit. Commands complete synchronously at the MMIO write.
pub fn write(r: &mut [u8], addr: usize, v: u8) {
    match addr {
        0xf400 => command(r, v),
        0xf402 => r[addr] = (v & 15).clamp(1, 6),
        0xf404 => r[addr] = v & 31,
        0xf405 => run_macro(r, v),
        0xf410 => r[addr] = v & 0xc0,
        _ => {}
    }
}

fn reg(r: &[u8], i: usize) -> u128 {
    let start = 0xf480 + 32 * i;
    let mut bytes = [0; 16];
    bytes[..12].copy_from_slice(&r[start..start + 12]);
    u128::from_le_bytes(bytes)
}

fn command(r: &mut [u8], cmd: u8) {
    r[0xf400] = cmd;
    let op = cmd >> 4;
    let src = usize::from(cmd >> 2 & 3);
    let dst = usize::from(cmd & 3);
    let width = usize::from(r[0xf402]) * 16;
    let mut x = reg(r, dst);
    let y = reg(r, src);
    if matches!(op, 1 | 2 | 7 | 8..=15) {
        let mut carry = op == 7 && r[0xf410] & 128 != 0;
        let mut zero = op != 7 || r[0xf410] & 64 != 0;
        let end = match op {
            7 => 96,
            8.. => 32,
            _ => width,
        };
        for bit in (if op == 7 { 32 } else { 0 }..end).step_by(4) {
            let a = ((x >> bit) & 15) as i32;
            let b = ((y >> bit) & 15) as i32;
            let n = if op == 2 {
                a - b - i32::from(carry)
            } else {
                a + b + i32::from(carry)
            };
            carry = !(0..10).contains(&n);
            let digit = n.rem_euclid(10) as u128;
            zero &= digit == 0;
            if op < 8 {
                x = (x & !(15 << bit)) | digit << bit;
            }
            if bit + 4 == width || bit + 4 == end && (op < 8 || width >= end) {
                r[0xf410] = (u8::from(carry) << 7) | (u8::from(zero) << 6);
            }
        }
    }
    let shift = 4 << src;
    x = match op {
        8 => x << shift,
        9 => x >> shift,
        10 => [0, 1, 2, 5][src],
        11 => y,
        12 => x << shift | reg(r, (dst + 3) % 4) >> (96 - shift),
        13 => x >> shift | reg(r, (dst + 1) % 4) << (96 - shift),
        15 => 0,
        _ => x,
    };
    let start = 0xf480 + 32 * dst;
    r[start..start + 12].copy_from_slice(&x.to_le_bytes()[..12]);
    x &= (1 << width) - 1;
    r[0xf414] = (x.trailing_zeros() / 4).min(24) as u8;
    r[0xf415] = (x.leading_zeros() / 4 - 8) as u8;
}

fn run_macro(r: &mut [u8], id: u8) {
    let mut count = r[0xf404] + 1;
    match id {
        8..=15 => {
            while count > 0 {
                let size = count.ilog2().min(3) as u8;
                command(r, 0x80 | ((id & 4) << 2) | size << 2 | (id & 3));
                count -= 1 << size;
            }
        }
        // Multiply a digit at a time with C = 4B and D = B.
        2 | 3 => {
            if id == 2 {
                for c in [0xb7, 0xb6, 0x1a, 0x1a, 0xa1] {
                    command(r, c);
                }
            }
            for _ in 0..count {
                let d = r[0xf480] & 15;
                command(r, 0xd0);
                command(r, 0x91);
                for _ in 0..d / 4 {
                    command(r, 0x19);
                }
                for _ in 0..d % 4 {
                    command(r, 0x1d);
                }
            }
            command(r, 0);
        }
        // Division uses C = 3B and D = B to form each quotient digit.
        4..=7 => {
            if id & 1 == 0 {
                for c in [
                    0xb7,
                    0xb6,
                    0x16,
                    0x16,
                    0xb1,
                    if id == 4 { 0xa0 } else { 0xcd },
                ] {
                    command(r, c);
                }
            }
            for _ in 0..count {
                command(r, if id < 6 { 0x81 } else { 0xc1 });
                command(r, if id < 6 { 0x80 } else { 0x8c });
                let mut digit = 0;
                for (weight, sub, add) in [(3, 0x29, 0x19), (1, 0x2d, 0x1d)] {
                    while digit + weight <= 9 {
                        command(r, sub);
                        if r[0xf410] & 128 != 0 {
                            command(r, add);
                            break;
                        }
                        digit += weight;
                    }
                }
                r[0xf480] = r[0xf480] & 0xf0 | digit;
            }
            command(r, 0);
        }
        _ => {}
    }
}

#[test]
fn decimal_registers_and_macros() {
    let mut ram = vec![0; 0x10000];
    write(&mut ram, 0xf402, 1);
    ram[0xf480..0xf482].fill(0x99);
    ram[0xf4a0] = 1;
    write(&mut ram, 0xf400, 0x14);
    assert_eq!((reg(&ram, 0), ram[0xf410]), (0, 0xc0));
    write(&mut ram, 0xf400, 0x24);
    assert_eq!((reg(&ram, 0), ram[0xf410]), (0x9999, 0x80));

    write(&mut ram, 0xf402, 6);
    ram[0xf480..0xf482].copy_from_slice(&[9, 0]);
    ram[0xf4a0] = 9;
    write(&mut ram, 0xf405, 2);
    assert_eq!(reg(&ram, 1), 0x81);

    ram[0xf480] = 4;
    ram[0xf4a0] = 5;
    write(&mut ram, 0xf405, 4);
    assert_eq!((reg(&ram, 0), reg(&ram, 1)), (8, 0));
}
