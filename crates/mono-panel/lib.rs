//! Verified GRAPH85 and fx-9860 face geometry and key mappings.
//!
//! Coordinates are pixels of the original face bitmaps (RT_BITMAP 130):
//! origin at the top-left, x right, y down. Rectangles are `[x, y, w, h]`.
//! `(column, row)` is the pair passed to `mono_lcd::guest::Machine::press`.
//! See `README.md` for the static evidence and integration notes.

/// One face key: the original key-table label, its hit rectangle, and the
/// emulator key-grid coordinate.
pub struct Key {
    pub label: &'static str,
    pub rect: [f32; 4],
    pub column: u8,
    pub row: u8,
}

/// Pack `(column, row)` into a `u16` key code (column high byte, row low
/// byte), matching the `ex_panel::Key::code` interface used by the app.
pub const fn pack(column: u8, row: u8) -> u16 {
    ((column as u16) << 8) | row as u16
}

/// Inverse of [`pack`].
pub const fn split(code: u16) -> (u8, u8) {
    ((code >> 8) as u8, (code & 0xff) as u8)
}

pub mod graph85 {
    use super::Key;

    /// Face width in face pixels (RT_BITMAP 130, 353x705).
    pub const WIDTH: f32 = 353.0;
    /// Face height in face pixels.
    pub const HEIGHT: f32 = 705.0;
    /// LCD content rectangle `[x, y, w, h]`: `StretchBlt` dest `(44, 83,
    /// 256, 128)`, the 128x64 LCD at 2 face pixels per LCD pixel.
    pub const LCD: [f32; 4] = [44.0, 83.0, 256.0, 128.0];

