//! TI-89, TI-89 Titanium, TI-92 Plus and Voyage 200, running TI's AMS.
//! Board behaviour follows TiEmu (GPL-2.0-or-later), read as a reference; no code is copied.

mod cpu;

use cpu::{Bus, Cpu};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;

pub const MODELS: &str = include_str!("../models.csv");
pub const KEYS: &str = include_str!("../keys.csv");

/// Key code of ON. The other codes are matrix row * 8 + column.
pub const ON: u16 = 80;
const RAM: usize = 0x40000;
/// CPU cycles for each tick of the second oscillator divided by 32.
const TICK: u32 = 732;
/// Shortest time a key stays down or up, so that a quick tap outlasts the keyboard scan.
const KEY_SECONDS: f64 = 0.1;
const SCALE: usize = 2;

pub struct Key {
    pub label: &'static str,
    pub code: u16,
    pub rect: [u16; 4],
}

/// The keys of a model, which its other versions share.
pub fn keys(id: &str) -> impl Iterator<Item = Key> {
    let panel = row(id).map_or("", |f| f[8]);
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

fn row(id: &str) -> Option<Vec<&'static str>> {
    MODELS
        .lines()
        .skip(1)
        .find(|row| row.split(',').next() == Some(id))
        .map(|row| row.split(',').collect())
}

/// Face size and the display rectangle on it, in face pixels.
pub fn face(id: &str) -> ([u16; 2], [u16; 4]) {
    let row = row(id).expect("known TI 68k model");
    let numbers = |n: usize| {
        row[n]
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect::<Vec<u16>>()
    };
    (
        numbers(5).try_into().unwrap(),
        numbers(6).try_into().unwrap(),
    )
}

/// Names the model by the SHA-256 of its flash image.
pub fn identify(guest: &[u8], preferred: Option<&str>) -> Option<&'static str> {
    let digest = format!("{:x}", Sha256::digest(guest));
    MODELS
        .lines()
        .skip(1)
        .filter_map(|row| {
            let id = row.split(',').next()?;
            (row.split(',').nth(4)? == digest).then_some(id)
        })
        .min_by_key(|id| Some(*id) != preferred)
}

struct Board {
    ram: Vec<u8>,
    flash: Vec<u8>,
    /// Address of the flash.
    base: u32,
    titanium: bool,
    /// Flash write state: the last setup command, and bytes still to program.
    command: u8,
    writes: u8,
    status: bool,
    /// Ports at 600000, 700000 and 710000.
    io: [u8; 32],
    io2: [u8; 64],
    io3: [u8; 256],
    /// Held keys, one bit per column in each row.
    matrix: [u8; 10],
    on: bool,
    pending: u8,
    stop: bool,
    ticks: u32,
    timer: u8,
    rtc: u16,
}

impl Board {
    fn flash_offset(&self, address: u32) -> Option<usize> {
        let size = self.flash.len() as u32;
        let offset = address.wrapping_sub(self.base);
        (offset < size.max(0x20_0000)).then_some((offset & (size - 1)) as usize)
    }

    fn ram_offset(&self, address: u32) -> Option<usize> {
        let mapped = if self.titanium {
            matches!(address >> 18, 0 | 8 | 16)
        } else {
            address < 0x20_0000
        };
        mapped.then_some(address as usize & (RAM - 1))
    }

    fn flash_write(&mut self, offset: usize, value: u8) {
        if self.writes > 0 {
            // Programming can only clear bits.
            self.flash[offset] &= value;
            self.writes -= 1;
            self.status = true;
            return;
        }
        match value {
            0x50 => self.command = 0x50,
            0x10 if self.command == 0x10 => {
                self.writes = 2;
                self.command = 0x50;
            }
            0x10 if self.command == 0x50 => self.command = 0x10,
            0x20 if self.command == 0x50 => self.command = 0x20,
            0xd0 if self.command == 0x20 => {
                self.command = 0x50;
                self.status = true;
                let block = offset & !0xffff;
                self.flash[block..block + 0x10000].fill(0xff);
            }
            0xff if self.command == 0x50 => self.status = false,
            0x90 => self.command = 0x90,
            _ => {}
        }
    }

    fn read_io(&mut self, port: usize) -> u8 {
        let value = self.io[port];
        match port {
            0x00 => value | 4,
            0x06..=0x0b | 0x10..=0x13 | 0x1e | 0x1f => 0x14,
            0x0d => {
                self.io[port] = value & 0x80 | 0x40;
                value
            }
            0x0f => 0,
            0x17 => self.timer,
            0x1a => value & !2 | u8::from(!self.on) << 1,
            0x1b => {
                let selected = u16::from_be_bytes([self.io[0x18], self.io[0x19]]);
                !(0..10)
                    .filter(|row| selected & 1 << row == 0)
                    .fold(0, |bits, row| bits | self.matrix[row])
            }
            _ => value,
        }
    }

