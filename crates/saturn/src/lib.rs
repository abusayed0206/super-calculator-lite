//! HP 48S/G, 38G, 39G/40G and 49G graphing calculators running their own ROMs on a Saturn core.

mod board;
mod cpu;

use board::{Board, Kind};
use cpu::Cpu;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;

pub const MODELS: &str = include_str!("../models.csv");
pub const KEYS: &str = include_str!("../keys.csv");
/// Shortest time between key changes, so that a quick tap outlasts the ROM debounce.
const KEY_SECONDS: f64 = 0.1;
/// Key code of ON, which has its own line instead of a matrix position.
const ON: u16 = 15;
const BACKGROUND: [u8; 3] = [168, 192, 176];
const WIDTH: usize = 131 * 3;
/// Left arrow, right arrow, alpha, alert, busy and transmit marks, 8 by 5 dots.
const MARKS: [[u8; 5]; 6] = [
    [0x10, 0x30, 0x7f, 0x30, 0x10],
    [0x08, 0x0c, 0xfe, 0x0c, 0x08],
    [0x32, 0x4c, 0x48, 0x4c, 0x32],
    [0x18, 0x3c, 0x3c, 0x7e, 0x18],
    [0x7e, 0x24, 0x18, 0x24, 0x7e],
    [0x04, 0x06, 0x7f, 0x26, 0x24],
];

pub struct Key {
    pub label: &'static str,
    pub code: u16,
    pub rect: [u16; 4],
}

/// The keys of a model, which its other versions share.
pub fn keys(id: &str) -> impl Iterator<Item = Key> {
    let panel = row(id).map_or("", |f| f[10]);
    KEYS.lines().skip(1).filter_map(move |row| {
        let mut f = row.split(',');
        if f.next()? != panel {
            return None;
        }
        Some(Key {
            label: f.next()?,
            code: f.next()?.parse().ok()?,
            rect: std::array::from_fn(|_| f.next().unwrap().parse().unwrap()),
        })
    })
}

fn row(id: &str) -> Option<Vec<&'static str>> {
    MODELS
        .lines()
        .skip(1)
        .map(|row| row.split(',').collect::<Vec<_>>())
        .find(|f| f[0] == id)
}

fn numbers<const N: usize>(text: &str) -> [u16; N] {
    let mut values = text.split_whitespace().map(|n| n.parse().unwrap());
    std::array::from_fn(|_| values.next().unwrap())
}

/// Face size and the display rectangle on it, annunciators included, in face pixels.
pub fn face(id: &str) -> ([u16; 2], [u16; 4]) {
    let f = row(id).expect("known Saturn model");
    (numbers(f[6]), numbers(f[7]))
}

/// Names the model by its ROM hash. Some models share a ROM, so prefer the folder name.
pub fn identify(guest: &[u8], preferred: Option<&str>) -> Option<&'static str> {
    let digest = format!("{:x}", Sha256::digest(guest));
    MODELS
        .lines()
        .skip(1)
        .filter_map(|row| {
            let mut f = row.split(',');
            let id = f.next()?;
            (f.nth(4)? == digest).then_some(id)
        })
        .min_by_key(|id| Some(*id) != preferred)
}

pub struct Machine {
    cpu: Cpu,
    board: Board,
    display: [u16; 4],
    marks: [u16; 6],
    hz: f64,
    events: VecDeque<(u16, bool)>,
    /// Cycles until the next key event may be taken.
    hold: u32,
    budget: f64,
}

impl Machine {
    pub fn new(id: &str, guest: &[u8]) -> Result<Self, String> {
        let f = row(id).ok_or_else(|| format!("Unknown Saturn model {id}"))?;
        if format!("{:x}", Sha256::digest(guest)) != f[5] {
            return Err(format!("{id} ROM hash does not match"));
        }
        let kind = match f[2] {
            "sx" => Kind::Sx,
            "gx" => Kind::Gx,
            "39" | "40" => Kind::E39,
            _ => Kind::X49,
        };
        let hz: u64 = f[3].parse().unwrap();
        let board = Board::new(kind, guest, f[4].parse().unwrap(), hz, f[2] == "40");
        let mut machine = Self {
            cpu: Cpu::default(),
            board,
            display: numbers(f[7]),
            marks: numbers(f[8]),
            hz: hz as f64,
            events: VecDeque::new(),
            hold: 0,
            budget: 0.0,
        };
        machine.reset();
        Ok(machine)
    }

