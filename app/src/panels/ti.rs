//! TI-30X Plus/Prio/Pro MathPrint face geometry and key codes.
//!
//! Geometry comes from the layout in the TI-30X Plus MathPrint package
//! config (`interface.png` 660x1500). Key codes are the package button
//! `kiko` values delivered to the guest through MathPrint SWI 2.

use ex_panel::Key;

pub const SIZE: [f32; 2] = [660.0, 1500.0];
pub const LCD: [f32; 4] = [41.0, 140.0, 579.0, 230.0];

pub const KEYS: &[Key] = &[
    Key { label: ":", rect: [39., 1194., 102., 64.], code: 1 },
    Key { label: "y", rect: [39., 1084., 102., 64.], code: 2 },
    Key { label: "x", rect: [39., 973., 102., 64.], code: 3 },
    Key { label: "fn4", rect: [39., 864., 102., 64.], code: 4 },
    Key { label: "fn5", rect: [39., 754., 102., 64.], code: 5 },
    Key { label: "fn6", rect: [39., 643., 102., 64.], code: 6 },
    Key { label: "l", rect: [39., 534., 102., 64.], code: 7 },
    Key { label: "F2", rect: [39., 424., 102., 64.], code: 8 },
    Key { label: "0", rect: [159., 1303., 102., 64.], code: 9 },
    Key { label: "1", rect: [159., 1194., 102., 64.], code: 10 },
    Key { label: "4", rect: [159., 1084., 102., 64.], code: 11 },
    Key { label: "7", rect: [159., 973., 102., 64.], code: 12 },
    Key { label: "s", rect: [159., 864., 102., 64.], code: 13 },
    Key { label: "s2", rect: [159., 754., 102., 64.], code: 14 },
    Key { label: "e", rect: [159., 643., 102., 64.], code: 15 },
    Key { label: "r", rect: [159., 534., 102., 64.], code: 16 },
    Key { label: ".", rect: [279., 1303., 102., 64.], code: 17 },
    Key { label: "2", rect: [279., 1194., 102., 64.], code: 18 },
    Key { label: "5", rect: [279., 1084., 102., 64.], code: 19 },
    Key { label: "8", rect: [279., 973., 102., 64.], code: 20 },
    Key { label: "(", rect: [279., 864., 102., 64.], code: 21 },
    Key { label: "c", rect: [279., 754., 102., 64.], code: 22 },
    Key { label: "'", rect: [279., 643., 102., 64.], code: 23 },
    Key { label: "fn24", rect: [279., 534., 102., 64.], code: 24 },
    Key { label: "_", rect: [399., 1303., 102., 64.], code: 25 },
    Key { label: "3", rect: [399., 1194., 102., 64.], code: 26 },
    Key { label: "6", rect: [399., 1084., 102., 64.], code: 27 },
    Key { label: "9", rect: [399., 973., 102., 64.], code: 28 },
    Key { label: "t", rect: [399., 864., 102., 64.], code: 29 },
    Key { label: "t2", rect: [399., 754., 102., 64.], code: 30 },
    Key { label: "a", rect: [399., 643., 102., 64.], code: 31 },
    Key { label: "f3", rect: [159., 424., 102., 64.], code: 32 },
    Key { label: "=", rect: [519., 1303., 102., 64.], code: 33 },
    Key { label: "~", rect: [519., 1194., 102., 64.], code: 34 },
    Key { label: "+", rect: [519., 1084., 102., 64.], code: 35 },
    Key { label: "-", rect: [519., 973., 102., 64.], code: 36 },
    Key { label: "×", rect: [519., 864., 102., 64.], code: 37 },
    Key { label: "÷", rect: [519., 754., 102., 64.], code: 38 },
    Key { label: "␣", rect: [519., 643., 102., 64.], code: 39 },
    Key { label: "DEL", rect: [279., 424., 102., 64.], code: 40 },
    Key { label: "f4", rect: [39., 1303., 102., 64.], code: 41 },
    Key { label: "Down", rect: [456., 552., 108., 48.], code: 45 },
    Key { label: "Right", rect: [550., 478., 70., 64.], code: 46 },
    Key { label: "Left", rect: [399., 478., 70., 64.], code: 47 },
    Key { label: "Up", rect: [456., 421., 108., 48.], code: 48 },
];

