//! fx-570EX / fx-991EX face geometry and key codes.
//!
//! Coordinate system: pixels of the original 644x1250 face bitmap
//! (`classwiz_p2.dll` RT_BITMAP 103), origin at the top-left, x to the
//! right, y downwards. All rectangles are `[x, y, width, height]` in
//! those pixels. See `README.md` for the static evidence, the field
//! layout of the original table, and the remaining ambiguities.
//!
//! Key codes: the original host represents a key as a pair of bytes
//! `(a, b)` (see `README.md`). [`Key::code`] packs them as
//! `(a << 8) | b`, where `a` is the byte the host writes to guest data
//! address `0x48E01` and `b` the byte written to `0x48E02`. Use
//! [`pack`] / [`split`] instead of open-coding the shifts.

/// Face width in face pixels.
pub const WIDTH: f32 = 644.0;
/// Face height in face pixels.
pub const HEIGHT: f32 = 1250.0;

/// LCD content rectangle `[x, y, w, h]` in face pixels: origin
/// `(130, 256)` is the DLL's `GetDisplayPosition`; the size is the
/// 192x64 LCD at 2 face pixels per LCD pixel.
pub const LCD: [f32; 4] = [130.0, 256.0, 384.0, 128.0];

/// One face key: original label (KeyLog string without its brackets),
/// hit rectangle `[x, y, w, h]` in face pixels, packed `(a, b)` code.
pub struct Key {
    pub label: &'static str,
    pub rect: [f32; 4],
    pub code: u16,
}

/// Pack the host's `(a, b)` byte pair. `a` goes to guest `0x48E01`,
/// `b` to `0x48E02`.
pub const fn pack(a: u8, b: u8) -> u16 {
    ((a as u16) << 8) | b as u16
}

/// Inverse of [`pack`]: returns `(a, b)`.
pub const fn split(code: u16) -> (u8, u8) {
    ((code >> 8) as u8, (code & 0xff) as u8)
}