    /// Cold start with cleared memory.
    pub fn reset(&mut self) {
        self.cpu = Cpu::default();
        self.board.reset();
        self.events.clear();
        self.hold = 0;
        self.budget = 0.0;
    }

    /// Queues a key press or release.
    pub fn key(&mut self, code: u16, down: bool) {
        self.events.push_back((code, down));
    }

    fn apply(&mut self, code: u16, down: bool) {
        if code == ON {
            self.board.on = down;
        } else if let Some(row) = self.board.rows.get_mut(usize::from(code / 16)) {
            let bit = 1 << (code % 16);
            *row = if down { *row | bit } else { *row & !bit };
        }
        self.board.scan(false, false);
    }

    /// Runs for this much calculator time.
    pub fn run(&mut self, seconds: f64) {
        // A stalled window must not turn into a long catch-up.
        self.budget += seconds.min(0.25) * self.hz;
        while self.budget > 0.0 {
            if self.hold == 0 {
                if let Some((code, down)) = self.events.pop_front() {
                    self.apply(code, down);
                    self.hold = (KEY_SECONDS * self.hz) as u32;
                }
            }
            let cycles = if self.board.shutdown {
                self.board.cycles_to_tick()
            } else {
                self.board.interrupt(&mut self.cpu);
                self.cpu.step(&mut self.board)
            };
            self.board.elapse(cycles);
            self.hold = self.hold.saturating_sub(cycles);
            self.budget -= f64::from(cycles);
        }
    }

    /// The 131 by 64 LCD dots, without annunciators.
    pub fn pixels(&self) -> Vec<bool> {
        self.board.lcd().0
    }

    /// Pixel size of `frame`: three times the LCD width, and the annunciator row above it.
    pub fn size(&self) -> [usize; 2] {
        [WIDTH, usize::from(self.display[3])]
    }

    /// The display window as RGBA pixels.
    pub fn frame(&self) -> Vec<u8> {
        let [width, height] = self.size();
        let (pixels, annunciators) = self.board.lcd();
        let contrast = f32::from(self.board.contrast());
        // Higher contrast settings are darker, and very high ones shade the unlit dots too.
        let shade = |amount: f32| BACKGROUND.map(|c| (f32::from(c) * (1.0 - amount)) as u8);
        let ink = shade(((contrast - 3.0) / 12.0).clamp(0.0, 1.0));
        let paper = shade(((contrast - 19.0) / 12.0).clamp(0.0, 0.6));
        let mut rgba: Vec<u8> =
            std::iter::repeat_n([paper[0], paper[1], paper[2], 255], width * height)
                .flatten()
                .collect();
        let mut dot = |x: usize, y: usize| {
            for dy in 0..3 {
                for dx in 0..3 {
                    let at = 4 * ((y + dy) * width + x + dx);
                    rgba[at..at + 3].copy_from_slice(&ink);
                }
            }
        };
        let top = height - 64 * 3;
        for (i, &lit) in pixels.iter().enumerate() {
            if lit {
                dot(i % 131 * 3, top + i / 131 * 3);
            }
        }
        for ((mark, &x), lit) in MARKS.iter().zip(&self.marks).zip(annunciators) {
            if lit {
                for (y, bits) in mark.iter().enumerate() {
                    for column in (0..8).filter(|c| bits & 0x80 >> c != 0) {
                        dot(usize::from(x) + 3 * column, 1 + 3 * y);
                    }
                }
            }
        }
        rgba
    }
}

state::state!(Machine { cpu, board, events, hold, budget } skip { display, marks, hz });

#[cfg(test)]
mod tests;
