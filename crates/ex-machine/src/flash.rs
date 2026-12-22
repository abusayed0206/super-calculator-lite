//! fx-5800P program flash with its AMD-style command set, following CasioEmuMsvc (GPL-3.0).

pub const SIZE: usize = 0x80000;

#[derive(Default)]
pub struct Flash {
    data: Vec<u8>,
    /// Commands seen so far in the current unlock sequence.
    unlock: u8,
    status: bool,
}

impl Flash {
    pub fn new(data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
            unlock: 0,
            status: false,
        }
    }

    pub fn code(&self, addr: u32) -> u8 {
        self.data[addr as usize % SIZE]
    }

    pub fn read(&mut self, addr: u32) -> u8 {
        // The first read after an erase polls DQ7, which reports completion.
        if std::mem::take(&mut self.status) {
            return 0x80;
        }
        self.code(addr)
    }

    pub fn write(&mut self, addr: u32, value: u8) {
        let offset = addr as usize % SIZE;
        self.unlock = match (self.unlock, offset, value) {
            (3, ..) => {
                // Programming only clears bits; an erase sets them.
                self.data[offset] &= value;
                0
            }
            (0, 0xaaa, 0xaa) => 1,
            (1, 0x555, 0x55) => 2,
            (2, 0xaaa, 0xa0) => 3,
            (2, 0xaaa, 0x80) => 4,
            (4, 0xaaa, 0xaa) => 5,
            (5, 0x555, 0x55) => 6,
            (6, _, 0x30) => {
                // shortcut: only the sectors the guest erases are known, extend with a chip ID
                let len = match offset {
                    0 => 0x8000,
                    0x20000 | 0x30000 => 0x10000,
                    _ => 0,
                };
                self.data[offset..offset + len].fill(0xff);
                self.status = true;
                0
            }
            _ => 0,
        };
    }
}

state::state!(Flash { data, unlock, status });

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_erases_through_unlock_sequences() {
        let mut flash = Flash::new(&[0xff; SIZE]);
        flash.write(0xa0000, 0x12);
        assert_eq!(flash.read(0xa0000), 0xff);
        for (a, v) in [
            (0x80aaa, 0xaa),
            (0x80555, 0x55),
            (0x80aaa, 0xa0),
            (0xa0000, 0x12),
        ] {
            flash.write(a, v);
        }
        assert_eq!(flash.read(0xa0000), 0x12);
        for (a, v) in [
            (0x80aaa, 0xaa),
            (0x80555, 0x55),
            (0x80aaa, 0x80),
            (0x80aaa, 0xaa),
            (0x80555, 0x55),
            (0xa0000, 0x30),
        ] {
            flash.write(a, v);
        }
        assert_eq!(flash.read(0xa0000), 0x80);
        assert_eq!(flash.read(0xa0000), 0xff);
    }
}