    /// The 50 keys in the original hit-table order. Overlapping arrow-pad
    /// edges resolve to the earlier entry (the vendor scans first-match).
    pub const KEYS: &[Key] = &[
        Key { label: "F1", rect: [44.0, 296.0, 40.0, 20.0], column: 7, row: 10 },
        Key { label: "F2", rect: [88.0, 296.0, 40.0, 20.0], column: 6, row: 10 },
        Key { label: "F3", rect: [132.0, 296.0, 40.0, 20.0], column: 5, row: 10 },
        Key { label: "F4", rect: [176.0, 296.0, 40.0, 20.0], column: 4, row: 10 },
        Key { label: "F5", rect: [220.0, 296.0, 40.0, 20.0], column: 3, row: 10 },
        Key { label: "F6", rect: [264.0, 296.0, 40.0, 20.0], column: 2, row: 10 },
        Key { label: "SHIFT", rect: [44.0, 335.0, 40.0, 24.0], column: 7, row: 9 },
        Key { label: "OPT", rect: [88.0, 335.0, 40.0, 24.0], column: 6, row: 9 },
        Key { label: "VARS", rect: [132.0, 335.0, 40.0, 24.0], column: 5, row: 9 },
        Key { label: "MENU", rect: [176.0, 335.0, 40.0, 24.0], column: 4, row: 9 },
        Key { label: "ALPHA", rect: [44.0, 372.0, 40.0, 24.0], column: 7, row: 8 },
        Key { label: "^2", rect: [88.0, 372.0, 40.0, 24.0], column: 6, row: 8 },
        Key { label: "^", rect: [132.0, 372.0, 40.0, 24.0], column: 5, row: 8 },
        Key { label: "ESC", rect: [176.0, 372.0, 40.0, 24.0], column: 4, row: 8 },
        Key { label: "XtT", rect: [44.0, 410.0, 40.0, 23.0], column: 7, row: 7 },
        Key { label: "log", rect: [88.0, 410.0, 40.0, 23.0], column: 6, row: 7 },
        Key { label: "ln", rect: [132.0, 410.0, 40.0, 23.0], column: 5, row: 7 },
        Key { label: "sin", rect: [176.0, 410.0, 40.0, 23.0], column: 4, row: 7 },
        Key { label: "cos", rect: [220.0, 410.0, 40.0, 23.0], column: 3, row: 7 },
        Key { label: "tan", rect: [264.0, 410.0, 40.0, 23.0], column: 2, row: 7 },
        Key { label: "ab/c", rect: [44.0, 447.0, 40.0, 23.0], column: 7, row: 6 },
        Key { label: "F<>D", rect: [88.0, 447.0, 40.0, 23.0], column: 6, row: 6 },
        Key { label: "(", rect: [132.0, 447.0, 40.0, 23.0], column: 5, row: 6 },
        Key { label: ")", rect: [176.0, 447.0, 40.0, 23.0], column: 4, row: 6 },
        Key { label: ",", rect: [220.0, 447.0, 40.0, 23.0], column: 3, row: 6 },
        Key { label: "->", rect: [264.0, 447.0, 40.0, 23.0], column: 2, row: 6 },
        Key { label: "7", rect: [47.0, 490.0, 47.0, 32.0], column: 7, row: 5 },
        Key { label: "8", rect: [99.0, 490.0, 47.0, 32.0], column: 6, row: 5 },
        Key { label: "9", rect: [151.0, 490.0, 47.0, 32.0], column: 5, row: 5 },
        Key { label: "DEL", rect: [203.0, 490.0, 47.0, 32.0], column: 4, row: 5 },
        Key { label: "AC", rect: [255.0, 490.0, 47.0, 32.0], column: 1, row: 1 },
        Key { label: "4", rect: [47.0, 534.0, 47.0, 32.0], column: 7, row: 4 },
        Key { label: "5", rect: [99.0, 534.0, 47.0, 32.0], column: 6, row: 4 },
        Key { label: "6", rect: [151.0, 534.0, 47.0, 32.0], column: 5, row: 4 },
        Key { label: "*", rect: [203.0, 534.0, 47.0, 32.0], column: 4, row: 4 },
        Key { label: "/", rect: [255.0, 534.0, 47.0, 32.0], column: 3, row: 4 },
        Key { label: "1", rect: [47.0, 578.0, 47.0, 32.0], column: 7, row: 3 },
        Key { label: "2", rect: [99.0, 578.0, 47.0, 32.0], column: 6, row: 3 },
        Key { label: "3", rect: [151.0, 578.0, 47.0, 32.0], column: 5, row: 3 },
        Key { label: "+", rect: [203.0, 578.0, 47.0, 32.0], column: 4, row: 3 },
        Key { label: "-", rect: [255.0, 578.0, 47.0, 32.0], column: 3, row: 3 },
        Key { label: "0", rect: [47.0, 622.0, 47.0, 32.0], column: 7, row: 2 },
        Key { label: ".", rect: [99.0, 622.0, 47.0, 32.0], column: 6, row: 2 },
        Key { label: "EXP", rect: [151.0, 622.0, 47.0, 32.0], column: 5, row: 2 },
        Key { label: "(-)", rect: [203.0, 622.0, 47.0, 32.0], column: 4, row: 2 },
        Key { label: "EXE", rect: [255.0, 622.0, 47.0, 32.0], column: 3, row: 2 },
        Key { label: "UP", rect: [250.0, 320.0, 30.0, 38.0], column: 2, row: 9 },
        Key { label: "LEFT", rect: [221.0, 320.0, 30.0, 76.0], column: 3, row: 9 },
        Key { label: "RIGHT", rect: [279.0, 320.0, 30.0, 76.0], column: 2, row: 8 },
        Key { label: "DOWN", rect: [250.0, 357.0, 30.0, 39.0], column: 3, row: 8 },
    ];
}

pub mod fx9860 {
    use super::Key;

    /// Face width in face pixels (RT_BITMAP 130, 351x700).
    pub const WIDTH: f32 = 351.0;
    /// Face height in face pixels.
    pub const HEIGHT: f32 = 700.0;
    /// LCD content rectangle `[x, y, w, h]`: `StretchBlt` dest `(44, 83,
    /// 256, 128)`, the 128x64 LCD at 2 face pixels per LCD pixel.
    pub const LCD: [f32; 4] = [44.0, 83.0, 256.0, 128.0];

