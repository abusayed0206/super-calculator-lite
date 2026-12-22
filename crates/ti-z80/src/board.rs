//! Paging, flash, LCD controller, keypad, interrupts, timers and clock of the TI-84 Plus ASIC,
//! and the simpler hardware of the TI-73, TI-83 Plus, TI-85 and TI-86.
//! Execution protection, link traffic, USB and the MD5 unit are not modelled.

use crate::z80::Bus;
use crate::{LCD_HEIGHT, LCD_WIDTH, ON};

pub const PAGE: usize = 0x4000;
/// Periods of the first hardware timer, chosen by port 4.
const PERIODS: [f64; 4] = [1.0 / 512.0, 1.0 / 227.0, 1.0 / 158.0, 1.0 / 108.0];
/// The same on the TI-73 and TI-83 Plus.
const OLD_PERIODS: [f64; 4] = [1.0 / 560.0, 1.0 / 248.0, 1.0 / 170.0, 1.0 / 118.0];
/// The only interrupt timer of the TI-85 and TI-86.
const ROM_PERIOD: f64 = 1.0 / 200.0;
const LCD_STRIDE: usize = 15;

/// T6A04 style controller: 64 rows of 120 pixels.
pub struct Lcd {
    ram: [u8; LCD_STRIDE * 64],
    on: bool,
    eight: bool,
    /// Bit 1 selects the column counter, bit 0 counts up.
    mode: u8,
    row: u8,
    column: u8,
    scroll: u8,
    latch: u8,
}

impl Default for Lcd {
    fn default() -> Self {
        Self {
            ram: [0; LCD_STRIDE * 64],
            on: false,
            eight: true,
            mode: 3,
            row: 0,
            column: 0,
            scroll: 0,
            latch: 0,
        }
    }
}

impl Lcd {
    // shortcut: no greyscale from fast redraws and no contrast; add if a guest program needs them.
    pub fn pixel(&self, x: usize, y: usize) -> bool {
        debug_assert!(x < LCD_WIDTH && y < LCD_HEIGHT);
        let row = (y + usize::from(self.scroll)) % 64;
        self.on && self.ram[row * LCD_STRIDE + x / 8] & 0x80 >> (x % 8) != 0
    }

    fn command(&mut self, v: u8) {
        match v {
            0 | 1 => self.eight = v == 1,
            2 | 3 => self.on = v == 3,
            4..=7 => self.mode = v - 4,
            0x20..=0x3f => self.column = v - 0x20,
            0x40..=0x7f => self.scroll = v - 0x40,
            0x80..=0xbf => self.row = v - 0x80,
            _ => {}
        }
    }

    /// Never busy: the OS only waits for the controller, so no delay is needed.
    fn status(&self) -> u8 {
        u8::from(self.eight) << 6 | u8::from(self.on) << 5 | self.mode
    }

    /// Bit offset of the cursor cell in the frame memory.
    fn cell(&self) -> usize {
        let width = if self.eight { 8 } else { 6 };
        usize::from(self.row) * LCD_STRIDE * 8 + usize::from(self.column) * width
    }

    fn transfer(&mut self, write: Option<u8>) -> u8 {
        let width = if self.eight { 8 } else { 6 };
        let start = self.cell();
        let mut old = 0;
        for i in 0..width {
            let bit = start + i;
            // Column addresses past the last cell have no memory.
            if bit / (LCD_STRIDE * 8) != usize::from(self.row) {
                break;
            }
            let (byte, mask) = (bit / 8, 0x80u8 >> (bit % 8));
            if self.ram[byte] & mask != 0 {
                old |= 1 << (width - 1 - i);
            }
            if let Some(v) = write {
                if v >> (width - 1 - i) & 1 != 0 {
                    self.ram[byte] |= mask;
                } else {
                    self.ram[byte] &= !mask;
                }
            }
        }
        let columns = if self.eight { 15 } else { 20 };
        match self.mode {
            0 => self.row = (self.row + 63) % 64,
            1 => self.row = (self.row + 1) % 64,
            2 => self.column = (self.column + columns - 1) % columns,
            _ => self.column = (self.column + 1) % columns,
        }
        old
    }

    fn data_read(&mut self) -> u8 {
        // Reads come one access late, hence the dummy read in every driver.
        let out = self.latch;
        self.latch = self.transfer(None);
        out
    }
}

#[derive(Default, Clone, Copy)]
struct Timer {
    source: u8,
    control: u8,
    count: u8,
    reload: u8,
    running: bool,
    underflow: bool,
    /// Time towards the next count, in seconds.
    phase: f64,
}

