use sha2::{Digest, Sha256};
use u8_cpu::{Bus, Cpu};

pub const MODELS: &str = include_str!("../models.csv");
pub const KEYS: &str = include_str!("../keys.csv");

pub struct Key {
    pub label: &'static str,
    pub code: (u8, u8),
    pub rect: [u16; 4],
}

pub fn keys(id: &str) -> impl Iterator<Item = Key> + '_ {
    KEYS.lines().skip(1).filter_map(move |row| {
        let (model, fields) = row.split_once(',')?;
        if model != id {
            return None;
        }
        // KeyLog names can contain commas. The six trailing fields are numeric.
        let mut f = fields.rsplitn(7, ',');
        let [h, w, y, x] = std::array::from_fn(|_| f.next().unwrap().parse().unwrap());
        let [b, a] = std::array::from_fn(|_| f.next().unwrap().parse().unwrap());
        let label = match f.next().unwrap() {
            "\"''\"\"\"" => "''\"",
            name => name.trim_matches('"'),
        };
        Some(Key {
            label,
            code: (a, b),
            rect: [x, y, w, h],
        })
    })
}

struct Memory {
    rom: Vec<u8>,
    ram: Vec<u8>,
    stop: bool,
}
impl Bus for Memory {
    fn read_code(&mut self, a: u32) -> u8 {
        self.rom.get(a as usize).copied().unwrap_or(0xff)
    }
    fn read_data(&mut self, a: u32) -> u8 {
        let i = a as usize;
        match i {
            0..=0x7fff | 0x10000..=0x1ffff => self.rom[i],
            0xf040 => 255,
            0xf050 => 0,
            _ => self.ram[i],
        }
    }
    fn write_data(&mut self, a: u32, v: u8) {
        self.ram[a as usize] = v;
        if a == 0xf009 && v & 3 != 0 {
            self.stop = true
        }
    }
}

/// A shared guest can have different panel DLLs. Prefer the named runtime directory.
pub fn identify(rom: &[u8], preferred: Option<&str>) -> Option<&'static str> {
    let digest = format!("{:x}", Sha256::digest(rom));
    MODELS
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split(',');
            let id = fields.next()?;
            (fields.nth(1)? == digest).then_some(id)
        })
        .min_by_key(|id| Some(*id) != preferred)
}

pub struct Machine {
    cpu: Cpu,
    mem: Memory,
}
impl Machine {
    pub fn new(id: &str, rom: &[u8]) -> Result<Self, String> {
        if rom.len() != 0x20000 || identify(rom, Some(id)) != Some(id) {
            return Err(format!("Unexpected PLUS guest for {id}"));
        }
        let mut machine = Self {
            cpu: Cpu::default(),
            mem: Memory {
                rom: rom.to_vec(),
                ram: vec![0; 1 << 20],
                stop: false,
            },
        };
        machine.reset()?;
        Ok(machine)
    }
    pub fn reset(&mut self) -> Result<(), String> {
        self.mem.ram.fill(0);
        self.mem.stop = false;
        self.cpu = Cpu::default();
        self.cpu.reset(&mut self.mem);
        self.run()
    }
    pub fn press(&mut self, a: u8, b: u8) -> Result<(), String> {
        if (a, b) == (0, 0) {
            return self.reset();
        }
        self.reply(a, b)
    }
    // A timeout returns zero bytes without the physical ON key's reset.
    pub fn idle(&mut self) -> Result<(), String> {
        self.reply(0, 0)
    }
    fn reply(&mut self, a: u8, b: u8) -> Result<(), String> {
        self.mem.ram[0x8e01..=0x8e02].copy_from_slice(&[a, b]);
        self.run()
    }
    fn run(&mut self) -> Result<(), String> {
        let m = &mut self.mem;
        for _ in 0..2_000_000 {
            if m.stop {
                m.stop = false;
                // shortcut: deliver timer pending on STOP, revisit for timed modes.
                m.ram[0xf014] |= 32;
            }
            self.cpu.step(m)?;
            if m.stop {
                match m.ram[0x8e00] {
                    1 => return Ok(()),
                    2..=8 => m.ram[0x8e00] = 0,
                    _ => {}
                }
            }
        }
        Err(format!("PLUS guest timed out at {:x}", self.cpu.pc()))
    }
    /// 96 x 32, MSB first. Row zero contains the status annunciators.
    pub fn lcd(&self) -> [u8; 384] {
        let mut lcd = [0; 384];
        for (dest, src) in lcd.chunks_mut(12).zip(self.mem.ram[0xf800..].chunks(16)) {
            dest.copy_from_slice(&src[..12]);
        }
        lcd
    }
}

