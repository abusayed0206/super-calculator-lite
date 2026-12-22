// Model IDs, key labels and the display they must give. Also used by the app's tests.
const CASES: &[(&str, &str, &str)] = &[
    // Published hardware results of arcsin(arccos(arctan(tan(cos(sin 9 deg))))),
    // https://www.rskey.org/~mwsebastian/miscprj/models.htm. The early HP-35 has a ROM bug.
    (
        "hp-35-early",
        "9 SIN COS TAN ARC TAN ARC COS ARC SIN",
        "9.002983113",
    ),
    (
        "hp-35",
        "9 SIN COS TAN ARC TAN ARC COS ARC SIN",
        "9.004076901",
    ),
    (
        "hp-45 hp-45-early",
        "9 SIN COS TAN SHIFT TAN SHIFT COS SHIFT SIN FIX 9",
        "9.004076644",
    ),
    (
        "hp-55",
        "FIX 9 9 f yˣ f 1/x f % g % g 1/x g yˣ",
        "9.004076898",
    ),
    (
        "hp-21",
        "DSP . 9 9 SIN COS TAN SHIFT TAN SHIFT COS SHIFT SIN",
        "9.004076649",
    ),
    // The rest show fewer digits, so scale the part after 9.000.
    (
        "hp-25",
        "9 f 4 f 5 f 6 g 6 g 5 g 4 9 − EEX 9 ×",
        "4076649.00",
    ),
    (
        "hp-27 hp-29c",
        "9 f 4 f 5 f 6 g 6 g 5 g 4 9 − EEX 9 ×",
        "417403.00",
    ),
    (
        "hp-31e",
        "9 SHIFT 7 SHIFT 8 SHIFT 9 SHIFT 6 SHIFT 5 SHIFT 4 9 − EEX 9 ×",
        "417,403.0000",
    ),
    (
        "hp-32e hp-33e hp-33c hp-34c",
        "9 f 7 f 8 f 9 g 9 g 8 g 7 9 − EEX 9 ×",
        "417,403.0000",
    ),
    (
        "hp-10c",
        "f 7 9 9 SIN COS TAN f TAN f COS f SIN",
        "9.000417403",
    ),
    (
        "hp-11c hp-15c",
        "f 7 9 9 SIN COS TAN g TAN g COS g SIN",
        "9.000417403",
    ),
    (
        "hp-41c hp-41cv hp-41cx",
        "SHIFT 1 9 9 SIN COS TAN SHIFT TAN SHIFT COS SHIFT SIN",
        "9.000417403",
    ),
    // e^(ln 2.02) loses its fraction on the first HP-35 ROM.
    ("hp-35-early", "2 . 0 2 LN eˣ", "2."),
    ("hp-35", "2 . 0 2 LN eˣ", "2.02"),
    // Payment on 1000 over 30 periods at 1%.
    ("hp-70 hp-80 hp-22", "3 0 n 1 i 1 0 0 0 PV PMT", "38.75"),
    (
        "hp-37e hp-38e hp-38c hp-12c",
        "3 0 n 1 i 1 0 0 0 PV PMT",
        "-38.75",
    ),
    // Two-step programs: double the number in X.
    (
        "hp-25",
        "MODE 2 × GTO 0 0 MODE GTO 0 0 7 ENTER R/S",
        "14.00",
    ),
    (
        "hp-55",
        "MODE MODE 2 × GTO 0 0 MODE GTO 0 0 7 R/S",
        "14.000000",
    ),
    (
        "hp-33e hp-33c",
        "MODE 2 × GTO 0 0 MODE GTO 0 0 7 R/S",
        "14.0000",
    ),
    ("hp-29c", "MODE 2 × MODE g GSB 7 R/S", "14.00"),
    ("hp-34c", "MODE 2 × MODE h B 7 R/S", "14.0000"),
    ("hp-38e hp-38c", "g − 2 × g − 7 R/S", "14.00"),
    ("hp-10c", "P/R 2 × P/R 7 R/S", "14.0000"),
    ("hp-11c hp-15c", "g R/S 2 × g R/S g GSB 7 R/S", "14.0000"),
    ("hp-12c", "f R/S 2 × f R/S 7 R/S", "14.00"),
    (
        "hp-41c hp-41cv hp-41cx",
        "PRGM 2 × SHIFT SST PRGM 7 R/S",
        "14.0000",
    ),
    ("hp-16c", "HEX F F ENTER 1 +", "100 h"),
    ("hp-16c", "HEX F F DEC", "255 d"),
    ("hp-41c hp-41cv hp-41cx", "ALPHA Σ+ 1/x √x", "ABC_"),
    (
        "hp-41c hp-41cv hp-41cx",
        "5 XEQ ALPHA x≷y Σ+ √x 9 ALPHA",
        "120.0000",
    ),
    // The same published hardware results for the TI models. The first SR-50 ROM differs.
    (
        "sr-50-early",
        "9 sin cos tan arc tan arc cos arc sin",
        "9.000005273",
    ),
    (
        "sr-50 sr-50a",
        "9 sin cos tan arc tan arc cos arc sin",
        "9.000004661",
    ),
    (
        "sr-51 sr-51a sr-52 sr-56",
        "9 sin cos tan INV tan INV cos INV sin",
        "9.000004661",
    ),
    (
        "sr-51-ii",
        "9 sin cos tan INV tan INV cos INV sin",
        "9.000005273",
    ),
    (
        "ti-58 ti-58c ti-59",
        "9 2nd x² 2nd √x 2nd 1/x INV 2nd 1/x INV 2nd √x INV 2nd x²",
        "9.000004661",
    ),
    (
        "ti-57",
        "9 2nd x² 2nd √x 2nd 1/x INV 2nd 1/x INV 2nd √x INV 2nd x²",
        "9.0047464",
    ),
    ("sr-50 sr-51 sr-52", "MODE 1 sin", ".8414709848"),
    // The SR-56 switch selects gradians, and a key selects radians.
    ("sr-56", "2nd − 1 sin", ".8414709848"),
    ("sr-56", "MODE 1 0 0 sin", "1."),
    // Multiplication before addition, except on the chain Datamath.
    (
        "sr-50-early sr-50 sr-50a sr-51 sr-51a sr-51-ii sr-52 sr-56 ti-57 ti-58 ti-58c ti-59",
        "1 2 + 3 × 4 =",
        "24.",
    ),
    ("ti-datamath", "1 2 + 3 × 4 =", "60."),
    ("ti-datamath", "2 − 5 =", "-3."),
    ("ti-datamath", "7 ÷ 3 =", "2.3333333"),
    ("sinclair-scientific", "9 + 1 +", "1.0000 01"),
    ("sinclair-scientific", "2 ▼ ×", "1.0000 02"),
    // Programs that double the number in the display.
    (
        "ti-57 ti-58 ti-58c ti-59 sr-56",
        "LRN × 2 = R/S LRN RST 7 R/S",
        "14.",
    ),
    ("sr-52", "LRN × 2 = HLT LRN 2nd HLT 7 RUN", "14."),
    // The TI-55 value is published for the TMC1503; it shows eight digits.
    (
        "ti-55",
        "9 sin cos tan INV tan INV cos INV sin",
        "9.0077265",
    ),
    ("ti-55 ti-42", "", "0"),
    ("ti-55 ti-42", "1 2 + 3 × 4 =", "24."),
    // Memory, mean of 2 and 4, and a stored program that doubles a number.
    ("ti-55 ti-42", "4 2 STO 1 CLR RCL 1", "42."),
    ("ti-55", "2 Σ+ 4 Σ+ 2nd x²", "3."),
    ("ti-42", "2 Σ+ 4 Σ+ 2nd x:y", "3."),
    ("ti-55", "2nd . × 2 = 2nd CE 2nd . 2nd 0 7 2nd CE", "14."),
    ("ti-42", "2nd RST × 2 = R/S 2nd RST RST 7 R/S", "14."),
    // Payment and future value at 1% per period.
    ("ti-42", "3 0 N 1 %i 1 0 0 0 PV CPT PMT", "38.74811317"),
    ("ti-42", "1 2 N 1 %i 1 0 0 PV CPT FV", "112.682503"),
];
