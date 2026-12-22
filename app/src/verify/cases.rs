//! What to type on each kind of calculator, and what must come out.

use super::*;
use ex_machine::Guest;

include!("../../../crates/vintage/src/cases.rs");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// ES, PLUS and ClassWiz EX and X scientific models.
    Scientific,
    ClassWizCw,
    Fx5800,
    Ti30,
    Vintage,
    Hp48,
    Hp38,
    Hp49,
    /// Also the TI-83 Plus.
    Ti84,
    /// TI-84 Evo.
    Evo,
    Ti73,
    /// Also the TI-86.
    Ti85,
    Ti89,
    /// fx-CG10/20 and fx-CG50.
    Color,
    /// fx-CG100 family.
    Color100,
    /// fx-9860G, GII and GIII series.
    Mono,
    ClassPad,
}
use Kind::*;

pub type Case = (&'static str, &'static str, &'static str);

/// Name, expression and the number it must equal. Models without a key skip that row.
const ARITHMETIC: &[Case] = &[
    ("multiply", "7 * 8", "5 6"),
    ("subtract", "1 2 - 9", "3"),
    ("below zero", "9 - 1 2", "neg 3"),
    ("precedence", "2 + 3 * 4", "1 4"),
    ("brackets", "( 2 + 3 ) * 4", "2 0"),
    ("decimals", "0 . 1 + 0 . 2", "0 . 3"),
    ("fraction", "2 / 8", "1 / 4"),
    ("negative", "neg 5 + 3", "neg 2"),
    ("ten digits", "9 9 9 9 9 * 9 9 9 9 9", "9 9 9 9 8 0 0 0 0 1"),
    ("square", "1 2 sq", "1 4 4"),
    ("power", "2 pow 1 0", "1 0 2 4"),
];
const DEGREES: &[Case] = &[
    ("square root", "sqrt 1 4 4", "1 2"),
    ("sine", "sin 3 0", "1 / 2"),
    ("cosine", "cos 6 0", "1 / 2"),
    ("tangent", "tan 4 5", "1"),
    ("natural logarithm", "ln 1", "0"),
    ("logarithm", "log 1 0 0 0", "3"),
    ("exponent key", "2 exp 3", "2 0 0 0"),
    ("last answer", "1 + 2 = ans * 5", "1 5"),
];
const RADIANS: &[Case] = &[
    ("square root", "sqrt 1 4 4", "1 2"),
    ("sine and cosine", "( sin 1 ) sq + ( cos 1 ) sq", "1"),
    ("tangent", "tan 0", "0"),
    ("natural logarithm", "ln 1", "0"),
    ("logarithm", "log 1 0 0 0", "3"),
    ("exponent key", "2 exp 3", "2 0 0 0"),
];
const TI84: &[Case] = &[
    ("square root", "2ND x² 1 4 4 )", "1 2"),
    ("sine and cosine", "SIN 1 ) x² + COS 1 ) x²", "1"),
    ("tangent", "TAN 0 )", "0"),
    ("natural logarithm", "LN 1 )", "0"),
    ("logarithm", "LOG 1 0 0 0 )", "3"),
    ("exponent key", "2 2ND COMMA 3", "2 0 0 0"),
    ("last answer", "1 + 2 ENTER 2ND (-) * 5", "1 5"),
    (
        "list",
        "2ND ( 4 COMMA 5 2ND ) STO→ 2ND 1 ENTER 2ND 1 ( 2 )",
        "5",
    ),
];
const TI73: &[Case] = &[
    ("square root", "2ND x² 1 4 4 )", "1 2"),
    ("percent", "5 0 % * 8", "4"),
    ("last answer", "1 + 2 ENTER CLEAR 2ND (-) * 5", "1 5"),
];
const TI85: &[Case] = &[
    ("square root", "2ND x² 1 4 4", "1 2"),
    ("sine and cosine", "( SIN 1 ) x² + ( COS 1 ) x²", "1"),
    ("tangent", "TAN 0", "0"),
    ("natural logarithm", "LN 1", "0"),
    ("logarithm", "LOG 1 0 0 0", "3"),
    ("exponent key", "2 EE 3", "2 0 0 0"),
    ("last answer", "1 + 2 ENTER 2ND (-) * 5", "1 5"),
];
const TI89: &[Case] = &[
    ("square root", "2ND * 1 4 4 )", "1 2"),
    ("big integer", "2 ^ 4 0", "1 0 9 9 5 1 1 6 2 7 7 7 6"),
    ("algebra", "X + X", "2 X"),
    ("symbolic power", "X * X * X", "X ^ 3"),
];
/// Reverse Polish: ENTER stands between the numbers.
const HP48: &[Case] = &[
    ("multiply", "7 ENTER 8 *", "5 6 ENTER"),
    ("subtract", "9 ENTER 1 2 -", "3 +/− ENTER"),
    ("stack order", "2 ENTER 3 ENTER 4 * +", "1 4 ENTER"),
    ("decimals", ". 1 ENTER . 2 +", ". 3 ENTER"),
    ("divide", "1 ENTER 8 /", ". 1 2 5 ENTER"),
    ("square root", "1 4 4 √x", "1 2 ENTER"),
    ("power", "2 ENTER 1 0 yˣ", "1 0 2 4 ENTER"),
    ("sine", "3 0 SIN", ". 5 ENTER"),
    ("cosine", "6 0 COS", ". 5 ENTER"),
    ("tangent", "4 5 TAN", "1 ENTER"),
    ("reciprocal", "4 1/x", ". 2 5 ENTER"),
    ("exponent key", "2 EEX 3 ENTER", "2 0 0 0 ENTER"),
];

/// The model whose keys this version shares.
fn base(model: &Model) -> &'static str {
    match model.guest {
        Profile::Graph(id) => graph::panel(id),
        _ => model.id,
    }
}

