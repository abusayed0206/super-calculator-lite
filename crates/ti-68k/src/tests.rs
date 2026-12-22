use super::*;

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read8(&mut self, a: u32) -> u8 {
        self.0[a as usize]
    }
    fn read16(&mut self, a: u32) -> u16 {
        u16::from_be_bytes([self.read8(a), self.read8(a + 1)])
    }
    fn write8(&mut self, a: u32, v: u8) {
        self.0[a as usize] = v;
    }
    fn write16(&mut self, a: u32, v: u16) {
        let [h, l] = v.to_be_bytes();
        self.write8(a, h);
        self.write8(a + 1, l);
    }
}

/// Runs one instruction at 0x100 and returns the CPU.
fn run(code: &[u16], setup: impl FnOnce(&mut Cpu, &mut Ram)) -> (Cpu, Ram) {
    let mut ram = Ram(vec![0; 0x10000]);
    for (i, &w) in code.iter().enumerate() {
        ram.write16(0x100 + 2 * i as u32, w);
    }
    let mut cpu = Cpu::default();
    cpu.reset(0x8000, 0x100);
    setup(&mut cpu, &mut ram);
    cpu.step(&mut ram);
    (cpu, ram)
}

/// XNZVC.
fn flags(c: &Cpu) -> u16 {
    c.sr() & 31
}

fn regs(code: u16, d0: u32, d1: u32, ccr: u16) -> (u32, u16) {
    let (c, _) = run(&[code], |c, _| {
        c.d[0] = d0;
        c.d[1] = d1;
        c.set_sr(0x2700 | ccr);
    });
    (c.d[1], flags(&c))
}

#[test]
fn add_sub_cmp_flags() {
    // ADD.B D0,D1: signed overflow, then carry with zero.
    assert_eq!(regs(0xd200, 1, 0x7f, 0), (0x80, 0b01010));
    assert_eq!(regs(0xd200, 1, 0xff, 0), (0, 0b10101));
    // SUB.W D0,D1 borrows; CMP.L keeps X and the register.
    assert_eq!(regs(0x9240, 1, 0, 0), (0xffff, 0b11001));
    assert_eq!(regs(0xb280, 1, 0, 0b10000), (0, 0b11001));
    assert_eq!(regs(0x9240, 1, 0x8000, 0), (0x7fff, 0b00010));
}

#[test]
fn extended_and_bcd_flags() {
    // ADDX.L D0,D1 adds X and only clears Z.
    assert_eq!(regs(0xd380, 0, 0xffff_ffff, 0b10100), (0, 0b10101));
    assert_eq!(regs(0xd380, 0, 0, 0), (0, 0));
    // ABCD 19 + 28 and 99 + 01; SBCD 10 - 05 and 00 - 01.
    assert_eq!(regs(0xc300, 0x19, 0x28, 0), (0x47, 0));
    assert_eq!(regs(0xc300, 0x01, 0x99, 0b00100), (0, 0b10101));
    assert_eq!(regs(0x8300, 0x05, 0x10, 0).0, 0x05);
    let (r, f) = regs(0x8300, 0x01, 0x00, 0);
    assert_eq!((r, f & 0b10001), (0x99, 0b10001));
}

#[test]
fn shifts_and_rotates() {
    // #1 into D1: ASL.B overflows, ASR keeps the sign, LSR does not.
    assert_eq!(regs(0xe301, 0, 0x40, 0), (0x80, 0b01010));
    assert_eq!(regs(0xe201, 0, 0x81, 0), (0xc0, 0b11001));
    assert_eq!(regs(0xe209, 0, 0x81, 0), (0x40, 0b10001));
    // ROXL.B takes X in; ROL.B leaves X alone.
    assert_eq!(regs(0xe311, 0, 0, 0b10000), (1, 0));
    assert_eq!(regs(0xe319, 0, 0x80, 0), (1, 0b00001));
    // A zero register count keeps X and clears C.
    assert_eq!(regs(0xe069, 0, 5, 0b10001), (5, 0b10000));
}

#[test]
fn multiply_and_divide() {
    // MULS.W D0,D1 and MULU.W D0,D1.
    assert_eq!(regs(0xc3c0, 0xffff, 3, 0), (0xffff_fffd, 0b01000));
    assert_eq!(regs(0xc2c0, 0xffff, 3, 0).0, 0x2fffd);
    // DIVS.W: -7 / 2 is -3 remainder -1; an overflow leaves the register.
    assert_eq!(regs(0x83c0, 2, -7i32 as u32, 0), (0xffff_fffd, 0b01000));
    let (r, f) = regs(0x83c0, 1, 0x10_0000, 0);
    assert_eq!((r, f & 2), (0x10_0000, 2));
    assert_eq!(regs(0x82c0, 10, 1234567 / 10, 0).0, 0x0006_3039);
    let (c, _) = run(&[0x83c0], |_, m| m.write16(20 + 2, 0x500));
    assert_eq!(c.pc, 0x500);
}