impl Timer {
    fn period(&self, hz: f64) -> f64 {
        match self.source >> 6 {
            0 => f64::INFINITY,
            1 => {
                const DIVIDERS: [f64; 8] = [3.0, 32.0, 327.0, 3276.0, 1.0, 16.0, 256.0, 4096.0];
                DIVIDERS[usize::from(self.source & 7)] / 32768.0
            }
            _ => {
                // The highest set bit of the low six selects the CPU clock divider.
                let shift = 8 - (self.source & 0x3f).leading_zeros();
                f64::from(1u32 << shift.saturating_sub(1)) / hz
            }
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Command {
    #[default]
    Read,
    Unlock1,
    Unlock2,
    Program,
    Erase,
    Erase1,
    Erase2,
    AutoSelect,
}

/// The generations of hardware, told apart by the size of the image.
#[derive(Clone, Copy, PartialEq)]
enum Chip {
    /// TI-85 and TI-86: mask ROM, and a display that shows a part of the RAM.
    Rom,
    /// TI-73 and TI-83 Plus.
    Old,
    /// TI-83 Plus Silver Edition and the TI-84 Plus models.
    Silver,
}

pub struct Board {
    flash: Vec<u8>,
    ram: Vec<u8>,
    pub lcd: Lcd,
    /// Ports 5, 6 and 7.
    page_c: u8,
    page_a: u8,
    page_b: u8,
    boot_map: bool,
    /// The boot page stays at address 0 until code runs from a flash bank above it.
    booting: bool,
    remap: [u8; 2],
    unlocked: bool,
    command: Command,
    /// Active-low group select written to port 1.
    groups: u8,
    keys: [u8; 8],
    on_key: bool,
    mask: u8,
    pending: u8,
    fast: bool,
    period: f64,
    phase: [f64; 2],
    timers: [Timer; 3],
    time: f64,
    clock_control: u8,
    clock_set: u32,
    clock_base: u32,
    clock_from: f64,
    ports: [u8; 256],
    /// Port 2 without the flash lock bit. It tells the models apart.
    status: u8,
}

impl Board {
    pub fn new(id: &str, flash: Vec<u8>) -> Self {
        let pages = flash.len() / PAGE;
        let (chip, ram_pages) = match pages {
            8 => (Chip::Rom, 2),
            16 => (Chip::Rom, 8),
            32 => (Chip::Old, 2),
            _ => (Chip::Silver, 8),
        };
        let period = match chip {
            Chip::Rom => ROM_PERIOD,
            Chip::Old => OLD_PERIODS[3],
            Chip::Silver => PERIODS[3],
        };
        // The boot page of the first flash models is in the third bank at the start.
        let (page_a, page_b) = match (chip, pages) {
            (Chip::Rom, 8) => (0, 0x40),
            (Chip::Old, _) => (0x1f, 0x1f),
            _ => (0, 0),
        };
        let mut ports = [0; 256];
        if chip == Chip::Rom {
            (ports[0], ports[3], ports[4]) = (0x3c, 0x0b, 0x16);
        }
        Self {
            flash,
            ram: vec![0; ram_pages * PAGE],
            lcd: Lcd::default(),
            page_c: 0,
            page_a,
            page_b,
            boot_map: chip == Chip::Old,
            booting: chip == Chip::Silver,
            remap: [0; 2],
            unlocked: false,
            command: Command::Read,
            groups: 0xff,
            keys: [0; 8],
            on_key: false,
            mask: 0,
            pending: 0,
            fast: false,
            period,
            phase: [0.0, -period / 4.0],
            timers: [Timer::default(); 3],
            time: 0.0,
            clock_control: 0,
            clock_set: 0,
            clock_base: 0,
            clock_from: 0.0,
            ports,
            status: match id {
                _ if id.starts_with("ti-73") => 0x39,
                _ if chip == Chip::Old => 0x3b,
                _ if id.starts_with("ti-83") => 0xc3,
                _ => 0xe3,
            },
        }
    }

    fn chip(&self) -> Chip {
        match self.pages() {
            0..=16 => Chip::Rom,
            32 => Chip::Old,
            _ => Chip::Silver,
        }
    }

    /// Where the processor starts after a reset.
    pub fn start(&self) -> u16 {
        if self.chip() == Chip::Old {
            0x8000
        } else {
            0
        }
    }

    pub fn size(&self) -> [usize; 2] {
        match self.chip() {
            Chip::Rom => [128, 64],
            _ => [LCD_WIDTH, LCD_HEIGHT],
        }
    }

    pub fn pixel(&self, x: usize, y: usize) -> bool {
        if self.chip() != Chip::Rom {
            return self.lcd.pixel(x, y);
        }
        let stride = [10, 12, 16, 20][usize::from(self.ports[4] >> 3 & 3)];
        let start = usize::from(self.ports[0] & 0x3f) << 8;
        let byte = self.ram[(start + y * stride + x / 8) % PAGE];
        self.ports[3] & 8 != 0 && x / 8 < stride && byte & 0x80 >> (x % 8) != 0
    }

    fn pages(&self) -> usize {
        self.flash.len() / PAGE
    }

    pub fn hz(&self) -> f64 {
        if self.fast {
            15_000_000.0
        } else {
            6_000_000.0
        }
    }

    pub fn key(&mut self, code: u16, down: bool) {
        if code == ON {
            if down && !self.on_key {
                self.pending |= self.mask & 1;
            }
            self.on_key = down;
        } else if code < 56 {
            let (group, bit) = (usize::from(code / 8), 1 << (code % 8));
            if down {
                self.keys[group] |= bit;
            } else {
                self.keys[group] &= !bit;
            }
        }
    }

    pub fn interrupt_line(&self) -> bool {
        self.pending != 0
            || self
                .timers
                .iter()
                .any(|t| t.underflow && t.control & 2 != 0)
    }

    /// Advances the peripherals by CPU cycles and returns the seconds they took.
    pub fn tick(&mut self, cycles: u32) -> f64 {
        let hz = self.hz();
        let seconds = f64::from(cycles) / hz;
        self.time += seconds;
        for (i, phase) in self.phase.iter_mut().enumerate() {
            *phase += seconds;
            if *phase >= self.period {
                *phase -= self.period;
                self.pending |= self.mask & 2 << i;
            }
        }
        for timer in &mut self.timers {
            if !timer.running {
                continue;
            }
            let period = timer.period(hz);
            timer.phase += seconds;
            while timer.running && timer.phase >= period {
                timer.phase -= period;
                timer.count = timer.count.wrapping_sub(1);
                if timer.count == 0 {
                    timer.underflow = true;
                    timer.count = timer.reload;
                    timer.running = timer.control & 1 != 0;
                }
            }
        }
        seconds
    }

    /// Flash page or, with the flag set, RAM page seen at an address.
    pub fn map(&self, address: u16) -> (bool, usize) {
        let ram_pages = self.ram.len() / PAGE;
        let chip = self.chip();
        let ram_bit = if chip == Chip::Silver { 0x80 } else { 0x40 };
        let select = |port: u8| {
            if port & ram_bit != 0 {
                (true, usize::from(port) % ram_pages)
            } else {
                (false, usize::from(port) % self.pages())
            }
        };
        let bank = address >> 14;
        match (bank, self.boot_map) {
            (0, _) => (false, if self.booting { self.pages() - 1 } else { 0 }),
            (1, false) => select(self.page_a),
            (2, false) => select(self.page_b),
            (3, false) => (true, usize::from(self.page_c) % ram_pages),
            (1, true) => select(self.page_a & !1),
            (2, true) => select(self.page_a | 1),
            _ => select(self.page_b),
        }
    }

    /// Index into RAM or flash, with the small RAM windows of ports 27h and 28h.
    fn resolve(&self, address: u16) -> (bool, usize) {
        let offset = usize::from(address) % PAGE;
        if !self.boot_map {
            let low = 0x10000 - 64 * usize::from(self.remap[0]);
            if self.remap[0] != 0 && usize::from(address) >= low.max(0xfb64) {
                return (true, offset);
            }
            if address >> 14 == 2 && offset < 64 * usize::from(self.remap[1]) {
                return (true, PAGE + offset);
            }
        }
        let (ram, page) = self.map(address);
        (ram, page * PAGE + offset)
    }

    fn flash_write(&mut self, address: u16, index: usize, value: u8) {
        use Command::*;
        let low = address & 0x0fff;
        if value == 0xf0 && self.command != Program {
            self.command = Read;
            return;
        }
        self.command = match (self.command, low, value) {
            (Read, 0xaaa, 0xaa) => Unlock1,
            (Unlock1, 0x555, 0x55) => Unlock2,
            (Unlock2, 0xaaa, 0xa0) => Program,
            (Unlock2, 0xaaa, 0x80) => Erase,
            (Unlock2, 0xaaa, 0x90) => AutoSelect,
            (Erase, 0xaaa, 0xaa) => Erase1,
            (Erase1, 0x555, 0x55) => Erase2,
            (Program, ..) => {
                // Programming can only clear bits.
                self.flash[index] &= value;
                Read
            }
            (Erase2, _, 0x30) => {
                self.erase(index);
                Read
            }
            _ => Read,
        };
    }

    /// Sectors are 64 KB, except that the last one is split into 32, 8, 8 and 16 KB.
    fn erase(&mut self, index: usize) {
        let top = self.flash.len() - 0x10000;
        let (start, size) = if index < top {
            (index & !0xffff, 0x10000)
        } else {
            match index - top {
                0..=0x7fff => (top, 0x8000),
                0x8000..=0x9fff => (top + 0x8000, 0x2000),
                0xa000..=0xbfff => (top + 0xa000, 0x2000),
                // The boot sector is not erasable from software.
                _ => return,
            }
        };
        self.flash[start..start + size].fill(0xff);
    }

    fn clock(&self) -> u32 {
        if self.clock_control & 1 != 0 {
            self.clock_base
                .wrapping_add((self.time - self.clock_from) as u32)
        } else {
            self.clock_base
        }
    }

    fn keypad(&self) -> u8 {
        let mut groups = !self.groups & 0x7f;
        // Without diodes, keys sharing a column also pull each other's groups.
        let mut down;
        loop {
            let before = groups;
            down = 0;
            for (i, &k) in self.keys.iter().enumerate() {
                if groups & 1 << i != 0 {
                    down |= k;
                }
            }
            for (i, &k) in self.keys.iter().enumerate().take(7) {
                if k & down != 0 {
                    groups |= 1 << i;
                }
            }
            if groups == before {
                break;
            }
        }
        !down
    }

    /// The TI-85 and TI-86 have eight ports of their own.
    fn rom_input(&self, port: u8) -> u8 {
        match port {
            1 => self.keypad(),
            3 => u8::from(!self.on_key) << 3 | self.pending & 3,
            // The battery is good.
            4 => 1,
            5 => self.page_a,
            6 => self.page_b,
            7 => {
                // Nothing is plugged into the link port, so undriven lines read high.
                let driven = self.ports[7] >> 4 | 0xf0;
                self.ports[7] & driven | 3 & !driven
            }
            _ => 0,
        }
    }

    fn rom_output(&mut self, port: u8, value: u8) {
        match port {
            1 => self.groups = value,
            3 => {
                self.mask = value & 3;
                self.pending &= value;
            }
            5 => self.page_a = value,
            6 => self.page_b = value,
            _ => {}
        }
        self.ports[usize::from(port)] = value;
    }
}

impl Bus for Board {
    fn fetch(&mut self, address: u16) -> u8 {
        let bank = address >> 14;
        if self.booting && (bank == 1 || self.boot_map && bank == 2) && !self.map(address).0 {
            self.booting = false;
        }
        self.read(address)
    }

    fn read(&mut self, address: u16) -> u8 {
        let (ram, index) = self.resolve(address);
        if ram {
            self.ram[index]
        } else if self.command == Command::AutoSelect {
            // AMD, with the device code of the 512 KB, 1 MB and 2 MB chips.
            match index & 0x3fff {
                0 => 1,
                2 if self.pages() == 32 => 0x23,
                2 if self.pages() == 64 => 0xda,
                2 => 0xc4,
                _ => 0,
            }
        } else {
            self.flash[index]
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        let (ram, index) = self.resolve(address);
        if ram {
            self.ram[index] = value;
        } else if self.unlocked {
            self.flash_write(address, index, value);
        }
    }

    fn input(&mut self, port: u16) -> u8 {
        let port = port as u8;
        match self.chip() {
            Chip::Rom => return self.rom_input(port),
            // These have no ports above the flash lock and page protection.
            Chip::Old if port == 5 || port >= 0x14 => return 0,
            _ => {}
        }
        match port {
            // Nothing is plugged into the link port.
            0x00 => 0x03 ^ (self.ports[0] & 3) | (self.ports[0] & 3) << 4,
            0x01 => self.keypad(),
            0x02 => self.status | u8::from(self.unlocked) << 2,
            0x03 => self.mask,
            0x04 => {
                let timers = self.timers.iter().enumerate();
                self.pending & 7
                    | u8::from(!self.on_key) << 3
                    | timers.fold(0, |all, (i, t)| all | u8::from(t.underflow) << (5 + i))
            }
            0x05 => self.page_c,
            0x06 => self.page_a,
            0x07 => self.page_b,
            0x10 | 0x12 => self.lcd.status(),
            0x11 | 0x13 => self.lcd.data_read(),
            0x14 => u8::from(self.unlocked),
            0x15 => match self.status {
                0xc3 => 0x33,
                _ if self.pages() == 64 => 0x55,
                _ => 0x44,
            },
            0x20 => u8::from(self.fast),
            0x21 => u8::from(self.pages() != 64) | self.ports[0x21] & 0x30,
            0x30..=0x38 => {
                let timer = &self.timers[usize::from(port - 0x30) / 3];
                match port % 3 {
                    0 => timer.source,
                    1 => timer.control & 3 | u8::from(timer.underflow) << 2,
                    _ => timer.count,
                }
            }
            0x40 => self.clock_control,
            0x41..=0x44 => self.clock_set.to_le_bytes()[usize::from(port - 0x41)],
            0x45..=0x48 => self.clock().to_le_bytes()[usize::from(port - 0x45)],
            // An idle USB controller with no cable.
            0x4c => 0x22,
            0x4d => 0xa5,
            0x55 => 0x1f,
            0x56 => 0x00,
            0x57 => 0x50,
            0x22..=0x2f | 0x3a => self.ports[usize::from(port)],
            _ => 0,
        }
    }

    fn output(&mut self, port: u16, value: u8) {
        let port = port as u8;
        match self.chip() {
            Chip::Rom => return self.rom_output(port, value),
            // Port 2 is read only here, and interrupts are acknowledged through port 3.
            Chip::Old if matches!(port, 2 | 5) || port > 0x14 => return,
            _ => {}
        }
        match port {
            0x01 => self.groups = value,
            // Clearing a mask bit also acknowledges its interrupt.
            0x02 => self.pending &= value,
            0x03 => {
                self.mask = value;
                self.pending &= value;
            }
            0x04 => {
                self.boot_map = value & 1 != 0;
                let periods = if self.chip() == Chip::Old {
                    OLD_PERIODS
                } else {
                    PERIODS
                };
                self.period = periods[usize::from(value >> 1 & 3)];
            }
            0x05 => self.page_c = value & 0x7f,
            0x06 => self.page_a = value,
            0x07 => self.page_b = value,
            0x10 | 0x12 => self.lcd.command(value),
            0x11 | 0x13 => {
                self.lcd.transfer(Some(value));
            }
            0x14 => self.unlocked = value & 1 != 0,
            0x20 => self.fast = value & 3 != 0,
            0x27 => self.remap[0] = value,
            0x28 => self.remap[1] = value,
            0x30..=0x38 => {
                let timer = &mut self.timers[usize::from(port - 0x30) / 3];
                match port % 3 {
                    0 => {
                        timer.source = value;
                        timer.running = false;
                    }
                    1 => {
                        timer.control = value;
                        timer.underflow = false;
                    }
                    _ => {
                        timer.count = value;
                        timer.reload = value;
                        timer.phase = 0.0;
                        timer.running = timer.source >> 6 != 0;
                    }
                }
            }
            0x40 => {
                if value & !self.clock_control & 2 != 0 {
                    self.clock_base = self.clock_set;
                    self.clock_from = self.time;
                } else if (value ^ self.clock_control) & 1 != 0 {
                    self.clock_base = self.clock();
                    self.clock_from = self.time;
                }
                self.clock_control = value & 3;
            }
            0x41..=0x44 => {
                let mut bytes = self.clock_set.to_le_bytes();
                bytes[usize::from(port - 0x41)] = value;
                self.clock_set = u32::from_le_bytes(bytes);
            }
            _ => {}
        }
        self.ports[usize::from(port)] = value;
    }
}

state::state!(Lcd { ram, on, eight, mode, row, column, scroll, latch });
state::state!(Timer { source, control, count, reload, running, underflow, phase });
state::state!(enum Command {
    Read, Unlock1, Unlock2, Program, Erase, Erase1, Erase2, AutoSelect,
});
state::state!(Board {
    flash, ram, lcd, page_c, page_a, page_b, boot_map, booting, remap, unlocked, command, groups,
    keys, on_key, mask, pending, fast, period, phase, timers, time, clock_control, clock_set,
    clock_base, clock_from, ports,
} skip { status });