    /// The 50 keys in the original hit-table order. Overlapping arrow-pad
    /// edges resolve to the earlier entry (the vendor scans first-match).
    pub const KEYS: &[Key] = &[
        Key { label: "F1", rect: [44.0, 293.0, 40.0, 23.0], column: 7, row: 10 },
        Key { label: "F2", rect: [88.0, 293.0, 40.0, 23.0], column: 6, row: 10 },
        Key { label: "F3", rect: [132.0, 293.0, 40.0, 23.0], column: 5, row: 10 },
        Key { label: "F4", rect: [176.0, 293.0, 40.0, 23.0], column: 4, row: 10 },
        Key { label: "F5", rect: [220.0, 293.0, 40.0, 23.0], column: 3, row: 10 },
        Key { label: "F6", rect: [264.0, 293.0, 40.0, 23.0], column: 2, row: 10 },
        Key { label: "SHIFT", rect: [44.0, 332.0, 40.0, 24.0], column: 7, row: 9 },
        Key { label: "OPT", rect: [88.0, 332.0, 40.0, 24.0], column: 6, row: 9 },
        Key { label: "VARS", rect: [132.0, 332.0, 40.0, 24.0], column: 5, row: 9 },
        Key { label: "MENU", rect: [176.0, 332.0, 40.0, 24.0], column: 4, row: 9 },
        Key { label: "ALPHA", rect: [44.0, 369.0, 40.0, 24.0], column: 7, row: 8 },
        Key { label: "^2", rect: [88.0, 369.0, 40.0, 24.0], column: 6, row: 8 },
        Key { label: "^", rect: [132.0, 369.0, 40.0, 24.0], column: 5, row: 8 },
        Key { label: "ESC", rect: [176.0, 369.0, 40.0, 24.0], column: 4, row: 8 },
        Key { label: "XtT", rect: [44.0, 407.0, 40.0, 23.0], column: 7, row: 7 },
        Key { label: "log", rect: [88.0, 407.0, 40.0, 23.0], column: 6, row: 7 },
        Key { label: "ln", rect: [132.0, 407.0, 40.0, 23.0], column: 5, row: 7 },
        Key { label: "sin", rect: [176.0, 407.0, 40.0, 23.0], column: 4, row: 7 },
        Key { label: "cos", rect: [220.0, 407.0, 40.0, 23.0], column: 3, row: 7 },
        Key { label: "tan", rect: [264.0, 407.0, 40.0, 23.0], column: 2, row: 7 },
        Key { label: "ab/c", rect: [44.0, 444.0, 40.0, 23.0], column: 7, row: 6 },
        Key { label: "F<>D", rect: [88.0, 444.0, 40.0, 23.0], column: 6, row: 6 },
        Key { label: "(", rect: [132.0, 444.0, 40.0, 23.0], column: 5, row: 6 },
        Key { label: ")", rect: [176.0, 444.0, 40.0, 23.0], column: 4, row: 6 },
        Key { label: ",", rect: [220.0, 444.0, 40.0, 23.0], column: 3, row: 6 },
        Key { label: "->", rect: [264.0, 444.0, 40.0, 23.0], column: 2, row: 6 },
        Key { label: "7", rect: [44.0, 486.0, 47.0, 32.0], column: 7, row: 5 },
        Key { label: "8", rect: [96.0, 486.0, 47.0, 32.0], column: 6, row: 5 },
        Key { label: "9", rect: [148.0, 486.0, 47.0, 32.0], column: 5, row: 5 },
        Key { label: "DEL", rect: [200.0, 486.0, 47.0, 32.0], column: 4, row: 5 },
        Key { label: "AC", rect: [252.0, 486.0, 47.0, 32.0], column: 1, row: 1 },
        Key { label: "4", rect: [44.0, 530.0, 47.0, 32.0], column: 7, row: 4 },
        Key { label: "5", rect: [96.0, 530.0, 47.0, 32.0], column: 6, row: 4 },
        Key { label: "6", rect: [148.0, 530.0, 47.0, 32.0], column: 5, row: 4 },
        Key { label: "*", rect: [200.0, 530.0, 47.0, 32.0], column: 4, row: 4 },
        Key { label: "/", rect: [252.0, 530.0, 47.0, 32.0], column: 3, row: 4 },
        Key { label: "1", rect: [44.0, 574.0, 47.0, 32.0], column: 7, row: 3 },
        Key { label: "2", rect: [96.0, 574.0, 47.0, 32.0], column: 6, row: 3 },
        Key { label: "3", rect: [148.0, 574.0, 47.0, 32.0], column: 5, row: 3 },
        Key { label: "+", rect: [200.0, 574.0, 47.0, 32.0], column: 4, row: 3 },
        Key { label: "-", rect: [252.0, 574.0, 47.0, 32.0], column: 3, row: 3 },
        Key { label: "0", rect: [44.0, 618.0, 47.0, 32.0], column: 7, row: 2 },
        Key { label: ".", rect: [96.0, 618.0, 47.0, 32.0], column: 6, row: 2 },
        Key { label: "EXP", rect: [148.0, 618.0, 47.0, 32.0], column: 5, row: 2 },
        Key { label: "(-)", rect: [200.0, 618.0, 47.0, 32.0], column: 4, row: 2 },
        Key { label: "EXE", rect: [252.0, 618.0, 47.0, 32.0], column: 3, row: 2 },
        Key { label: "UP", rect: [248.0, 320.0, 31.0, 38.0], column: 2, row: 9 },
        Key { label: "LEFT", rect: [218.0, 320.0, 31.0, 76.0], column: 3, row: 9 },
        Key { label: "RIGHT", rect: [278.0, 320.0, 31.0, 76.0], column: 2, row: 8 },
        Key { label: "DOWN", rect: [248.0, 357.0, 31.0, 39.0], column: 3, row: 8 },
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn expected_grid() -> BTreeSet<(u8, u8)> {
        let mut grid = BTreeSet::new();
        grid.insert((1, 1));
        for column in 3..=7 {
            for row in 2..=4 {
                grid.insert((column, row));
            }
        }
        for column in 4..=7 {
            grid.insert((column, 5));
        }
        for column in 2..=7 {
            for row in 6..=10 {
                grid.insert((column, row));
            }
        }
        assert_eq!(grid.len(), 50);
        grid
    }

    fn hit<'a>(keys: &'a [Key], x: f32, y: f32) -> Option<&'a Key> {
        keys.iter().find(|key| {
            let [rx, ry, rw, rh] = key.rect;
            x >= rx && x < rx + rw && y >= ry && y < ry + rh
        })
    }

    fn check(keys: &[Key], width: f32, height: f32, lcd: [f32; 4]) {
        assert_eq!(keys.len(), 50);
        assert_eq!(lcd, [44.0, 83.0, 256.0, 128.0]);
        assert!(lcd[0] >= 0.0 && lcd[1] >= 0.0);
        assert!(lcd[0] + lcd[2] <= width && lcd[1] + lcd[3] <= height);

        let mut grid = BTreeSet::new();
        for a in keys {
            assert!(!a.label.is_empty());
            assert!(grid.insert((a.column, a.row)), "duplicate grid {}", a.label);
            let [x, y, w, h] = a.rect;
            assert!(w > 0.0 && h > 0.0, "{}", a.label);
            assert!(x >= 0.0 && y >= 0.0 && x + w <= width && y + h <= height, "{}", a.label);
            // Hit test at the rectangle center; non-arrow keys do not share
            // borders, so their inclusive pixel corners and outside edges work.
            let center = hit(keys, x + w * 0.5, y + h * 0.5).unwrap();
            assert_eq!(center.label, a.label, "{}", a.label);
            let arrows = ["UP", "DOWN", "LEFT", "RIGHT"];
            if !arrows.contains(&a.label) {
                assert_eq!(hit(keys, x, y).unwrap().label, a.label);
                assert_eq!(hit(keys, x + w - 1.0, y + h - 1.0).unwrap().label, a.label);
                assert!(hit(keys, x - 1.0, y).is_none());
                assert!(hit(keys, x + w, y).is_none());
            }
        }
        assert_eq!(grid, expected_grid());

        // Only the arrow pad shares borders; every other pair is disjoint.
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                let arrows = ["UP", "DOWN", "LEFT", "RIGHT"];
                if arrows.contains(&a.label) && arrows.contains(&b.label) {
                    continue;
                }
                let overlap = a.rect[0] < b.rect[0] + b.rect[2]
                    && b.rect[0] < a.rect[0] + a.rect[2]
                    && a.rect[1] < b.rect[1] + b.rect[3]
                    && b.rect[1] < a.rect[1] + a.rect[3];
                assert!(!overlap, "{} overlaps {}", a.label, b.label);
            }
        }
    }

    #[test]
    fn graph85_panel() {
        check(graph85::KEYS, graph85::WIDTH, graph85::HEIGHT, graph85::LCD);
        assert_eq!((graph85::WIDTH, graph85::HEIGHT), (353.0, 705.0));
        let by_label = |label| graph85::KEYS.iter().find(|k| k.label == label).unwrap();
        for (label, column, row) in [
            ("MENU", 4, 9),
            ("5", 6, 4),
            ("XtT", 7, 7),
            ("EXE", 3, 2),
            ("F6", 2, 10),
            ("2", 6, 3),
            ("+", 4, 3),
            ("AC", 1, 1),
        ] {
            let key = by_label(label);
            assert_eq!((key.column, key.row), (column, row), "{}", label);
        }
        assert_eq!(by_label("F1").rect, [44.0, 296.0, 40.0, 20.0]);
        assert_eq!(by_label("UP").rect, [250.0, 320.0, 30.0, 38.0]);
        assert_eq!(by_label("EXE").rect, [255.0, 622.0, 47.0, 32.0]);
    }

    #[test]
    fn fx9860_panel() {
        check(fx9860::KEYS, fx9860::WIDTH, fx9860::HEIGHT, fx9860::LCD);
        assert_eq!((fx9860::WIDTH, fx9860::HEIGHT), (351.0, 700.0));
        let by_label = |label| fx9860::KEYS.iter().find(|k| k.label == label).unwrap();
        for (label, column, row) in [
            ("MENU", 4, 9),
            ("5", 6, 4),
            ("XtT", 7, 7),
            ("EXE", 3, 2),
            ("F6", 2, 10),
            ("2", 6, 3),
            ("+", 4, 3),
            ("AC", 1, 1),
        ] {
            let key = by_label(label);
            assert_eq!((key.column, key.row), (column, row), "{}", label);
        }
        assert_eq!(by_label("F1").rect, [44.0, 293.0, 40.0, 23.0]);
        assert_eq!(by_label("UP").rect, [248.0, 320.0, 31.0, 38.0]);
        assert_eq!(by_label("EXE").rect, [252.0, 618.0, 47.0, 32.0]);
    }

    #[test]
    fn arrow_border_precedence() {
        // Vendor lookup scans in table order with inclusive bounds:
        // UP (index 46) wins over LEFT/RIGHT/DOWN on their shared borders.
        assert_eq!(hit(graph85::KEYS, 250.0, 357.0).unwrap().label, "UP");
        assert_eq!(hit(graph85::KEYS, 279.0, 395.0).unwrap().label, "RIGHT");
        assert_eq!(hit(graph85::KEYS, 221.0, 320.0).unwrap().label, "LEFT");
    }

    #[test]
    fn pack_split() {
        for (column, row) in [(1, 1), (7, 10), (4, 9), (2, 6)] {
            assert_eq!(split(pack(column, row)), (column, row));
        }
        assert_eq!(pack(7, 10), 0x070a);
    }
}
