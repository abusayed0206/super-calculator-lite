//! TI-84 Evo. `vendor/` holds the emulator by Conner (MIT); this crate fits it to the app.

use evo_core::{NvState, StopReason, CPU_HZ};
use evo_image::Layout;
use sha2::{Digest, Sha256};
use state::{State, Stream};
use std::collections::VecDeque;

pub const MODELS: &str = include_str!("../models.csv");
pub const KEYS: &str = include_str!("../keys.csv");

/// Size of the image, up to the last written byte of the flash.
const GUEST: usize = 6_769_756;
const FLASH: usize = 16 << 20;
const SECREGS: usize = 768;
pub const SIZE: [usize; 2] = [320, 240];
pub const ON: u16 = 64;

pub struct Machine {
    inner: evo_core::Machine,
    /// Share of the last moments in which the processor was awake.
    load: f64,
}

pub struct Key {
    pub label: &'static str,
    pub code: u16,
    pub rect: [u16; 4],
}

pub fn keys(_: &str) -> impl Iterator<Item = Key> {
    KEYS.lines().skip(1).filter_map(|row| {
        let mut f = row.split(',').skip(1);
        let label = f.next()?;
        let code = f.next()?.parse().ok()?;
        Some(Key {
            label,
            code,
            rect: std::array::from_fn(|_| f.next().unwrap().parse().unwrap()),
        })
    })
}

/// The one row of models.csv: id,name,sha256,size,display,version,panel
fn row() -> Vec<&'static str> {
    MODELS.lines().nth(1).unwrap().split(',').collect()
}

/// Face size and the display rectangle on it, in face pixels.
pub fn face(_: &str) -> ([u16; 2], [u16; 4]) {
    let numbers = |text: &str| -> Vec<u16> {
        text.split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect()
    };
    let row = row();
    (
        numbers(row[3]).try_into().unwrap(),
        numbers(row[4]).try_into().unwrap(),
    )
}

pub fn identify(guest: &[u8], _: Option<&str>) -> Option<&'static str> {
    let row = row();
    // Hashing is slow, and no other image has this size.
    (guest.len() == GUEST && format!("{:x}", Sha256::digest(guest)) == row[2]).then_some(row[0])
}

/// `flash` is the start of the 16 MB flash; the rest is erased.
fn power_on(flash: &[u8], secregs: Vec<u8>) -> Result<evo_core::Machine, String> {
    let mut all = flash.to_vec();
    all.resize(FLASH, 0xff);
    let nv = NvState::new(all, secregs).map_err(|e| e.to_string())?;
    evo_core::Machine::from_nv(nv, &Layout::EVO_7_1).map_err(|e| e.to_string())
}

impl Machine {
    /// The start of the flash, then the security registers of the flash chip.
    pub fn new(_: &str, guest: &[u8]) -> Result<Self, String> {
        identify(guest, None).ok_or("Unknown TI-84 Evo image")?;
        let (flash, secregs) = guest
            .split_at_checked(guest.len().saturating_sub(SECREGS))
            .ok_or("The image is too short")?;
        let inner = power_on(flash, secregs.to_vec())?;
        Ok(Self { inner, load: 1. })
    }

    pub fn reset(&mut self) {
        self.inner.power_cycle();
    }

    pub fn key(&mut self, code: u16, down: bool) {
        let key = if code == ON {
            evo_core::Key::On
        } else {
            evo_core::Key::Matrix {
                row: (code / 8) as u8,
                col: (code % 8) as u8,
            }
        };
        self.inner.set_key(key, down);
    }

    pub fn run(&mut self, seconds: f64) {
        let cycles = (seconds * CPU_HZ as f64) as u64;
        let awake = self.inner.awake_cycles();
        let end = self.inner.sched.now + cycles;
        while self.inner.sched.now < end {
            // Switched off, it stops for good until ON.
            if self.inner.run(end - self.inner.sched.now) != StopReason::CycleLimit {
                break;
            }
        }
        let load = (self.inner.awake_cycles() - awake) as f64 / cycles.max(1) as f64;
        // Even at rest it wakes for short moments, so look at the last 30 ms.
        self.load += (load - self.load) * (seconds / 0.03).min(1.);
    }

    /// Whether it mostly sleeps, as it does while it waits for a key.
    pub fn resting(&self) -> bool {
        self.load < 0.3
    }

    pub fn size(&self) -> [usize; 2] {
        SIZE
    }

    /// RGBA pixels, black while the display is off.
    pub fn frame(&self) -> Vec<u8> {
        let rgba = |p: &[u8]| [p[0], p[1], p[2], 255];
        match self.inner.screen() {
            Some(f) if [f.width as usize, f.height as usize] == SIZE => {
                f.rgb.chunks(3).flat_map(rgba).collect()
            }
            _ => [0, 0, 0, 255].repeat(SIZE[0] * SIZE[1]),
        }
    }
}

impl State for Machine {
    fn sync(&mut self, s: &mut Stream) {
        let nv = self.inner.nv_state();
        let mut flash = nv.flash().to_vec();
        let mut secregs = nv.secregs().to_vec();
        // Unlike a memory it varies in length, so it is stored as a list.
        let mut rest = VecDeque::from(self.inner.save_state());
        s.tag("ti-evo");
        flash.sync(s);
        secregs.sync(s);
        rest.sync(s);
        if s.loading() {
            let restored = power_on(&flash, secregs).and_then(|mut m| {
                m.load_state(rest.make_contiguous())
                    .map_err(|e| e.to_string())?;
                Ok(m)
            });
            match restored {
                Ok(m) => self.inner = m,
                Err(_) => s.fail(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_adds_and_continues_from_a_saved_state() {
        let guest = std::fs::read("../../roms/ti-84-evo/guest.bin").unwrap();
        let open = || Machine::new("ti-84-evo", &guest).unwrap();
        let tap = |m: &mut Machine, label: &str| {
            let code = keys("").find(|k| k.label == label).unwrap().code;
            for down in [true, false] {
                m.key(code, down);
                m.run(0.06);
            }
        };
        let mut m = open();
        m.run(4.);
        let apps = m.frame();
        for label in ["ENTER", "2", "+", "3", "ENTER"] {
            tap(&mut m, label);
        }
        m.run(1.);
        assert!(m.resting() && m.frame() != apps);

        let mut copy = open();
        let fresh = state::Fresh::of(&mut copy, &[]);
        let saved = fresh.save(&mut m);
        fresh.load(&mut copy, &saved).unwrap();
        assert!(fresh.save(&mut copy) == saved);
        for m in [&mut m, &mut copy] {
            tap(m, "7");
            m.run(0.5);
        }
        assert!(m.frame() == copy.frame());
    }
}
