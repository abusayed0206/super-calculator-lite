use super::Key;
pub const SIZE: [f32; 2] = [992., 2082.];
pub const LCD: [f32; 4] = [112., 345., 768., 252.];
pub static KEYS: [Key; 48] = [
    Key {
        label: "ON",
        rect: [87., 750., 90., 90.],
        code: 0x0000,
    },
    Key {
        label: "HOME",
        rect: [230., 749., 96., 96.],
        code: 0x8002,
    },
    Key {
        label: "Up",
        rect: [522., 749., 96., 96.],
        code: 0x8008,
    },
    Key {
        label: "PageUp",
        rect: [814., 756., 96., 110.],
        code: 0x8020,
    },
    Key {
        label: "SETTINGS",
        rect: [84., 891., 96., 96.],
        code: 0x4001,
    },
    Key {
        label: "Back",
        rect: [230., 891., 96., 96.],
        code: 0x4002,
    },
    Key {
        label: "Left",
        rect: [376., 891., 96., 96.],
        code: 0x4004,
    },
    Key {
        label: "OK",
        rect: [522., 891., 96., 96.],
        code: 0x4008,
    },
    Key {
        label: "Right",
        rect: [668., 891., 96., 96.],
        code: 0x4010,
    },
    Key {
        label: "PageDown",
        rect: [814., 891., 96., 96.],
        code: 0x4020,
    },
    Key {
        label: "Down",
        rect: [522., 1017., 96., 96.],
        code: 0x2008,
    },
    Key {
        label: "SHIFT",
        rect: [84., 1039., 96., 96.],
        code: 0x2001,
    },
    Key {
        label: "VARIABLE",
        rect: [230., 1039., 96., 96.],
        code: 0x2002,
    },
    Key {
        label: "FUNCTION",
        rect: [376., 1039., 96., 96.],
        code: 0x2004,
    },
    Key {
        label: "CATALOG",
        rect: [668., 1039., 96., 96.],
        code: 0x2010,
    },
    Key {
        label: "TOOLS",
        rect: [814., 1039., 96., 96.],
        code: 0x2020,
    },
    Key {
        label: "x",
        rect: [85., 1175., 94., 94.],
        code: 0x1001,
    },
    Key {
        label: "Fraction",
        rect: [231., 1175., 94., 94.],
        code: 0x1002,
    },
    Key {
        label: "sqrt",
        rect: [377., 1175., 94., 94.],
        code: 0x1004,
    },
    Key {
        label: "^",
        rect: [523., 1175., 94., 94.],
        code: 0x1008,
    },
    Key {
        label: "Square",
        rect: [669., 1175., 94., 94.],
        code: 0x1010,
    },
    Key {
        label: "log",
        rect: [815., 1175., 94., 94.],
        code: 0x1020,
    },
    Key {
        label: "Ans",
        rect: [85., 1303., 94., 94.],
        code: 0x0801,
    },
    Key {
        label: "sin",
        rect: [231., 1303., 94., 94.],
        code: 0x0802,
    },
    Key {
        label: "cos",
        rect: [377., 1303., 94., 94.],
        code: 0x0804,
    },
    Key {
        label: "tan",
        rect: [523., 1303., 94., 94.],
        code: 0x0808,
    },
    Key {
        label: "(",
        rect: [669., 1303., 94., 94.],
        code: 0x0810,
    },
    Key {
        label: ")",
        rect: [815., 1303., 94., 94.],
        code: 0x0820,
    },
    Key {
        label: "7",
        rect: [78., 1432., 122., 122.],
        code: 0x0401,
    },
    Key {
        label: "8",
        rect: [257., 1432., 122., 122.],
        code: 0x0402,
    },
    Key {
        label: "9",
        rect: [436., 1432., 122., 122.],
        code: 0x0404,
    },
    Key {
        label: "DEL",
        rect: [615., 1432., 122., 122.],
        code: 0x0408,
    },
    Key {
        label: "AC",
        rect: [794., 1432., 122., 122.],
        code: 0x0410,
    },
    Key {
        label: "4",
        rect: [78., 1582., 122., 122.],
        code: 0x0201,
    },
    Key {
        label: "5",
        rect: [257., 1582., 122., 122.],
        code: 0x0202,
    },
    Key {
        label: "6",
        rect: [436., 1582., 122., 122.],
        code: 0x0204,
    },
    Key {
        label: "×",
        rect: [615., 1582., 122., 122.],
        code: 0x0208,
    },
    Key {
        label: "÷",
        rect: [794., 1582., 122., 122.],
        code: 0x0210,
    },
    Key {
        label: "1",
        rect: [78., 1732., 122., 122.],
        code: 0x0101,
    },
    Key {
        label: "2",
        rect: [257., 1732., 122., 122.],
        code: 0x0102,
    },
    Key {
        label: "3",
        rect: [436., 1732., 122., 122.],
        code: 0x0104,
    },
    Key {
        label: "+",
        rect: [615., 1732., 122., 122.],
        code: 0x0108,
    },
    Key {
        label: "-",
        rect: [794., 1732., 122., 122.],
        code: 0x0110,
    },
    Key {
        label: "0",
        rect: [78., 1882., 122., 122.],
        code: 0x1040,
    },
    Key {
        label: ".",
        rect: [257., 1882., 122., 122.],
        code: 0x0840,
    },
    Key {
        label: "EXP",
        rect: [436., 1882., 122., 122.],
        code: 0x0440,
    },
    Key {
        label: "FORMAT",
        rect: [615., 1882., 122., 122.],
        code: 0x0240,
    },
    Key {
        label: "EXE",
        rect: [794., 1882., 122., 122.],
        code: 0x0140,
    },
];

// CN artwork uses a 284×562 panel followed by a strip of indicator sprites.
pub const CN_SIZE: [f32; 2] = [284., 562.];
pub const CN_LCD: [f32; 4] = [46., 100., 192., 63.];
pub static CN_KEYS: std::sync::LazyLock<[Key; 48]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let key = &KEYS[i];
        let (x, y, size) = match i {
            0 => (34, 208, 22),
            1..=3 => (71 + 78 * (i - 1), 209, 25),
            4..=9 => (32 + 39 * (i - 4), 245, 25),
            10 => (150, 280, 24),
            11..=13 => (32 + 40 * (i - 11), 286, 25),
            14..=15 => (188 + 40 * (i - 14), 286, 25),
            16..=27 => (32 + 39 * ((i - 16) % 6), 322 + 34 * ((i - 16) / 6), 25),
            _ => (30 + 48 * ((i - 28) % 5), 392 + 41 * ((i - 28) / 5), 32),
        };
        Key {
            label: if key.label == "Ans" { "(-)" } else { key.label },
            code: key.code,
            rect: [x as f32, y as f32, size as f32, size as f32],
        }
    })
});
