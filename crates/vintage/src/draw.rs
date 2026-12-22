//! Draws display cells as slanted segments, so no vendor artwork is needed.

use crate::{ANNUNCIATOR, POINT, TAIL, UPPER};

pub const SCALE: usize = 2;

/// Start and end of a stroke inside a digit cell of size one.
type Stroke = [f32; 4];

const LED: [Stroke; 7] = [
    [0.33, 0.09, 0.86, 0.09],
    [0.88, 0.12, 0.81, 0.40],
    [0.79, 0.50, 0.71, 0.77],
    [0.15, 0.80, 0.66, 0.80],
    [0.20, 0.50, 0.12, 0.77],
    [0.29, 0.12, 0.22, 0.40],
    [0.26, 0.45, 0.74, 0.45],
];
const VOYAGER: [Stroke; 7] = [
    [0.17, 0.09, 0.50, 0.09],
    [0.56, 0.11, 0.52, 0.36],
    [0.54, 0.47, 0.49, 0.75],
    [0.11, 0.77, 0.46, 0.77],
    [0.12, 0.47, 0.08, 0.74],
    [0.15, 0.12, 0.11, 0.36],
    [0.17, 0.41, 0.49, 0.41],
];
const HP41: [Stroke; 14] = [
    [0.16, 0.065, 0.65, 0.065],
    [0.68, 0.09, 0.64, 0.40],
    [0.65, 0.50, 0.61, 0.81],
    [0.08, 0.83, 0.59, 0.83],
    [0.09, 0.50, 0.06, 0.80],
    [0.13, 0.10, 0.10, 0.40],
    [0.15, 0.45, 0.30, 0.45],
    [0.41, 0.45, 0.58, 0.45],
    [0.39, 0.17, 0.35, 0.38],
    [0.34, 0.48, 0.30, 0.74],
    [0.60, 0.13, 0.43, 0.36],
    [0.19, 0.13, 0.29, 0.35],
    [0.42, 0.52, 0.55, 0.78],
    [0.28, 0.52, 0.12, 0.78],
];

const HP41_MARKS: [(&str, usize, usize); 12] = [
    ("BAT", 20, 37),
    ("USER", 44, 37),
    ("G", 74, 37),
    ("RAD", 80, 37),
    ("SHIFT", 104, 37),
    ("0", 140, 37),
    ("1", 146, 37),
    ("2", 152, 37),
    ("3", 158, 37),
    ("4", 164, 37),
    ("PRGM", 176, 37),
    ("ALPHA", 206, 37),
];
const VOYAGER_MARKS: [(&str, usize, usize); 11] = [
    ("", 0, 0),
    ("*", 13, 42),
    ("USER", 45, 42),
    ("f", 88, 42),
    ("g", 105, 44),
    ("BEGIN", 124, 42),
    ("G", 181, 42),
    ("RAD", 187, 42),
    ("D.MY", 211, 42),
    ("C", 244, 42),
    ("PRGM", 271, 42),
];
/// Five by seven letters for the annunciators, one row per number.
const FONT: &[(char, [u8; 7])] = &[
    ('*', [0, 4, 21, 14, 21, 4, 0]),
    ('0', [14, 17, 17, 17, 17, 17, 14]),
    ('1', [4, 12, 4, 4, 4, 4, 14]),
    ('2', [14, 17, 1, 2, 4, 8, 31]),
    ('3', [14, 17, 1, 6, 1, 17, 14]),
    ('4', [2, 6, 10, 18, 31, 2, 2]),
    ('A', [4, 10, 17, 17, 31, 17, 17]),
    ('B', [30, 17, 17, 30, 17, 17, 30]),
    ('C', [14, 17, 16, 16, 16, 17, 14]),
    ('D', [30, 17, 17, 17, 17, 17, 30]),
    ('E', [31, 16, 16, 30, 16, 16, 31]),
    ('F', [31, 16, 16, 30, 16, 16, 16]),
    ('G', [14, 17, 16, 19, 17, 17, 14]),
    ('H', [17, 17, 17, 31, 17, 17, 17]),
    ('I', [14, 4, 4, 4, 4, 4, 14]),
    ('L', [16, 16, 16, 16, 16, 16, 31]),
    ('M', [17, 27, 21, 21, 17, 17, 17]),
    ('N', [17, 25, 21, 19, 17, 17, 17]),
    ('P', [30, 17, 17, 30, 16, 16, 16]),
    ('R', [30, 17, 17, 30, 20, 18, 17]),
    ('S', [14, 17, 16, 14, 1, 17, 14]),
    ('T', [31, 4, 4, 4, 4, 4, 4]),
    ('U', [17, 17, 17, 17, 17, 17, 14]),
    ('Y', [17, 17, 10, 4, 4, 4, 4]),
    ('f', [6, 8, 8, 28, 8, 8, 8]),
    ('g', [0, 15, 17, 17, 15, 1, 14]),
];

