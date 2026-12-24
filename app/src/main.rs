#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
// A page has no arguments, windows or guest files of its own.
#![cfg_attr(web, allow(dead_code, unused_imports, unused_variables))]

//! Desktop catalog for in-process calculator guests.

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, Event, FontId, Key as EKey, Pos2,
    Rect, RichText, Sense, TextureHandle, TextureOptions, Vec2,
};
pub mod catalog;
mod chooser;
mod graph;
mod live;
mod ruler;
mod saves;
mod theme;
#[cfg(web)]
mod web;
use catalog::{Model, Profile, MODELS};
#[cfg(not(web))]
use eframe::icon_data::from_png_bytes as decode_png;
use ex_machine::Machine;
use live::{Input, Live};
#[cfg(not(web))]
use std::fs;
use std::{
    collections::BTreeSet,
    env,
    path::{Path, PathBuf},
};
#[cfg(web)]
use web::{decode_png, fs};
use web_time::{Duration, Instant};

fn search_text(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '+')
        .collect()
}
const BODY: Color32 = Color32::from_rgb(24, 24, 28);
const APP_NAME: &str = "Super Calculator";
const LCD_BG: Color32 = Color32::from_rgb(198, 214, 190);
const LCD_INK: Color32 = Color32::from_rgb(24, 28, 24);

const LCD_W: usize = 192;
const LCD_H: usize = 64;

/// Guest steps per UI frame while a machine is loaded. This is a fixed,
/// documented stepping rate, not a calibration against hardware timing.
const STEPS_PER_FRAME: usize = 20_000;

/// Repo-relative location of the default guest image.
/// Resolved against the working directory and the crate manifest (see
/// `firmware_candidates`), so `cargo run` works from the repo root or from `app/`.
#[cfg(any(test, not(feature = "bundled")))]
const DEFAULT_FIRMWARE: &str = "roms/fx-991ex/guest.bin";

#[cfg(any(faces, test))]
fn face_image(model: &Model, png: &[u8]) -> Result<ColorImage, String> {
    let mut image = decode_png(png).map_err(|e| format!("Invalid {} face: {e}", model.name))?;
    let panel_size = model.size().map(|n| n as usize);
    if matches!(
        (panel_size, image.width, image.height),
        ([284, 597], 307, 615) | ([410, 810], 442, 810)
    ) {
        let [w, h] = panel_size;
        let stride = image.width as usize;
        for y in 1..h {
            image
                .rgba
                .copy_within(y * stride * 4..(y * stride + w) * 4, y * w * 4);
        }
        image.width = w as u32;
        image.height = h as u32;
        image.rgba.truncate(w * h * 4);
    }
    if model.id == "fx-991cncw" && image.height == 575 {
        image.height = panel_size[1] as u32;
        image.rgba.truncate(panel_size[0] * panel_size[1] * 4);
    }
    if [image.width as usize, image.height as usize] != panel_size {
        return Err("Face dimensions do not match the panel".into());
    }

    const MAX_TEXTURE_SIDE: usize = 2048;
    let longest_side = panel_size[0].max(panel_size[1]);
    if longest_side <= MAX_TEXTURE_SIDE {
        return Ok(ColorImage::from_rgba_unmultiplied(panel_size, &image.rgba));
    }

    let scale = MAX_TEXTURE_SIDE as f32 / longest_side as f32;
    let texture_size = [
        (panel_size[0] as f32 * scale).round() as usize,
        (panel_size[1] as f32 * scale).round() as usize,
    ];
    let mut rgba = Vec::with_capacity(texture_size[0] * texture_size[1] * 4);
    for y in 0..texture_size[1] {
        let source_y = y * panel_size[1] / texture_size[1];
        for x in 0..texture_size[0] {
            let source_x = x * panel_size[0] / texture_size[0];
            let offset = (source_y * panel_size[0] + source_x) * 4;
            rgba.extend_from_slice(&image.rgba[offset..offset + 4]);
        }
    }
    Ok(ColorImage::from_rgba_unmultiplied(texture_size, &rgba))
}

/// Make the plain backdrop around a photographed face transparent.
#[cfg(any(faces, test))]
fn clear_corners(image: &mut ColorImage) {
    let [w, h] = image.size;
    for corner in [0, w - 1, (h - 1) * w, h * w - 1] {
        let backdrop = image.pixels[corner];
        let [r, g, b, a] = backdrop.to_array();
        let (low, high) = (r.min(g).min(b), r.max(g).max(b));
        if a < 255 || low < 150 || high - low > 4 {
            continue;
        }
        let mut found = vec![corner];
        image.pixels[corner] = Color32::TRANSPARENT;
        let mut next = 0;
        while let Some(&i) = found.get(next) {
            next += 1;
            let x = i % w;
            let neighbors = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                i.checked_sub(w),
                Some(i + w).filter(|&i| i < w * h),
            ];
            for i in neighbors.into_iter().flatten() {
                if image.pixels[i] == backdrop {
                    image.pixels[i] = Color32::TRANSPARENT;
                    found.push(i);
                }
            }
        }
        // White can run into a white body. A large area is the body, so put it back.
        let limit = if low > 250 { 12 } else { 35 };
        if found.len() > w * h * limit / 100 {
            for i in found {
                image.pixels[i] = backdrop;
            }
        }
    }
}

/// A catalog-size copy, so the full faces need not all stay in memory.
#[cfg(any(feature = "bundled", test))]
fn thumbnail(image: &ColorImage) -> ColorImage {
    const LONGEST_SIDE: f32 = 320.;
    let [w, h] = image.size;
    let scale = (LONGEST_SIDE / w.max(h) as f32).min(1.);
    let size = [w, h].map(|n| (n as f32 * scale).round() as u32);
    let full = image::RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec())
        .expect("four bytes per pixel");
    let small = image::imageops::thumbnail(&full, size[0], size[1]);
    ColorImage::from_rgba_premultiplied(size.map(|n| n as usize), &small)
}

#[cfg(faces)]
fn load_face(ctx: &egui::Context, name: &str, image: ColorImage) -> TextureHandle {
    ctx.load_texture(
        name,
        image,
        TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
    )
}

fn corner(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8)
}

fn normalize(label: &str) -> String {
    label.trim().to_lowercase()
}

// ---------------------------------------------------------------------------
// Firmware loading
// ---------------------------------------------------------------------------

enum ArgAction {
    Run(Option<String>),
    Help,
}

/// Parse `--firmware <path>`, `--firmware=<path>`, a bare positional path,
/// or `--help`/`-h`. Pure so it can be unit-tested.
fn parse_args(args: &[String]) -> Result<ArgAction, String> {
    let mut firmware: Option<String> = None;
    let mut iter = args.iter().skip(1).peekable();
    while let Some(arg) = iter.next() {
        if arg == "--help" || arg == "-h" {
            return Ok(ArgAction::Help);
        } else if arg == "--firmware" {
            let value = iter
                .next()
                .ok_or_else(|| "--firmware requires a path value".to_string())?;
            firmware = Some(value.clone());
        } else if let Some(value) = arg.strip_prefix("--firmware=") {
            if value.is_empty() {
                return Err("--firmware requires a path value".to_string());
            }
            firmware = Some(value.to_string());
        } else if arg.starts_with('-') {
            return Err(format!("unknown option: {arg}"));
        } else if firmware.is_none() {
            firmware = Some(arg.clone());
        } else {
            return Err(format!("unexpected extra argument: {arg}"));
        }
    }
    Ok(ArgAction::Run(firmware))
}

const USAGE: &str = "\
Super Calculator - standalone calculator firmware emulator host

Usage: super-calculator [--firmware <path>] [path]

Options:
  --firmware <path>  Calculator guest image to load at startup
  -h, --help         Show this help

Without a path, open the calculator catalog.";

/// Candidate locations for a firmware path, in priority order. Absolute
/// paths are used as-is; relative paths are tried against the working
/// directory first, then the repository root derived from this crate's
/// manifest directory (`app/..`), then the manifest directory itself.
fn firmware_candidates(input: &Path, cwd: &Path, manifest_dir: &Path) -> Vec<PathBuf> {
    if input.is_absolute() {
        return vec![input.to_path_buf()];
    }
    vec![
        cwd.join(input),
        manifest_dir.join("..").join(input),
        manifest_dir.join(input),
    ]
}

fn resolve_firmware_path(input: &Path) -> PathBuf {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = firmware_candidates(input, &cwd, &manifest_dir);
    candidates
        .iter()
        .find(|candidate| candidate.is_file())
        .cloned()
        .unwrap_or_else(|| candidates.into_iter().next().unwrap())
}

enum Session {
    ClassPad(Box<classpad::Machine>),
    ClassWiz(Box<Machine>),
    Vintage(Box<vintage_machine::Machine>),
    Graph(Box<dyn graph::Machine>),
    Plus(plus_machine::Machine),
    #[cfg(feature = "mono")]
    Mono(mono_lcd::guest::Machine),
    Color(Box<color_machine::Machine>),
    /// A color guest, ClassPad or TI-84 Evo on its own thread.
    Live(Live),
}

impl Profile {
    fn open(self, bytes: &[u8]) -> Result<Session, String> {
        match self {
            Self::ClassPad(version) => {
                classpad::Machine::fresh(bytes, version).map(|m| Session::ClassPad(Box::new(m)))
            }
            Self::ClassWiz(g) => {
                Machine::for_guest(g, bytes).map(|m| Session::ClassWiz(Box::new(m)))
            }
            Self::Graph(id) => graph::open(id, bytes).map(Session::Graph),
            Self::Vintage(id) => {
                vintage_machine::Machine::new(id, bytes).map(|m| Session::Vintage(Box::new(m)))
            }
            Self::Plus(id) => plus_machine::Machine::new(id, bytes).map(Session::Plus),
            #[cfg(feature = "mono")]
            Self::Mono(_) => mono_lcd::guest::Machine::boot(bytes)
                .map(Session::Mono)
                .map_err(|e| format!("{e:?}")),
            Self::Color { board, version, .. } => {
                if !matches_color(bytes, board, version) {
                    return Err(format!("Expected {board} OS {version}"));
                }
                color_machine::Machine::new(bytes)
                    .map(|m| Session::Color(Box::new(m)))
                    .map_err(|e| format!("{e:?}"))
            }
        }
    }
}

impl Profile {
    /// Prepare a machine that is not continued from a saved state.
    fn setup(self, session: &mut Session) -> Result<(), String> {
        match (self, session) {
            (Self::ClassPad(version), Session::ClassPad(m)) => m.setup(version),
            _ => Ok(()),
        }
    }
}

fn matches_color(bytes: &[u8], board: &str, version: &str) -> bool {
    color_machine::identify(bytes).is_some_and(|(b, v)| b == board && v == version)
}

