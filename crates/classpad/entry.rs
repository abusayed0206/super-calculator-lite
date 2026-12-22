mod machine;
mod panel;
pub use machine::{identify, staged_version, Machine, COLOR_STORAGE};
pub use panel::Panel;
use sh_cpu::{bcd, Bus, Width};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Copy, Clone)]
pub struct Transfer {
    pub data: bool,
    pub width: Width,
    pub value: u32,
}
pub struct Board {
    index: usize,
    pen: Option<(u16, u16)>,
    pub panel: Panel,
    storage: Vec<u8>,
    erase: Option<usize>,
    remaining: Option<usize>,
    pending: Vec<(usize, u16)>,
    gpio: [u8; 256],
    tick: u8,
    bcd_carry: u32,
    // SH7724 CMT (manual section 22): CMSTR.STR5, CMCSR cfg/flags, CMCNT, CMCOR.
    cmt_str: bool,
    cmt_cfg: u16,
    cmt_f: bool,
    cmt_ovf: bool,
    cmt_done: bool,
    cmt_wrfl: u8,
    cmt_cnt: u32,
    cmt_cor: u32,
    #[cfg(test)]
    pub display: Vec<Transfer>,
    rom: Vec<u8>,
    scratch: Box<[u8]>,
    xy: Box<[u8]>,
    ram_base: u32,
    ram: Box<[u8]>,
    regs: BTreeMap<(u32, usize), u32>,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Read(u32, Width),
    Write(u32, Width, u32),
}

fn range(a: u32, w: Width, base: u32) -> std::ops::Range<usize> {
    let i = a.wrapping_sub(base) as usize;
    i..i.saturating_add(w as usize)
}

impl Board {
    pub fn storage(&self) -> &[u8] {
        &self.storage
    }
    pub fn from_image(rom: &[u8]) -> Option<Self> {
        let id = match rom.len() {
            0xd60000 => 0x8804ca24u32,
            0x1500000 => 0xfd800b04,
            _ => return None,
        };
        (rom[0xa0..0xa4] == id.to_be_bytes() && &rom[0x20000..0x20008] == b"CASIOWIN")
            .then(|| Self::new(rom))
    }

    fn new(rom: &[u8]) -> Self {
        Self {
            index: 0,
            pen: None,
            panel: Panel::new(rom.len() == 0xd60000),
            storage: vec![255; 0x4000000 - rom.len()],
            erase: None,
            remaining: None,
            pending: vec![],
            gpio: [0; 256],
            tick: 0,
            bcd_carry: 0,
            cmt_str: false,
            cmt_cfg: 0b100,
            cmt_f: false,
            cmt_ovf: false,
            cmt_done: false,
            cmt_wrfl: 0,
            cmt_cnt: 0,
            cmt_cor: 0xffff_ffff,
            #[cfg(test)]
            display: Vec::new(),
            rom: rom.to_vec(),
            scratch: vec![0; 0x4000].into_boxed_slice(),
            xy: vec![0; 20480].into_boxed_slice(),
            ram_base: if rom.len() == 0xd60000 {
                0x08000000
            } else {
                0x0c000000
            },
            ram: vec![0; 0x1000000].into_boxed_slice(),
            regs: BTreeMap::from([
                ((0xff000024, 4), 0),
                ((0xa4080008, 2), 0),
                ((0xfe2ffd1c, 4), 0),
                ((0xfe3ffd1c, 4), 0),
                ((0xa4150024, 4), 0),
                ((0xa4150000, 4), 0),
                ((0xa4150030, 4), 0x1000),
                ((0xa4150060, 4), 0),
                ((0xfe2ffc24, 4), 0),
            ]),
        }
    }