impl Kind {
    pub fn of(model: &Model) -> Self {
        match model.guest {
            Profile::Vintage(_) => Vintage,
            Profile::Plus(_) => Scientific,
            Profile::ClassPad(_) => ClassPad,
            Profile::ClassWiz(Guest::Cw991 | Guest::CnCw991) => ClassWizCw,
            Profile::ClassWiz(Guest::Fx5800) => Fx5800,
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => Ti30,
            Profile::ClassWiz(_) => Scientific,
            Profile::Color { board: "875", .. } => Color100,
            Profile::Color { board, .. }
                if color_machine::GII_BOARDS.contains(&board)
                    || matches!(board, "835A" | "837A" | "838A") =>
            {
                Mono
            }
            Profile::Color { .. } => Color,
            Profile::Graph("hp-49g") => Hp49,
            Profile::Graph("hp-38g" | "hp-39g" | "hp-40g") => Hp38,
            Profile::Graph(id) if id.starts_with("hp-") => Hp48,
            Profile::Graph(id) => match graph::panel(id) {
                "ti-84-evo" => Evo,
                "ti-73" => Ti73,
                "ti-85" | "ti-86" => Ti85,
                panel if panel.starts_with("ti-8") && !panel.starts_with("ti-89") => Ti84,
                _ => Ti89,
            },
            #[cfg(feature = "mono")]
            Profile::Mono(_) => Mono,
        }
    }

    /// Seconds of calculator time.
    pub fn boot_time(self) -> f64 {
        match self {
            Ti89 => 20.,
            Color | Color100 => 14.,
            Mono => 6.,
            Hp48 | Hp38 | Hp49 | Evo => 4.,
            ClassWizCw | Ti30 => 3.,
            _ => 2.,
        }
    }

    pub fn hold_time(self) -> f64 {
        match self {
            Color | Color100 | Mono | Ti84 | Evo | Ti73 | Ti85 => 0.06,
            Ti30 => 0.1,
            _ => 0.,
        }
    }

    pub fn key_time(self) -> f64 {
        match self {
            Vintage => 2.,
            Hp48 | Hp38 | Hp49 | Ti89 => 0.5,
            Color | Color100 | Mono | Ti84 | Evo | Ti73 | Ti85 => 0.35,
            Ti30 => 0.4,
            _ => 0.15,
        }
    }

    pub fn answer_time(self) -> f64 {
        match self {
            Hp48 | Hp38 | Hp49 | Ti84 | Evo | Ti73 | Ti85 => 1.5,
            Ti89 => 3.,
            _ => 1.,
        }
    }