/// Load and validate a guest image. Errors name the path and the failure
/// class (empty input, directory, missing file, unreadable, empty, or
/// rejected by the machine's pinned-hash validation).
fn load_machine(input: &Path) -> Result<(Profile, Session), String> {
    if input.as_os_str().is_empty() {
        return Err("Enter the path to a firmware guest image first.".to_string());
    }
    let path = resolve_firmware_path(input);
    if path.is_dir() {
        return Err(format!(
            "Firmware path is a directory, not a file: {}",
            path.display()
        ));
    }
    if !path.is_file() {
        return Err(format!(
            "Firmware not found: {} (from '{}'). Pass --firmware <path> or correct the path in the catalog.",
            path.display(),
            input.display()
        ));
    }
    let bytes =
        fs::read(&path).map_err(|e| format!("Could not read firmware {}: {e}", path.display()))?;
    if bytes.is_empty() {
        return Err(format!("Firmware file is empty: {}", path.display()));
    }
    let preferred = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|v| v.to_str());
    if let Some(id) = vintage_machine::identify(&bytes, preferred) {
        let guest = Profile::Vintage(id);
        return Ok((guest, guest.open(&bytes)?));
    }
    if let Some(id) = graph::identify(&bytes, preferred) {
        let guest = Profile::Graph(id);
        return Ok((guest, guest.open(&bytes)?));
    }
    if bytes.len() == 0x20000 {
        if let Some(id) = plus_machine::identify(&bytes, preferred) {
            let guest = Profile::Plus(id);
            return Ok((guest, guest.open(&bytes)?));
        }
    }
    if let Some(version) = classpad::identify(&bytes) {
        let guest = Profile::ClassPad(version);
        return Ok((guest, guest.open(&bytes)?));
    }
    if matches!(
        bytes.len(),
        color_machine::PAYLOAD | color_machine::GIII_PAYLOAD
    ) || color_machine::GII_PAYLOADS.contains(&bytes.len())
    {
        let guest = MODELS
            .iter()
            .filter(|model| match model.guest {
                Profile::Color { board, version, .. } => matches_color(&bytes, board, version),
                _ => false,
            })
            .min_by_key(|model| Some(model.id) != preferred)
            .ok_or("Unsupported color board or OS version")?
            .guest;
        return Ok((guest, guest.open(&bytes)?));
    }
    #[cfg(feature = "mono")]
    if let Some(id) = mono_lcd::guest::identify(&bytes) {
        let guest = Profile::Mono(id);
        return Ok((guest, guest.open(&bytes)?));
    }
    Machine::from_image(&bytes)
        .map(|(g, m)| (Profile::ClassWiz(g), Session::ClassWiz(Box::new(m))))
        .map_err(|e| format!("{} was rejected: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// Panel geometry (original face pixels, scaled into the available rect)
// ---------------------------------------------------------------------------

/// Fit panel coordinates into `avail`,
/// preserving aspect ratio and centering. Returns (origin, scale) where
/// screen = origin + panel * scale.
fn fit_panel(model: &Model, avail: Rect) -> (Pos2, f32) {
    let [w, h] = model.size();
    let scale = (avail.width() / w).min(avail.height() / h);
    let origin = avail.center() - Vec2::new(w, h) * (scale * 0.5);
    (origin, scale)
}

fn panel_rect_to_screen(rect: [f32; 4], origin: Pos2, scale: f32) -> Rect {
    Rect::from_min_size(
        Pos2::new(origin.x + rect[0] * scale, origin.y + rect[1] * scale),
        Vec2::new(rect[2] * scale, rect[3] * scale),
    )
}

/// The display point under `pos`, on a model with a touchscreen. A drag that leaves the
/// screen stays at its edge when `clamp` is set.
fn touch_point(
    model: &Model,
    pos: Pos2,
    origin: Pos2,
    scale: f32,
    clamp: bool,
) -> Option<(u16, u16)> {
    // The icon strip below the display is part of the touchscreen.
    let (size, bottom) = match model.guest {
        Profile::ClassPad("03.10.2000" | "03.10.3000") => ([160., 240.], 264.),
        Profile::ClassPad(_) => ([320., 528.], 590.),
        _ => return None,
    };
    let lcd = panel_rect_to_screen(model.lcd(), origin, scale);
    let x = (pos.x - lcd.left()) / lcd.width() * size[0];
    let y = (pos.y - lcd.top()) / lcd.height() * size[1];
    if !clamp && !((0. ..size[0]).contains(&x) && (0. ..bottom).contains(&y)) {
        return None;
    }
    Some((x.clamp(0., size[0] - 1.) as u16, y.clamp(0., bottom) as u16))
}

fn screen_to_panel(pos: Pos2, origin: Pos2, scale: f32) -> (f32, f32) {
    ((pos.x - origin.x) / scale, (pos.y - origin.y) / scale)
}

/// Topmost (last-drawn) ex-panel key containing `pos`, if any.
fn hit_key(model: &Model, pos: Pos2, origin: Pos2, scale: f32) -> Option<&'static ex_panel::Key> {
    let (x, y) = screen_to_panel(pos, origin, scale);
    let hit = |key: &&ex_panel::Key| {
        let [kx, ky, kw, kh] = key.rect;
        x >= kx && x < kx + kw && y >= ky && y < ky + kh
    };
    #[cfg(feature = "mono")]
    if matches!(model.guest, Profile::Mono(_)) {
        return model.keys().iter().find(hit);
    }
    model.keys().iter().rev().find(hit)
}

// ---------------------------------------------------------------------------
// LCD conversion (192x64 framebuffer, 0 = blank, 255 = dark)
// ---------------------------------------------------------------------------

// PLUS row zero uses individual segment bits, numbered MSB first. The fx-5800P
// keeps the layout and relabels the statistics, matrix and vector segments.
/// Status symbols that system fonts often lack, drawn to fill `b`.
fn symbol(label: &str, b: Rect) -> Option<Vec<egui::Shape>> {
    use egui::Shape;
    let stroke = egui::Stroke::new((b.height() * 0.14).max(1.), LCD_INK);
    let line = |from: Pos2, to: Pos2| Shape::line_segment([from, to], stroke);
    let solid = |points: [Pos2; 3]| {
        vec![Shape::convex_polygon(
            points.to_vec(),
            LCD_INK,
            egui::Stroke::NONE,
        )]
    };
    let arrow = |tip: Pos2, tail: Pos2| {
        let wing = (tail.y - tip.y) * 0.4;
        vec![
            line(tail, tip),
            line(tip, tip + Vec2::new(-wing, wing)),
            line(tip, tip + Vec2::new(wing, wing)),
        ]
    };
    Some(match label {
        "▲" => solid([b.left_bottom(), b.center_top(), b.right_bottom()]),
        "▼" => solid([b.left_top(), b.right_top(), b.center_bottom()]),
        "◀" => solid([b.right_top(), b.right_bottom(), b.left_center()]),
        "▶" => solid([b.left_top(), b.right_center(), b.left_bottom()]),
        "↑" => arrow(b.center_top(), b.center_bottom()),
        "↓" => arrow(b.center_bottom(), b.center_top()),
        "∠" => vec![
            line(b.right_top(), b.left_bottom()),
            line(b.left_bottom(), b.right_bottom()),
        ],
        "Ⅱ" => [0.3, 0.7]
            .map(|x| {
                let x = b.left() + b.width() * x;
                line(Pos2::new(x, b.top()), Pos2::new(x, b.bottom()))
            })
            .to_vec(),
        "☀" => std::iter::once(Shape::circle_filled(b.center(), b.width() * 0.24, LCD_INK))
            .chain((0..8).map(|i| {
                let ray = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * b.width();
                line(b.center() + ray * 0.34, b.center() + ray * 0.5)
            }))
            .collect(),
        _ => return None,
    })
}

/// Paints a status label from its left edge and returns its right edge.
fn paint_indicator(painter: &egui::Painter, left: Pos2, size: f32, label: &str) -> f32 {
    let side = size * 0.7;
    let bounds = Rect::from_min_size(left - Vec2::new(0., side / 2.), Vec2::splat(side));
    if let Some(shapes) = symbol(label, bounds) {
        painter.extend(shapes);
        return bounds.right();
    }
    let font = FontId::proportional(size);
    painter
        .text(left, Align2::LEFT_CENTER, label, font, LCD_INK)
        .right()
}

fn plus_indicators(
    row: &[u8],
    programmable: bool,
) -> impl Iterator<Item = (usize, &'static str)> + '_ {
    let modes: &[(usize, &str)] = if programmable {
        &[
            (25, "SD"),
            (32, "REG"),
            (41, "FMLA"),
            (43, "PRGM"),
            (46, "ENG"),
        ]
    } else {
        &[(25, "STAT"), (32, "CMPLX"), (41, "MAT"), (47, "VCT")]
    };
    [(3, "S"), (5, "A"), (11, "M"), (14, "STO"), (17, "RCL")]
        .into_iter()
        .chain(modes.iter().copied())
        .chain([
            (58, "D"),
            (62, "R"),
            (67, "G"),
            (71, "FIX"),
            (74, "SCI"),
            (81, "Math"),
            (84, "↓"),
            (88, "↑"),
            (91, "Disp"),
        ])
        .filter(|&(bit, _)| row[bit] != 0)
}

fn lcd_to_rgba(lcd: &[u8]) -> Vec<u8> {
    let mut rgba = vec![0u8; lcd.len() * 4];
    for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let color = match lcd[i] {
            0 => LCD_BG,
            85 | 170 => LCD_BG.lerp_to_gamma(LCD_INK, f32::from(lcd[i]) / 255.),
            _ => LCD_INK,
        };
        pixel.copy_from_slice(&color.to_array());
    }
    rgba
}

// ---------------------------------------------------------------------------
// Keyboard mapping (app-side mnemonics over ex-panel labels)
// ---------------------------------------------------------------------------

/// Panel labels tried, in preference order, for a keyboard key. Digits and
/// operators match the printed key labels; letters (S/C/T/L/N/X/O) are
/// documented mnemonics, and Shift+8/9/0 produce ×/(/) on a US layout.
/// The code sent to the machine is always the matched key's ex_panel code.
fn keyboard_labels(key: EKey, shift: bool) -> &'static [&'static str] {
    match (key, shift) {
        (EKey::Num0, true) => &[")", "0"],
        (EKey::Num0, false) => &["0"],
        (EKey::Num1, _) => &["1"],
        (EKey::Num2, _) => &["2"],
        (EKey::Num3, _) => &["3"],
        (EKey::Num4, _) => &["4"],
        (EKey::Num5, _) => &["5"],
        (EKey::Num6, _) => &["6"],
        (EKey::Num7, _) => &["7"],
        (EKey::Num8, true) => &["×", "*", "8"],
        (EKey::Num8, false) => &["8"],
        (EKey::Num9, true) => &["(", "9"],
        (EKey::Num9, false) => &["9"],
        (EKey::Period, _) => &[".", ","],
        (EKey::Comma, _) => &[",", "."],
        (EKey::Plus, _) => &["+"],
        (EKey::Minus, _) => &["-", "−"],
        (EKey::Slash, _) => &["/", "÷"],
        (EKey::Equals, _) | (EKey::Enter, _) => &["EXE", "=", "ENTER", "SAVE"],
        (EKey::Backspace, _) => &["DEL", "SUPPR", "EFF", "⌫", "BSP", "CLx", "CE", "←"],
        (EKey::Delete, _) => &["DEL", "SUPPR", "EFF", "⌫", "CLR"],
        (EKey::Escape, _) => &["AC", "Clear", "CLx", "CLR", "CANCEL"],
        (EKey::ArrowUp, _) => &["Up", "▲", "↑"],
        (EKey::ArrowDown, _) => &["Down", "▼", "↓"],
        (EKey::ArrowLeft, _) => &["Left", "◀", "←"],
        (EKey::ArrowRight, _) => &["Right", "▶", "→"],
        (EKey::S, _) => &["sin"],
        (EKey::C, _) => &["cos"],
        (EKey::T, _) => &["tan"],
        (EKey::L, _) => &["log(a,b)", "log"],
        (EKey::N, _) => &["ln"],
        (EKey::X, _) => &["×", "*"],
        (EKey::O, _) => &["ON"],
        _ => &[],
    }
}

fn code_for_keyboard(model: &Model, key: EKey, shift: bool) -> Option<u16> {
    let labels = keyboard_labels(key, shift);
    labels.iter().find_map(|want| {
        model
            .keys()
            .iter()
            .enumerate()
            .find(|(i, _)| model.label(*i).eq_ignore_ascii_case(want))
            .map(|(_, candidate)| candidate.code)
    })
}

