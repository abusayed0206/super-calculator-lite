use super::{Key, KEYS};
pub const SIZE: [f32; 2] = [410., 810.];
pub const LCD: [f32; 4] = [61., 127., 288., 107.];
pub static PANEL: std::sync::LazyLock<[Key; 50]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let (x, y, w, h) = match i {
            0..=3 => (
                [44, 100, 262, 317][i],
                [290, 298, 298, 290][i],
                [49, 48, 48, 49][i],
                [39, 38, 38, 39][i],
            ),
            4 => (188, 289, 34, 30),
            5 => (188, 351, 34, 30),
            6 => (155, 319, 33, 32),
            7 => (222, 319, 33, 32),
            8..=11 => ([40, 94, 268, 322][i - 8], 359, 48, 31),
            12..=29 => (46 + 54 * ((i - 12) % 6), 406 + 46 * ((i - 12) / 6), 48, 31),
            _ => (46 + 65 * ((i - 30) % 5), 544 + 57 * ((i - 30) / 5), 58, 41),
        };
        Key {
            label: match i {
                2 => "MODE",
                8..=29 => [
                    "CALC",
                    "Integral",
                    "x^-1",
                    "log(a,b)",
                    "d/c",
                    "Square Root",
                    "x^2",
                    "^",
                    "log",
                    "ln",
                    "(-)",
                    "DMS",
                    "hyp",
                    "sin",
                    "cos",
                    "tan",
                    "RCL",
                    "ENG",
                    "(",
                    ")",
                    "S<>D",
                    "M+",
                ][i - 8],
                _ => KEYS[i].label,
            },
            code: KEYS[i].code,
            rect: [x as f32, y as f32, w as f32, h as f32],
        }
    })
});
