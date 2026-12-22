//! HP, Texas Instruments and Sinclair calculators of the 1970s and 1980s, running their own ROMs.

mod act;
mod classic;
mod digits;
mod draw;
mod nut;
mod tms0500;
mod tms0800;
mod tms1500;

use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::sync::OnceLock;

pub const MODELS: &str = include_str!("../models.csv");
pub const KEYS: &str = include_str!("../keys.csv");
const GLYPHS: &str = include_str!("../glyphs.csv");

/// ROM words are 10 to 13 bits, so this marks an address without a chip.
const MISSING: u16 = 0xffff;
// Cell bits: 0 to 13 are display segments, then the marks beside a digit.
const MINUS: u32 = 1 << 6;
const POINT: u32 = 1 << 14;
const TAIL: u32 = 1 << 15;
const UPPER: u32 = 1 << 16;
const ANNUNCIATOR: u32 = 1 << 17;
/// Segments of the hexadecimal digits on the TI and Sinclair displays.
const DIGITS: [u32; 16] = [
    0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f, 0x77, 0x7c, 0x39, 0x5e, 0x79, 0x71,
];
/// Shortest time a key stays down or up, so that a quick tap outlasts the firmware debounce.
const KEY_SECONDS: f64 = 0.08;
/// Key code of the slide switch.
pub const SWITCH: u16 = 0x100;
const ON: u16 = 0x18;

pub struct Key {
    pub label: &'static str,
    pub code: u16,
    pub rect: [u16; 4],
}

pub fn keys(id: &str) -> impl Iterator<Item = Key> + '_ {
    KEYS.lines().skip(1).filter_map(move |row| {
        let mut f = row.split(',');
        if f.next()? != id {
            return None;
        }
        let label = f.next()?;
        let code = f.next()?.parse().ok()?;
        Some(Key {
            label,
            code,
            rect: std::array::from_fn(|_| f.next().unwrap().parse().unwrap()),
        })
    })
}

/// One row of models.csv.
struct Model {
    id: &'static str,
    family: &'static str,
    hz: f64,
    ram: Vec<(usize, usize)>,
    sha256: &'static str,
    display: Vec<usize>,
    digits: Vec<usize>,
    glyphs: &'static str,
    /// Default position, then F1 and F2 for each position.
    switch: Vec<usize>,
}

fn numbers(text: &str) -> Vec<usize> {
    text.split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect()
}

fn model(id: &str) -> Option<Model> {
    let row = MODELS
        .lines()
        .skip(1)
        .find(|row| row.split(',').next() == Some(id))?;
    let f: Vec<_> = row.split(',').collect();
    let hex = |n| usize::from_str_radix(n, 16).unwrap();
    Some(Model {
        id: f[0],
        family: f[2],
        hz: f[3].parse().unwrap(),
        ram: f[4]
            .split_whitespace()
            .filter_map(|range| range.split_once('+'))
            .map(|(base, size)| (hex(base), hex(size)))
            .collect(),
        sha256: f[5],
        display: numbers(f[7]),
        digits: numbers(f[8]),
        glyphs: f[9],
        switch: numbers(f[10]),
    })
}

/// Face size and the display rectangle on it, in face pixels.
pub fn face(id: &str) -> ([u16; 2], [u16; 4]) {
    let field = |n| {
        let row = MODELS.lines().find(|row| row.split(',').next() == Some(id));
        let text = row
            .and_then(|row| row.split(',').nth(n))
            .expect("known vintage model");
        numbers(text)
            .into_iter()
            .map(|n| n as u16)
            .collect::<Vec<_>>()
    };
    (field(6).try_into().unwrap(), field(7).try_into().unwrap())
}