/// The 50 keys, in the original table's index order
/// (`GetKeyCount` = 50, `GetKeyInfo(index)`).
pub const KEYS: &[Key] = &[
    Key {
        label: "SHIFT",
        rect: [99.0, 479.0, 49.0, 49.0],
        code: pack(128, 1),
    },
    Key {
        label: "ALPHA",
        rect: [169.0, 479.0, 49.0, 49.0],
        code: pack(128, 2),
    },
    Key {
        label: "MENU",
        rect: [427.0, 479.0, 49.0, 49.0],
        code: pack(128, 16),
    },
    Key {
        label: "ON",
        rect: [496.0, 479.0, 49.0, 49.0],
        code: pack(0, 0),
    },
    Key {
        label: "Up",
        rect: [298.0, 478.0, 49.0, 49.0],
        code: pack(128, 4),
    },
    Key {
        label: "Down",
        rect: [298.0, 546.0, 49.0, 49.0],
        code: pack(64, 8),
    },
    Key {
        label: "Left",
        rect: [236.0, 512.0, 49.0, 49.0],
        code: pack(64, 4),
    },
    Key {
        label: "Right",
        rect: [360.0, 512.0, 49.0, 49.0],
        code: pack(128, 8),
    },
    Key {
        label: "OPTN",
        rect: [94.0, 575.0, 68.0, 40.0],
        code: pack(64, 1),
    },
    Key {
        label: "CALC",
        rect: [172.0, 575.0, 68.0, 40.0],
        code: pack(64, 2),
    },
    Key {
        label: "Integral",
        rect: [406.0, 575.0, 68.0, 40.0],
        code: pack(64, 16),
    },
    Key {
        label: "x",
        rect: [484.0, 575.0, 68.0, 40.0],
        code: pack(64, 32),
    },
    Key {
        label: "d/c",
        rect: [94.0, 640.0, 68.0, 40.0],
        code: pack(32, 1),
    },
    Key {
        label: "Square Root",
        rect: [172.0, 640.0, 68.0, 40.0],
        code: pack(32, 2),
    },
    Key {
        label: "x^2",
        rect: [250.0, 640.0, 68.0, 40.0],
        code: pack(32, 4),
    },
    Key {
        label: "^",
        rect: [329.0, 640.0, 68.0, 40.0],
        code: pack(32, 8),
    },
    Key {
        label: "log(a,b)",
        rect: [406.0, 640.0, 68.0, 40.0],
        code: pack(32, 16),
    },
    Key {
        label: "ln",
        rect: [484.0, 640.0, 68.0, 40.0],
        code: pack(32, 32),
    },
    Key {
        label: "(-)",
        rect: [94.0, 706.0, 68.0, 40.0],
        code: pack(16, 1),
    },
    Key {
        label: "''\"",
        rect: [172.0, 706.0, 68.0, 40.0],
        code: pack(16, 2),
    },
    Key {
        label: "x^-1",
        rect: [250.0, 706.0, 68.0, 40.0],
        code: pack(16, 4),
    },
    Key {
        label: "sin",
        rect: [329.0, 706.0, 68.0, 40.0],
        code: pack(16, 8),
    },
    Key {
        label: "cos",
        rect: [406.0, 706.0, 68.0, 40.0],
        code: pack(16, 16),
    },
    Key {
        label: "tan",
        rect: [484.0, 706.0, 68.0, 40.0],
        code: pack(16, 32),
    },
    Key {
        label: "STO",
        rect: [94.0, 772.0, 68.0, 40.0],
        code: pack(8, 1),
    },
    Key {
        label: "ENG",
        rect: [172.0, 772.0, 68.0, 40.0],
        code: pack(8, 2),
    },
    Key {
        label: "(",
        rect: [250.0, 772.0, 68.0, 40.0],
        code: pack(8, 4),
    },
    Key {
        label: ")",
        rect: [329.0, 772.0, 68.0, 40.0],
        code: pack(8, 8),
    },
    Key {
        label: "S<>D",
        rect: [406.0, 772.0, 68.0, 40.0],
        code: pack(8, 16),
    },
    Key {
        label: "M+",
        rect: [484.0, 772.0, 68.0, 40.0],
        code: pack(8, 32),
    },
    Key {
        label: "7",
        rect: [96.0, 841.0, 80.0, 56.0],
        code: pack(4, 1),
    },
    Key {
        label: "8",
        rect: [189.0, 841.0, 80.0, 56.0],
        code: pack(4, 2),
    },
    Key {
        label: "9",
        rect: [282.0, 841.0, 80.0, 56.0],
        code: pack(4, 4),
    },
    Key {
        label: "DEL",
        rect: [375.0, 841.0, 80.0, 56.0],
        code: pack(4, 8),
    },
    Key {
        label: "AC",
        rect: [468.0, 841.0, 80.0, 56.0],
        code: pack(4, 16),
    },
    Key {
        label: "4",
        rect: [96.0, 921.0, 80.0, 56.0],
        code: pack(2, 1),
    },
    Key {
        label: "5",
        rect: [189.0, 921.0, 80.0, 56.0],
        code: pack(2, 2),
    },
    Key {
        label: "6",
        rect: [282.0, 921.0, 80.0, 56.0],
        code: pack(2, 4),
    },
    Key {
        label: "*",
        rect: [375.0, 921.0, 80.0, 56.0],
        code: pack(2, 8),
    },
    Key {
        label: "/",
        rect: [468.0, 921.0, 80.0, 56.0],
        code: pack(2, 16),
    },
    Key {
        label: "1",
        rect: [96.0, 1001.0, 80.0, 56.0],
        code: pack(1, 1),
    },
    Key {
        label: "2",
        rect: [189.0, 1001.0, 80.0, 56.0],
        code: pack(1, 2),
    },
    Key {
        label: "3",
        rect: [282.0, 1001.0, 80.0, 56.0],
        code: pack(1, 4),
    },
    Key {
        label: "+",
        rect: [375.0, 1001.0, 80.0, 56.0],
        code: pack(1, 8),
    },
    Key {
        label: "-",
        rect: [468.0, 1001.0, 80.0, 56.0],
        code: pack(1, 16),
    },
    Key {
        label: "0",
        rect: [96.0, 1081.0, 80.0, 56.0],
        code: pack(16, 64),
    },
    Key {
        label: ".",
        rect: [189.0, 1081.0, 80.0, 56.0],
        code: pack(8, 64),
    },
    Key {
        label: "*10^x",
        rect: [282.0, 1081.0, 80.0, 56.0],
        code: pack(4, 64),
    },
    Key {
        label: "Ans",
        rect: [375.0, 1081.0, 80.0, 56.0],
        code: pack(2, 64),
    },
    Key {
        label: "=",
        rect: [468.0, 1081.0, 80.0, 56.0],
        code: pack(1, 64),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn by_label(label: &str) -> &Key {
        KEYS.iter().find(|k| k.label == label).expect(label)
    }

    #[test]
    fn face_and_lcd() {
        assert_eq!([WIDTH, HEIGHT], [644.0, 1250.0]);
        // GetDisplayPosition origin; 192x64 LCD at 2 face px per LCD px.
        assert_eq!(LCD, [130.0, 256.0, 384.0, 128.0]);
        assert!(LCD[0] + LCD[2] <= WIDTH && LCD[1] + LCD[3] <= HEIGHT);
    }

    #[test]
    fn fifty_unique_keys() {
        assert_eq!(KEYS.len(), 50);
        for (i, a) in KEYS.iter().enumerate() {
            assert!(!a.label.is_empty());
            for b in &KEYS[i + 1..] {
                assert_ne!(a.code, b.code, "{} vs {}", a.label, b.label);
            }
        }
    }

    #[test]
    fn rects_inside_and_disjoint() {
        for k in KEYS {
            let [x, y, w, h] = k.rect;
            assert!(w > 0.0 && h > 0.0, "{}", k.label);
            assert!(
                x >= 0.0 && y >= 0.0 && x + w <= WIDTH && y + h <= HEIGHT,
                "{}",
                k.label
            );
        }
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                let overlap = a.rect[0] < b.rect[0] + b.rect[2]
                    && b.rect[0] < a.rect[0] + a.rect[2]
                    && a.rect[1] < b.rect[1] + b.rect[3]
                    && b.rect[1] < a.rect[1] + a.rect[3];
                assert!(!overlap, "{} overlaps {}", a.label, b.label);
            }
        }
    }

    #[test]
    fn verified_codes() {
        // Pair (a, b) as written to guest data 0x48E01 / 0x48E02.
        assert_eq!(split(by_label("ON").code), (0, 0)); // IsOnKeyCode
        assert_eq!(split(by_label("AC").code), (4, 16)); // IsAcKeyCode
        assert_eq!(split(by_label("SHIFT").code), (128, 1));
        assert_eq!(split(by_label("7").code), (4, 1));
        assert_eq!(split(by_label("=").code), (1, 64));
        assert_eq!(split(by_label("x").code), (64, 32));
        for k in KEYS {
            let (a, b) = split(k.code);
            assert_eq!(pack(a, b), k.code);
            assert!(a == 0 || a.is_power_of_two(), "{}", k.label);
            assert!(b == 0 || b.is_power_of_two(), "{}", k.label);
        }
    }

    #[test]
    fn spot_rects() {
        assert_eq!(by_label("SHIFT").rect, [99.0, 479.0, 49.0, 49.0]);
        assert_eq!(by_label("ON").rect, [496.0, 479.0, 49.0, 49.0]);
        assert_eq!(by_label("7").rect, [96.0, 841.0, 80.0, 56.0]);
        assert_eq!(by_label("AC").rect, [468.0, 841.0, 80.0, 56.0]);
        assert_eq!(by_label("=").rect, [468.0, 1081.0, 80.0, 56.0]);
    }
}

pub mod cw;
pub mod es;
pub mod regional_x;