    pub fn boot_keys(self, model: &Model) -> &'static str {
        match (self, model.guest) {
            (ClassWizCw, _) => "OK",
            (Fx5800, _) => "1",
            // The landscape models start switched off.
            (Vintage, _) if model.size()[0] > 500. => "ON",
            (Hp48, _) => "F",
            (Hp38, _) => "ON",
            (Hp49, _) => "F6 F6",
            (Ti84 | Ti73 | Ti85, _) => "ON CLEAR",
            // It starts on its Apps screen, where the calculator is the first one.
            (Evo, _) => "ENTER CLEAR",
            (Ti89, _) if model.id.starts_with("ti-89") => "ESC HOME CLEAR",
            (Ti89, _) => "ESC ◆ Q CLEAR",
            // Language, display, power and battery questions, then Run-Matrix.
            (Color, _) => "F6 F6 F6 F1 F1 F6 EXE",
            (Color100, _) => "OK 1 Next Next Next OK OK Next OK",
            // These versions first ask to initialize the empty storage memory.
            (
                Mono,
                Profile::Color {
                    version: "02.01.0000" | "02.08.0000" | "02.09.0000" | "02.11.0000",
                    ..
                },
            ) => "F6 MENU EXE",
            (Mono, _) => "EXE",
            _ => "",
        }
    }

    pub fn clear(self) -> &'static str {
        match self {
            Scientific | Fx5800 | Color | Mono => "AC",
            // The first press only leaves an error message.
            ClassWizCw => "AC AC",
            Ti30 => "clear clear",
            Ti84 | Evo | Ti73 | Ti85 | Ti89 => "CLEAR",
            Vintage => "clear",
            // On an empty line AC would erase the whole history.
            Color100 | Hp48 | Hp38 | Hp49 | ClassPad => "",
        }
    }

    pub fn enter(self) -> &'static str {
        match self {
            Hp48 | Vintage => "",
            _ => "=",
        }
    }

    /// Where answers appear, as fractions of the display.
    pub fn window(self, model: &Model) -> [f32; 4] {
        match self {
            // The first PLUS row holds the status marks.
            Scientific | ClassWizCw | Fx5800 => [0., 0.035, 1., 1.],
            Ti30 => [0., 0., 1., 1.],
            Vintage => [0., 0., 1., 1.],
            Hp38 => [0., 0.3, 1., 0.7],
            Hp48 | Hp49 => [0., 0.3, 1., 0.885],
            Ti84 | Ti73 | Ti85 => [0., 0., 1., 1.],
            // Below the status bar.
            Evo => [0., 0.13, 1., 1.],
            // Down to the line above the entry line.
            Ti89 if model.id.starts_with("ti-89") => [0., 0.15, 1., 0.825],
            Ti89 => [0., 0.15, 1., 0.845],
            Color | Color100 => [0., 0.12, 0.978, 0.88],
            Mono => [0., 0., 1., 0.87],
            // Left of the scroll bar.
            ClassPad => [0., 0.12, 0.91, 0.9],
        }
    }

    pub fn plot_window(self) -> [f32; 4] {
        match self {
            Ti89 => [0., 0.18, 1., 0.88],
            Color => [0., 0.12, 1., 1.],
            Hp48 | Hp38 => [0., 0.12, 1., 1.],
            Evo => [0., 0.13, 1., 1.],
            _ => [0., 0., 1., 1.],
        }
    }

    /// 1 + 2, then 3 and 4 on their own.
    pub fn sum(self) -> Case {
        match self {
            Hp48 => ("1 ENTER 2 +", "3 ENTER", "4 ENTER"),
            _ => ("1 + 2", "3", "4"),
        }
    }

    pub fn cases(self, model: &Model) -> Vec<Case> {
        let more: &[Case] = match self {
            Vintage => return Vec::new(),
            Hp48 => return HP48.to_vec(),
            Scientific | ClassWizCw | Fx5800 | Ti30 => DEGREES,
            Color | Color100 | Mono | Hp38 | Hp49 => RADIANS,
            Ti84 | Evo => TI84,
            Ti73 => TI73,
            Ti85 => TI85,
            Ti89 => TI89,
            ClassPad => &[
                ("symbolic", "x + x", "2 * x"),
                ("symbolic power", "x * x * x", "x ^ 3"),
            ],
        };
        let mut cases = [ARITHMETIC, more].concat();
        for case in &mut cases {
            match (case.0, self) {
                // Most CW models ask for a base first.
                ("logarithm", ClassWizCw) if !matches!(model.id, "fx-991cw" | "fx-jp700cw") => {
                    case.1 = "log 1 0 Right 1 0 0 0";
                }
                // Shown as a fraction or a decimal depending on how it was found.
                ("sine", Ti30) => (case.1, case.2) = ("sin 3 0 ) * 2", "1"),
                ("cosine", Ti30) => (case.1, case.2) = ("cos 6 0 ) * 4", "2"),
                _ => {}
            }
        }
        cases
    }

    /// An impossible division, and the answer it must not give.
    pub fn divide_by_zero(self) -> (&'static str, &'static str) {
        match self {
            Vintage => ("", ""),
            // The numbers stay on the stack.
            Hp48 => ("1 ENTER 0 /", "1 ENTER"),
            _ => ("1 / 0", "0"),
        }
    }

    pub fn bad_syntax(self) -> &'static str {
        match self {
            Scientific | ClassWizCw | Fx5800 | Ti30 | Color | Color100 | Mono | Ti84 | Evo
            | Ti73 | Ti85 => "1 + * 2",
            _ => "",
        }
    }

    pub fn recover(self) -> &'static str {
        match self {
            Ti84 | Evo | Ti73 => "2ND MODE CLEAR",
            Ti85 => "EXIT EXIT CLEAR CLEAR",
            Color | Mono => "EXIT AC AC",
            Color100 => "AC AC",
            Ti89 => "ESC CLEAR CLEAR",
            Hp48 | Hp49 => "ON",
            Hp38 => "ON ON",
            _ => self.clear(),
        }
    }

    /// Store 5, recall it plus 1, the expected 6, and the keys that switch off and on.
    pub fn storage(self, model: &Model) -> Option<[&'static str; 4]> {
        Some(match self {
            Scientific if model.id == "fx-55plus" => return None,
            Scientific => ["5 M+", "1 + ALPHA M+", "6", ""],
            Fx5800 => return None,
            Color | Mono => ["5 → ALPHA X,θ,T =", "ALPHA X,θ,T + 1", "6", "SHIFT AC AC"],
            Hp48 => ["5 ENTER ' α A STO", "α A ENTER 1 +", "6 ENTER", "↱ ON ON"],
            Hp38 if model.id == "hp-38g" => {
                ["5 F1 A...Z HOME =", "A...Z HOME + 1", "6", "SHIFT ON ON"]
            }
            Hp38 => ["5 F1 ALPHA VARS =", "ALPHA VARS + 1", "6", "SHIFT ON ON"],
            Hp49 => ["5 STO▶ ALPHA F1 =", "ALPHA F1 + 1", "6", "↱ ON ON"],
            Ti84 => ["5 STO→ ALPHA MATH =", "ALPHA MATH + 1", "6", "2ND ON ON"],
            // It wakes on its Apps screen.
            Evo => [
                "5 STO→ ALPHA MATH =",
                "ALPHA MATH + 1",
                "6",
                "2ND ON ON ENTER",
            ],
            Ti73 => ["5 STO→ x =", "x + 1", "6", "2ND ON ON"],
            // STO→ turns the letters on by itself.
            Ti85 => ["5 STO→ LOG =", "ALPHA LOG + 1", "6", "2ND ON ON"],
            // The Voyage 200 wakes to its Apps desktop.
            Ti89 if base(model) == "ti-voyage-200" => ["5 STO Y =", "Y + 1", "6", "2ND ON ON ◆ Q"],
            // It wakes on its Apps screen.
            Ti89 if base(model) == "ti-89-titanium" => {
                ["5 STO Y =", "Y + 1", "6", "2ND ON ON HOME"]
            }
            Ti89 => ["5 STO Y =", "Y + 1", "6", "2ND ON ON"],
            Ti30 => ["5 sto var enter", "var + 1", "6", ""],
            _ => return None,
        })
    }

    /// Keys that draw y = x² from the calculation screen.
    pub fn plot(self, model: &Model) -> Option<&'static str> {
        Some(match self {
            Ti84 | Evo => "Y= XTθn x² GRAPH",
            Ti73 => "Y= x x² GRAPH",
            // The y(x)= editor moves the GRAPH menu to M1 to M5.
            Ti85 => "GRAPH F1 x-VAR x² 2ND F5",
            Ti89 if model.id.starts_with("ti-89") => "◆ F1 ENTER X ^ 2 ENTER ◆ F3",
            Ti89 => "◆ W ENTER X ^ 2 ENTER ◆ R",
            Color | Mono => "MENU 5 X,θ,T x² EXE F6",
            Hp38 if model.id == "hp-38g" => "SYMB X‚T‚θ xʸ 2 ENTER PLOT",
            Hp38 => "SYMB X‚T‚θ x² ENTER PLOT",
            // 'X^2' STEQ ERASE DRAX DRAW 7 FREEZE
            Hp48 => {
                "' α 1/x yˣ 2 ENTER α α SIN COS E ▼ SPC E ▶ A SIN E SPC D ▶ A 1/x SPC D ▶ A yˣ SPC 7 SPC F ▶ E E EEX E ENTER"
            }
            _ => return None,
        })
    }

    /// Key codes for a token: a shared name, or the printed label.
    pub fn codes(self, model: &Model, token: &str) -> Option<Vec<u16>> {
        if self == Ti30 {
            return ti30(token).map(|code| vec![code]);
        }
        let names: &[&str] = match token {
            "*" => &["*", "×"],
            "/" => &["/", "÷"],
            "-" => &["-", "−"],
            "+" => &["+"],
            "." => &[".", ","],
            // Models with both keys use = to write equations.
            "=" => &["EXE", "ENTER", "="],
            "neg" => &["(-)", "(−)", "−x"],
            "sqrt" => &["Square Root", "sqrt", "√", "√x"],
            "sq" => &["x^2", "Square", "x²"],
            "pow" => &["^", "xʸ"],
            "sin" => &["sin", "sen", "SIN"],
            "cos" => &["cos", "COS"],
            "tan" => &["tan", "tg", "TAN"],
            "ln" => &["ln", "LN"],
            "log" => &["log", "LOG"],
            "exp" => &["*10^x", "*10", "EXP", "×10^x"],
            "ans" => &["Ans", "Rep", "Rép"],
            "clear" => &["CLx", "⌫", "BSP", "CLR"],
            _ => &[token],
        };
        let find = |name: &&str| {
            let keys = model.keys().iter().enumerate();
            let mut hits = keys.filter(|(i, _)| model.label(*i) == *name);
            hits.next_back().map(|(_, key)| vec![key.code])
        };
        // ClassPad prints both = and EXE; only EXE calculates.
        if self == ClassPad && token == "=" {
            return find(&"EXE");
        }
        if self == Color100 && token == "→" {
            return None;
        }
        names.iter().find_map(find)
    }
}