struct Canvas {
    size: [usize; 2],
    pixels: Vec<u8>,
    ink: [u8; 3],
}

impl Canvas {
    fn blend(&mut self, x: usize, y: usize, cover: f32) {
        if x < self.size[0] && y < self.size[1] && cover > 0.0 {
            let at = 4 * (y * self.size[0] + x);
            for (pixel, ink) in self.pixels[at..].iter_mut().zip(self.ink) {
                *pixel = (f32::from(*pixel) + (f32::from(ink) - f32::from(*pixel)) * cover) as u8;
            }
        }
    }

    /// A round-ended line with half width `r`, in pixels.
    fn line(&mut self, [x0, y0, x1, y1]: Stroke, r: f32) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = dx * dx + dy * dy;
        let edge = r + 1.0;
        for y in (y0.min(y1) - edge).max(0.0) as usize..=(y0.max(y1) + edge) as usize {
            for x in (x0.min(x1) - edge).max(0.0) as usize..=(x0.max(x1) + edge) as usize {
                let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
                let t = if length > 0.0 {
                    ((px * dx + py * dy) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let distance = (px - t * dx).hypot(py - t * dy);
                self.blend(x, y, (r + 0.5 - distance).clamp(0.0, 1.0));
            }
        }
    }

    fn word(&mut self, text: &str, mut x: usize, y: usize) {
        for c in text.chars() {
            let rows = FONT
                .iter()
                .find(|(f, _)| *f == c)
                .map_or([0, 0, 0, 0, 0, 24, 24], |(_, r)| *r);
            for (row, bits) in rows.iter().enumerate() {
                for column in (0..5).filter(|column| bits >> (4 - column) & 1 != 0) {
                    for i in 0..SCALE * SCALE {
                        let (px, py) = (
                            (x + column) * SCALE + i % SCALE,
                            (y + row) * SCALE + i / SCALE,
                        );
                        self.blend(px, py, 1.0);
                    }
                }
            }
            x += if c == '.' { 3 } else { 6 };
        }
    }
}

pub fn frame(family: &str, size: [usize; 2], digits: &[usize], cells: &[u32]) -> Vec<u8> {
    // Strokes, point, comma tail, colon dot, stroke width, background and ink.
    type Style = (&'static [Stroke], [f32; 2], Stroke, f32, [u8; 3], [u8; 3]);
    let (strokes, point, tail, width, paper, ink): Style = match family {
        "classic" => (
            &LED,
            [0.45, 0.635],
            [0.87, 0.86, 0.79, 0.94],
            0.10,
            [24, 0, 0],
            [255, 40, 30],
        ),
        "woodstock" | "spice" | "tms0500" | "tms0800" | "tms1500" => (
            &LED,
            [0.885, 0.81],
            [0.86, 0.86, 0.79, 0.94],
            0.10,
            [24, 0, 0],
            [255, 40, 30],
        ),
        "voyager" => (
            &VOYAGER,
            [0.80, 0.75],
            [0.79, 0.85, 0.70, 0.94],
            0.11,
            [165, 175, 145],
            [16, 18, 16],
        ),
        _ => (
            &HP41,
            [0.85, 0.76],
            [0.86, 0.84, 0.75, 0.94],
            0.09,
            [182, 165, 149],
            [16, 16, 16],
        ),
    };
    let mut canvas = Canvas {
        size,
        pixels: [paper[0], paper[1], paper[2], 255].repeat(size[0] * size[1]),
        ink,
    };
    let scale = SCALE as f32;
    let [count, w, h, left, top] = digits[..] else {
        return canvas.pixels;
    };
    let radius = width * w as f32 * scale / 2.0;
    for (i, &cell) in cells.iter().take(count).enumerate() {
        let place = |x: f32, y: f32| {
            [
                ((left + i * w) as f32 + x * w as f32) * scale,
                (top as f32 + y * h as f32) * scale,
            ]
        };
        let line = |[x0, y0, x1, y1]: Stroke| {
            let ([x0, y0], [x1, y1]) = (place(x0, y0), place(x1, y1));
            [x0, y0, x1, y1]
        };
        for (bit, stroke) in strokes.iter().enumerate() {
            if cell >> bit & 1 != 0 {
                canvas.line(line(*stroke), radius);
            }
        }
        let dot = |x, y| line([x, y, x, y]);
        if cell & POINT != 0 {
            canvas.line(dot(point[0], point[1]), radius * 1.25);
        }
        if cell & TAIL != 0 {
            canvas.line(line(tail), radius * 0.8);
        }
        if cell & UPPER != 0 {
            canvas.line(dot(0.91, 0.13), radius * 1.25);
        }
        if cell & ANNUNCIATOR != 0 {
            let marks: &[_] = if family == "voyager" {
                &VOYAGER_MARKS
            } else {
                &HP41_MARKS
            };
            let (text, x, y) = marks[i];
            canvas.word(text, x, y);
        }
    }
    canvas.pixels
}