#[test]
fn addressing_modes() {
    let setup = |c: &mut Cpu, m: &mut Ram| {
        c.a[0] = 0x2000;
        c.d[1] = 4;
        for i in 0..16 {
            m.write16(0x2000 + 2 * i, 0x1100 + i as u16);
        }
    };
    // MOVE.W <ea>,D0 for (A0), (A0)+, -(A0), d16, d8 with index, abs.w, abs.l, PC relative, imm.
    let cases: [(&[u16], u32, u32); 9] = [
        (&[0x3010], 0x1100, 0x2000),
        (&[0x3018], 0x1100, 0x2002),
        (&[0x3020], 0, 0x1ffe),
        (&[0x3028, 6], 0x1103, 0x2000),
        (&[0x3030, 0x1002], 0x1103, 0x2000),
        (&[0x3038, 0x2004], 0x1102, 0x2000),
        (&[0x3039, 0, 0x2008], 0x1104, 0x2000),
        (&[0x303a, 2], 0xabcd, 0x2000),
        (&[0x303c, 0x1234], 0x1234, 0x2000),
    ];
    for (code, d0, a0) in cases {
        let (c, _) = run(code, |c, m| {
            setup(c, m);
            m.write16(0x104, if code[0] == 0x303a { 0xabcd } else { 0 });
            for (i, &w) in code.iter().enumerate() {
                m.write16(0x100 + 2 * i as u32, w);
            }
        });
        assert_eq!((c.d[0], c.a[0]), (d0, a0), "{code:x?}");
    }
    // Byte pushes keep A7 even.
    let (c, _) = run(&[0x1f00], |_, _| {});
    assert_eq!(c.a[7], 0x7ffe);
}

#[test]
fn movem_and_address_error() {
    // MOVEM.L D0/A0,-(A7) puts D0 at the lowest address.
    let (c, mut m) = run(&[0x48e7, 0x8080], |c, _| {
        c.d[0] = 1;
        c.a[0] = 2;
    });
    assert_eq!(c.a[7], 0x7ff8);
    assert_eq!((m.read16(0x7ffa), m.read16(0x7ffe)), (1, 2));
    // MOVE.W (A0),D0 from an odd address takes vector 3 with a 14 byte frame.
    let (c, _) = run(&[0x3010], |c, m| {
        c.a[0] = 0x2001;
        m.write16(14, 0x600);
    });
    assert_eq!((c.pc, c.a[7]), (0x600, 0x8000 - 14));
}

#[test]
fn every_key_has_its_own_code() {
    for id in MODELS
        .lines()
        .skip(1)
        .filter_map(|row| row.split(',').next())
    {
        let mut codes: Vec<_> = keys(id).map(|k| k.code).collect();
        let count = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert!(count >= 50 && codes.len() == count, "{id}");
    }
}

fn boot(id: &str) -> Machine {
    let path = format!(
        "{}/../../roms/{id}/guest.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    let guest = std::fs::read(path).expect("staged guest");
    assert!(identify(&guest, None) == Some(row(id).unwrap()[0]));
    Machine::new(id, &guest).unwrap()
}

fn wait(m: &mut Machine, seconds: f64) {
    for _ in 0..(seconds * 10.0).ceil() as u32 {
        m.run(0.1);
    }
}

fn press(m: &mut Machine, id: &str, labels: &str) {
    for label in labels.split(' ') {
        let key = keys(id)
            .find(|k| k.label == label)
            .unwrap_or_else(|| panic!("no key {label}"));
        m.key(key.code, true);
        m.key(key.code, false);
        wait(m, 0.5);
    }
}

/// Writes the LCD as a PGM beside the build, for looking at.
fn dump(m: &Machine, name: &str) {
    let [w, h] = m.size();
    let mut out = format!("P5 {w} {h} 255\n").into_bytes();
    out.extend(m.frame().chunks(4).map(|p| p[1]));
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/lcd");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/{name}.pgm"), out).unwrap();
}

/// Boots, enters 2+3, 1÷3 exact and approximate, and factor(120).
fn calculate(id: &str, expected: &str) {
    let mut m = boot(id);
    wait(&mut m, 20.0);
    dump(&m, &format!("{id}-boot"));
    for (step, keys) in [
        "ESC HOME CLEAR 2 + 3 ENTER",
        "CLEAR 1 ÷ 3 ENTER",
        "◆ ENTER",
        "CLEAR F2 2 1 2 0 ) ENTER",
    ]
    .iter()
    .enumerate()
    {
        // The wide models reach HOME through diamond Q.
        let keys = if id.starts_with("ti-89") {
            keys.to_string()
        } else {
            keys.replace("HOME", "◆ Q")
        };
        press(&mut m, id, &keys);
        wait(&mut m, 3.0);
        dump(&m, &format!("{id}-{step}"));
    }
    // The last screen, checked by eye: 2+3=5, 1/3, .333333 and factor(120)=2^3*3*5.
    let screen = m.frame();
    assert_eq!(format!("{:x}", Sha256::digest(&screen)), expected, "{id}");
    // 2ND ON switches off and ON wakes with the same screen.
    press(&mut m, id, "2ND ON");
    wait(&mut m, 2.0);
    let blank = |m: &Machine| m.frame().chunks(4).all(|p| p[1] == 0xc4);
    assert!(blank(&m), "{id} did not switch off");
    press(&mut m, id, "ON");
    wait(&mut m, 2.0);
    dump(&m, &format!("{id}-wake"));
    assert!(!blank(&m), "{id} did not wake");
    let woken = m.frame();
    press(&mut m, id, "ENTER");
    assert!(m.frame() != woken, "{id} ignores keys after waking");
}

#[test]
fn ti_89_titanium() {
    calculate(
        "ti-89-titanium",
        "4c7a5cb6d02457fba46975775ce7069dc40fbe46e82070132613340bb029f376",
    );
}

#[test]
fn ti_89() {
    calculate(
        "ti-89",
        "4c7a5cb6d02457fba46975775ce7069dc40fbe46e82070132613340bb029f376",
    );
}

#[test]
fn ti_92_plus() {
    calculate(
        "ti-92-plus",
        "fcd6c6692298088c1c569082068a70fcc7741fbaa61550772aacb2ca52016058",
    );
}

#[test]
fn voyage_200() {
    calculate(
        "ti-voyage-200",
        "fcd6c6692298088c1c569082068a70fcc7741fbaa61550772aacb2ca52016058",
    );
}
