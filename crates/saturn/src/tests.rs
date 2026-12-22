use super::*;
use crate::cpu::{add, sub, Bus, Control};
use std::path::PathBuf;

/// A flat memory for instruction tests.
struct Flat(Vec<u8>);

impl Bus for Flat {
    fn fetch(&mut self, address: u32) -> u8 {
        self.0[address as usize]
    }
    fn read(&mut self, address: u32, n: u32) -> u64 {
        (0..n).fold(0, |v, i| {
            v | u64::from(self.0[(address + i) as usize]) << (4 * i)
        })
    }
    fn write(&mut self, address: u32, value: u64, n: u32) {
        for i in 0..n {
            self.0[(address + i) as usize] = (value >> (4 * i)) as u8 & 15;
        }
    }
    fn control(&mut self, _: &mut Cpu, _: Control) {}
}

/// Runs hex opcodes on a prepared CPU.
fn execute(code: &str, setup: impl FnOnce(&mut Cpu)) -> Cpu {
    let mut memory: Vec<u8> = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_digit(16).unwrap() as u8)
        .collect();
    let end = memory.len() as u32;
    memory.resize(0x1000, 0);
    let mut bus = Flat(memory);
    let mut cpu = Cpu::default();
    setup(&mut cpu);
    while cpu.pc < end {
        cpu.step(&mut bus);
    }
    cpu
}

#[test]
fn bcd_and_binary_arithmetic() {
    assert_eq!(add(0x999, 0x001, false, 3, true), (0, true));
    assert_eq!(add(0x458, 0x367, false, 3, true), (0x825, false));
    assert_eq!(add(0xfff, 0x001, false, 3, false), (0, true));
    assert_eq!(add(u64::MAX, 1, false, 16, false), (0, true));
    assert_eq!(sub(0x000, 0x001, false, 3, true), (0x999, true));
    assert_eq!(sub(0x500, 0x123, false, 3, true), (0x377, false));
    assert_eq!(sub(0x10, 0x01, false, 2, false), (0x0f, false));
}

#[test]
fn field_selects_and_carry() {
    let cpu = execute("05 A26", |c| {
        // SETDEC, then C=C+C XS... on the one digit at position 2.
        c.r[2] = 0x1234_5678;
    });
    assert_eq!(cpu.r[2], 0x1234_5278);
    assert!(cpu.carry);
    // A=A+B M adds digits 3 to 14 only.
    let cpu = execute("A50", |c| (c.r[0], c.r[1]) = (0x0ff0_0fff, u64::MAX));
    assert_eq!(cpu.r[0], 0x0fef_ffff);
    assert!(cpu.carry);
    // A=0 WP with P=3 clears digits 0 to 3.
    let cpu = execute("23 A90", |c| c.r[0] = u64::MAX);
    assert_eq!(cpu.r[0], u64::MAX << 16);
}

#[test]
fn shifts_and_sticky_bit() {
    // ASL W, then BSR W losing a nonzero digit.
    let cpu = execute("BF0 BF5", |c| {
        (c.r[0], c.r[1]) = (0x8000_0000_0000_0012, 0x21)
    });
    assert_eq!((cpu.r[0], cpu.r[1], cpu.hst), (0x120, 2, cpu::SB));
    // ASRB shifts one bit, ASRC rotates a digit, ASLC rotates it back.
    let cpu = execute("81C", |c| c.r[0] = 5);
    assert_eq!((cpu.r[0], cpu.hst), (2, cpu::SB));
    let cpu = execute("814", |c| c.r[0] = 0x21);
    assert_eq!(cpu.r[0], 0x1000_0000_0000_0002);
    let cpu = execute("810", |c| c.r[0] = 0x1000_0000_0000_0002);
    assert_eq!(cpu.r[0], 0x21);
}

#[test]
fn constants_jumps_and_memory() {
    // LC 00123, D0=C, DAT0=C A, A=DAT0 B, then ?A=0 A which fails.
    let cpu = execute("34 32100  134 144  14A  8A8 40", |_| {});
    assert_eq!(cpu.r[2], 0x123);
    assert_eq!((cpu.d[0], cpu.r[0]), (0x123, 0x23));
    // GOSUB to a RTNSC placed after a GOTO that skips it.
    let cpu = execute("7400 6500 02 420", |_| {});
    assert!(cpu.carry);
    // Adding a constant stays binary in decimal mode.
    let cpu = execute("05 818F09", |c| c.r[0] = 9);
    assert_eq!(cpu.r[0], 0x13);
}

