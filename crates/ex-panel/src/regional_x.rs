//! Shared physical fx-580VN X and fx-991CN X layout in the 284×597 panel sheet.
use super::{Key, KEYS};
pub const SIZE: [f32; 2] = [284., 597.];
pub const LCD: [f32; 4] = [47., 112., 192., 63.];
pub static PANEL: std::sync::LazyLock<[Key; 50]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let (x, y, w, h) = match i {
            0..=3 => ([29, 64, 193, 228][i], 222, 28, 28),
            4 => (123, 224, 40, 23),
            5 => (123, 257, 40, 23),
            6 => (100, 239, 24, 26),
            7 => (162, 239, 24, 26),
            8..=11 => ([29, 67, 181, 219][i - 8], 271, 33, 20),
            12..=29 => (29 + 38 * ((i - 12) % 6), 303 + 32 * ((i - 12) / 6), 33, 20),
            _ => (29 + 47 * ((i - 30) % 5), 404 + 40 * ((i - 30) / 5), 41, 29),
        };
        Key {
            label: KEYS[i].label,
            code: KEYS[i].code,
            rect: [x as f32, y as f32, w as f32, h as f32],
        }
    })
});
