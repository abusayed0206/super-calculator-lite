use super::*;
use sh_cpu::{Cpu, Fault, Width::*};

pub struct Machine {
    pub cpu: Cpu,
    pub board: Board,
    /// Sees the display while a key or tap is handled, and stops the machine by returning
    /// false. With it, long calculations have no time limit.
    pub watch: Option<Watch>,
    /// Samples taken since the pen went down.
    samples: u32,
}
pub type Watch = Box<dyn FnMut(&Panel) -> bool>;
impl Machine {
    pub fn new(image: &[u8]) -> Option<Self> {
        Some(Self {
            cpu: Cpu::new(0xa0000000),
            board: Board::from_image(image)?,
            watch: None,
            samples: 0,
        })
    }

    /// Run until SLEEP or the instruction budget expires.
    pub fn run(&mut self, limit: u64) -> Result<(), Fault<Error>> {
        self.advance(limit).map(drop)
    }

    /// As `run`; true when the guest went to sleep with nothing to wake it.
    fn advance(&mut self, limit: u64) -> Result<bool, Fault<Error>> {
        let b = &mut self.board;
        let c = &mut self.cpu;
        for _ in 0..limit {
            if c.sleeping {
                let enable = b.read(0xa447000c, Byte).map_err(Fault::Bus)?;
                if enable & 3 == 0
                    || !c
                        .interrupt(b, 1, if enable & 1 != 0 { 0xe60 } else { 0xe40 })
                        .map_err(Fault::Bus)?
                {
                    return Ok(true);
                }
            }
            // shortcut: instruction-driven timer and I2C cadence until peripheral clocks are calibrated.
            if c.cycles.is_multiple_of(32768)
                && b.read(0xa44d0030, Byte).map_err(Fault::Bus)? & 1 != 0
            {
                b.write(0xa44d003c, Byte, 3).map_err(Fault::Bus)?;
                c.interrupt(b, 12, 0x9e0).map_err(Fault::Bus)?;
            }
            if c.cycles.is_multiple_of(512) || (b.pen.is_some() && c.cycles.is_multiple_of(8)) {
                let adc = b.read(0xa461008a, Word).map_err(Fault::Bus)?;
                let enable = b.read(0xa447000c, Byte).map_err(Fault::Bus)?;
                if c.cycles.is_multiple_of(512) && adc & 0xc000 == 0xc000 {
                    c.interrupt(b, 12, 0x560).map_err(Fault::Bus)?;
                } else if (b.pen.is_some() || c.cycles.is_multiple_of(1024)) && enable & 3 != 0 {
                    c.interrupt(b, 1, if enable & 1 != 0 { 0xe60 } else { 0xe40 })
                        .map_err(Fault::Bus)?;
                }
            }
            c.step(b)?;
        }
        Ok(false)
    }

    fn touch(&mut self, point: Option<(u16, u16)>) -> Result<bool, Error> {
        let b = &mut self.board;
        let start = b.pen.is_none() && point.is_some();
        b.pen = point;
        if start {
            if b.panel.width == 320 {
                return self.cpu.interrupt(b, 12, 0x700);
            }
            b.write(0xa4140024, Byte, 128)?;
            return self.cpu.interrupt(b, 12, 0x600);
        }
        Ok(false)
    }

    fn sample(&mut self) -> Result<bool, Error> {
        let b = &mut self.board;
        if b.read(0xa44d0050, Byte)? & 1 == 0 {
            return Ok(false);
        }
        b.write(0xa44d005c, Byte, 3)?;
        self.cpu.interrupt(b, 12, 0xc20)
    }
}

const STAGED_SIZE: usize = 0xd60000 + 0x900000;
const COLOR_SIZE: usize = 0x1500000 + 0x110000;
/// Non-erased 64 KiB runs after the color OS formats blank user flash.
pub const COLOR_STORAGE: [std::ops::Range<usize>; 3] =
    [0x80000..0xf0000, 0x520000..0x580000, 0x2360000..0x23a0000];