fn glyphs(name: &str) -> Vec<u32> {
    GLYPHS
        .lines()
        .filter_map(|row| row.split_once(','))
        .find(|(id, _)| *id == name)
        .map(|(_, values)| {
            values
                .split(' ')
                .map(|v| u32::from_str_radix(v, 16).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

/// Names the model by its ROM hash. The HP-41C and 41CV differ only in RAM, so prefer the folder.
pub fn identify(guest: &[u8], preferred: Option<&str>) -> Option<&'static str> {
    let digest = format!("{:x}", Sha256::digest(guest));
    MODELS
        .lines()
        .skip(1)
        .filter_map(|row| {
            let id = row.split(',').next()?;
            (row.split(',').nth(5)? == digest).then_some(id)
        })
        .min_by_key(|id| Some(*id) != preferred)
}

enum Cpu {
    Classic(classic::Classic),
    Act(act::Act),
    Nut(nut::Nut),
    Tms0500(Box<tms0500::Tms0500>),
    Tms0800(tms0800::Tms0800),
    Tms1500(tms1500::Tms1500),
}

pub struct Machine {
    model: Model,
    glyphs: Vec<u32>,
    rom: Vec<u16>,
    cpu: Cpu,
    /// Position of the slide switch.
    position: usize,
    events: VecDeque<Option<u16>>,
    /// Words until the next key event may be taken.
    hold: u32,
    budget: f64,
    cells: Vec<u32>,
}

impl Machine {
    pub fn new(id: &str, guest: &[u8]) -> Result<Self, String> {
        let model = model(id).ok_or_else(|| format!("Unknown vintage model {id}"))?;
        if format!("{:x}", Sha256::digest(guest)) != model.sha256 {
            return Err(format!("{id} ROM hash does not match"));
        }
        let rom = guest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|w| u16::from_le_bytes(*w))
            .collect();
        let mut machine = Self {
            glyphs: glyphs(model.glyphs),
            position: model.switch.first().copied().unwrap_or(0),
            cpu: Cpu::Classic(classic::Classic::default()),
            model,
            rom,
            events: VecDeque::new(),
            hold: 0,
            budget: 0.0,
            cells: Vec::new(),
        };
        machine.reset();
        Ok(machine)
    }

    /// Cold start with cleared registers. The switch keeps its position.
    pub fn reset(&mut self) {
        let size = self
            .model
            .ram
            .iter()
            .map(|(base, size)| base + size)
            .max()
            .unwrap_or(0);
        let ram = vec![[0; digits::WIDTH]; size];
        self.cpu = match self.model.family {
            "classic" => Cpu::Classic(classic::Classic::new(ram)),
            "woodstock" | "spice" => Cpu::Act(act::Act::new(self.model.family == "spice", ram)),
            "tms0500" => {
                let id = self.model.id;
                let compact = ["ti-58", "ti-58c", "ti-59", "sr-51-ii"].contains(&id);
                let mut cpu = tms0500::Tms0500::new(&self.rom, size, id == "ti-58c", compact);
                // Contacts that tell the shared ROM whether a card reader is fitted and closed.
                cpu.wired = match id {
                    "ti-58" => vec![0x47],
                    "ti-59" => vec![0x4a],
                    _ => Vec::new(),
                };
                Cpu::Tms0500(Box::new(cpu))
            }
            "tms0800" => Cpu::Tms0800(tms0800::Tms0800::new(
                self.model.id == "sinclair-scientific",
            )),
            "tms1500" => Cpu::Tms1500(tms1500::Tms1500::default()),
            _ => {
                let hp41 = self.model.family == "coconut";
                // Only the HP-41CX has a second bank, stored as a seventh page.
                let mut nut = nut::Nut::new(hp41, self.rom.len() > 0x6000);
                for &(base, size) in &self.model.ram {
                    nut.ram[base..base + size].fill(Some([0; digits::WIDTH]));
                }
                if !hp41 {
                    nut.ram[9..11].fill(Some([0; digits::WIDTH]));
                }
                Cpu::Nut(nut)
            }
        };
        self.events.clear();
        self.hold = 0;
        self.budget = 0.0;
        self.cells.clear();
        self.set_switch();
        if self.model.family == "voyager" {
            // A new Voyager waits for ON. Its battery contact powers it up asleep.
            self.advance(20_000);
        }
    }

    fn set_switch(&mut self) {
        let flags = self
            .model
            .switch
            .get(1 + self.position)
            .copied()
            .unwrap_or(0) as u8;
        match &mut self.cpu {
            Cpu::Classic(cpu) => cpu.flags = flags,
            Cpu::Act(cpu) => cpu.flags = flags,
            Cpu::Tms0500(cpu) => cpu.radians = flags != 0,
            _ => {}
        }
    }

    /// Queues a key press or release.
    pub fn key(&mut self, code: u16, down: bool) {
        if code != SWITCH {
            self.events.push_back(down.then_some(code));
        } else if down && self.model.switch.len() > 1 {
            self.position = (self.position + 1) % (self.model.switch.len() - 1);
            self.set_switch();
        }
    }

    /// Position of the slide switch from the left, and the number of positions.
    pub fn switch(&self) -> Option<(usize, usize)> {
        let count = self.model.switch.len().checked_sub(1)?;
        Some((self.position, count))
    }

    /// Instruction cycles per second.
    fn rate(&self) -> f64 {
        let clocks = match self.model.family {
            "tms0500" => 32.0,
            // Only measured instruction rates are known for the single-chip models.
            "tms0800" | "tms1500" => 1.0,
            _ => 56.0,
        };
        self.model.hz / clocks
    }

    pub fn run(&mut self, seconds: f64) {
        // A stalled window must not turn into a long catch-up.
        self.budget += seconds.min(0.25) * self.rate();
        let words = self.budget as u32;
        self.budget -= f64::from(self.advance(words));
    }

    /// Runs at least this many cycles and returns the number used.
    fn advance(&mut self, words: u32) -> u32 {
        let hold = (KEY_SECONDS * self.rate()) as u32;
        let mut used = 0;
        while used < words {
            let mut cost = 1;
            if self.hold == 0 {
                if let Some(key) = self.events.pop_front() {
                    self.hold = hold;
                    match &mut self.cpu {
                        Cpu::Classic(cpu) => cpu.key = key,
                        Cpu::Act(cpu) => cpu.key = key,
                        Cpu::Nut(cpu) => cpu.key = key,
                        Cpu::Tms0500(cpu) => cpu.key = key,
                        Cpu::Tms0800(cpu) => cpu.key = key,
                        Cpu::Tms1500(cpu) => cpu.key = key,
                    }
                }
            }
            match &mut self.cpu {
                Cpu::Classic(cpu) => {
                    cpu.step(&self.rom);
                    if cpu.scanned() {
                        self.cells = cpu.cells(&self.glyphs);
                    }
                }
                Cpu::Act(cpu) => {
                    cpu.step(&self.rom);
                    if cpu.scanned() {
                        self.cells = cpu.cells(&self.glyphs);
                    }
                }
                Cpu::Nut(cpu) => cpu.step(&self.rom),
                Cpu::Tms0500(cpu) => {
                    cost = cpu.step(&self.rom);
                    if cpu.scanned() {
                        self.cells = cpu.cells();
                    }
                }
                Cpu::Tms0800(cpu) => cpu.step(&self.rom),
                Cpu::Tms1500(cpu) => cost = cpu.step(&self.rom),
            }
            self.hold = self.hold.saturating_sub(cost);
            used += cost;
        }
        match &self.cpu {
            Cpu::Nut(cpu) => self.cells = cpu.cells(&self.glyphs),
            Cpu::Tms0800(cpu) => self.cells = cpu.cells(),
            Cpu::Tms1500(cpu) => self.cells = cpu.cells(),
            _ => {}
        }
        used
    }

    /// Pixel size of `frame`, twice the display window of the face.
    pub fn size(&self) -> [usize; 2] {
        [
            self.model.display[2] * draw::SCALE,
            self.model.display[3] * draw::SCALE,
        ]
    }

    /// The display window as RGBA pixels.
    pub fn frame(&self) -> Vec<u8> {
        draw::frame(
            self.model.family,
            self.size(),
            &self.model.digits,
            &self.cells,
        )
    }

    /// The display as text, for tests. Unknown shapes read as `?`.
    pub fn text(&self) -> String {
        static ASCII: OnceLock<Vec<u32>> = OnceLock::new();
        let hp41 = ASCII.get_or_init(|| glyphs("41c"));
        let mut out = String::new();
        for &cell in &self.cells {
            let shape = cell & 0x3fff;
            let c = if shape == 0 {
                ' '
            } else if self.model.family == "coconut" {
                match hp41.iter().position(|&g| g == shape) {
                    Some(i) if i < 32 => (i as u8 + 64) as char,
                    Some(i) if i < 64 => i as u8 as char,
                    _ => '?',
                }
            } else {
                const SHAPES: [(u32, char); 24] = [
                    (0x3f, '0'),
                    (0x06, '1'),
                    (0x5b, '2'),
                    (0x4f, '3'),
                    (0x66, '4'),
                    (0x6d, '5'),
                    (0x7d, '6'),
                    (0x07, '7'),
                    (0x7f, '8'),
                    (0x6f, '9'),
                    (0x40, '-'),
                    (0x79, 'E'),
                    (0x50, 'r'),
                    (0x5c, 'o'),
                    (0x71, 'F'),
                    (0x73, 'P'),
                    (0x77, 'A'),
                    (0x7c, 'b'),
                    (0x39, 'C'),
                    (0x5e, 'd'),
                    (0x74, 'h'),
                    (0x76, 'H'),
                    (0x58, 'c'),
                    (0x27, '7'),
                ];
                SHAPES
                    .iter()
                    .find(|(s, _)| *s == shape)
                    .map_or('?', |(_, c)| *c)
            };
            if shape != 0 || cell & POINT == 0 {
                out.push(c);
            }
            if cell & POINT != 0 {
                out.push(match (cell & TAIL != 0, cell & UPPER != 0) {
                    (true, _) => ',',
                    (_, true) => ':',
                    _ => '.',
                });
            }
        }
        out.trim().to_owned()
    }
}

impl state::State for Cpu {
    fn sync(&mut self, s: &mut state::Stream) {
        // The model decides the processor, so it is not stored.
        match self {
            Self::Classic(cpu) => state::State::sync(cpu, s),
            Self::Act(cpu) => state::State::sync(cpu, s),
            Self::Nut(cpu) => state::State::sync(cpu, s),
            Self::Tms0500(cpu) => state::State::sync(cpu, s),
            Self::Tms0800(cpu) => state::State::sync(cpu, s),
            Self::Tms1500(cpu) => state::State::sync(cpu, s),
        }
    }
}
state::state!(Machine { cpu, position, events, hold, budget, cells } skip { model, glyphs, rom });

#[cfg(test)]
mod tests;