/// The TI-30X panel table has no printed names, so these come from its face.
fn ti30(token: &str) -> Option<u16> {
    Some(match token {
        "sto" => 1,
        "var" => 2,
        "sq" => 3,
        "pow" => 4,
        "ln" => 7,
        "0" => 9,
        "1" => 10,
        "4" => 11,
        "7" => 12,
        "sin" => 14,
        "exp" => 15,
        "." => 17,
        "2" => 18,
        "5" => 19,
        "8" => 20,
        "(" => 21,
        "cos" => 22,
        "neg" => 25,
        "3" => 26,
        "6" => 27,
        "9" => 28,
        ")" => 29,
        "tan" => 30,
        "=" | "enter" => 33,
        "+" => 35,
        "-" => 36,
        "*" => 37,
        "/" => 38,
        "clear" => 39,
        _ => return None,
    })
}

/// What a segment display must show.
#[derive(Debug)]
pub enum Want {
    Text(&'static str),
    Number(f64),
}

impl Want {
    pub fn matches(&self, text: &str) -> bool {
        match self {
            Self::Text(want) => text == *want,
            Self::Number(want) => {
                number(text).is_some_and(|got| (got - want).abs() <= want.abs() * 1e-6)
            }
        }
    }
}

/// Reads "-38.75", "417,403.0000", "14." and "1.0000 02".
pub fn number(text: &str) -> Option<f64> {
    let text = match text.strip_prefix('-') {
        Some(rest) => format!("-{}", rest.trim_start()),
        None => text.to_owned(),
    };
    let mut parts = text.split_whitespace();
    let value: f64 = parts.next()?.replace(',', "").parse().ok()?;
    match parts.next() {
        None => Some(value),
        Some(exponent) => Some(value * 10f64.powi(exponent.parse().ok()?)),
    }
}

/// HP models take the operator last. The HP-80 calls its ENTER key SAVE.
pub fn vintage_sum(id: &str) -> &'static str {
    match id {
        "hp-80" => "1 SAVE 2 +",
        "hp-16c" => "DEC 1 ENTER 2 +",
        _ if id.starts_with("hp-") => "1 ENTER 2 +",
        "sinclair-scientific" => "1 + 2 +",
        _ => "1 + 2 =",
    }
}