#[test]
fn panels() {
    for row in MODELS.lines().skip(1) {
        let id = row.split(',').next().unwrap();
        assert_eq!(keys(id).count(), 50);
        let last = keys(id).last().unwrap();
        assert!(matches!(last.label, "=" | "EXE"));
        assert_eq!(last.code, (1, 64));
    }
}
#[test]
fn rejects_bad_rom() {
    assert!(Machine::new("fx-55plus", &[0; 0x20000]).is_err());
}
#[test]
fn arithmetic() {
    for row in MODELS.lines().skip(1) {
        let id = row.split(',').next().unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../roms")
            .join(id);
        let b = std::fs::read(dir.join("guest.bin")).unwrap();
        let face = std::fs::read(dir.join("face.png")).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(face)),
            row.split(',').nth(3).unwrap()
        );
        let mut m = Machine::new(id, &b).unwrap();
        let initial = m.lcd();
        assert!(initial.iter().any(|&v| v != 0));
        for label in ["1", "+", "2", keys(id).last().unwrap().label] {
            let (a, b) = keys(id).find(|k| k.label == label).unwrap().code;
            m.press(a, b).unwrap();
        }
        let result = m.lcd();
        // Bottom-right 5x9 glyph for the guest's answer 3.
        let glyph: [u8; 9] = std::array::from_fn(|i| result[(23 + i) * 12 + 11]);
        assert_eq!(glyph, [14, 17, 17, 1, 6, 1, 17, 17, 14], "{id}");
        assert_ne!(initial, result);
        m.press(4, 16).unwrap();
        // AC clears the calculation area but can leave status indicators set.
        assert_eq!(&m.lcd()[12..], &initial[12..], "{id} AC");
        println!("{id} passed");
    }
}

#[test]
fn disc_restarts() {
    let ids = MODELS
        .lines()
        .filter_map(|row| row.split(',').next())
        .filter(|id| id.ends_with("-330") || id.ends_with("-30d"));
    assert_eq!(ids.clone().count(), 15);
    for id in ids {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../roms")
            .join(id)
            .join("guest.bin");
        let rom = std::fs::read(path).unwrap();
        let initial = Machine::new(id, &rom).unwrap().lcd();
        let input = ["1", "+", "2", keys(id).last().unwrap().label]
            .map(|label| keys(id).find(|k| k.label == label).unwrap().code);
        let on = keys(id).find(|k| k.label == "ON").unwrap().code;
        for cycle in 1..=32 {
            let mut machine = Machine::new(id, &rom).unwrap();
            assert_eq!(machine.lcd(), initial, "{id} boot {cycle}");
            for (a, b) in input {
                machine.press(a, b).unwrap();
            }
            let lcd = machine.lcd();
            let glyph: [u8; 9] = std::array::from_fn(|i| lcd[(23 + i) * 12 + 11]);
            assert_eq!(
                glyph,
                [14, 17, 17, 1, 6, 1, 17, 17, 14],
                "{id} answer {cycle}"
            );
            machine.press(on.0, on.1).unwrap();
            assert_eq!(machine.lcd(), initial, "{id} reset {cycle}");
        }
        println!("{id} passed 32 cycles");
    }
}

state::state!(Memory { ram, stop } skip { rom });
state::state!(Machine { cpu, mem });
