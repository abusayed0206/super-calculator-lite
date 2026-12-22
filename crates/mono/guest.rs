use sha2::{Digest, Sha256};
use unicorn_engine::{
    unicorn_const::{uc_error, Arch, Mode, Prot},
    RegisterX86::{EAX, EIP, ESP},
    Unicorn,
};

#[derive(Debug)]
pub enum Error {
    UnknownImage,
    InvalidKey,
    Cpu(uc_error),
    UnexpectedStop(u64),
    Storage,
    OutOfMemory,
    Timeout,
}
impl From<uc_error> for Error {
    fn from(e: uc_error) -> Self {
        Self::Cpu(e)
    }
}

#[derive(Clone, Copy)]
struct Layout {
    format: u64,
    ram: u64,
    init: u64,
    start: u64,
    key: u64,
    queue: u64,
    frame: u64,
    wait: u64,
    refresh: u64,
    paint: u64,
    pump: u64,
    seek: u64,
    read: u64,
    write: u64,
    alloc: u64,
    resize: u64,
    free: u64,
}
const GRAPH85: Layout = Layout {
    format: 0x41c520,
    ram: 0x42fb10,
    init: 0x4aac20,
    start: 0x4a94a0,
    key: 0x42fba0,
    queue: 0x5cdbc8,
    frame: 0x5d8280,
    wait: 0x40e610,
    refresh: 0x40ad30,
    paint: 0x40ade0,
    pump: 0x40ae30,
    seek: 0x555055,
    read: 0x554e17,
    write: 0x55512d,
    alloc: 0x553b98,
    resize: 0x553c24,
    free: 0x553b50,
};
const FX9860: Layout = Layout {
    format: 0x41c640,
    ram: 0x42fc10,
    init: 0x4aaee0,
    start: 0x4a9740,
    key: 0x42fca0,
    queue: 0x5cf1c8,
    frame: 0x5d9880,
    wait: 0x40e6a0,
    refresh: 0x40ade0,
    paint: 0x40ae90,
    pump: 0x40aee0,
    seek: 0x555b65,
    read: 0x555927,
    write: 0x555c3d,
    alloc: 0x554258,
    resize: 0x5542e4,
    free: 0x554210,
};
const RETURN: u64 = 0x700000;
pub struct Machine {
    cpu: Unicorn<'static, ()>,
    layout: Layout,
    image: Vec<u8>,
    flash: Vec<u8>,
    pos: usize,
    heap: std::collections::BTreeMap<u32, u32>,
}
pub fn identify(image: &[u8]) -> Option<&'static str> {
    match format!("{:x}", Sha256::digest(image)).as_str() {
        "dd3f66b4c96467afc3f13f763d958a1b4b80954a15f78bd9f20af6ff66969ba5" => Some("graph85"),
        "7618cb68ff194ac479965626ba94f81a5f6ab3370f53b1765bb0a46997fa9e0d" => Some("9860"),
        _ => None,
    }
}
impl Machine {
    pub fn boot(image: &[u8]) -> Result<Self, Error> {
        let l = match identify(image) {
            Some("graph85") => GRAPH85,
            Some("9860") => FX9860,
            _ => return Err(Error::UnknownImage),
        };
        let mut cpu = Unicorn::new(Arch::X86, Mode::MODE_32)?;
        // Empty SEH chain for the guest CRT's setjmp and longjmp.
        cpu.mem_map(0, 4096, Prot::READ | Prot::WRITE)?;
        cpu.mem_write(0, &u32::MAX.to_le_bytes())?;
        cpu.mem_map(0x400000, image.len() as u64, Prot::ALL)?;
        cpu.mem_write(0x400000, image)?;
        cpu.mem_map(0x800000, 0x600000, Prot::READ | Prot::WRITE)?;
        for addr in [
            l.wait, l.refresh, l.paint, l.pump, l.seek, l.read, l.write, l.alloc, l.resize, l.free,
        ] {
            cpu.add_block_hook(addr, addr, |u, _, _| {
                let _ = u.emu_stop();
            })?;
        }
        let mut m = Self {
            cpu,
            layout: l,
            image: image.to_vec(),
            flash: vec![255; 0x400000],
            pos: 0,
            heap: Default::default(),
        };
        m.call(l.format, &[0x900000])?;
        m.call(l.ram, &[])?;
        m.call(l.init, &[])?;
        m.call(l.start, &[])?;
        Ok(m)
    }
    pub fn frame(&self) -> Result<[u8; 1024], Error> {
        let mut out = [0; 1024];
        self.cpu.mem_read(self.layout.frame, &mut out)?;
        Ok(out)
    }
    pub fn press(&mut self, column: u8, row: u8) -> Result<(), Error> {
        if !matches!(
            (column, row),
            (1, 1) | (3..=7, 2..=4) | (4..=7, 5) | (2..=7, 6..=10)
        ) {
            return Err(Error::InvalidKey);
        }
        let ctx = self.cpu.context_init()?;
        self.call(self.layout.key, &[column as u32, row as u32, 0, 0])?;
        self.cpu.context_restore(&ctx)?;
        self.execute(self.layout.wait, true)
    }
    pub fn idle(&mut self) -> Result<(), Error> {
        let sp = self.cpu.reg_read(ESP)?;
        let pc = self.word(sp)? as u64;
        self.cpu.reg_write(ESP, sp + 4)?;
        self.execute(pc, true)
    }
    pub fn reset(&mut self) -> Result<(), Error> {
        *self = Self::boot(&self.image.clone())?;
        Ok(())
    }
    fn word(&self, addr: u64) -> Result<u32, Error> {
        let mut v = [0; 4];
        self.cpu.mem_read(addr, &mut v)?;
        Ok(u32::from_le_bytes(v))
    }
    fn call(&mut self, entry: u64, args: &[u32]) -> Result<(), Error> {
        let sp = if entry == self.layout.key {
            0xcff000
        } else {
            0xdff000
        };
        for (i, value) in std::iter::once(RETURN as u32)
            .chain(args.iter().copied())
            .enumerate()
        {
            self.cpu
                .mem_write(sp + 4 * i as u64, &value.to_le_bytes())?;
        }
        self.cpu.reg_write(ESP, sp)?;
        self.execute(entry, entry == self.layout.start)
    }
    fn allocate(&mut self, size: u32) -> Result<u32, Error> {
        let mut ptr = 0x800000;
        for (&addr, &len) in &self.heap {
            if addr - ptr >= size.max(1) {
                break;
            }
            ptr = addr + len;
        }
        if size.max(1) > 0xb00000 - ptr {
            return Err(Error::OutOfMemory);
        }
        self.heap.insert(ptr, size.max(1).next_multiple_of(16));
        Ok(ptr)
    }
    fn execute(&mut self, mut pc: u64, interactive: bool) -> Result<(), Error> {
        let l = self.layout;
        for _ in 0..10000 {
            self.cpu.emu_start(pc, RETURN, 0, 100_000_000)?;
            pc = self.cpu.reg_read(EIP)?;
            if pc == RETURN && !interactive {
                return Ok(());
            }
            let sp = self.cpu.reg_read(ESP)?;
            let result = if pc == l.wait {
                if interactive && self.word(l.queue)? == 0 {
                    return Ok(());
                }
                0
            } else if pc == l.alloc {
                self.allocate(self.word(sp + 4)?)?
            } else if pc == l.free {
                self.heap.remove(&self.word(sp + 4)?);
                0
            } else if pc == l.resize {
                let ptr = self.word(sp + 4)?;
                let size = self.word(sp + 8)?;
                if ptr == 0 {
                    self.allocate(size)?
                } else {
                    let old = self.heap.remove(&ptr).ok_or(Error::OutOfMemory)?;
                    if size == 0 {
                        0
                    } else {
                        let data = self
                            .cpu
                            .mem_read_as_vec(ptr as u64, old.min(size) as usize)?;
                        let dest = self.allocate(size)?;
                        self.cpu.mem_write(dest as u64, &data)?;
                        dest
                    }
                }
            } else if pc == l.seek {
                let offset = self.word(sp + 8)?;
                if self.word(sp + 12)? != 0 || offset as usize > self.flash.len() {
                    return Err(Error::Storage);
                }
                self.pos = offset as usize;
                offset
            } else if pc == l.read || pc == l.write {
                let addr = self.word(sp + 8)? as u64;
                let n = self.word(sp + 12)?;
                let end = self.pos.checked_add(n as usize).ok_or(Error::Storage)?;
                let data = self.flash.get_mut(self.pos..end).ok_or(Error::Storage)?;
                if pc == l.read {
                    self.cpu.mem_write(addr, data)?
                } else {
                    self.cpu.mem_read(addr, data)?
                }
                self.pos = end;
                n
            } else if [l.refresh, l.paint, l.pump].contains(&pc) {
                0
            } else {
                return Err(Error::UnexpectedStop(pc));
            };
            pc = self.word(sp)? as u64;
            self.cpu.reg_write(EAX, result as u64)?;
            self.cpu.reg_write(ESP, sp + 4)?;
        }
        Err(Error::Timeout)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unknown() {
        assert!(matches!(Machine::boot(&[]), Err(Error::UnknownImage)));
    }
    #[test]
    fn graph() {
        for file in ["graph85.guest", "9860.guest"] {
            let bytes = std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../roms/mono")
                    .join(file),
            )
            .unwrap();
            let mut m = Machine::boot(&bytes).unwrap();
            assert!(matches!(m.press(0, 0), Err(Error::InvalidKey)));
            // Reset, MENU, 5 (GRAPH), X, EXE, F6 (DRAW).
            for (x, y, hash) in [
                (
                    0,
                    0,
                    "27bd56027654bd7d698dc761b4996ce7b43b4a62b26a85a09e8c4ab39699908a",
                ),
                (
                    4,
                    9,
                    "e93b627753fc1104e20cf63d43ed00fb29cc27c63456db6f7e16e6d4d6aef665",
                ),
                (
                    6,
                    4,
                    "60c175ca80cb5779eef6eae61ea5233bb8e36e23658b849dfda360016ba3da2b",
                ),
                (
                    7,
                    7,
                    "b189bdf1878d9ce1c68bb94a95f7bd1bd3e9ed52555e61143bfc7a4207d3afee",
                ),
                (
                    3,
                    2,
                    "a429b2b052e461a0d2dddcd6b508c8e2f3b80aea9a1086f89db69fbd9dd336c4",
                ),
                (
                    2,
                    10,
                    "447758edcaadda5edb51ca2796c09e03565a7bffa8919fb9c8dd6d6a8536c936",
                ),
            ] {
                if x != 0 {
                    m.press(x, y).unwrap();
                }
                assert_eq!(
                    format!("{:x}", Sha256::digest(m.frame().unwrap())),
                    hash,
                    "{file} {x} {y}"
                );
            }
            // Fresh RUN-MAT session, 2 + 2 EXE.
            let mut m = Machine::boot(&bytes).unwrap();
            for (x, y) in [(4, 9), (7, 3), (6, 3), (4, 3), (6, 3), (3, 2)] {
                m.press(x, y).unwrap();
            }
            assert_eq!(
                format!("{:x}", Sha256::digest(m.frame().unwrap())),
                "8017fb4d5b0a853d3e213b9ca83d66e7816bafc65a9cab4eb2cc9fdf00c6ffb8"
            );
        }
    }
}