/// Checks shared by a line of models, then the ones written for this model.
pub fn vintage(id: &str) -> Vec<(&'static str, Want)> {
    const RPN: &[(&str, f64)] = &[
        ("7 ENTER 8 ×", 56.),
        ("9 ENTER 1 2 −", -3.),
        ("1 0 ENTER 4 ÷", 2.5),
        ("2 ENTER 3 ENTER 4 × +", 14.),
        ("5 CHS ENTER 8 +", 3.),
        ("6 ENTER 7 clear 8 +", 14.),
    ];
    const ALGEBRAIC: &[(&str, f64)] = &[
        ("7 × 8 =", 56.),
        ("9 − 1 2 =", -3.),
        ("1 0 ÷ 4 =", 2.5),
        ("5 +/− + 8 =", 3.),
        ("6 + 7 CE 8 =", 14.),
        ("1 4 4 √x", 12.),
        ("4 1/x", 0.25),
        ("1 2 x²", 144.),
        ("2 yˣ 1 0 =", 1024.),
        ("( 2 + 3 ) × 4 =", 20.),
        ("3 0 sin", 0.5),
        ("6 0 cos", 0.5),
        ("4 5 tan", 1.),
    ];
    const STORE: (&str, f64) = ("4 2 STO 1 clear RCL 1", 42.);
    let mut out: Vec<(&'static str, Want)> = Vec::new();
    let model = MODELS.iter().find(|m| m.id == id).unwrap();
    let mut add = |rows: &[(&'static str, f64)]| {
        for &(keys, value) in rows {
            let known = keys
                .split_whitespace()
                .all(|t| Vintage.codes(model, t).is_some());
            if known {
                out.push((keys, Want::Number(value)));
            }
        }
    };
    match id {
        "sinclair-scientific" => {}
        "hp-80" => add(&[
            ("7 SAVE 8 ×", 56.),
            ("9 SAVE 1 2 −", -3.),
            ("1 0 SAVE 4 ÷", 2.5),
        ]),
        // Integer model.
        "hp-16c" => {}
        // These store without a register number.
        "hp-35" | "hp-35-early" => {
            add(RPN);
            add(&[
                ("4 2 STO clear RCL", 42.),
                ("1 4 4 √x", 12.),
                ("3 0 SIN", 0.5),
            ]);
        }
        "hp-70" => add(RPN),
        _ if id.starts_with("hp-") => {
            add(RPN);
            add(&[match id {
                "hp-21" => ("4 2 STO clear RCL", 42.),
                "hp-41c" | "hp-41cv" | "hp-41cx" => ("4 2 STO 0 1 clear RCL 0 1", 42.),
                _ => STORE,
            }]);
        }
        _ => {
            add(ALGEBRAIC);
            add(&[match id {
                "sr-52" | "ti-58" | "ti-58c" | "ti-59" => ("4 2 STO 0 1 CLR RCL 0 1", 42.),
                "sr-50" | "sr-50-early" | "sr-50a" => ("4 2 STO CLR RCL", 42.),
                _ => ("4 2 STO 1 CLR RCL 1", 42.),
            }]);
        }
    }
    for (ids, keys, want) in CASES {
        if ids.split(' ').any(|i| i == id) {
            out.push((keys, Want::Text(want)));
        }
    }
    out
}

#[test]
fn display_numbers_are_read() {
    for (text, value) in [
        ("-38.75", -38.75),
        ("-         3.", -3.),
        ("417,403.0000", 417403.),
        ("14.", 14.),
        ("1.0000 02", 100.),
    ] {
        assert_eq!(number(text), Some(value));
    }
    assert_eq!(number("Error"), None);
}