    fn write_io(&mut self, port: usize, value: u8) {
        match port {
            0x05 => self.stop = true,
            0x17 => self.timer = value,
            _ => {}
        }
        self.io[port] = value;
    }

    /// The hardware gate that lets interrupts 1 to 5 through on HW2 and HW3.
    fn interrupts_on(&self) -> bool {
        self.io2[0x1f] & 6 != 4
    }

    fn raise(&mut self, level: u8) {
        self.pending |= 1 << level;
    }

    fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        let t = self.ticks;
        let control = self.io[0x15];
        let osc2 = control & 2 != 0;
        let step = t & [0, 15, 127, 8191][usize::from(control >> 4) & 3] == 0;
        if osc2 && step && control & 8 != 0 {
            self.timer = if self.timer == 0 {
                self.io[0x17]
            } else {
                self.timer.wrapping_add(1)
            };
        }
        if t.is_multiple_of(192) {
            self.io2[0x1d] ^= 0x80;
        }
        if control & 0x80 == 0 && self.interrupts_on() {
            if osc2 && t & 63 == 0 {
                self.raise(1);
            }
            if t & 16383 == 0 && control & 4 != 0 {
                self.raise(3);
            }
            if osc2 && step && control & 8 != 0 && self.timer == 0 {
                self.raise(5);
            }
        }
        // Real time clock of HW2: one count every 8192 seconds.
        if self.io2[0x1f] & 6 == 6 && t.is_multiple_of(16384 * 8192) {
            self.rtc = self.rtc.wrapping_add(1);
        }
    }
}

impl Bus for Board {
    fn read8(&mut self, address: u32) -> u8 {
        if let Some(i) = self.ram_offset(address) {
            self.ram[i]
        } else if let Some(i) = self.flash_offset(address) {
            if self.command == 0x90 {
                // The identifier is a word: the maker code, then the device code.
                match address & 0xffff {
                    0 | 2 => 0,
                    1 => {
                        if self.flash.len() > 0x20_0000 {
                            0xb0
                        } else {
                            0x89
                        }
                    }
                    3 => 0xb5,
                    _ => 0xff,
                }
            } else if self.status {
                0xff
            } else {
                self.flash[i]
            }
        } else {
            match address >> 16 {
                0x60..=0x6f => self.read_io(address as usize & 31),
                0x70 => match address as usize & 63 {
                    0x14 if address & 0xffff < 0x100 => (self.rtc >> 8) as u8,
                    0x15 if address & 0xffff < 0x100 => self.rtc as u8,
                    port => self.io2[port],
                },
                0x71 if self.titanium => self.io3[address as usize & 255],
                _ => 0x14,
            }
        }
    }

    fn read16(&mut self, address: u32) -> u16 {
        u16::from_be_bytes([self.read8(address), self.read8(address + 1)])
    }

    fn write8(&mut self, address: u32, value: u8) {
        if let Some(i) = self.ram_offset(address) {
            self.ram[i] = value;
        } else if let Some(i) = self.flash_offset(address) {
            self.flash_write(i, value);
        } else {
            match address >> 16 {
                0x60..=0x6f => self.write_io(address as usize & 31, value),
                0x70 => self.io2[address as usize & 63] = value,
                0x71 if self.titanium => self.io3[address as usize & 255] = value,
                _ => {}
            }
        }
    }

    fn write16(&mut self, address: u32, value: u16) {
        let [high, low] = value.to_be_bytes();
        self.write8(address, high);
        self.write8(address + 1, low);
    }
}

pub struct Machine {
    cpu: Cpu,
    board: Board,
    image: Vec<u8>,
    hz: f64,
    lcd: [usize; 2],
    events: VecDeque<(u16, bool)>,
    /// Cycles until the next key event may be taken.
    hold: u32,
    tick: u32,
    budget: f64,
}

impl Machine {
    pub fn new(id: &str, guest: &[u8]) -> Result<Self, String> {
        let row = row(id).ok_or_else(|| format!("Unknown TI 68k model {id}"))?;
        if format!("{:x}", Sha256::digest(guest)) != row[4] {
            return Err(format!("{id} flash image hash does not match"));
        }
        let lcd = if id.starts_with("ti-89") {
            [160, 100]
        } else {
            [240, 128]
        };
        let base = u32::from_str_radix(row[3], 16).map_err(|e| e.to_string())?;
        let mut machine = Self {
            cpu: Cpu::default(),
            board: Board {
                ram: Vec::new(),
                flash: Vec::new(),
                base,
                titanium: id.starts_with("ti-89-titanium"),
                command: 0x50,
                writes: 0,
                status: false,
                io: [0; 32],
                io2: [0; 64],
                io3: [0; 256],
                matrix: [0; 10],
                on: false,
                pending: 0,
                stop: false,
                ticks: 0,
                timer: 0,
                rtc: 0,
            },
            image: guest.to_vec(),
            hz: row[2].parse().map_err(|_| "bad clock rate")?,
            lcd,
            events: VecDeque::new(),
            hold: 0,
            tick: 0,
            budget: 0.0,
        };
        machine.reset();
        Ok(machine)
    }