/// Keys newly down / newly up going from `previous` to `desired`, sorted.
fn diff_keys(previous: &BTreeSet<u16>, desired: &BTreeSet<u16>) -> (Vec<u16>, Vec<u16>) {
    (
        desired.difference(previous).copied().collect(),
        previous.difference(desired).copied().collect(),
    )
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

/// Filled by the thread that decodes the picture.
#[cfg(feature = "bundled")]
type FullFace = std::sync::Arc<std::sync::OnceLock<TextureHandle>>;

#[derive(Default)]
struct SuperCalculator {
    chooser: chooser::Chooser,
    /// Catalog-size faces, one per model.
    faces: Vec<Option<TextureHandle>>,
    /// The full-size face shown last.
    #[cfg(feature = "bundled")]
    full_face: Option<(usize, FullFace)>,
    selected: usize,
    search: String,
    filter: usize,
    #[cfg(not(feature = "bundled"))]
    firmware_path: String,
    machine: Option<Session>,
    plus_deadline: Option<Instant>,
    /// When the color guest last ran, to follow wall time.
    last_run: Option<Instant>,
    error: Option<String>,
    lcd_texture: Option<TextureHandle>,
    last_lcd: Vec<u8>,
    /// When the display or the held keys last changed.
    last_change: Option<Instant>,
    /// When this calculator wants to be drawn again.
    wake: Option<Duration>,
    /// Where the window first opens.
    position: Option<Pos2>,
    /// Codes last sent to the machine as down (via mouse or keyboard).
    sent_keys: BTreeSet<u16>,
    /// Codes currently held from the physical keyboard.
    kbd_keys: BTreeSet<u16>,
    /// Where the pen rests on a touchscreen.
    pen: Option<(u16, u16)>,
    /// Open calculators. Each is another instance, with a machine and no windows of its own.
    windows: Vec<SuperCalculator>,
    /// Closed calculators that are still being saved.
    saving: Vec<(usize, std::thread::JoinHandle<()>)>,
    /// Where to save this calculator. One on its own thread does it there.
    keep: Option<saves::Keep>,
    /// This calculator keeps its real size, instead of filling its window.
    real_size: bool,
    /// Something was pressed since it was last saved.
    used: bool,
    /// What the progress bar shows, and since when.
    #[cfg(web)]
    step: Option<(String, Instant)>,
    /// The calculator of this browser tab. The catalog has none.
    #[cfg(web)]
    only: Option<usize>,
}

fn open_guest(index: usize) -> Result<Session, String> {
    let mut session = open_fresh(index)?;
    MODELS[index].guest.setup(&mut session)?;
    Ok(session)
}

/// A machine that has not run yet.
fn open_fresh(index: usize) -> Result<Session, String> {
    let model = &MODELS[index];
    #[cfg(feature = "bundled")]
    return model.guest.open(model.image);
    #[cfg(web)]
    {
        let image = fs::read(web::guest_path(index)).map_err(|e| e.to_string())?;
        model.guest.open(&image)
    }
    #[cfg(not(any(web, feature = "bundled")))]
    {
        let path = match model.guest {
            #[cfg(feature = "mono")]
            Profile::Mono(id) => format!("roms/mono/{id}.guest"),
            _ if index == 0 => DEFAULT_FIRMWARE.into(),
            _ => format!("roms/{}/guest.bin", model.id),
        };
        let (guest, machine) = load_machine(Path::new(&path))?;
        if guest == model.guest {
            Ok(machine)
        } else {
            Err(format!("Incorrect guest for {}", model.name))
        }
    }
}

impl SuperCalculator {
    #[cfg(feature = "bundled")]
    fn load_faces(ctx: &egui::Context) -> Result<Vec<Option<TextureHandle>>, String> {
        // Models can share a face, so decode each one once.
        let first: Vec<Option<usize>> = MODELS
            .iter()
            .map(|m| {
                (!m.face.is_empty()).then(|| MODELS.iter().position(|n| n.face == m.face).unwrap())
            })
            .collect();
        let unique: BTreeSet<usize> = first.iter().copied().flatten().collect();
        let unique: Vec<usize> = unique.into_iter().collect();
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let decoded = std::thread::scope(|scope| {
            let workers: Vec<_> = unique
                .chunks(unique.len().div_ceil(threads).max(1))
                .map(|part| {
                    scope.spawn(move || {
                        part.iter()
                            .map(|&i| {
                                let mut image = face_image(&MODELS[i], MODELS[i].face)?;
                                clear_corners(&mut image);
                                Ok((i, thumbnail(&image)))
                            })
                            .collect::<Result<Vec<_>, String>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().expect("face decoder"))
                .collect::<Result<Vec<_>, String>>()
        })?;
        let mut textures: Vec<Option<TextureHandle>> = vec![None; MODELS.len()];
        for (i, image) in decoded.into_iter().flatten() {
            textures[i] = Some(load_face(ctx, MODELS[i].name, image));
        }
        Ok(first
            .into_iter()
            .map(|i| i.and_then(|i| textures[i].clone()))
            .collect())
    }

    /// The catalog-size face.
    #[cfg(not(web))]
    fn thumb(&self, _: &egui::Context, index: usize) -> Option<TextureHandle> {
        self.faces.get(index).cloned().flatten()
    }

    /// The catalog-size face, loaded when it is first shown.
    #[cfg(web)]
    fn thumb(&self, ctx: &egui::Context, index: usize) -> Option<TextureHandle> {
        let path = format!("thumbs/{}.png", MODELS[index].face_id());
        web::picture(ctx, path, |png| {
            let image = web::decode_png(png).map_err(|e| e.to_string())?;
            let size = [image.width as usize, image.height as usize];
            Ok(ColorImage::from_rgba_unmultiplied(size, &image.rgba))
        })
    }

    #[cfg(web)]
    fn same_face(&self, a: usize, b: usize) -> bool {
        MODELS[a].face_id() == MODELS[b].face_id()
    }

    /// Models with the same picture share its texture.
    #[cfg(not(web))]
    fn same_face(&self, a: usize, b: usize) -> bool {
        let id = |i: usize| self.faces.get(i)?.as_ref().map(TextureHandle::id);
        a == b || id(a) == id(b)
    }

    /// The full-size face, or the catalog-size one while the other is being decoded.
    #[cfg(feature = "bundled")]
    fn full_face(&mut self, ctx: &egui::Context, index: usize) -> Option<TextureHandle> {
        let model = &MODELS[index];
        let shown = self.full_face.as_ref().map(|(i, _)| *i);
        if shown.is_none_or(|i| !self.same_face(i, index)) {
            let slot = FullFace::default();
            self.full_face = Some((index, slot.clone()));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                if let Ok(mut image) = face_image(model, model.face) {
                    clear_corners(&mut image);
                    let _ = slot.set(load_face(&ctx, "Calculator face", image));
                    ctx.request_repaint();
                }
            });
        }
        self.full_face
            .as_ref()
            .and_then(|(_, face)| face.get().cloned())
            .or_else(|| self.faces.get(index).cloned().flatten())
    }

    /// The full-size face, or the catalog-size one while the other is loading.
    #[cfg(web)]
    fn full_face(&mut self, ctx: &egui::Context, index: usize) -> Option<TextureHandle> {
        let model = &MODELS[index];
        let path = web::face_path(index);
        web::picture(ctx, path, |png| {
            let mut image = face_image(model, png)?;
            clear_corners(&mut image);
            Ok(image)
        })
        .or_else(|| self.thumb(ctx, index))
    }

    /// Source-only builds have no face images.
    #[cfg(not(faces))]
    fn full_face(&mut self, _: &egui::Context, _: usize) -> Option<TextureHandle> {
        None
    }

    /// Open a model where it was left, without making the window wait for a slow one.
    fn launch(&mut self, ctx: &egui::Context, index: usize) {
        self.close();
        self.selected = index;
        let path = saves::path(index);
        if match MODELS[index].guest {
            Profile::Color { .. } | Profile::ClassPad(_) => true,
            Profile::Graph(id) => graph::threaded(id),
            _ => false,
        } {
            #[cfg(web)]
            let live = Live::open(ctx, index);
            #[cfg(not(web))]
            let live = Live::open(ctx, window_id(index), move || saves::open(index, path));
            self.machine = Some(Session::Live(live));
            return;
        }
        match saves::open(index, path) {
            Ok(opened) => {
                self.machine = Some(opened.session);
                self.keep = opened.keep;
            }
            Err(error) => self.error = Some(error),
        }
    }

    /// Save this calculator and end it. A slow one finishes on its thread.
    fn finish(&mut self) -> Option<(usize, std::thread::JoinHandle<()>)> {
        self.apply_key_diff(&BTreeSet::new());
        match self.machine.take()? {
            Session::Live(live) => Some((self.selected, live.close()?)),
            mut session => {
                if let (Some(keep), None) = (&self.keep, &self.error) {
                    keep.save(&mut session);
                }
                None
            }
        }
    }

    /// Forget everything the calculator has stored, and start it as new.
    fn erase(&mut self, ctx: &egui::Context) {
        self.close();
        if let Some(path) = saves::path(self.selected) {
            if let Err(e) = fs::remove_file(&path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    self.error = Some(format!("Could not erase {}: {e}", path.display()));
                    return;
                }
            }
        }
        self.launch(ctx, self.selected);
    }

    fn open_model(&mut self, index: usize) {
        self.close();
        self.selected = index;
        match open_guest(index) {
            Ok(machine) => self.machine = Some(machine),
            Err(error) => self.error = Some(error),
        }
    }

    fn start(&mut self, path: &Path) {
        self.close();
        match load_machine(path) {
            Ok((guest, mut machine)) => {
                if let Err(error) = guest.setup(&mut machine) {
                    self.error = Some(error);
                    return;
                }
                let folder = path
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(|s| s.to_str());
                let selected = MODELS
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.guest == guest)
                    .min_by_key(|(_, m)| Some(m.id) != folder);
                if let Some((i, _)) = selected {
                    self.selected = i;
                    self.machine = Some(machine);
                } else {
                    self.error = Some("No matching panel".into());
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn reset(&mut self, ctx: &egui::Context) {
        self.clear_input();
        match &mut self.machine {
            Some(Session::ClassWiz(m)) => m.reset(),
            Some(Session::Vintage(m)) => m.reset(),
            Some(Session::Graph(m)) => m.reset(),
            Some(Session::Plus(m)) => self.error = m.reset().err(),
            #[cfg(feature = "mono")]
            Some(Session::Mono(m)) => self.error = m.reset().err().map(|e| format!("{e:?}")),
            Some(Session::ClassPad(_)) => self.open_model(self.selected),
            Some(Session::Color(m)) => m.restart(),
            // A ClassPad goes back to its last saved state, and so does one that never opened.
            Some(Session::Live(live)) => {
                if live.ready() && !matches!(MODELS[self.selected].guest, Profile::ClassPad(_)) {
                    live.send(Input::Reset);
                } else {
                    self.launch(ctx, self.selected);
                }
            }
            None => {}
        }
    }

    fn close(&mut self) {
        self.machine = None;
        self.keep = None;
        self.clear_input();
    }

    fn clear_input(&mut self) {
        self.plus_deadline = None;
        self.last_run = None;
        self.error = None;
        self.last_lcd.clear();
        self.sent_keys.clear();
        self.kbd_keys.clear();
        self.pen = None;
    }

    /// Send press/release transitions for `desired` - (keyboard ∪ mouse)
    /// held codes - to the machine, in code order.
    fn apply_key_diff(&mut self, desired: &BTreeSet<u16>) {
        let (downs, ups) = diff_keys(&self.sent_keys, desired);
        self.used |= !downs.is_empty();
        // A machine stopped by a run error takes no further keys until Reset.
        if self.error.is_none() {
            match &mut self.machine {
                Some(Session::ClassWiz(machine)) => {
                    for code in downs {
                        machine.key(code, true);
                    }
                    for code in ups {
                        machine.key(code, false);
                    }
                }
                Some(Session::Vintage(machine)) => {
                    for code in downs {
                        machine.key(code, true);
                    }
                    for code in ups {
                        machine.key(code, false);
                    }
                }
                Some(Session::Graph(machine)) => {
                    for code in downs {
                        machine.key(code, true);
                    }
                    for code in ups {
                        machine.key(code, false);
                    }
                }
                Some(Session::Plus(machine)) => {
                    for code in downs {
                        self.plus_deadline = None;
                        let (a, b) = ex_panel::split(code);
                        if let Err(e) = machine.press(a, b) {
                            self.error = Some(e);
                            break;
                        }
                    }
                }
                Some(Session::ClassPad(machine)) => {
                    for code in downs {
                        if let Err(e) = machine.press(code) {
                            self.error = Some(e);
                            break;
                        }
                    }
                }
                Some(Session::Color(machine)) => {
                    for code in downs {
                        machine.key(code as u8, true);
                    }
                    for code in ups {
                        machine.key(code as u8, false);
                    }
                }
                Some(Session::Live(live)) => {
                    for code in downs {
                        live.send(Input::Key(code, true));
                    }
                    for code in ups {
                        live.send(Input::Key(code, false));
                    }
                }
                #[cfg(feature = "mono")]
                Some(Session::Mono(machine)) => {
                    for code in downs {
                        let (column, row) = mono_panel::split(code);
                        if let Err(e) = machine.press(column, row) {
                            self.error = Some(format!("{e:?}"));
                            break;
                        }
                    }
                }
                None => {}
            }
        }
        self.sent_keys = desired.clone();
    }

    fn update_keyboard(&mut self, ctx: &egui::Context, mouse: Option<u16>) {
        // While a text field has focus, keystrokes belong to the field.
        // On window blur, drop held keys so none stick in the guest.
        if ctx.wants_keyboard_input() || !ctx.input(|i| i.focused) {
            self.kbd_keys.clear();
            return;
        }
        let events: Vec<Event> = ctx.input(|i| i.events.clone());
        for event in events {
            if let Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } = event
            {
                if repeat {
                    continue;
                }
                // Leave Ctrl/Alt/Cmd shortcuts to the host application.
                if modifiers.ctrl || modifiers.alt || modifiers.command {
                    continue;
                }
                if let Some(code) = code_for_keyboard(&MODELS[self.selected], key, modifiers.shift)
                {
                    if pressed {
                        self.kbd_keys.insert(code);
                    } else {
                        self.kbd_keys.remove(&code);
                    }
                    // Preserve taps that begin and end in the same frame.
                    let mut held = self.kbd_keys.clone();
                    held.extend(mouse);
                    self.apply_key_diff(&held);
                }
            }
        }
    }

    fn run_machine(&mut self, now: Instant) {
        if self.machine.is_none() || self.error.is_some() {
            return;
        }
        let mut elapsed = self.last_run.map_or(Duration::ZERO, |t| now - t);
        if cfg!(web) {
            // A page in the background stands still, and does not catch up afterwards.
            elapsed = elapsed.min(Duration::from_millis(250));
        }
        if let Some(Session::Graph(_) | Session::Vintage(_)) = &self.machine {
            self.last_run = Some(now);
        }
        match &mut self.machine {
            Some(Session::Plus(m)) => {
                // Desktop command 1 polls every 15 ms, 36 times on second editions.
                let polls = if MODELS[self.selected].id.ends_with("-2") {
                    36
                } else {
                    30
                };
                let wait = Duration::from_millis(15 * polls);
                let deadline = self.plus_deadline.get_or_insert(now + wait);
                if now >= *deadline {
                    self.error = m.idle().err();
                    *deadline = now + wait;
                }
            }
            #[cfg(feature = "mono")]
            Some(Session::Mono(m)) => {
                if let Err(e) = m.idle() {
                    self.error = Some(format!(
                        "Monochrome guest stopped: {e:?}. Press Reset to restart the guest."
                    ));
                }
            }
            Some(Session::ClassPad(_)) | None => {}
            Some(Session::Live(live)) => self.error = live.error(),
            Some(Session::Graph(m)) => {
                m.run(elapsed.as_secs_f64());
            }
            Some(Session::Vintage(m)) => {
                m.run(elapsed.as_secs_f64());
            }
            Some(Session::Color(m)) => {
                // Follow wall time, but give the guest at most 12 ms of host time per frame.
                let elapsed = self.last_run.map_or(Duration::from_millis(16), |t| now - t);
                self.last_run = Some(now);
                if let Err(e) = m.run_for(
                    elapsed.min(Duration::from_millis(100)),
                    Duration::from_millis(12),
                ) {
                    self.error = Some(format!(
                        "Color guest stopped at PC 0x{:X}: {e:?}. Press Reset to restart the guest.",
                        m.cpu.pc
                    ));
                }
            }
            Some(Session::ClassWiz(m)) => {
                if let Err(e) = m.run_at(STEPS_PER_FRAME, now) {
                    let pc = m.pc();
                    self.sent_keys.clear();
                    self.kbd_keys.clear();
                    self.error = Some(format!(
                        "Emulator stopped at PC 0x{pc:X}: {e}. Press Reset to restart the guest."
                    ));
                }
            }
        }
    }

    fn sync_lcd_texture(&mut self) {
        let Some(machine) = &self.machine else { return };
        let ready = match machine {
            Session::Vintage(m) => Some((m.size(), m.frame(), TextureOptions::LINEAR)),
            Session::Graph(m) => Some(live::graph_picture(&**m)),
            Session::Color(m) => Some(live::color_picture(m)),
            Session::ClassPad(m) => Some(live::classpad_picture(&m.board.panel)),
            Session::Live(live) => match live.picture() {
                None => return,
                picture => picture,
            },
            _ => None,
        };
        if let Some((size, pixels, options)) = ready {
            if pixels != self.last_lcd {
                if let Some(texture) = &mut self.lcd_texture {
                    let image = if pixels.len() == size[0] * size[1] {
                        ColorImage::from_rgba_unmultiplied(size, &lcd_to_rgba(&pixels))
                    } else {
                        ColorImage::from_rgba_unmultiplied(size, &pixels)
                    };
                    texture.set(image, options);
                }
                self.last_lcd = pixels;
                self.last_change = Some(Instant::now());
            }
            return;
        }
        let pixels: Vec<u8>;
        let (lcd, size) = match machine {
            Session::ClassWiz(m) => (
                m.lcd(),
                if m.lcd().len() == 3072 {
                    [96, 32]
                } else {
                    [LCD_W, LCD_H]
                },
            ),
            Session::Plus(m) => {
                let packed = m.lcd();
                pixels = std::array::from_fn::<_, 3072, _>(|i| {
                    if packed[i / 8] & (0x80 >> (i % 8)) != 0 {
                        255
                    } else {
                        0
                    }
                })
                .to_vec();
                (pixels.as_slice(), [96, 32])
            }
            #[cfg(feature = "mono")]
            Session::Mono(m) => {
                let frame = match m.frame() {
                    Ok(frame) => frame,
                    Err(e) => {
                        self.error = Some(format!("Could not read guest LCD: {e:?}"));
                        return;
                    }
                };
                pixels = std::array::from_fn::<_, { 128 * 64 }, _>(|i| {
                    if frame[i / 8] & (0x80 >> (i % 8)) != 0 {
                        255
                    } else {
                        0
                    }
                })
                .to_vec();
                (pixels.as_slice(), [128, 64])
            }
            _ => unreachable!("frames are drawn above"),
        };
        if lcd == self.last_lcd.as_slice() {
            return;
        }
        if let Some(texture) = &mut self.lcd_texture {
            texture.set(
                ColorImage::from_rgba_unmultiplied(size, &lcd_to_rgba(lcd)),
                TextureOptions::NEAREST,
            );
        }
        self.last_lcd = lcd.to_vec();
        self.last_change = Some(Instant::now());
    }

    fn panel(&mut self, ui: &mut egui::Ui, now: Instant) {
        let model = &MODELS[self.selected];
        let avail = ui.available_rect_before_wrap();
        let (origin, scale) = fit_panel(model, avail);
        let body = Rect::from_min_size(origin, Vec2::from(model.size()) * scale);
        // Register the exact panel rect for hit-testing/clipping;
        // press/release itself is tracked from raw pointer state below.
        let _ = ui.interact(
            body,
            ui.id().with("calculator-panel"),
            Sense::click_and_drag(),
        );

        // A press belongs to the place where it began, even if the hand slips a little.
        let (primary_active, pointer_pos, pressed_at) = ui.ctx().input(|i| {
            let pos = i.pointer.interact_pos();
            (
                i.pointer.primary_down() || i.pointer.primary_clicked(),
                pos,
                i.pointer.press_origin().or(pos),
            )
        });
        let key_at = |pos: Option<Pos2>| {
            pos.filter(|&pos| body.contains(pos) && avail.contains(pos))
                .and_then(|pos| hit_key(model, pos, origin, scale))
        };
        let hovered = key_at(pointer_pos);
        if hovered.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        if let (Some(Session::Live(live)), Some(pos)) = (&self.machine, pointer_pos) {
            if live.busy() && body.contains(pos) {
                ui.ctx().set_cursor_icon(CursorIcon::Progress);
            } else if touch_point(model, pos, origin, scale, false).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
            let pen = pressed_at
                .filter(|_| primary_active)
                .and_then(|start| touch_point(model, start, origin, scale, false))
                .and_then(|_| touch_point(model, pos, origin, scale, true));
            if pen != self.pen {
                live.send(Input::Pen(pen));
                self.pen = pen;
                self.used = true;
            }
        }
        let mouse = key_at(pressed_at)
            .filter(|_| primary_active)
            .map(|key| key.code);
        self.update_keyboard(ui.ctx(), mouse);
        let mut desired = self.kbd_keys.clone();
        desired.extend(mouse);
        self.apply_key_diff(&desired);

        self.run_machine(now);
        self.sync_lcd_texture();
        self.wake = None;
        let keep_lcd_live = match &self.machine {
            Some(Session::ClassWiz(_) | Session::Vintage(_) | Session::Graph(_)) => true,
            #[cfg(feature = "mono")]
            Some(Session::Mono(_)) => true,
            Some(Session::Color(_)) => true,
            // Its thread asks for a repaint, but a click must also end.
            Some(Session::Live(_)) => !self.sent_keys.is_empty() || self.pen.is_some(),
            _ => false,
        };
        if keep_lcd_live && self.error.is_none() {
            // Keep the LCD live, but look less often while the calculator just waits.
            let working = matches!(&self.machine, Some(Session::ClassWiz(m)) if !m.idle());
            let recent = |at: Instant| at.elapsed() < Duration::from_millis(100);
            let busy =
                working || !self.sent_keys.is_empty() || self.last_change.is_some_and(recent);
            let wait = if busy { 16 } else { 50 };
            self.wake = Some(Duration::from_millis(wait));
        } else if let Some(deadline) = self.plus_deadline.filter(|_| self.error.is_none()) {
            self.wake = Some(deadline.saturating_duration_since(now));
        }

        let accent = theme::palette(ui.visuals()).accent;
        let face = self.full_face(ui.ctx(), self.selected);
        let painter = ui.painter_at(avail);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
        let lcd = panel_rect_to_screen(model.lcd(), origin, scale);
        if let Some(face) = &face {
            painter.image(face.id(), body, uv, Color32::WHITE);
        } else {
            painter.rect_filled(body, corner(16. * scale), BODY);
            painter.rect_filled(lcd.expand(6. * scale), 4., Color32::BLACK);
        }
        let starting = matches!(&self.machine, Some(Session::Live(live)) if !live.ready());
        if starting {
            painter.rect_filled(lcd, 0., LCD_BG);
            // A page shows a progress bar instead.
            if cfg!(not(web)) && self.error.is_none() {
                let font = FontId::proportional((lcd.width() * 0.07).clamp(11., 20.));
                painter.text(
                    lcd.center(),
                    Align2::CENTER_CENTER,
                    "Starting…",
                    font,
                    LCD_INK,
                );
            }
        } else if let Some(texture) = &self.lcd_texture {
            let mut display = lcd;
            let mut source = uv;
            if self.last_lcd.len() == 3072 {
                source.min.y = 1. / 32.;
                let height = lcd.height() * 0.11;
                display.min.y += height;
                painter.rect_filled(lcd, 0., LCD_BG);
                let programmable = model.guest == Profile::ClassWiz(ex_machine::Guest::Fx5800);
                for (bit, label) in plus_indicators(&self.last_lcd[..96], programmable) {
                    let x = lcd.left() + lcd.width() * bit as f32 / 96.;
                    let center = Pos2::new(x, lcd.top() + height * 0.5);
                    let size = height * 0.88;
                    if label.is_ascii() {
                        let font = FontId::proportional(size);
                        painter.text(center, Align2::CENTER_CENTER, label, font, LCD_INK);
                    } else {
                        let left = center - Vec2::new(size * 0.35, 0.);
                        paint_indicator(&painter, left, size, label);
                    }
                }
            } else if let Some(Session::ClassWiz(machine)) = &self.machine {
                let height = lcd.width() * 0.045;
                let strip =
                    Rect::from_min_max(lcd.left_top() - Vec2::new(0., height), lcd.right_top());
                painter.rect_filled(strip, 0., LCD_BG);
                let mut x = strip.left() + height * 0.25;
                for (offset, label) in machine.indicators() {
                    if offset >= 16 {
                        x = strip.right() - height * (23 - offset) as f32;
                    }
                    let left = Pos2::new(x, strip.center().y);
                    x = paint_indicator(&painter, left, height * 0.84, label) + height * 0.4;
                }
            }
            painter.image(texture.id(), display, source, Color32::WHITE);
        }

        #[cfg(web)]
        if let (Some(Session::Live(live)), None) = (&self.machine, &self.error) {
            if let Some(done) = live.starting() {
                // In the middle of an empty display, below what a starting one shows.
                let size = Vec2::new(lcd.width() * 0.86, (lcd.height() * 0.12).clamp(20., 28.));
                let bottom =
                    lcd.center_bottom() - Vec2::new(0., size.y * 0.5 + lcd.height() * 0.03);
                let center = if starting { lcd.center() } else { bottom };
                self.progress_bar(ui, Rect::from_center_size(center, size), "Starting", done);
            }
        }

        for (i, key) in model.keys().iter().enumerate() {
            let rect = panel_rect_to_screen(key.rect, origin, scale);
            if let (Some(Session::Vintage(m)), vintage_machine::SWITCH) = (&self.machine, key.code)
            {
                // The face shows the default position, so draw the knob where it is now.
                if let Some((position, count)) = m.switch() {
                    let width = rect.width() / count as f32;
                    let left = rect.left() + width * position as f32;
                    let knob = Rect::from_min_size(
                        Pos2::new(left, rect.top()),
                        Vec2::new(width, rect.height()),
                    );
                    painter.rect_filled(rect, 1., Color32::BLACK);
                    painter.rect_filled(knob.shrink(scale), 1., Color32::from_rgb(200, 196, 186));
                }
                continue;
            }
            let pressed = desired.contains(&key.code);
            if face.is_some() {
                let over = hovered.is_some_and(|k| k.code == key.code);
                if pressed || over {
                    painter.rect_filled(
                        rect,
                        corner(rect.height() * 0.25),
                        accent.gamma_multiply(if pressed { 0.5 } else { 0.18 }),
                    );
                }
                continue;
            }
            let text = MODELS[self.selected].label(i);
            let label = normalize(text);
            let fill = if pressed {
                accent
            } else if label == "=" {
                Color32::from_rgb(0, 110, 96)
            } else if label == "on" {
                Color32::from_rgb(120, 38, 38)
            } else if label.chars().all(|c| c.is_ascii_digit())
                || matches!(
                    label.as_str(),
                    "." | "+" | "-" | "−" | "×" | "*" | "÷" | "/" | "="
                )
            {
                Color32::from_rgb(56, 58, 68)
            } else {
                Color32::from_rgb(36, 36, 42)
            };
            let key_radius = (rect.height() * 0.25).clamp(2.0, 10.0);
            painter.rect_filled(rect, corner(key_radius), fill);
            // Shrink long labels ("log(a,b)", "Square Root") to fit the key.
            let fit_by_width = rect.width() / (text.chars().count().max(1) as f32 * 0.62);
            let font_size = (rect.height() * 0.42).min(fit_by_width).clamp(5.0, 30.0);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(font_size),
                if pressed {
                    Color32::BLACK
                } else {
                    Color32::from_rgb(235, 238, 245)
                },
            );
        }
    }
}

impl eframe::App for SuperCalculator {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        #[cfg(web)]
        if let Some(index) = self.only {
            return self.tab(ctx, index);
        }
        #[cfg(web)]
        if web::has_moved() {
            self.chooser.set_pending(web::versions_step());
        }
        #[cfg(web)]
        let before = self.chooser.pending();
        let p = theme::palette(&ctx.style().visuals);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.base))
            .show(ctx, |ui| {
                self.show_error(ui, "Could not open the calculator.");
                self.catalog(ui);
            });
        #[cfg(web)]
        {
            let pending = self.chooser.pending();
            if pending != before {
                web::set_versions_step(pending);
            }
            web::keep_faces(pending);
        }
        // Closing the catalog closes and saves every calculator.
        let quit = ctx.input(|i| i.viewport().close_requested());
        let mut windows = std::mem::take(&mut self.windows);
        windows.retain_mut(|calculator| {
            let open = !quit && calculator.window(ctx);
            if !open {
                self.saving.extend(calculator.finish());
            }
            open
        });
        self.windows = windows;
        // Drawing one window draws them all, so they share one timer. It runs on a visible
        // window, because a minimized catalog may get no paint messages.
        if let Some(wake) = self.windows.iter().filter_map(|c| c.wake).min() {
            let visible = ctx.input(|i| {
                let mut ids = self.windows.iter().map(|c| window_id(c.selected));
                ids.find(|id| {
                    let info = i.raw.viewports.get(id);
                    info.is_some_and(|v| v.minimized != Some(true))
                })
            });
            ctx.request_repaint_after_for(wake, visible.unwrap_or(egui::ViewportId::ROOT));
        }
        if quit {
            self.wait_for_saves(None);
        }
    }

    /// Lets the page save the app when its tab is hidden.
    #[cfg(web)]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    #[cfg(web)]
    fn save(&mut self, _: &mut dyn eframe::Storage) {
        self.save_all();
    }

    #[cfg(web)]
    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(5)
    }
}