/// Models supported by the current desktop panel.
pub fn identify(bytes: &[u8]) -> Option<&'static str> {
    if !matches!(bytes.len(), STAGED_SIZE | COLOR_SIZE) {
        return None;
    }
    staged_version(bytes)
}
pub fn staged_version(bytes: &[u8]) -> Option<&'static str> {
    use sha2::{Digest, Sha256};
    if !matches!(bytes.len(), STAGED_SIZE | COLOR_SIZE) {
        return None;
    }
    match format!("{:x}", Sha256::digest(bytes)).as_str() {
        "c27febc9fb341e440a25c0a306a849e5ca9c4c0e5abc7694231de91680689f8b" => Some("03.10.2000"),
        "1b324d89b80ce3b6bea9fc8b407bc088dba267c71d9e97bacf1ac42c81022365" => Some("03.10.3000"),
        "b7c80e9cee559bf3eecad8c3323a71ea1e49546ec56427f6daafcde9dfa57525" => {
            Some("02.00.1000.0000")
        }
        "1531675cc8fd1c092942edd59118a683d6c9eb649eb8f6e806421450272abb10" => {
            Some("02.00.0000.0000")
        }
        "002ce5a5b60ca56b2b9c4a4ed4178eaba1bffd91113a1c92739a56924647c0b1" => {
            Some("02.01.7001.0000")
        }
        "372b6506e51e7a5b81f1690f41fb5751ee10c773927ab5297009a3c90096f550" => {
            Some("02.01.7002.0000")
        }
        "4ee5bfcfa2afe4392175f256de04415c96c551cd2cbbeb98506ccd16d7f1fea7" => {
            Some("02.01.7003.0000")
        }
        "bbeaa6a93ba03870137740198f1fb22cfc2d522c3df8cbf859d27541cd61ec6e" => {
            Some("02.01.6000.0000")
        }
        "2cbf9d4f7ce908f2b1f0261290dd983393261bfe8ee3615275c21cc3ad656970" => {
            Some("02.01.5000.0000")
        }
        "8769ba168c27b132670d1f5c2a5118b9dbb49398fb6366ad2cae893dc7d92534" => {
            Some("02.01.2000.0000")
        }
        "ad515d435caa1ef205d18f94b812e964cf84aec2618f36494e3c78bd35be0327" => {
            Some("02.01.1000.0000")
        }
        _ => None,
    }
}

impl Machine {
    pub fn boot(bytes: &[u8], version: &str) -> Result<Self, String> {
        let mut m = Self::fresh(bytes, version)?;
        m.setup(version)?;
        Ok(m)
    }

    /// The machine before its first instruction.
    pub fn fresh(bytes: &[u8], version: &str) -> Result<Self, String> {
        if staged_version(bytes) != Some(version) {
            return Err("Unknown ClassPad flash image".into());
        }
        let color = bytes.len() == COLOR_SIZE;
        let (rom, storage) = bytes.split_at(if color { 0x1500000 } else { 0xd60000 });
        let mut m = Self::new(rom).ok_or("Invalid ClassPad header")?;
        if color {
            let mut data = storage;
            for range in COLOR_STORAGE {
                let (part, rest) = data.split_at(range.len());
                m.board.storage[range].copy_from_slice(part);
                data = rest;
            }
        } else {
            m.board.storage[..storage.len()].copy_from_slice(storage);
        }
        Ok(m)
    }

