//! Pictures of a calculator display, reduced to ink and paper.

pub const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/verify");

#[derive(PartialEq)]
pub struct Screen {
    w: usize,
    h: usize,
    ink: Vec<bool>,
}

impl Screen {
    pub fn new([w, h]: [usize; 2], lcd: &[u8]) -> Self {
        let ink = if lcd.len() == w * h * 4 {
            // The most common color is the paper.
            let mut counts = std::collections::HashMap::new();
            for pixel in lcd.chunks(4) {
                *counts.entry(pixel).or_insert(0) += 1;
            }
            let paper = counts
                .into_iter()
                .max_by_key(|c| c.1)
                .map_or(&[][..], |c| c.0);
            lcd.chunks(4).map(|p| p != paper).collect()
        } else {
            lcd.iter().map(|&p| p != 0).collect()
        };
        Self { w, h, ink }
    }

    fn at(&self, x: usize, y: usize) -> bool {
        self.ink.get(y * self.w + x).copied().unwrap_or(false)
    }

    fn crop(&self, [x0, y0, x1, y1]: [usize; 4]) -> Self {
        Self {
            w: x1 - x0,
            h: y1 - y0,
            ink: (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| self.at(x, y)))
                .collect(),
        }
    }

    fn window(&self, part: [f32; 4]) -> Self {
        let side = |size: usize, f: f32| (size as f32 * f).round() as usize;
        self.crop([
            side(self.w, part[0]),
            side(self.h, part[1]),
            side(self.w, part[2]),
            side(self.h, part[3]),
        ])
    }

    /// The lowest right-aligned group of dots, which is where every model puts its answer.
    pub fn answer(&self, window: [f32; 4]) -> Option<Self> {
        let s = self.window(window);
        let row = |y: usize| (s.w * 17 / 20..s.w).any(|x| s.at(x, y));
        let bottom = (0..s.h).rev().find(|&y| row(y))?;
        // A fraction bar has a blank row on each side.
        let gap = (s.h / 60).max(2);
        let mut top = bottom;
        while let Some(y) = (top.saturating_sub(gap)..top).find(|&y| row(y)) {
            top = y;
        }
        let column = |x: usize| (top..=bottom).any(|y| s.at(x, y));
        let right = (0..s.w).rev().find(|&x| column(x))?;
        let mut left = right;
        while let Some(x) = (left.saturating_sub(s.w / 10)..left).find(|&x| column(x)) {
            left = x;
        }
        Some(s.crop([left, top, right + 1, bottom + 1]))
    }

    /// Whether the dots away from the axes mirror each other left to right.
    pub fn is_mirrored(&self, window: [f32; 4]) -> Result<(), String> {
        let s = self.window(window);
        let column = |x: usize| (0..s.h).filter(|&y| s.at(x, y)).count();
        let row = |y: usize| (0..s.w).filter(|&x| s.at(x, y)).count();
        let axis = (0..s.w).max_by_key(|&x| column(x)).unwrap();
        let ground = (0..s.h).max_by_key(|&y| row(y)).unwrap();
        if column(axis) < s.h / 2 || row(ground) < s.w / 2 {
            return Err("no axes on the plot".into());
        }
        let margin = s.h / 16;
        let (mut dots, mut pairs) = (0, 0);
        for y in 0..ground.saturating_sub(margin) {
            for x in (0..s.w).filter(|x| x.abs_diff(axis) > margin && s.at(*x, y)) {
                dots += 1;
                let mirror = (2 * axis).wrapping_sub(x);
                pairs += usize::from((0..7).any(|d| s.at((mirror + d).wrapping_sub(3), y)));
            }
        }
        if dots < s.h / 2 || pairs * 10 < dots * 8 {
            return Err(format!("{pairs} of {dots} dots mirrored"));
        }
        Ok(())
    }

    pub fn save(&self, name: &str) {
        let pixels: Vec<u8> = self.ink.iter().map(|&i| if i { 0 } else { 255 }).collect();
        if cfg!(web) {
            return;
        }
        std::fs::create_dir_all(FOLDER).unwrap();
        let name = name.replace(['/', ' '], "_");
        image::GrayImage::from_raw(self.w as u32, self.h as u32, pixels)
            .expect("one byte per dot")
            .save(format!("{FOLDER}/{name}.png"))
            .unwrap();
    }
}

/// Save a ClassPad display in its own colors.
pub fn save_picture(name: &str, lcd: &[u8]) {
    if cfg!(web) {
        return;
    }
    std::fs::create_dir_all(FOLDER).unwrap();
    let path = format!("{FOLDER}/{name}.png");
    if lcd.len() == 160 * 240 {
        image::GrayImage::from_raw(160, 240, lcd.iter().map(|p| 255 - p).collect())
            .expect("one byte per dot")
            .save(path)
            .unwrap();
    } else {
        image::RgbaImage::from_raw(320, 528, lcd.to_vec())
            .expect("four bytes per dot")
            .save(path)
            .unwrap();
    }
}

#[test]
fn answers_and_mirrors_are_found() {
    let mut lcd = vec![0; 40 * 20];
    for (x, y) in [(2, 3), (36, 12), (36, 14), (38, 13)] {
        lcd[y * 40 + x] = 255;
    }
    let screen = Screen::new([40, 20], &lcd);
    let answer = screen.answer([0., 0., 1., 1.]).unwrap();
    assert_eq!((answer.w, answer.h), (3, 3));
    assert!(screen.is_mirrored([0., 0., 1., 1.]).is_err());
}