/// How much larger than measured the user wants real sizes, kept between runs.
fn size_correction(ctx: &egui::Context) -> f32 {
    ctx.data_mut(|d| *d.get_persisted_mut_or(egui::Id::new("size correction"), 1.))
}

/// Points per millimetre on a screen with this many pixels per point.
fn points_per_mm(ctx: &egui::Context, pixels_per_point: f32) -> f32 {
    static DENSITY: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let measured = DENSITY.get_or_init(ruler::pixels_per_mm);
    let points = match measured {
        Some(pixels) => pixels / pixels_per_point,
        // Without a known screen size, a point is taken as 1/96 inch.
        None => 96. / 25.4 / ctx.zoom_factor(),
    };
    points * size_correction(ctx)
}

/// The size of the calculator in a new window: as tall as the screen allows, but not much
/// larger than the real one. At real size a window that is too small shows a part of it.
fn window_size(real: Vec2, room: Vec2, real_size: bool) -> Vec2 {
    if real_size {
        real.min(room)
    } else {
        real * (room.x / real.x).min(room.y / real.y).min(1.5)
    }
}

fn window_id(index: usize) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("calculator", index))
}

impl SuperCalculator {
    /// Height of the bar above a calculator.
    const BAR: f32 = 40.;

    /// Wait until closed calculators are on disk: all of them, or one model.
    fn wait_for_saves(&mut self, only: Option<usize>) {
        for (index, thread) in std::mem::take(&mut self.saving) {
            if only.is_none_or(|i| i == index) || thread.is_finished() {
                if thread.join().is_err() {
                    eprintln!("Could not save {}", MODELS[index].name);
                }
            } else {
                self.saving.push((index, thread));
            }
        }
    }

