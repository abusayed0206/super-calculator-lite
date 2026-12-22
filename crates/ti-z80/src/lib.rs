//! TI's Z80 graphing calculators: TI-73, TI-83 Plus, TI-84 Plus, TI-85 and TI-86.
//! The boot page of the flash models is the open-source BootFree (Benjamin Moody), not TI's.
//! Port behaviour follows Wabbitemu (MIT, Spencer Putt and Chris Shappell). TilEm was read as a
//! reference for the TI-85 and TI-86; no code is copied.

mod board;
mod z80;

use sha2::{Digest, Sha256};
use std::collections::VecDeque;

pub const MODELS: &str = include_str!("../models.csv");
pub const KEYS: &str = include_str!("../keys.csv");

/// Shortest time a key stays down or up, so that a quick tap outlasts the OS debounce.
const KEY_SECONDS: f64 = 0.05;
/// Key code of ON, which has its own interrupt line. Other codes are group * 8 + bit.
pub const ON: u16 = 40;
pub const LCD_WIDTH: usize = 96;
pub const LCD_HEIGHT: usize = 64;

pub struct Key {
    pub label: &'static str,
    pub code: u16,
    pub rect: [u16; 4],
}

/// The keys of a model, which its other versions share.
pub fn keys(id: &str) -> impl Iterator<Item = Key> {
    let panel = row(id).map_or("", |f| f[7]);
    KEYS.lines().skip(1).filter_map(move |row| {
        let mut f = row.split(',');
        if f.next()? != panel {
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

/// One row of models.csv: id,name,pages,sha256,size,display,version,panel
fn row(id: &str) -> Option<[&'static str; 8]> {
    let row = MODELS
        .lines()
        .skip(1)
        .find(|row| row.split(',').next() == Some(id))?;
    row.split(',').collect::<Vec<_>>().try_into().ok()
}

/// Face size and the display rectangle on it, in face pixels.
pub fn face(id: &str) -> ([u16; 2], [u16; 4]) {
    let numbers = |text: &str| -> Vec<u16> {
        text.split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect()
    };
    let f = row(id).expect("known TI Z80 model");
    (
        numbers(f[4]).try_into().unwrap(),
        numbers(f[5]).try_into().unwrap(),
    )
}

fn digest(guest: &[u8]) -> String {
    format!("{:x}", Sha256::digest(guest))
}

/// Names the model by the hash of its flash image.
pub fn identify(guest: &[u8], preferred: Option<&str>) -> Option<&'static str> {
    let digest = digest(guest);
    MODELS
        .lines()
        .skip(1)
        .filter_map(|row| {
            let id = row.split(',').next()?;
            (row.split(',').nth(3)? == digest).then_some(id)
        })
        .min_by_key(|id| Some(*id) != preferred)
}

pub struct Machine {
    id: &'static str,
    cpu: z80::Z80,
    board: board::Board,
    image: Vec<u8>,
    events: VecDeque<(u16, bool)>,
    hold: f64,
    budget: f64,
}

impl Machine {
    pub fn new(id: &str, guest: &[u8]) -> Result<Self, String> {
        let f = row(id).ok_or_else(|| format!("Unknown TI Z80 model {id}"))?;
        if digest(guest) != f[3] {
            return Err(format!("{id} image hash does not match"));
        }
        let pages: usize = f[2].parse().map_err(|_| "bad page count")?;
        if guest.len() != pages * board::PAGE {
            return Err(format!("{id} image has the wrong size"));
        }
        let mut machine = Self {
            id: f[0],
            cpu: z80::Z80::default(),
            board: board::Board::new(id, guest.to_vec()),
            image: guest.to_vec(),
            events: VecDeque::new(),
            hold: 0.0,
            budget: 0.0,
        };
        machine.cpu.pc = machine.board.start();
        Ok(machine)
    }

    /// Battery pull: RAM is cleared and flash goes back to the staged image.
    pub fn reset(&mut self) {
        self.cpu = z80::Z80::default();
        self.board = board::Board::new(self.id, self.image.clone());
        self.cpu.pc = self.board.start();
        self.events.clear();
        self.hold = 0.0;
        self.budget = 0.0;
    }

    /// Queues a key press or release.
    pub fn key(&mut self, code: u16, down: bool) {
        self.events.push_back((code, down));
    }

    pub fn run(&mut self, seconds: f64) {
        // A stalled window must not turn into a long catch-up.
        self.budget += seconds.min(0.25);
        while self.budget > 0.0 {
            if self.hold <= 0.0 {
                if let Some((code, down)) = self.events.pop_front() {
                    self.board.key(code, down);
                    self.hold = KEY_SECONDS;
                }
            }
            let mut cycles = 0;
            if self.board.interrupt_line() {
                cycles = self.cpu.interrupt(&mut self.board);
            }
            if cycles == 0 {
                cycles = self.cpu.step(&mut self.board);
            }
            let spent = self.board.tick(cycles);
            self.budget -= spent;
            self.hold -= spent;
        }
    }

    pub fn size(&self) -> [usize; 2] {
        self.board.size()
    }

    /// The LCD as RGBA pixels.
    pub fn frame(&self) -> Vec<u8> {
        let [width, height] = self.size();
        let mut out = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let ink = self.board.pixel(x, y);
                out.extend_from_slice(if ink {
                    &[28, 34, 40, 255]
                } else {
                    &[164, 176, 144, 255]
                });
            }
        }
        out
    }
}

state::state!(Machine { cpu, board, events, hold, budget } skip { id, image });

#[cfg(test)]
mod tests;