    // shortcut: one CMT tick per CMCSR read until the core provides a cycle
    // clock; firmware polls CMF, so match timing is read-counted, not wall time.
    fn cmt_tick(&mut self) {
        if !self.cmt_str || self.cmt_done {
            return;
        }
        if self.regs.get(&(0xa4150030, 4)).copied().unwrap_or(0x1000) & 0x4000 != 0 {
            return;
        }
        let bits16 = self.cmt_cfg & 0x0200 != 0;
        self.cmt_cnt = if bits16 {
            (self.cmt_cnt + 1) & 0xffff
        } else {
            self.cmt_cnt.wrapping_add(1)
        };
        let cor = if bits16 {
            self.cmt_cor & 0xffff
        } else {
            self.cmt_cor
        };
        // shortcut: cap long polling delays until a cycle clock is available.
        if self.cmt_cnt == cor || (cor > 256 && self.cmt_cnt == 256) {
            self.cmt_cnt = 0;
            self.cmt_f = true;
            if cor == if bits16 { 0xffff } else { 0xffff_ffff } {
                self.cmt_ovf = true;
            }
            if self.cmt_cfg & 0x0100 == 0 {
                self.cmt_done = true;
            }
        }
    }
}

impl Bus for Board {
    type Error = Error;
    // Specific registers come before the block that contains them.
    #[allow(clippy::match_overlapping_arm)]
    fn read(&mut self, a: u32, w: Width) -> Result<u32, Error> {
        let b = match a {
            0xa44d00d8
                if self.panel.width == 320 && self.regs.get(&(0xa44d00d0, 1)) == Some(&1) =>
            {
                let counter = self.regs.entry((a, 4)).or_insert(0);
                *counter = counter.wrapping_sub(16);
                return Ok(*counter);
            }
            // shortcut: provisional zero guard before color SDRAM until its mirror is established.
            0x8bfffffc if self.panel.width == 320 && w == Width::Long => return Ok(0),
            0xa4610080..=0xa4610086 => {
                // The battery shares this channel with the pen. The OS writes 0x8000 to the
                // register at 0x8c for the pen, and 0 for the battery.
                let reg = |a| self.regs.get(&(a, 2)).copied().unwrap_or(0);
                let battery = reg(0xa4610088) & 255 == 0x42;
                if a == 0xa4610084 && battery && (self.pen.is_none() || reg(0xa461008c) != 0x8000) {
                    return Ok(0xd000);
                }
                let Some((x, y)) = self.pen else {
                    return Ok(0);
                };
                let (x, y) = (x.min(1023), y.min(1023));
                return Ok(
                    u32::from([y, 1023 - y, x, 1023 - x][((a - 0xa4610080) / 2) as usize]) << 6,
                );
            }
            0xa405013c if self.panel.width == 320 => {
                return Ok(if self.pen.is_some() {
                    self.gpio[0x3c] as u32 & !32
                } else {
                    self.gpio[0x3c] as u32 | 32
                })
            }
            0xa405013a if self.rom.len() == 0xd60000 => return Ok(self.gpio[0x3a] as u32 | 3),
            0xa4050134 if self.pen.is_none() => return Ok(self.gpio[0x34] as u32 | 1),
            0xa4050100..=0xa40501ff => self.gpio.get(range(a, w, 0xa4050100)),
            0xfe008020..=0xfe00807c => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xa4080000..=0xa40800ff => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xa4140010..=0xa414007f => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xa44b0000..=0xa44b0040
            | 0xa413fec2..=0xa413feff
            | 0xa4610080..=0xa46100ff
            | 0xa4490000..=0xa449003f
            | 0xb7000000..=0xb700000f
            | 0xa4410000..=0xa441003f
            | 0xa4d80000..=0xa4d800ff
            | 0xa44c0000..=0xa44c0040 => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xa44d0000..=0xa44d00dc | 0xa4cb0010..=0xa4cb001f => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xa4150010..=0xa415004c => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xfe200000..=0xfe3fffff => {
                return Ok(self.regs.get(&(a, w as usize)).copied().unwrap_or(0));
            }
            0xa4470000 => {
                if let Some((x, y)) = self.pen {
                    let v = [x, y, 4095 - x, 4095 - y, 0, 0, 0, 0][self.index / 2 % 8] << 4;
                    let d = v.to_be_bytes()[self.index % 2];
                    self.index += 1;
                    return Ok(d.into());
                }
                return Ok(2);
            }
            0xa4470008 => {
                return Ok(
                    if self.regs.get(&(0xa447000c, 1)) == Some(&14)
                        && self.regs.get(&(0xa4470004, 1)) == Some(&0x94)
                    {
                        0x93
                    } else {
                        0xc1
                    },
                )
            }
            0xa4470000..=0xa447003f => return Ok(*self.regs.get(&(a, w as usize)).unwrap_or(&0)),
            0xb4000000 | 0xb4008000 => return Ok(0), // shortcut: advance on RTC reads until the core provides a cycle clock.
            0xa413fec0 if w == Width::Byte => {
                self.tick = (self.tick + 1) & 63;
                return Ok(self.tick.into());
            }
            // SH7724 CMT at physical 0x044a0000; P2 (0xa44a..) and P1 (0x844a..) aliases.
            0xa44a0000 | 0x844a0000 if w == Width::Word => return Ok(u32::from(self.cmt_str) << 5),
            0xa44a0060 | 0x844a0060 if w == Width::Word => {
                self.cmt_tick();
                let wrfl = self.cmt_wrfl > 0;
                if wrfl {
                    self.cmt_wrfl -= 1;
                }
                return Ok(u32::from(self.cmt_f) << 15
                    | u32::from(self.cmt_ovf) << 14
                    | u32::from(wrfl) << 13
                    | u32::from(self.cmt_cfg));
            }
            0xa44a0064 | 0x844a0064 if w == Width::Long => return Ok(self.cmt_cnt),
            0xa44a0068 | 0x844a0068 if w == Width::Long => return Ok(self.cmt_cor),
            0xe5007000..=0xe5008fff => {
                let i = a - 0xe5007000;
                return Ok(self
                    .xy
                    .get(i as usize..i as usize + w as usize)
                    .ok_or(Error::Read(a, w))?
                    .iter()
                    .fold(0, |x, &y| x << 8 | u32::from(y)));
            }
            0xe5017000..=0xe5018fff => {
                let i = a - 0xe5017000 + 8192;
                return Ok(self
                    .xy
                    .get(i as usize..i as usize + w as usize)
                    .ok_or(Error::Read(a, w))?
                    .iter()
                    .fold(0, |x, &y| x << 8 | u32::from(y)));
            }
            0xe5200000..=0xe5200fff => {
                let i = a - 0xe5200000 + 16384;
                return Ok(self
                    .xy
                    .get(i as usize..i as usize + w as usize)
                    .ok_or(Error::Read(a, w))?
                    .iter()
                    .fold(0, |x, &y| x << 8 | u32::from(y)));
            }

            0x80000000..=0x83ffffff | 0xa0000000..=0xa3ffffff => {
                let off = a & 0x3ffffff;
                if self.erase == Some(off as usize) {
                    self.erase = None;
                    return Ok(0);
                }
                if off as usize >= self.rom.len() {
                    self.storage.get(range(off, w, self.rom.len() as u32))
                } else {
                    self.rom.get(range(off, w, 0))
                }
            }
            0x88000000..=0x88ffffff
            | 0xa8000000..=0xa8ffffff
            | 0x8c000000..=0x8cffffff
            | 0xac000000..=0xacffffff => self.ram.get(range(a & 0x1fffffff, w, self.ram_base)),
            0xfd800000..=0xfd803fff => self.scratch.get(range(a, w, 0xfd800000)),
            _ => {
                return self
                    .regs
                    .get(&(a, w as usize))
                    .copied()
                    .ok_or(Error::Read(a, w))
            }
        }
        .ok_or(Error::Read(a, w))?;
        Ok(b.iter().fold(0, |x, &y| x << 8 | u32::from(y)))
    }
    fn write(&mut self, a: u32, w: Width, v: u32) -> Result<(), Error> {
        let b = match a {
            0xa4050100..=0xa40501ff => self.gpio.get_mut(range(a, w, 0xa4050100)),
            0xe5007000..=0xe5008fff => {
                let i = a - 0xe5007000;
                self.xy.get_mut(i as usize..i as usize + w as usize)
            }
            0xe5017000..=0xe5018fff => {
                let i = a - 0xe5017000 + 8192;
                self.xy.get_mut(i as usize..i as usize + w as usize)
            }
            0xe5200000..=0xe5200fff => {
                let i = a - 0xe5200000 + 16384;
                self.xy.get_mut(i as usize..i as usize + w as usize)
            }
            0xfe008020..=0xfe00802c => {
                self.regs.insert(
                    (a, w as usize),
                    if a == 0xfe00802c && v & 1 != 0 {
                        v | 2
                    } else {
                        v
                    },
                );
                return Ok(());
            }
            0xfe008060 if matches!(w, Width::Word | Width::Long) => {
                self.regs.insert((a, w as usize), v);
                if v == 1 {
                    let mode = self.regs.get(&(0xfe00807c, 4)).copied().unwrap_or(0);
                    let src = self.regs.get(&(0xfe008070, 4)).copied().unwrap_or(0);
                    let dst = self.regs.get(&(0xfe008074, 4)).copied().unwrap_or(0);
                    let count = self.regs.get(&(0xfe008078, 4)).copied().unwrap_or(0) as usize;
                    if mode == 0x104421 && src == 0xe5007000 && count > 0 {
                        let physical = dst & 0x1fffffff;
                        let offset = (physical & 0x3ffffff) as usize;
                        if matches!(physical >> 24, 8 | 12) {
                            if let Some(data) = self.ram.get_mut(offset..offset + count * 32) {
                                for block in data.as_chunks_mut::<32>().0 {
                                    block.copy_from_slice(&self.xy[..32]);
                                }
                                self.regs.insert((0xfe00807c, 4), mode | 2);
                            }
                        }
                    }
                }
                return Ok(());
            }
            0x80000000..=0x83ffffff | 0xa0000000..=0xa3ffffff
                if matches!(self.rom.len(), 0xd60000 | 0x1500000) =>
            {
                if w == Width::Word {
                    let off = (a & 0x3ffffff) as usize;
                    if self.panel.width == 320
                        && self.remaining.is_none()
                        && off >= self.rom.len()
                        && off.is_multiple_of(0x20000)
                        && v == 0x30
                    {
                        let i = off - self.rom.len();
                        self.storage[i..i + 0x20000].fill(255);
                        self.erase = Some(off);
                    }
                    match self.remaining {
                        None if v == 0xa0 && off < 0x1000 => self.remaining = Some(usize::MAX - 1),
                        Some(n) if n == usize::MAX - 1 => {
                            if off >= self.rom.len() && off.is_multiple_of(2) {
                                for (b, d) in self.storage[off - self.rom.len()..][..2]
                                    .iter_mut()
                                    .zip((v as u16).to_be_bytes())
                                {
                                    *b &= d;
                                }
                            }
                            self.remaining = None;
                        }
                        None if v == 0x25 => self.remaining = Some(usize::MAX),
                        Some(usize::MAX) => self.remaining = Some(v as usize + 1),
                        Some(0) => {
                            if v == 0x29 {
                                for (i, x) in self.pending.drain(..) {
                                    for (b, d) in
                                        self.storage[i..i + 2].iter_mut().zip(x.to_be_bytes())
                                    {
                                        *b &= d;
                                    }
                                }
                            }
                            self.pending.clear();
                            self.remaining = None;
                        }
                        Some(n) => {
                            if off >= self.rom.len() && off.is_multiple_of(2) {
                                self.pending.push((off - self.rom.len(), v as u16));
                            }
                            self.remaining = Some(n - 1);
                        }
                        _ => (),
                    }
                }
                return Ok(());
            }
            // BCD unit, as in the color models: bit 0 adds, bit 1 chains the carry, bit 2 sets it.
            0xa4cb0010 => {
                let reg = |at| self.regs.get(&(at, 4)).copied().unwrap_or(0);
                let carry = match v & 6 {
                    0 => 0,
                    2 => self.bcd_carry,
                    _ => 1,
                };
                let (sum, carry) = bcd(reg(0xa4cb0014), reg(0xa4cb0018), v & 1 == 0, carry);
                self.bcd_carry = carry;
                self.regs.insert((0xa4cb001c, 4), sum);
                self.regs.insert((a, w as usize), v);
                return Ok(());
            }
            0xa4cb0014 | 0xa4cb0018 if w == Width::Long => {
                self.regs.insert((a, 4), v);
                return Ok(());
            }
            0xa44b0014 => {
                self.regs.insert((a, 2), v & 0xff00);
                return Ok(());
            }
            0xa461008a if v & 0x2000 != 0 => {
                self.regs.insert((a, 2), v ^ 0xa000);
                return Ok(());
            }
            0xa4470000..=0xa447003f => {
                if a == 0xa4470000 && v == 0x81 {
                    self.index = 0;
                }
                self.regs.insert((a, w as usize), v);
                return Ok(());
            }
            0xb4000000 | 0xb4008000 => {
                self.panel.write(self.gpio[0x3c] & 16 != 0, v as u16);
                #[cfg(test)]
                self.display.push(Transfer {
                    data: self.gpio[0x3c] & 16 != 0,
                    width: w,
                    value: v,
                });
                return Ok(());
            }
            0xa44a0000 | 0x844a0000 if w == Width::Word => {
                self.cmt_str = v >> 5 & 1 != 0;
                self.cmt_done = false;
                return Ok(());
            }
            0xa44a0060 | 0x844a0060 if w == Width::Word => {
                self.cmt_cfg = v as u16 & 0x03b7;
                if v & 0x8000 == 0 {
                    self.cmt_f = false;
                }
                if v & 0x4000 == 0 {
                    self.cmt_ovf = false;
                }
                return Ok(());
            }
            0xa44a0064 | 0x844a0064 if w == Width::Long => {
                self.cmt_cnt = if self.cmt_cfg & 0x0200 != 0 {
                    v & 0xffff
                } else {
                    v
                };
                self.cmt_wrfl = 2;
                return Ok(());
            }
            0xa44a0068 | 0x844a0068 if w == Width::Long => {
                self.cmt_cor = v;
                return Ok(());
            }
            // FSI/SPU2/tile config writes retained; no status semantics modeled.
            0xfe3c0000..=0xfe3c02ff
            | 0xfe2ffc00..=0xfe2ffcff
            | 0xfe2ffd00..=0xfe2ffd3f
            | 0xfe3ffd00..=0xfe3ffd3f
                if w == Width::Long =>
            {
                self.regs.insert((a, w as usize), v);
                return Ok(());
            }
            0xfe3c0210 | 0xfe3c0214 | 0xa408008c | 0xa4080008 | 0xfe2ffd1c | 0xfe3ffd1c
            | 0xff2f0004 | 0xfec15040 => {
                self.regs.insert((a, w as usize), v);
                return Ok(());
            }

            0x88000000..=0x88ffffff
            | 0xa8000000..=0xa8ffffff
            | 0x8c000000..=0x8cffffff
            | 0xac000000..=0xacffffff => self.ram.get_mut(range(a & 0x1fffffff, w, self.ram_base)),
            0xfd800000..=0xfd803fff => self.scratch.get_mut(range(a, w, 0xfd800000)),
            0xfec10000..=0xfec10058
            | 0xa4150000..=0xa415001c
            | 0xa4150020..=0xa415004c
            | 0xa4150050
            | 0xff000010
            | 0xff00001c..=0xff000028
            | 0xfe200000..=0xfe3fffff
            | 0xfe008020..=0xfe00807c
            | 0xa44d0000..=0xa44d00dc
            | 0xa4080000..=0xa40800ff
            | 0xa4140010..=0xa414007f
            | 0xa44b0000..=0xa44b0040
            | 0xa413fec2..=0xa413feff
            | 0xa4610080..=0xa46100ff
            | 0xa4490000..=0xa449003f
            | 0xb7000000..=0xb700000f
            | 0xa4410000..=0xa441003f
            | 0xa4d80000..=0xa4d800ff
            | 0xa44c0000..=0xa44c0040
            | 0xa4520000..=0xa4520004 => {
                self.regs.insert((a, w as usize), v);
                return Ok(());
            }
            _ => None,
        }
        .ok_or(Error::Write(a, w, v))?;
        b.copy_from_slice(&v.to_be_bytes()[4 - w as usize..]);
        Ok(())
    }
}