    /// Open a model in its own window, or bring that window to the front.
    fn open_window(&mut self, ctx: &egui::Context, index: usize) {
        // In a browser a calculator has its own tab or window.
        #[cfg(web)]
        {
            self.error = web::open_tab(ctx, index).err();
        }
        #[cfg(not(web))]
        {
            if self.windows.iter().any(|w| w.selected == index) {
                ctx.send_viewport_cmd_to(window_id(index), egui::ViewportCommand::Focus);
                return;
            }
            self.wait_for_saves(Some(index));
            self.add_window(ctx, |calculator| calculator.launch(ctx, index));
        }
    }

    fn add_window(&mut self, ctx: &egui::Context, open: impl FnOnce(&mut Self)) {
        let mut calculator = Self {
            faces: self.faces.clone(),
            lcd_texture: Some(ctx.load_texture(
                "Calculator LCD",
                ColorImage::new([LCD_W, LCD_H], LCD_BG),
                TextureOptions::NEAREST,
            )),
            ..Default::default()
        };
        // Cascade from the top of the screen, because most calculators need its full height.
        let main = ctx.input(|i| i.viewport().outer_rect).unwrap_or(Rect::ZERO);
        let step = 40. * (self.windows.len() % 8 + 1) as f32;
        let top = if (-50. ..1000.).contains(&main.top()) {
            0.
        } else {
            main.top()
        };
        calculator.position = Some(Pos2::new(main.left().max(0.) + step, top));
        open(&mut calculator);
        self.error = calculator.error.take();
        if calculator.machine.is_some() {
            self.windows.retain(|w| w.selected != calculator.selected);
            self.windows.push(calculator);
        }
    }

    fn show_error(&self, ui: &mut egui::Ui, title: &str) {
        let Some(error) = &self.error else { return };
        egui::Frame::NONE
            .fill(theme::palette(ui.visuals()).error)
            .corner_radius(4.)
            .outer_margin(8)
            .inner_margin(12)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("error")
                    .max_height(90.)
                    .show(ui, |ui| {
                        ui.label(theme::strong(title, 14.));
                        ui.add(egui::Label::new(error).wrap());
                    });
            });
    }

    /// Compare the screen with a bank card, which has the same size everywhere.
    fn check_size(ui: &mut egui::Ui, points_per_mm: f32) {
        ui.set_max_width(54. * points_per_mm);
        ui.label("Hold a bank card upright against the box. Move the slider until they match.");
        let mut correction = size_correction(ui.ctx());
        let slider = egui::Slider::new(&mut correction, 0.6..=1.6)
            .custom_formatter(|n, _| format!("{:.0}%", n * 100.))
            .custom_parser(|s| Some(s.trim_end_matches('%').parse::<f64>().ok()? / 100.))
            .step_by(0.005);
        if ui.add(slider).changed() {
            ui.ctx()
                .data_mut(|d| d.insert_persisted(egui::Id::new("size correction"), correction));
        }
        let card = Vec2::new(53.98, 85.6) * points_per_mm;
        let (card, _) = ui.allocate_exact_size(card, Sense::hover());
        let edge = egui::Stroke::new(1_f32, theme::palette(ui.visuals()).text);
        ui.painter().rect_stroke(
            card,
            corner(3.2 * points_per_mm),
            edge,
            egui::StrokeKind::Inside,
        );
    }

    /// Show this calculator in its own window. False once the user closes it.
    fn window(&mut self, ctx: &egui::Context) -> bool {
        const BAR: f32 = SuperCalculator::BAR;
        let model = &MODELS[self.selected];
        let [w, h] = model.size();
        let id = window_id(self.selected);
        // The window may be on another screen than the catalog.
        let (monitor, pixels) = ctx.input(|i| {
            let own = i.raw.viewports.get(&id);
            let main = i.viewport();
            (
                own.and_then(|v| v.monitor_size).or(main.monitor_size),
                own.and_then(|v| v.native_pixels_per_point)
                    .or(main.native_pixels_per_point),
            )
        });
        let pixels = pixels.map_or(ctx.pixels_per_point(), |p| p * ctx.zoom_factor());
        let points_per_mm = points_per_mm(ctx, pixels);
        let real = Vec2::new(w, h) * (model.height_mm() * points_per_mm / h);
        // Leave space for the title bar and the taskbar.
        let room = monitor.unwrap_or(Vec2::new(1200., 820.)) - Vec2::new(40., 90. + BAR);
        let size = |real_size| window_size(real, room, real_size) + Vec2::new(0., BAR);
        let title = [chooser::title(model), &chooser::label(model)].join(" ");
        let window = egui::ViewportBuilder::default()
            .with_title(title.trim())
            .with_app_id("super-calculator")
            .with_icon(app_icon())
            .with_min_inner_size([240., 200.])
            .with_inner_size(size(self.real_size));
        let window = match self.position {
            Some(position) => window.with_position(position),
            None => window,
        };
        ctx.show_viewport_immediate(id, window, |ctx, _| {
            let was = self.real_size;
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| self.contents(ui, real, points_per_mm));
            if was != self.real_size {
                let size = size(self.real_size);
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            !ctx.input(|i| i.viewport().close_requested())
        })
    }

    /// Everything in a calculator's window.
    fn contents(&mut self, ui: &mut egui::Ui, real: Vec2, points_per_mm: f32) {
        let model = &MODELS[self.selected];
        let id = window_id(self.selected);
        let ctx = &ui.ctx().clone();
        let area = ui.available_size() - Vec2::new(0., Self::BAR);
        let p = theme::palette(&ctx.style().visuals);
        let fill = egui::Frame::NONE.fill(p.base);
        egui::TopBottomPanel::top(egui::Id::new(id).with("bar"))
            .exact_height(Self::BAR)
            .show_separator_line(false)
            .frame(fill.inner_margin(egui::Margin::symmetric(8, 4)))
            .show_inside(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("Reset", |ui| {
                        let restart = ui.button("Restart").on_hover_text(
                            "Keeps what the real calculator keeps when it is reset.",
                        );
                        if restart.clicked() {
                            self.reset(ctx);
                            ui.close_menu();
                        }
                        let erase = ui
                            .button("Erase memory")
                            .on_hover_text("Deletes everything stored and starts as new.");
                        if erase.clicked() {
                            self.erase(ctx);
                            ui.close_menu();
                        }
                    });
                    let name = if self.real_size { "Fit" } else { "Real size" };
                    if ui.button(name).clicked() {
                        self.real_size = !self.real_size;
                    }
                    if self.real_size {
                        ui.menu_button("Check", |ui| Self::check_size(ui, points_per_mm));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let scale = (area.x / real.x).min(area.y / real.y);
                        let scale = if self.real_size { 1. } else { scale };
                        let text = format!("{:.0}%", scale * 100.);
                        let about = format!(
                            "{text} of the real size. The real one is about {:.0} mm tall.",
                            model.height_mm()
                        );
                        let small = |text: &str| RichText::new(text).size(12.).color(p.soft);
                        ui.label(small(&text)).on_hover_text(about);
                        if let Some((tag, about)) = chooser::skin(model) {
                            ui.add(egui::Label::new(small(tag)).truncate())
                                .on_hover_text(about);
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(fill)
            .show_inside(ui, |ui| {
                self.show_error(ui, "The calculator stopped. Select Reset to try again.");
                if !self.real_size {
                    self.panel(ui, Instant::now());
                    return;
                }
                egui::ScrollArea::both()
                    .id_salt(id)
                    .drag_to_scroll(false)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Centered in a window that is larger than the calculator.
                        let area = real.max(ui.available_size());
                        let (rect, _) = ui.allocate_exact_size(area, Sense::hover());
                        let rect = Rect::from_center_size(rect.center(), real);
                        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                            self.panel(ui, Instant::now());
                        });
                    });
            });
    }
}

#[cfg(web)]
impl SuperCalculator {
    /// The whole page of a tab with one calculator.
    fn tab(&mut self, ctx: &egui::Context, index: usize) {
        if let Some(result) = web::ready() {
            match result {
                Ok(()) => self.launch(ctx, index),
                Err(error) => self.error = Some(error),
            }
        }
        web::keep_faces(Some(index));
        let p = theme::palette(&ctx.style().visuals);
        let model = &MODELS[index];
        let points_per_mm = points_per_mm(ctx, ctx.pixels_per_point());
        let [w, h] = model.size();
        let real = Vec2::new(w, h) * (model.height_mm() * points_per_mm / h);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.base))
            .show(ctx, |ui| {
                if self.machine.is_some() {
                    let was = self.real_size;
                    self.contents(ui, real, points_per_mm);
                    if was != self.real_size {
                        let size = web::page_size(ctx, index, self.real_size);
                        web::resize(size.x, size.y);
                    }
                    return;
                }
                self.show_error(ui, "Could not open the calculator.");
                if self.error.is_none() {
                    let size = Vec2::new(ui.available_width().min(320.), 28.);
                    let bar = Rect::from_center_size(ui.max_rect().center(), size);
                    let label = format!("Loading {}", chooser::title(model));
                    self.progress_bar(ui, bar, &label, web::download_progress());
                }
            });
        if let Some(wake) = self.wake {
            ctx.request_repaint_after(wake);
        }
    }

    /// A bar with the percentage and the time left, or a moving one when that is unknown.
    fn progress_bar(&mut self, ui: &mut egui::Ui, rect: Rect, label: &str, done: Option<f32>) {
        let (step, since) = self
            .step
            .take()
            .filter(|(step, _)| step == label)
            .unwrap_or_else(|| (label.to_owned(), Instant::now()));
        let spent = since.elapsed().as_secs_f32();
        self.step = Some((step, since));
        let mut text = format!("{label}…");
        if let Some(done) = done {
            text = format!("{label} {:.0}%", done * 100.);
            // The first moments say little about the rest.
            if done > 0.05 && spent > 0.5 {
                let left = (spent / done * (1. - done)).ceil().max(1.);
                text += &format!(", about {left:.0} s left");
            }
        }
        let p = theme::palette(ui.visuals());
        ui.painter().rect_filled(rect, 4., p.layer);
        let share = done.unwrap_or(ui.input(|i| (i.time * 0.6).fract()) as f32);
        let filled = match done {
            Some(_) => {
                Rect::from_min_size(rect.min, Vec2::new(rect.width() * share, rect.height()))
            }
            // A block that moves from left to right.
            None => {
                let left = rect.left() + rect.width() * 0.75 * share;
                Rect::from_min_size(
                    Pos2::new(left, rect.top()),
                    Vec2::new(rect.width() * 0.25, rect.height()),
                )
            }
        };
        ui.painter()
            .rect_filled(filled, 4., p.accent.gamma_multiply(0.55));
        let edge = egui::Stroke::new(1_f32, p.stroke);
        ui.painter()
            .rect_stroke(rect, 4., edge, egui::StrokeKind::Inside);
        let font = FontId::proportional((rect.width() * 0.055).clamp(10., 14.));
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, text, font, p.text);
        ui.ctx().request_repaint();
    }

    /// Save what was used since the last time. A closed tab gives no other chance.
    pub fn save_all(&mut self) {
        if !std::mem::take(&mut self.used) || self.error.is_some() {
            return;
        }
        match (&mut self.machine, &self.keep) {
            (Some(Session::Live(live)), _) => live.send(Input::Save),
            (Some(session), Some(keep)) => keep.save(session),
            _ => {}
        }
    }
}