    /// Start it and answer the questions of a new calculator.
    pub fn setup(&mut self, version: &str) -> Result<(), String> {
        let m = self;
        if m.board.panel.width == 320 {
            m.settle()?;
            // Versions before 2.01.5000 ask for the four corners first.
            if version < "02.01.5000" {
                for p in [(680, 350), (3470, 350), (680, 3530), (3470, 3530)] {
                    m.tap_raw(p)?;
                }
            }
            for _ in 0..4 {
                m.press(10)?;
            }
            if version.starts_with("02.00.") {
                return Err("ClassPad II hardware configuration is unverified for this OS".into());
            }
            return m.tap(125, 70);
        }
        m.settle()?;
        // Crosses, contrast, English, QWERTY, alkaline, confirm, Main.
        for point in [
            (900, 850),
            (840, 150),
            (260, 880),
            (200, 180),
            (555, 653),
            (388, 666),
            (555, 653),
            (555, 536),
            (388, 666),
            (822, 750),
        ] {
            m.tap_raw(point)?;
        }
        Ok(())
    }
    fn settle(&mut self) -> Result<(), String> {
        if let Some(mut watch) = self.watch.take() {
            let result = loop {
                match self.advance(1 << 20) {
                    Ok(true) => break Ok(()),
                    Ok(false) if watch(&self.board.panel) => {}
                    Ok(false) => break Err("ClassPad closed".into()),
                    Err(e) => break Err(format!("ClassPad PC {:08x}: {e:x?}", self.cpu.pc)),
                }
            };
            self.watch = Some(watch);
            return result;
        }
        self.run(120_000_000)
            .map_err(|e| format!("ClassPad PC {:08x}: {e:x?}", self.cpu.pc))?;
        if self.cpu.sleeping {
            Ok(())
        } else {
            Err(format!("ClassPad timeout at {:08x}", self.cpu.pc))
        }
    }
    fn tap_raw(&mut self, point: (u16, u16)) -> Result<(), String> {
        self.pen_raw(Some(point))?;
        self.pen_raw(None)
    }
    /// Put the pen down, move it, or lift it. The OS needs a few samples to accept a tap.
    fn pen_raw(&mut self, point: Option<(u16, u16)>) -> Result<(), String> {
        let text = |e: Error| format!("{e:x?}");
        if point.is_some() {
            if self.board.pen.is_none() {
                self.samples = 0;
            }
            self.touch(point).map_err(text)?;
            return self.pen_step().map(drop);
        }
        if self.board.pen.is_none() {
            return Ok(());
        }
        let enough = if self.board.panel.width == 320 { 11 } else { 5 };
        while self.samples < enough && self.pen_step()? {}
        self.settle()?;
        self.touch(None).map_err(text)?;
        for _ in 0..20 {
            if !self.sample().map_err(text)? {
                break;
            }
            self.settle()?;
        }
        Ok(())
    }
    /// Let the OS sample a resting pen once; false when it is not sampling.
    pub fn pen_step(&mut self) -> Result<bool, String> {
        self.settle()?;
        self.samples += 1;
        self.sample().map_err(|e| format!("{e:x?}"))
    }
    /// `pen_raw` in display pixels. The icon strip continues below the last row.
    pub fn pen(&mut self, point: Option<(u16, u16)>) -> Result<(), String> {
        let raw = point.map(|(x, y)| {
            if self.board.panel.width == 320 {
                (523 + x * 97 / 10, (244 + y * 64 / 10).min(4095))
            } else {
                (
                    935u16.saturating_sub(y * 32 / 10),
                    960u16.saturating_sub(x * 53 / 10),
                )
            }
        });
        self.pen_raw(raw)
    }
    pub fn tap(&mut self, x: u16, y: u16) -> Result<(), String> {
        self.pen(Some((x, y)))?;
        self.pen(None)
    }
    pub fn press(&mut self, code: u16) -> Result<(), String> {
        if code >= 96 {
            return Err("Invalid KEYSC code".into());
        }
        for down in [true, false] {
            let b = &mut self.board;
            b.regs.insert(
                (0xa44b0000 + 2 * u32::from(code / 16), 2),
                if down { 1 << (code % 16) } else { 0 },
            );
            b.regs.insert((0xa44b0014, 2), 0x808);
            self.cpu
                .interrupt(b, 12, 0xbe0)
                .map_err(|e| format!("{e:x?}"))?;
            self.settle()?;
            for _ in 0..4 {
                let b = &mut self.board;
                if b.regs.get(&(0xa44d0070, 1)) != Some(&1) {
                    break;
                }
                b.regs.insert((0xa44d007c, 1), 3);
                self.cpu
                    .interrupt(b, 12, 0xc40)
                    .map_err(|e| format!("{e:x?}"))?;
                self.settle()?;
            }
        }
        Ok(())
    }
}

state::state!(Machine { cpu, board, samples } skip { watch });
