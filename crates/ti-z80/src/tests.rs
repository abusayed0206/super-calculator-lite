use super::*;

fn machine(id: &str) -> Machine {
    let path = format!(
        "{}/../../roms/{id}/guest.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    Machine::new(id, &std::fs::read(path).unwrap()).unwrap()
}

impl Machine {
    fn run_for(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.02).round() as u32 {
            self.run(0.02);
        }
    }

    /// Presses keys by their names in keys.csv, then lets the OS finish.
    fn tap(&mut self, id: &str, names: &str) {
        for name in names.split(' ') {
            let code = keys(id).find(|k| k.label == name).expect(name).code;
            self.key(code, true);
            self.run_for(0.1);
            self.key(code, false);
            self.run_for(0.3);
        }
        self.run_for(1.5);
    }

    /// Hash of some LCD rows, and a picture of the whole screen under target/lcd.
    fn screen(&self, name: &str, rows: std::ops::Range<usize>) -> String {
        let dir = format!("{}/../../target/lcd", env!("CARGO_MANIFEST_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        let frame = self.frame();
        std::fs::write(format!("{dir}/{name}.rgba"), &frame).unwrap();
        let row = self.size()[0] * 4;
        digest(&frame[rows.start * row..rows.end * row])[..16].to_owned()
    }
}

/// Every screen was looked at in target/lcd before its hash was written here.
fn calculator(id: &str) {
    let mut m = machine(id);
    m.run_for(2.0);
    m.tap(id, "ON");
    let mut seen = vec![m.screen(&format!("{id}-0on"), 0..64)];
    m.tap(id, "CLEAR 2 + 3 ENTER");
    seen.push(m.screen(&format!("{id}-1add"), 0..24));
    m.tap(id, "CLEAR SIN 1 ) ENTER");
    seen.push(m.screen(&format!("{id}-2sin"), 0..24));
    m.tap(id, "CLEAR 1 ÷ 3 ENTER");
    seen.push(m.screen(&format!("{id}-3third"), 0..24));
    // The OS drops keys typed while it redraws the Y= editor, so these wait one by one.
    for key in ["Y=", "XTθn", "x²", "GRAPH"] {
        m.tap(id, key);
    }
    m.run_for(3.0);
    seen.push(m.screen(&format!("{id}-4graph"), 0..64));
    println!("{id} {seen:?}");
    assert_eq!(seen, SCREENS[usize::from(id.ends_with("se"))]);
    m.reset();
    assert!(m.frame().chunks(4).all(|p| p == &m.frame()[..4]));
}

const SCREENS: [[&str; 5]; 2] = [
    [
        "88f5754db4324bb1",
        "c9efc70ea4e25ed1",
        "48828d170c6ee5a0",
        "b40b90e9013faedd",
        "4bebfbbcb48fca4a",
    ],
    [
        "cd7d3e0c4f6cea87",
        "c9efc70ea4e25ed1",
        "48828d170c6ee5a0",
        "b40b90e9013faedd",
        "4bebfbbcb48fca4a",
    ],
];

#[test]
fn ti_84_plus() {
    calculator("ti-84-plus");
}

#[test]
fn ti_84_plus_silver_edition() {
    calculator("ti-84-plus-se");
}

/// Every model and version starts, calculates and draws. The screens go to target/lcd.
#[test]
fn every_version_shows_the_same_sum() {
    let mut failed = Vec::new();
    for line in MODELS.lines().skip(1) {
        let id = line.split(',').next().unwrap();
        let mut m = machine(id);
        m.run_for(2.0);
        m.tap(id, "ON");
        m.screen(&format!("{id}-0on"), 0..64);
        let sum = |m: &mut Machine, keys: &str, name: &str| {
            m.tap(id, "CLEAR CLEAR");
            m.tap(id, keys);
            m.screen(&format!("{id}-{name}"), 0..64);
            m.frame()
        };
        let blank = sum(&mut m, "CLEAR", "1clear");
        let got = sum(&mut m, "2 + 3 ENTER", "2add");
        let other = sum(&mut m, "2 + 4 ENTER", "3add");
        if got == blank || got == other {
            failed.push(id);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn tables_are_consistent() {
    for row in MODELS.lines().skip(1) {
        let id = row.split(',').next().unwrap();
        let codes: Vec<_> = keys(id).map(|k| k.code).collect();
        assert_eq!(codes.len(), 50, "{id}");
        assert!(codes.iter().all(|&c| c < 56), "{id}");
        let ([w, h], [x, y, dw, dh]) = face(id);
        assert!(x + dw <= w && y + dh <= h);
    }
    assert_eq!(identify(&[0; 16], None), None);
    assert!(Machine::new("ti-84-plus", &[0; 16]).is_err());
}