fn app_icon() -> std::sync::Arc<egui::IconData> {
    static ICON: std::sync::OnceLock<std::sync::Arc<egui::IconData>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        decode_png(include_bytes!("../assets/icon.png"))
            .expect("valid app icon")
            .into()
    })
    .clone()
}

#[cfg(web)]
fn main() {}

#[cfg(not(web))]
fn main() {
    let args: Vec<String> = env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let startup_path = match parse_args(&args) {
        Ok(ArgAction::Help) => {
            println!("{USAGE}");
            return;
        }
        Ok(ArgAction::Run(path)) => path,
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("super-calculator")
            .with_icon(app_icon())
            .with_inner_size([1200., 820.])
            .with_min_inner_size([360., 520.]),
        ..Default::default()
    };
    #[cfg(windows)]
    let options = {
        use eframe::{egui_wgpu::WgpuSetup, wgpu};
        let mut options = options;
        if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
            setup.power_preference = wgpu::PowerPreference::LowPower;
        }
        options
    };
    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            let mut app = SuperCalculator {
                #[cfg(feature = "bundled")]
                faces: SuperCalculator::load_faces(&cc.egui_ctx)?,
                #[cfg(not(feature = "bundled"))]
                firmware_path: startup_path
                    .clone()
                    .unwrap_or_else(|| DEFAULT_FIRMWARE.into()),
                ..Default::default()
            };
            if let Some(path) = startup_path {
                app.add_window(&cc.egui_ctx, |c| c.start(Path::new(&path)));
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        eprintln!("Super Calculator failed to start: {e}");
        std::process::exit(1);
    }
}

#[cfg(any(test, feature = "check"))]
mod verify;

#[cfg(test)]
mod tests {
    use super::*;

    fn panel_code(label: &str) -> Option<u16> {
        ex_panel::KEYS
            .iter()
            .find(|key| normalize(key.label) == normalize(label))
            .map(|key| key.code)
    }

    #[test]
    fn touches_land_on_the_point_below_the_finger() {
        let model = |id: &str| MODELS.iter().find(|m| m.id == id).unwrap();
        let at = |id: &str, x: f32, y: f32, clamp: bool| {
            let pos = Pos2::new(10. + 2. * x, 20. + 2. * y);
            touch_point(model(id), pos, Pos2::new(10., 20.), 2., clamp)
        };
        // The older ClassPad draws 160 x 240 dots on 191 x 252 face pixels.
        assert_eq!(at("classpad-3103", 35., 48., false), Some((0, 0)));
        assert_eq!(at("classpad-3103", 130.5, 174., false), Some((80, 120)));
        assert_eq!(at("classpad-3103", 225.9, 299.9, false), Some((159, 239)));
        // The Menu icon sits below the display.
        assert!(at("classpad-3103", 77., 313., false).unwrap().1 > 240);
        assert!(at("classpad-02.01.7003.0000", 133., 616., false).unwrap().1 > 528);
        assert_eq!(at("classpad-3103", 20., 174., false), None);
        assert_eq!(at("classpad-3103", 20., 174., true), Some((0, 120)));
        assert_eq!(at("fx-cg50", 400., 400., false), None);
    }

    #[test]
    fn a_new_window_fits_the_screen() {
        let real = Vec2::new(400., 1000.);
        let size = |x, y, real_size| window_size(real, Vec2::new(x, y), real_size);
        assert_eq!(size(2000., 500., false), Vec2::new(200., 500.));
        assert_eq!(size(2000., 500., true), Vec2::new(400., 500.));
        assert_eq!(size(200., 5000., false), Vec2::new(200., 500.));
        // A large screen does not make a pocket calculator huge.
        assert_eq!(size(9000., 9000., false), Vec2::new(600., 1500.));
        assert_eq!(size(9000., 9000., true), real);
    }

    #[test]
    fn real_sizes_are_those_of_a_hand_held() {
        for model in MODELS {
            let [w, h] = model.size();
            let height = model.height_mm();
            let width = height * w / h;
            assert!(
                (45. ..210.).contains(&width) && (75. ..210.).contains(&height),
                "{}: {width} x {height} mm",
                model.id
            );
        }
    }

    #[test]
    fn every_indicator_can_be_drawn() {
        let plus = [false, true].map(|p| plus_indicators(&[1; 96], p).collect::<Vec<_>>());
        let labels = plus.iter().flatten().map(|&(_, label)| label);
        for label in labels.chain(ex_machine::INDICATORS.into_iter().flatten()) {
            let drawn = symbol(label, Rect::from_min_size(Pos2::ZERO, Vec2::splat(8.)));
            assert!(label.is_ascii() || drawn.is_some(), "{label} needs a shape");
        }
    }