    /// Cold start with cleared RAM and a fresh flash image.
    pub fn reset(&mut self) {
        let b = &mut self.board;
        b.ram = vec![0; RAM];
        b.flash = self.image.clone();
        (b.command, b.writes, b.status) = (0x50, 0, false);
        (b.io, b.io2, b.io3) = ([0; 32], [0; 64], [0; 256]);
        b.io2[0x1d] = 2;
        (b.matrix, b.on, b.pending, b.stop) = ([0; 10], false, 0, false);
        (b.ticks, b.timer, b.rtc) = (0, 0, 0);
        // Without boot code the reset vectors come from the OS header, after field 807F.
        let marker = |w: &[u8]| w[0] == 0x80 && w[1] == 0x7f && w[6..10] == [0xcc; 4];
        let at = 0x12000
            + b.flash[0x12000..]
                .windows(10)
                .position(marker)
                .expect("AMS vector table")
            + 10;
        let long = |at: usize| u32::from_be_bytes(b.flash[at..at + 4].try_into().unwrap());
        self.cpu.reset(long(at), long(at + 4));
        self.events.clear();
        (self.hold, self.tick, self.budget) = (0, 0, 0.0);
    }

    /// Queues a key press or release.
    pub fn key(&mut self, code: u16, down: bool) {
        self.events.push_back((code, down));
    }

    fn apply(&mut self, code: u16, down: bool) {
        let b = &mut self.board;
        if code == ON {
            b.on = down;
            if down {
                b.raise(6);
            }
        } else if let Some(row) = b.matrix.get_mut(usize::from(code / 8)) {
            let bit = 0x80 >> (code % 8);
            if down {
                *row |= bit;
                if b.interrupts_on() {
                    b.raise(2);
                }
            } else {
                *row &= !bit;
            }
        }
    }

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
            let used = self.step();
            self.budget -= f64::from(used);
            self.hold = self.hold.saturating_sub(used);
        }
    }

    fn step(&mut self) -> u32 {
        self.cpu.cycles = 0;
        let (cpu, b) = (&mut self.cpu, &mut self.board);
        cpu.step(b);
        if b.stop {
            b.stop = false;
            cpu.stopped = true;
        }
        if b.pending != 0 {
            let level = 7 - b.pending.leading_zeros() as u8;
            // Port 5 picks which levels end the low power state; ON always does.
            if !cpu.stopped || level >= 6 || b.pending & (b.io[5] << 1) != 0 {
                cpu.stopped = false;
                if cpu.interrupt(b, level) {
                    b.pending &= !(1 << level);
                }
            }
        }
        self.tick += cpu.cycles;
        while self.tick >= TICK {
            self.tick -= TICK;
            b.tick();
        }
        cpu.cycles
    }

    /// Pixel size of `frame`, twice the LCD.
    pub fn size(&self) -> [usize; 2] {
        [self.lcd[0] * SCALE, self.lcd[1] * SCALE]
    }

    /// Whether the LCD pixel is dark.
    fn pixel(&self, x: usize, y: usize) -> bool {
        // AMS keeps 30 byte lines on every model.
        let line = (64 - usize::from(self.board.io[0x12] & 63)) * 2;
        let start = 0x4c00 + 0x1000 * usize::from(self.board.io2[0x17] & 3);
        let byte = self.board.ram[(start + y * line + x / 8) & (RAM - 1)];
        self.board.io2[0x1d] & 2 != 0 && byte & 0x80 >> (x % 8) != 0
    }

    /// The LCD as RGBA pixels.
    pub fn frame(&self) -> Vec<u8> {
        let [width, height] = self.size();
        let mut out = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                out.extend_from_slice(if self.pixel(x / SCALE, y / SCALE) {
                    &[0x1c, 0x24, 0x1c, 0xff]
                } else {
                    &[0xb4, 0xc4, 0xa8, 0xff]
                });
            }
        }
        out
    }
}

state::state!(Board {
    ram, flash, command, writes, status, io, io2, io3, matrix, on, pending, stop, ticks, timer, rtc,
} skip { base, titanium });
state::state!(Machine { cpu, board, events, hold, tick, budget } skip { image, hz, lcd });

#[cfg(test)]
mod tests;