state::state!(Board {
    index, pen, panel, storage, erase, remaining, pending, gpio, tick, bcd_carry, cmt_str, cmt_cfg,
    cmt_f, cmt_ovf, cmt_done, cmt_wrfl, cmt_cnt, cmt_cor, scratch, xy, ram_base, ram, regs,
} skip { rom, #[cfg(test)] display });

#[cfg(test)]
mod tests {
    use super::*;
    use sh_cpu::Width::*;
    #[test]
    fn memory() {
        let mut b = Board::new(&[1, 2]);
        assert_eq!(b.read(0xa0000000, Word), Ok(258));
        assert!(b.write(0x80000000, Word, 0).is_err());
        b.write(0x8c000004, Long, 0x12345678).unwrap();
        assert_eq!(b.read(0xac000006, Word), Ok(0x5678));
        assert!(b.read(0xfd803fff, Word).is_err());
    }
    #[test]
    fn cmt_xy_and_dma_registers() {
        let mut b = Board::new(&[1, 2]);
        b.write(0xa44a0000, Word, 0x20).unwrap();
        assert_eq!(b.read(0x844a0000, Word), Ok(0x20));
        b.write(0xa44a0064, Long, 1).unwrap();
        assert_eq!(b.read(0x844a0064, Long), Ok(1));

        b.write(0xe5007000, Long, 0x12345678).unwrap();
        assert_eq!(b.read(0xe5007000, Long), Ok(0x12345678));
        b.write(0xe5017000, Long, 0xabcdef01).unwrap();
        assert_eq!(b.read(0xe5017000, Long), Ok(0xabcdef01));

        b.write(0xfe008070, Long, 0xe5007000).unwrap();
        b.write(0xfe008074, Long, 0x8c000000).unwrap();
        b.write(0xfe008078, Long, 1).unwrap();
        b.write(0xfe00807c, Long, 0x104421).unwrap();
        b.write(0xfe008060, Word, 1).unwrap();
        assert_eq!(b.read(0xfe00807c, Long), Ok(0x104423));
        assert_eq!(&b.ram[..4], &[0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn bcd_unit_chains_its_carry() {
        let mut b = Board::new(&[1, 2]);
        let mut run = |command, x, y| {
            b.write(0xa4cb0014, Long, x).unwrap();
            b.write(0xa4cb0018, Long, y).unwrap();
            b.write(0xa4cb0010, Word, command).unwrap();
            b.read(0xa4cb001c, Long).unwrap()
        };
        assert_eq!(run(1, 0x99999999, 1), 0);
        assert_eq!(run(3, 0x12, 0x9), 0x22);
        assert_eq!(run(0, 0x10, 0x1), 0x9);
    }

    #[test]
    fn arithmetic() {
        for (id, version) in [("3102", "03.10.2000"), ("3103", "03.10.3000")] {
            let bytes = std::fs::read(format!("../../roms/classpad-{id}/guest.bin")).unwrap();
            let mut m = Machine::boot(&bytes, version).unwrap();
            assert!(m.board.panel.pixels.contains(&0));
            for code in [35, 11, 19, 10] {
                let before = m.board.panel.pixels.clone();
                m.press(code).unwrap();
                assert!(before != m.board.panel.pixels);
            }
            let digit: Vec<_> = (47..54)
                .map(|y| {
                    m.board.panel.pixels[y * 160 + 139..y * 160 + 145]
                        .iter()
                        .fold(0, |n, &p| n * 2 + u8::from(p == 0))
                })
                .collect();
            assert_eq!(digit, [63, 32, 62, 3, 3, 51, 30], "{version}");
        }
    }

    #[test]
    fn color_arithmetic() {
        for version in ["1000", "2000", "5000", "6000", "7001", "7002"] {
            let version = &format!("02.01.{version}.0000");
            let bytes = std::fs::read(format!("../../roms/classpad-{version}/guest.bin")).unwrap();
            let mut m = Machine::boot(&bytes, version).unwrap();
            for code in [35, 11, 19, 10] {
                let before = m.board.panel.pixels.clone();
                m.press(code).unwrap();
                assert!(before != m.board.panel.pixels);
            }
            let digit: Vec<_> = (103..116)
                .map(|y| {
                    m.board.panel.pixels[y * 320 + 279..y * 320 + 287]
                        .iter()
                        .fold(0, |n, &p| n * 2 + u8::from(p >> 8 < 100))
                })
                .collect();
            assert_eq!(
                digit,
                [127, 127, 64, 64, 124, 198, 131, 3, 3, 195, 195, 102, 60],
                "{version}"
            );
        }
    }
}