    /// Makes the catalog pictures for the browser: cargo test web_thumbnails -- --ignored
    #[test]
    #[ignore = "writes target/web/thumbs"]
    fn web_thumbnails() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let out = root.join("target/web/thumbs");
        fs::create_dir_all(&out).unwrap();
        let mut done = BTreeSet::new();
        for model in MODELS.iter().filter(|m| done.insert(m.face_id())) {
            let png = fs::read(root.join(format!("roms/{}/face.png", model.face_id()))).unwrap();
            let mut image = face_image(model, &png).unwrap();
            clear_corners(&mut image);
            let small = thumbnail(&image);
            let pixels = small.pixels.iter().flat_map(Color32::to_srgba_unmultiplied);
            let [w, h] = small.size.map(|n| n as u32);
            image::RgbaImage::from_raw(w, h, pixels.collect())
                .unwrap()
                .save(out.join(format!("{}.png", model.face_id())))
                .unwrap();
        }
        println!("{} pictures", done.len());
    }

    #[cfg(feature = "bundled")]
    #[test]
    fn bundled_faces_fit_egui_texture_limit() {
        for model in MODELS {
            if model.face.is_empty() {
                continue;
            }
            let face = face_image(model, model.face).unwrap();
            assert!(
                face.size[0] <= 2048 && face.size[1] <= 2048,
                "{}",
                model.name
            );
        }
    }

    #[cfg(feature = "bundled")]
    #[test]
    fn catalog_click_runs_bundled_guest_and_panel_keys() {
        let ctx = egui::Context::default();
        let mut app = SuperCalculator {
            faces: SuperCalculator::load_faces(&ctx).unwrap(),
            ..Default::default()
        };
        let screen = Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(
                ex_panel::WIDTH,
                ex_panel::HEIGHT.max(MODELS.len() as f32 * 280.),
            ),
        );
        let mut now = Instant::now();
        let mut frame = |app: &mut SuperCalculator, click: Option<Pos2>| {
            now += Duration::from_millis(16);
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            if let Some(pos) = click {
                input.events.push(Event::PointerMoved(pos));
                for pressed in [true, false] {
                    input.events.push(Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                }
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        if app.machine.is_some() {
                            app.panel(ui, now);
                        } else {
                            app.catalog(ui);
                        }
                    });
            });
        };
        let standard_models: Vec<_> = MODELS
            .iter()
            .enumerate()
            .filter(|(_, _model)| {
                #[cfg(feature = "mono")]
                if matches!(_model.guest, Profile::Mono(_)) {
                    return false;
                }
                !matches!(
                    _model.guest,
                    Profile::Color { .. }
                        | Profile::ClassPad(_)
                        | Profile::Vintage(_)
                        | Profile::Graph(_)
                )
            })
            .collect();
        assert_eq!(standard_models.len(), 116);
        for (index, model) in standard_models {
            chooser::launch(&mut app, &ctx, index);
            let ti = matches!(
                model.guest,
                Profile::ClassWiz(
                    ex_machine::Guest::Ti30xPlus
                        | ex_machine::Guest::Ti30xPrio
                        | ex_machine::Guest::Ti30xPro
                )
            );
            assert_eq!(
                code_for_keyboard(model, EKey::Enter, false),
                Some(match model.id {
                    "fx-5800p" => 0x840,
                    _ if ti => 33,
                    _ => 0x140,
                })
            );
            assert_eq!(
                code_for_keyboard(model, EKey::Backspace, false),
                Some(if ti { 40 } else { 0x408 })
            );
            let other = MODELS.iter().find(|m| m.guest != model.guest).unwrap();
            assert!(other.guest.open(model.image).is_err());

            assert!(app.machine.is_some(), "{:?}", app.error);
            frame(&mut app, None);
            let cw = model.series() == "CW";
            let labels: &[&str] = if cw {
                &["OK", "1", "+", "2", "="]
            } else if model.id == "fx-5800p" {
                // The first 1 picks COMP from the start-up MODE menu.
                &["1", "1", "+", "2", "="]
            } else {
                &["1", "+", "2", "="]
            };
            for &label in labels {
                let key = model
                    .keys()
                    .iter()
                    .rev()
                    .find(|k| k.label == label || (label == "=" && k.label == "EXE"))
                    .unwrap();
                frame(
                    &mut app,
                    Some(
                        panel_rect_to_screen(
                            key.rect,
                            fit_panel(model, screen).0,
                            fit_panel(model, screen).1,
                        )
                        .center(),
                    ),
                );
                for _ in 0..8 {
                    frame(&mut app, None);
                }
            }
            if ti {
                // MathPrint shows the result glyph at the top right.
                let result: Vec<u16> = app
                    .last_lcd
                    .chunks_exact(LCD_W)
                    .skip(1)
                    .take(14)
                    .map(|row| {
                        row[181..191]
                            .iter()
                            .fold(0u16, |bits, &pixel| (bits << 1) | u16::from(pixel != 0))
                    })
                    .collect();
                let three = [
                    0x0fc, 0x1fe, 0x386, 0x303, 0x003, 0x007, 0x07e, 0x07c, 0x006, 0x003, 0x303,
                    0x387, 0x1fe, 0x0fc,
                ];
                assert_eq!(result, three, "{}", model.name);
            } else if app.last_lcd.len() == 3072 {
                let glyph: [u8; 9] = std::array::from_fn(|i| {
                    app.last_lcd[(23 + i) * 96 + 91..(24 + i) * 96]
                        .iter()
                        .fold(0, |bits, &v| (bits << 1) | u8::from(v != 0))
                });
                let small = [0, 0, 14, 17, 1, 6, 1, 17, 14];
                let three = [14, 17, 17, 1, 6, 1, 17, 17, 14];
                assert!(
                    glyph == three || model.id == "fx-5800p" && glyph == small,
                    "{} {glyph:?}",
                    model.name
                );
            } else {
                // Match every row of the result glyph against the ex-machine fixture.
                let result: Vec<u16> = app
                    .last_lcd
                    .chunks_exact(LCD_W)
                    .skip(49)
                    .take(12)
                    .map(|row| {
                        row[LCD_W - 9..]
                            .iter()
                            .fold(0, |bits, &pixel| (bits << 1) | u16::from(pixel != 0))
                    })
                    .collect();
                let three = if cw {
                    [252, 510, 390, 6, 6, 124, 126, 6, 6, 390, 510, 252]
                } else {
                    [0xfc, 0x1c6, 0x183, 3, 6, 0x7c, 6, 3, 3, 0x183, 0x1c6, 0xfc]
                };
                assert_eq!(result, three, "{}", model.name);
            }
            app.reset(&egui::Context::default());
            assert!(app.last_lcd.is_empty() && app.error.is_none());
            if let Profile::Plus(id) = model.guest {
                assert_eq!(plus_machine::identify(model.image, Some(id)), Some(id));
                let start = Instant::now();
                let wait = Duration::from_millis(if id.ends_with("-2") { 540 } else { 450 });
                app.run_machine(start);
                app.sync_lcd_texture();
                let before = app.last_lcd.clone();
                app.run_machine(start + wait - Duration::from_millis(1));
                app.sync_lcd_texture();
                assert_eq!(before, app.last_lcd);
                app.run_machine(start + wait);
                app.sync_lcd_texture();
                assert!(before != app.last_lcd, "{id} cursor");
                app.run_machine(start + wait * 2);
                app.sync_lcd_texture();
                assert_eq!(before, app.last_lcd);
                app.reset(&egui::Context::default());
                assert!(app.plus_deadline.is_none());
                for (key, symbol) in [("SHIFT", "S"), ("SECONDE", "S"), ("ALPHA", "A")] {
                    if let Some(k) = model.keys().iter().find(|k| k.label == key) {
                        app.apply_key_diff(&BTreeSet::from([k.code]));
                        app.sync_lcd_texture();
                        assert!(
                            plus_indicators(&app.last_lcd, false).any(|(_, s)| s == symbol),
                            "{id} {key}"
                        );
                        app.reset(&egui::Context::default());
                    }
                }
                let mut input = egui::RawInput::default();
                for key in [EKey::Num1, EKey::Plus, EKey::Num2, EKey::Enter] {
                    for pressed in [true, false] {
                        input.events.push(Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                }
                let _ = ctx.run(input, |ctx| app.update_keyboard(ctx, None));
                app.sync_lcd_texture();
                assert!(app.error.is_none());
                assert_eq!(
                    &app.last_lcd[3072 - 5..],
                    &[0, 255, 255, 255, 0],
                    "{}",
                    model.name
                );
            }
            app.close();
            assert!(app.machine.is_none() && app.last_lcd.is_empty());
        }
    }

    /// Color models boot their payload to a setup screen, and a key press from the
    /// face key table moves the LCD to the next screen. Without the private
    /// guests a source-only build has nothing to run.
    /// Results are checked in each machine crate; here the keys must reach the LCD.
    #[test]
    fn graph_catalog_guests_boot_and_keys_update_lcd() {
        let ctx = egui::Context::default();
        let mut app = SuperCalculator {
            lcd_texture: Some(ctx.load_texture(
                "Graph test display",
                ColorImage::new([LCD_W, LCD_H], LCD_BG),
                TextureOptions::NEAREST,
            )),
            ..Default::default()
        };
        let models = MODELS.iter().enumerate();
        let models = models.filter(|(_, m)| matches!(m.guest, Profile::Graph(_)));
        assert_eq!(models.clone().count(), graph::count());
        // The TI-84 Evo runs on its own thread, where its own test opens it.
        let models = models.filter(|(_, m)| !graph::threaded(m.id));
        for (index, model) in models {
            #[cfg(not(feature = "bundled"))]
            if !Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../roms")
                .join(model.id)
                .join("guest.bin")
                .is_file()
            {
                continue;
            }
            chooser::launch(&mut app, &ctx, index);
            assert!(app.error.is_none(), "{}: {:?}", model.id, app.error);
            let mut now = Instant::now();
            let mut wait = |app: &mut SuperCalculator, frames: u32| {
                for _ in 0..frames {
                    now += Duration::from_millis(16);
                    app.run_machine(now);
                }
                app.sync_lcd_texture();
            };
            wait(&mut app, 400);
            // HP: answer NO or OK to the first question. Titanium and Voyage 200: leave the Apps desktop.
            let first: &[&str] = match model.id {
                id if id.starts_with("ti-voyage-200") => &["◆", "Q"],
                id if id.starts_with("ti-89-titanium") => &["HOME"],
                id if id.starts_with("hp-48") => &["F"],
                id if id.starts_with("hp-") => &["F6"],
                _ => &[],
            };
            for label in first {
                let key = model.keys().iter().find(|k| k.label == *label).unwrap();
                app.apply_key_diff(&BTreeSet::from([key.code]));
                app.apply_key_diff(&BTreeSet::new());
                wait(&mut app, 200);
            }
            for key in [
                EKey::O,
                EKey::Num6,
                EKey::Enter,
                EKey::Num2,
                EKey::Slash,
                EKey::Enter,
            ] {
                let code = code_for_keyboard(model, key, false).unwrap();
                let before = app.last_lcd.clone();
                // Shorter than a frame, as a quick click would be.
                app.apply_key_diff(&BTreeSet::from([code]));
                app.apply_key_diff(&BTreeSet::new());
                wait(&mut app, 120);
                if key != EKey::O {
                    assert!(app.last_lcd != before, "{} {key:?}", model.id);
                }
            }
            app.reset(&egui::Context::default());
            assert!(app.last_lcd.is_empty() && app.error.is_none());
            app.close();
        }
    }

    #[test]
    fn vintage_catalog_guests_boot_and_keys_update_lcd() {
        let ctx = egui::Context::default();
        let mut app = SuperCalculator {
            lcd_texture: Some(ctx.load_texture(
                "Vintage test display",
                ColorImage::new([LCD_W, LCD_H], LCD_BG),
                TextureOptions::NEAREST,
            )),
            ..Default::default()
        };
        let models = MODELS.iter().enumerate();
        let models = models.filter(|(_, m)| matches!(m.guest, Profile::Vintage(_)));
        assert_eq!(
            models.clone().count(),
            vintage_machine::MODELS.lines().count() - 1
        );
        for (index, model) in models {
            #[cfg(not(feature = "bundled"))]
            if !Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../roms")
                .join(model.id)
                .join("guest.bin")
                .is_file()
            {
                continue;
            }
            chooser::launch(&mut app, &ctx, index);
            assert!(app.error.is_none(), "{}: {:?}", model.id, app.error);
            let mut now = Instant::now();
            let mut wait = |app: &mut SuperCalculator, frames: u32| {
                for _ in 0..frames {
                    now += Duration::from_millis(16);
                    app.run_machine(now);
                }
                app.sync_lcd_texture();
            };
            wait(&mut app, 120);
            let mut tap = |app: &mut SuperCalculator, code: u16| {
                // Shorter than a frame, as a quick click would be.
                app.apply_key_diff(&BTreeSet::from([code]));
                app.apply_key_diff(&BTreeSet::new());
                wait(app, 60);
            };
            let key = |key| code_for_keyboard(model, key, false).unwrap();
            // The landscape Voyager models start switched off.
            if model.size()[0] > 500. {
                tap(&mut app, code_for_keyboard(model, EKey::O, false).unwrap());
            }
            let labels = if model.id.starts_with("hp-") {
                tap(&mut app, key(EKey::Backspace));
                [EKey::Num6, EKey::Enter, EKey::Num2, EKey::Slash]
            } else if model.id == "sinclair-scientific" {
                // Reverse Polish: plus adds the first number to a cleared register.
                [EKey::Num6, EKey::Plus, EKey::Num2, EKey::Slash]
            } else {
                [EKey::Num6, EKey::Slash, EKey::Num2, EKey::Enter]
            };
            for label in labels {
                tap(&mut app, key(label));
            }
            let Some(Session::Vintage(machine)) = &app.machine else {
                panic!("{}", model.id)
            };
            let text = machine.text();
            let value = text.split(' ').next().unwrap().parse::<f64>();
            assert_eq!(value, Ok(3.), "{} {text}", model.id);
            let [w, h] = machine.size();
            assert_eq!(app.last_lcd.len(), w * h * 4, "{}", model.id);
            app.reset(&egui::Context::default());
            assert!(app.last_lcd.is_empty() && app.error.is_none());
            app.close();
        }
    }

    #[test]
    fn color_catalog_guests_boot_and_keys_update_lcd() {
        boot_color_family(40, |board| {
            !matches!(board, "835A" | "837A" | "838A")
                && !color_machine::GII_BOARDS.contains(&board)
        });
    }

    #[test]
    fn giii_catalog_guests_boot_and_keys_update_lcd() {
        boot_color_family(18, |board| matches!(board, "835A" | "837A" | "838A"));
    }

    #[test]
    fn gii_catalog_guests_boot_and_keys_update_lcd() {
        boot_color_family(25, |board| color_machine::GII_BOARDS.contains(&board));
    }

    fn boot_color_family(count: usize, family: fn(&str) -> bool) {
        fn color(app: &mut SuperCalculator) -> &mut color_machine::Machine {
            match &mut app.machine {
                Some(Session::Color(m)) => m,
                _ => panic!("no color session: {:?}", app.error),
            }
        }
        let models: Vec<_> = MODELS
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m.guest, Profile::Color { board, .. } if family(board)))
            .collect();
        assert_eq!(models.len(), count);
        // Each guest boots on its own machine, so four workers share the list.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let worker = || {
            let ctx = egui::Context::default();
            let mut app = SuperCalculator {
                lcd_texture: Some(ctx.load_texture(
                    "color test LCD",
                    ColorImage::new([LCD_W, LCD_H], LCD_BG),
                    TextureOptions::NEAREST,
                )),
                ..Default::default()
            };
            while let Some(&(index, model)) =
                models.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            {
                #[cfg(not(feature = "bundled"))]
                if !Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../roms")
                    .join(model.id)
                    .join("guest.bin")
                    .is_file()
                {
                    continue;
                }
                chooser::launch(&mut app, &ctx, index);
                // The app runs it on its own thread; here it is stepped by hand.
                app.open_model(index);
                let m = color(&mut app);
                let drawn = |m: &color_machine::Machine| match m.mono_frame() {
                    Some(frame) => frame.contains(&255),
                    None => m.frame().iter().any(|p| *p != 0xffff && *p != 0),
                };
                for _ in 0..300 {
                    m.run(color_machine::IPS / 10).unwrap();
                    if m.cpu.sleeping && drawn(m) {
                        break;
                    }
                }
                assert!(m.cpu.sleeping && drawn(m), "{}", model.id);
                let mono = m.mono_frame().is_some();
                app.sync_lcd_texture();
                let size = if mono { 128 * 64 } else { 384 * 216 * 4 };
                assert_eq!(app.last_lcd.len(), size, "{}", model.name);
                let sequence: &[(&str, u16)] =
                    if matches!(model.guest, Profile::Color { board: "875", .. }) {
                        &[
                            ("OK", 48),
                            ("1", 72),
                            ("Next", 39),
                            ("Next", 39),
                            ("Next", 39),
                            ("OK", 48),
                            ("OK", 48),
                            ("Next", 39),
                            ("OK", 48),
                            ("1", 72),
                            ("+", 42),
                            ("2", 62),
                            ("EXE", 31),
                            ("HOME", 69),
                        ]
                    } else if mono {
                        &[
                            ("EXE", 31),
                            ("1", 72),
                            ("+", 42),
                            ("2", 62),
                            ("EXE", 31),
                            ("MENU", 48),
                        ]
                    } else {
                        &[("F6", 29)]
                    };
                // Most versions of the fx-9860G and GII series start at an initialize prompt.
                let first: &[(&str, u16)] = match model.guest {
                    Profile::Color {
                        version: "02.01.0000" | "02.08.0000" | "02.09.0000" | "02.11.0000",
                        ..
                    } if mono => &[("F6", 29), ("MENU", 48)],
                    _ => &[],
                };
                for &(label, code) in first.iter().chain(sequence) {
                    let before = app.last_lcd.clone();
                    let key = model.keys().iter().find(|k| k.label == label).unwrap();
                    let pos = panel_rect_to_screen(key.rect, Pos2::ZERO, 1.).center();
                    assert_eq!(hit_key(model, pos, Pos2::ZERO, 1.).unwrap().code, code);
                    app.apply_key_diff(&BTreeSet::from([code]));
                    color(&mut app).run(color_machine::IPS / 20).unwrap();
                    app.apply_key_diff(&BTreeSet::new());
                    color(&mut app).run(color_machine::IPS).unwrap();
                    app.sync_lcd_texture();
                    assert_ne!(before, app.last_lcd, "{} {label}", model.id);
                }
                let start = Instant::now();
                app.run_machine(start);
                app.run_machine(start + Duration::from_millis(16));
                assert!(app.error.is_none(), "{}: {:?}", model.name, app.error);
                app.reset(&egui::Context::default());
                assert!(app.machine.is_some() && app.error.is_none());
                app.close();
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(worker);
            }
        });
    }

    #[test]
    fn mono_models_are_feature_gated_by_inputs() {
        #[cfg(feature = "mono")]
        {
            let ids: Vec<_> = MODELS
                .iter()
                .filter(|model| matches!(model.guest, Profile::Mono(_)))
                .map(|model| model.id)
                .collect();
            assert_eq!(ids, ["graph85", "9860"]);
            for model in MODELS
                .iter()
                .filter(|model| matches!(model.guest, Profile::Mono(_)))
            {
                #[cfg(feature = "bundled")]
                assert!(!model.image.is_empty() && !model.face.is_empty());
                #[cfg(not(feature = "bundled"))]
                assert!(Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../roms/mono")
                    .join(format!("{}.guest", model.id))
                    .is_file());
            }
        }
        #[cfg(not(feature = "mono"))]
        assert!(!MODELS
            .iter()
            .any(|model| matches!(model.id, "graph85" | "9860")));
    }

    #[cfg(feature = "mono")]
    #[test]
    fn mono_catalog_guest_boot_and_menu_graph_update_lcd() {
        fn face_key(model: &Model, label: &str) -> &'static ex_panel::Key {
            let key = model.keys().iter().find(|key| key.label == label).unwrap();
            let pos = panel_rect_to_screen(key.rect, Pos2::ZERO, 1.).center();
            hit_key(model, pos, Pos2::ZERO, 1.).unwrap()
        }

        let ctx = egui::Context::default();
        let mut app = SuperCalculator {
            #[cfg(feature = "bundled")]
            faces: SuperCalculator::load_faces(&ctx).unwrap(),
            lcd_texture: Some(ctx.load_texture(
                "mono test LCD",
                ColorImage::new([LCD_W, LCD_H], LCD_BG),
                TextureOptions::NEAREST,
            )),
            ..Default::default()
        };
        for (index, model) in MODELS
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m.guest, Profile::Mono(_)))
        {
            chooser::launch(&mut app, &ctx, index);
            assert!(app.error.is_none(), "{}: {:?}", model.name, app.error);
            app.run_machine(Instant::now());
            assert!(app.error.is_none(), "{} idle: {:?}", model.name, app.error);
            app.sync_lcd_texture();
            assert_eq!(app.last_lcd.len(), 128 * 64);
            assert!(
                app.last_lcd.iter().any(|pixel| *pixel != 0),
                "{}",
                model.name
            );
            let boot_frame = app.last_lcd.clone();

            let menu = face_key(model, "MENU");
            assert_eq!(mono_panel::split(menu.code), (4, 9));
            app.apply_key_diff(&BTreeSet::from([menu.code]));
            app.run_machine(Instant::now());
            assert!(
                app.error.is_none(),
                "{} MENU idle: {:?}",
                model.name,
                app.error
            );
            app.sync_lcd_texture();
            let menu_frame = app.last_lcd.clone();
            assert_ne!(menu_frame, boot_frame, "{} MENU", model.name);

            let graph = face_key(model, "5");
            assert_eq!(mono_panel::split(graph.code), (6, 4));
            app.apply_key_diff(&BTreeSet::from([graph.code]));
            app.run_machine(Instant::now());
            assert!(
                app.error.is_none(),
                "{} GRAPH idle: {:?}",
                model.name,
                app.error
            );
            app.sync_lcd_texture();
            assert_ne!(app.last_lcd, menu_frame, "{} GRAPH", model.name);
            app.reset(&egui::Context::default());
            app.sync_lcd_texture();
            assert_eq!(app.last_lcd, boot_frame, "{} reset", model.name);
            app.close();
        }
    }

    #[cfg(feature = "bundled")]
    #[test]
    fn classpad_catalog_arithmetic() {
        let ctx = egui::Context::default();
        let mut app = SuperCalculator::default();
        for (index, model) in MODELS.iter().enumerate() {
            if !matches!(model.guest, Profile::ClassPad(_)) {
                continue;
            }
            chooser::launch(&mut app, &ctx, index);
            assert!(app.machine.is_some(), "{:?}", app.error);
            for key in [EKey::Num2, EKey::Plus, EKey::Num3, EKey::Enter] {
                let code = code_for_keyboard(model, key, false).unwrap();
                app.apply_key_diff(&BTreeSet::from([code]));
                app.apply_key_diff(&BTreeSet::new());
                assert!(app.error.is_none(), "{:?}", app.error);
            }
            app.sync_lcd_texture();
            if matches!(model.guest, Profile::ClassPad(v) if v.starts_with("02.01.7")) {
                assert_eq!(app.last_lcd.len(), 320 * 528);
                assert!(app.last_lcd.iter().any(|&p| p == 255));
            } else {
                assert_eq!(app.last_lcd.len(), 160 * 240);
                for (row, bits) in [63, 32, 62, 3, 3, 51, 30].into_iter().enumerate() {
                    let i = (47 + row) * 160 + 139;
                    assert_eq!(
                        app.last_lcd[i..i + 6]
                            .iter()
                            .fold(0, |n, &p| n * 2 + u8::from(p != 0)),
                        bits
                    );
                }
            }
            app.close();
        }
    }

    #[cfg(feature = "bundled")]
    #[test]
    fn classpad_color_catalog_images_are_identified() {
        for model in MODELS
            .iter()
            .filter(|model| matches!(model.guest, Profile::ClassPad(v) if v.starts_with("02.01.7")))
        {
            let Profile::ClassPad(version) = model.guest else {
                unreachable!();
            };
            assert_eq!(
                classpad::identify(model.image),
                Some(version),
                "{}",
                model.id
            );
        }
    }

    #[test]
    fn grid_resizes_and_filters_by_family_and_edition() {
        let ctx = egui::Context::default();
        let mut app = SuperCalculator::default();
        let card = |index: usize| egui::Id::new(("calculator", chooser::title(&MODELS[index])));
        let draw = |app: &mut SuperCalculator, width: f32| {
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 820.))),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.catalog(ui));
                });
            }
        };
        let names: BTreeSet<_> = MODELS.iter().map(chooser::title).collect();
        app.filter = 2;
        for (width, columns) in [(960., 4), (360., 2), (680., 4), (1260., 6)] {
            draw(&mut app, width);
            let cards: Vec<Rect> = names
                .iter()
                .filter_map(|name| ctx.read_response(egui::Id::new(("calculator", *name))))
                .map(|r| r.rect)
                .collect();
            let top = cards.iter().map(|r| r.top()).fold(f32::MAX, f32::min);
            assert_eq!(
                cards.iter().filter(|r| r.top() == top).count(),
                columns,
                "{width}"
            );
            assert!(cards.iter().all(|r| r.right() <= width));
        }
        app.filter = 0;
        let index = |id| MODELS.iter().position(|m| m.id == id).unwrap();
        let first = index("fx-82esplus");
        let second = index("fx-82es-85es-350esplus-2");
        app.search = "82es".into();
        draw(&mut app, 360.);
        assert!(ctx.read_response(card(first)).is_some());
        assert!(ctx.read_response(card(second)).is_some());
        app.search = "82ES PLUS 2nd".into();
        draw(&mut app, 360.);
        assert_eq!(card(first), card(second));
        assert!(ctx.read_response(card(second)).is_some());
        app.filter = 13; // HP
        draw(&mut app, 360.);
        assert!(ctx.read_response(card(second)).is_none());
        app.search.clear();
        draw(&mut app, 360.);
        assert!(ctx.read_response(card(index("hp-15c"))).is_some());
        assert!(ctx.read_response(card(0)).is_none());
    }

    #[test]
    fn key_centers_and_display_fit_every_face() {
        for model in MODELS {
            let [w, h] = model.size();
            let body = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let lcd = panel_rect_to_screen(model.lcd(), Pos2::ZERO, 1.);
            assert!(body.contains_rect(lcd));
            for key in model.keys() {
                let r = panel_rect_to_screen(key.rect, Pos2::ZERO, 1.);
                assert!(body.contains_rect(r) && !r.intersects(lcd));
                assert_eq!(
                    hit_key(model, r.center(), Pos2::ZERO, 1.).unwrap().code,
                    key.code,
                    "{} {}",
                    model.name,
                    key.label
                );
            }
        }
    }

    #[test]
    fn small_catalog_scrolls_to_last_model() {
        let ctx = egui::Context::default();
        let mut app = SuperCalculator::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(340., 500.));
        let id = egui::Id::new(("calculator", "Sinclair Scientific"));
        for tick in 0..MODELS.len() * 5 {
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            input.events.push(Event::PointerMoved(screen.center()));
            if tick > 1 {
                input.events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., -50.),
                    modifiers: Default::default(),
                });
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.catalog(ui));
            });
            if tick == 1 {
                assert!(!screen.contains(ctx.read_response(id).unwrap().rect.center()));
            }
        }
        assert!(screen.contains(ctx.read_response(id).unwrap().rect.center()));
    }

    #[test]
    fn panel_fits_and_centers_in_available_rect() {
        let avail = Rect::from_min_max(Pos2::ZERO, Pos2::new(600., 900.));
        let (origin, scale) = fit_panel(&MODELS[0], avail);
        assert!(scale > 0.);
        assert!((ex_panel::WIDTH * scale) <= avail.width() + 0.01);
        assert!((ex_panel::HEIGHT * scale) <= avail.height() + 0.01);
        let body = panel_rect_to_screen([0., 0., ex_panel::WIDTH, ex_panel::HEIGHT], origin, scale);
        assert!((body.center().x - avail.center().x).abs() < 0.01);
        assert!((body.center().y - avail.center().y).abs() < 0.01);
        // Within tolerance: HEIGHT*scale can land a float epsilon past the edge.
        assert!(body.min.x >= avail.min.x - 0.01 && body.min.y >= avail.min.y - 0.01);
        assert!(body.max.x <= avail.max.x + 0.01 && body.max.y <= avail.max.y + 0.01);
    }

    #[test]
    fn hit_test_uses_panel_coordinates() {
        let avail = Rect::from_min_max(Pos2::ZERO, Pos2::new(800., 800.));
        let (origin, scale) = fit_panel(&MODELS[0], avail);
        let first = &ex_panel::KEYS[0];
        let center = panel_rect_to_screen(first.rect, origin, scale).center();
        let hit = hit_key(&MODELS[0], center, origin, scale).expect("center of first key must hit");
        assert_eq!(hit.label, first.label);
        assert_eq!(hit.code, first.code);
        // Far outside the panel: no hit.
        assert!(hit_key(&MODELS[0], Pos2::new(-50., -50.), origin, scale).is_none());
    }

    #[test]
    fn lcd_conversion_maps_blank_and_dark() {
        let mut lcd = vec![0u8; LCD_W * LCD_H];
        lcd[0] = 255;
        lcd[1] = 0;
        let rgba = lcd_to_rgba(&lcd);
        assert_eq!(rgba.len(), LCD_W * LCD_H * 4);
        assert_eq!(&rgba[0..4], LCD_INK.to_array().as_slice());
        assert_eq!(&rgba[4..8], LCD_BG.to_array().as_slice());
        // Conversion follows the supplied framebuffer size.
        let short = lcd_to_rgba(&[255]);
        assert_eq!(&short[0..4], LCD_INK.to_array().as_slice());
        assert_eq!(short.len(), 4);
    }

    #[test]
    fn keyboard_mapping_matches_panel_labels() {
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::Num7, false),
            panel_code("7")
        );
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::Num0, false),
            panel_code("0")
        );
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::Plus, false),
            panel_code("+")
        );
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::Enter, false),
            panel_code("=")
        );
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::Escape, false),
            panel_code("AC")
        );
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::Backspace, false),
            panel_code("DEL")
        );
        // Shift+8 prefers the multiply key when the panel has one.
        let multiply = panel_code("×").or_else(|| panel_code("*"));
        if let Some(code) = multiply {
            assert_eq!(code_for_keyboard(&MODELS[0], EKey::Num8, true), Some(code));
        }
        // Unmapped letters produce no code rather than a guessed one.
        assert_eq!(
            code_for_keyboard(&MODELS[0], EKey::F9, false),
            panel_code("\0none")
        );
    }

    #[test]
    fn key_diff_reports_press_and_release() {
        let prev: BTreeSet<u16> = [1, 2].into_iter().collect();
        let desired: BTreeSet<u16> = [2, 3].into_iter().collect();
        let (downs, ups) = diff_keys(&prev, &desired);
        assert_eq!(downs, vec![3]);
        assert_eq!(ups, vec![1]);
        let (downs, ups) = diff_keys(&prev, &prev);
        assert!(downs.is_empty() && ups.is_empty());
    }

    #[test]
    fn firmware_candidates_prefer_cwd_then_repo_root() {
        let relative = Path::new(DEFAULT_FIRMWARE);
        let candidates = firmware_candidates(
            relative,
            Path::new("/work/repo"),
            Path::new("/work/repo/app"),
        );
        assert_eq!(
            candidates[0],
            Path::new("/work/repo/roms/fx-991ex/guest.bin")
        );
        assert_eq!(
            candidates[1],
            Path::new("/work/repo/app/../roms/fx-991ex/guest.bin")
        );
        let absolute = env::temp_dir().join("elsewhere/guest.bin");
        assert!(absolute.is_absolute());
        assert_eq!(
            firmware_candidates(&absolute, Path::new("work"), Path::new("work/app")),
            vec![absolute.clone()]
        );
    }

    #[test]
    fn arg_parsing_accepts_flag_and_positional() {
        let run = |args: &[&str]| match parse_args(
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        ) {
            Ok(ArgAction::Run(path)) => path,
            other => panic!("expected Run, got {}", matches!(other, Ok(ArgAction::Help))),
        };
        assert_eq!(run(&["super-calculator"]), None);
        assert_eq!(
            run(&["super-calculator", "--firmware", "a.bin"]),
            Some("a.bin".into())
        );
        assert_eq!(
            run(&["super-calculator", "--firmware=a.bin"]),
            Some("a.bin".into())
        );
        assert_eq!(run(&["super-calculator", "a.bin"]), Some("a.bin".into()));
        assert!(parse_args(&["super-calculator".into(), "--bogus".into()]).is_err());
        assert!(parse_args(&["super-calculator".into(), "--firmware".into()]).is_err());
        assert!(matches!(
            parse_args(&["super-calculator".into(), "--help".into()]),
            Ok(ArgAction::Help)
        ));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "super-calculator-app-test-{}-{tag}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(feature = "bundled")]
    #[test]
    fn explicit_paths_prefer_only_matching_shared_guests() {
        let dir = temp_dir("shared-guests");
        let mut app = SuperCalculator::default();
        for (i, model) in MODELS.iter().enumerate() {
            let path = dir.join(model.id).join("guest.bin");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, model.image).unwrap();
            app.start(&path);
            assert!(app.machine.is_some(), "{:?}", app.error);
            assert_eq!(
                app.selected,
                MODELS.iter().position(|m| m.id == model.id).unwrap(),
                "card {i}"
            );
        }
        let path = dir.join("fx-85ex/guest.bin");
        fs::write(&path, MODELS[0].image).unwrap();
        app.start(&path);
        assert_eq!(app.selected, 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn load_errors_are_specific_and_useful() {
        let dir = temp_dir("load-errors");

        let empty_err = load_machine(Path::new("")).err().expect("load must fail");
        assert!(empty_err.contains("Enter the path"), "{empty_err}");

        let missing = dir.join("does-not-exist.bin");
        let missing_err = load_machine(&missing).err().expect("load must fail");
        assert!(missing_err.contains("not found"), "{missing_err}");
        assert!(
            missing_err.contains(&missing.display().to_string()),
            "{missing_err}"
        );

        let dir_err = load_machine(&dir).err().expect("load must fail");
        assert!(dir_err.contains("directory"), "{dir_err}");

        let empty_file = dir.join("empty.bin");
        fs::write(&empty_file, []).unwrap();
        let empty_file_err = load_machine(&empty_file).err().expect("load must fail");
        assert!(empty_file_err.contains("empty"), "{empty_file_err}");

        let invalid = dir.join("invalid.bin");
        fs::write(&invalid, vec![0; 262144]).unwrap();
        let mut app = SuperCalculator::default();
        app.start(&invalid);
        assert!(app.machine.is_none());
        assert!(app.error.unwrap().contains("SHA-256"));

        fs::remove_dir_all(&dir).ok();
    }
}
