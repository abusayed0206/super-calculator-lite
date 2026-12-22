/// Visible LCD glass, row-major RGB565.
pub struct Panel {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u16>,
    command: u16,
    address: usize,
    params: usize,
    bounds: [u16; 4],
    x: u16,
    y: u16,
}

impl Panel {
    pub(crate) fn new(mono: bool) -> Self {
        let (width, height) = if mono { (160, 240) } else { (320, 528) };
        Self {
            width,
            height,
            pixels: vec![0xffff; width * height],
            command: 0,
            address: 0,
            params: 0,
            bounds: [40, 359, 0, 527],
            x: 40,
            y: 0,
        }
    }
    pub(crate) fn write(&mut self, data: bool, v: u16) {
        if self.width == 160 {
            if !data {
                self.address = (self.address >> 8) | ((v as usize & 255) << 8);
            } else {
                let x = self.address % 30;
                let y = self.address / 30;
                if x >= 10 && y < 240 {
                    let i = y * 160 + (x - 10) * 8;
                    for j in 0..8 {
                        self.pixels[i + j] = if v & (128 >> j) != 0 { 0 } else { 0xffff };
                    }
                }
                self.address = self.address.wrapping_add(1);
            }
            return;
        }
        if !data {
            self.command = v;
            self.params = 0;
            if v == 0x2c {
                self.x = self.bounds[0];
                self.y = self.bounds[2];
            }
        } else if matches!(self.command, 0x2a | 0x2b) && self.params < 4 {
            let i = 2 * (self.command - 0x2a) as usize + self.params / 2;
            self.bounds[i] = (self.bounds[i] << 8) | (v & 255);
            self.params += 1;
        } else if self.command == 0x2c {
            if (40..360).contains(&self.x) && self.y < 528 {
                self.pixels[self.y as usize * 320 + self.x as usize - 40] = v;
            }
            if self.x >= self.bounds[1] {
                self.x = self.bounds[0];
                self.y = if self.y >= self.bounds[3] {
                    self.bounds[2]
                } else {
                    self.y + 1
                };
            } else {
                self.x += 1;
            }
        }
    }
}

state::state!(Panel {
    pixels, command, address, params, bounds, x, y,
} skip { width, height });