#[test]
fn tables_describe_every_model() {
    let mut rows = 0;
    for line in MODELS.lines().skip(1) {
        let id = line.split(',').next().unwrap();
        let (size, display) = face(id);
        assert!(display[0] + display[2] <= size[0] && display[3] >= 64 * 3);
        let labels: Vec<_> = keys(id).map(|k| k.label).collect();
        assert!(labels.len() >= 47, "{id}");
        for wanted in ["0", "1", "9", "+", "−", "ON", "SIN"] {
            assert!(labels.contains(&wanted), "{id}: {wanted}");
        }
        for key in keys(id) {
            assert!(
                key.code == ON || (key.code / 16 < 9 && key.code % 16 < 9),
                "{id}"
            );
        }
        rows += 1;
    }
    assert_eq!(rows, 19);
}

fn guest(id: &str) -> Vec<u8> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../roms/{id}/guest.bin"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn settle(machine: &mut Machine, seconds: f64) {
    for _ in 0..(seconds / 0.05) as u32 {
        machine.run(0.05);
    }
}

fn press(machine: &mut Machine, id: &str, labels: &str) {
    for label in labels.split_whitespace() {
        let code = keys(id)
            .find(|k| k.label == label)
            .unwrap_or_else(|| panic!("{id}: no {label}"))
            .code;
        machine.key(code, true);
        machine.key(code, false);
        settle(machine, 0.6);
    }
    settle(machine, 2.0);
}

/// FNV-1a of the LCD dots, to pin a screen that was checked by eye.
fn hash(machine: &Machine) -> u64 {
    machine
        .pixels()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, &p| {
            (h ^ u64::from(p)).wrapping_mul(0x100_0000_01b3)
        })
}

/// Writes the frame as a PPM file when SATURN_DUMP names a folder.
fn dump(machine: &Machine, name: &str) {
    let Ok(folder) = std::env::var("SATURN_DUMP") else {
        return;
    };
    let [w, h] = machine.size();
    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
    for p in machine.frame().chunks(4) {
        out.extend_from_slice(&p[..3]);
    }
    std::fs::write(PathBuf::from(folder).join(format!("{name}.ppm")), out).unwrap();
}

/// Runs a script of key presses and dumps the screen after each step, then checks the last one.
fn session(id: &str, steps: &[&str], expected: u64) {
    let mut machine = Machine::new(id, &guest(id)).unwrap();
    settle(&mut machine, 4.0);
    dump(&machine, &format!("{id}-0"));
    for (i, step) in steps.iter().enumerate() {
        press(&mut machine, id, step);
        dump(&machine, &format!("{id}-{}", i + 1));
        println!("{id} step {} {step:?} hash {:016x}", i + 1, hash(&machine));
    }
    assert_eq!(hash(&machine), expected, "{id}");
}

/// Answers "Try To Recover Memory?" with NO, then adds, takes a sine and divides.
const RPN: [&str; 4] = ["F", "2 ENTER 3 +", "3 0 SIN", "3 1/x"];

#[test]
fn hp48s() {
    session("hp-48s", &RPN, 0xa6ab_7e02_ebdf_200a);
}

#[test]
fn hp48sx() {
    session("hp-48sx", &RPN, 0xa6ab_7e02_ebdf_200a);
}

#[test]
fn hp48g() {
    session("hp-48g", &RPN, 0x2e7c_06da_cf8e_6526);
}

#[test]
fn hp48gx() {
    session("hp-48gx", &RPN, 0x2e7c_06da_cf8e_6526);
}

#[test]
fn hp48g_plus() {
    session("hp-48g-plus", &RPN, 0x2e7c_06da_cf8e_6526);
}

#[test]
fn hp38g() {
    session("hp-38g", &["ON", "2 + 3 ENTER"], 0x04d0_3f0f_459e_51b1);
}

#[test]
fn hp39g() {
    session("hp-39g", &["ON", "2 + 3 ENTER"], 0x6194_de45_e69a_e1fc);
}

#[test]
fn hp40g() {
    session("hp-40g", &["ON", "2 + 3 ENTER"], 0x9137_4162_807b_888e);
}

#[test]
fn hp49g() {
    session(
        "hp-49g",
        &["F6", "F6", "2 + 3 ENTER", "7 × 6 ENTER"],
        0x2375_c383_38c0_d703,
    );
}

#[test]
fn shift_mark_auto_off_and_wake() {
    let mut machine = Machine::new("hp-48gx", &guest("hp-48gx")).unwrap();
    settle(&mut machine, 4.0);
    press(&mut machine, "hp-48gx", "F 2 ENTER 3 +");
    press(&mut machine, "hp-48gx", "↰");
    assert_eq!(
        machine.board.lcd().1,
        [true, false, false, false, false, false]
    );
    press(&mut machine, "hp-48gx", "↰");
    let stack = machine.pixels();
    // The ROM switches itself off after ten idle minutes.
    settle(&mut machine, 660.0);
    assert!(machine.pixels().iter().all(|&dot| !dot));
    press(&mut machine, "hp-48gx", "ON");
    assert_eq!(machine.pixels(), stack);
}
