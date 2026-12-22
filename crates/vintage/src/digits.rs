//! Digit-serial register arithmetic shared by the three processors.

use std::ops::RangeInclusive;

pub const WIDTH: usize = 14;
/// Fourteen digits, least significant first.
pub type Reg = [u8; WIDTH];
pub type Field = RangeInclusive<usize>;

fn step(sub: bool, x: u8, y: u8, carry: &mut bool, base: u8) -> u8 {
    // A subtraction adds the complement, with the carry acting as a borrow.
    let y = if sub { y ^ 15 } else { y };
    let mut s = x + y + u8::from(*carry != sub);
    let mut over = s > 15;
    if base == 10 {
        if sub {
            if !over {
                s += 10;
            }
        } else {
            over |= s > 9;
            if over {
                s += 6;
            }
        }
    }
    *carry = over != sub;
    s & 15
}

/// `x + y + carry` or `x - y - carry` over a field. Other digits keep `x`.
pub fn sum(sub: bool, x: &Reg, y: &Reg, field: Field, carry: &mut bool, base: u8) -> Reg {
    let mut out = *x;
    for i in field {
        out[i] = step(sub, x[i], y[i], carry, base);
    }
    out
}

pub fn copy(to: &mut Reg, from: &Reg, field: Field) {
    to[field.clone()].copy_from_slice(&from[field]);
}

pub fn swap(a: &mut Reg, b: &mut Reg, field: Field) {
    a[field.clone()].swap_with_slice(&mut b[field]);
}

pub fn is_zero(r: &Reg, field: Field) -> bool {
    r[field].iter().all(|&d| d == 0)
}

pub fn shift_right(r: &mut Reg, field: Field) {
    let (first, last) = field.into_inner();
    if first <= last {
        r.copy_within(first + 1..last + 1, first);
        r[last] = 0;
    }
}

pub fn shift_left(r: &mut Reg, field: Field) {
    let (first, last) = field.into_inner();
    if first <= last {
        r.copy_within(first..last, first + 1);
        r[first] = 0;
    }
}

#[test]
fn decimal_and_binary_arithmetic_carry_and_borrow() {
    let mut nine = [0; WIDTH];
    nine[..3].fill(9);
    let mut one = [0; WIDTH];
    one[0] = 1;
    let mut carry = false;
    let up = sum(false, &nine, &one, 0..=2, &mut carry, 10);
    assert_eq!((up[..3].to_vec(), carry), (vec![0; 3], true));
    carry = false;
    let down = sum(true, &up, &one, 0..=2, &mut carry, 10);
    assert_eq!((down, carry), (nine, true));
    carry = false;
    assert_eq!(sum(false, &nine, &one, 0..=0, &mut carry, 16)[0], 10);
    assert!(!carry);
    shift_left(&mut nine, 1..=3);
    assert_eq!(nine[..4], [9, 0, 9, 9]);
    shift_right(&mut nine, 0..=3);
    assert_eq!(nine[..4], [0, 9, 9, 0]);
}
