//! Windows 11 colours, type sizes and fonts, for the system's light and dark modes.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, RichText, Stroke, TextStyle, Theme, Vec2,
    Visuals,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once Segoe UI Semibold is loaded. Using an unknown font family panics.
static SEMIBOLD: AtomicBool = AtomicBool::new(false);

pub struct Palette {
    /// Window and navigation background.
    pub base: Color32,
    /// Content area on top of the base.
    pub layer: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub soft: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub error: Color32,
}

const DARK: Palette = Palette {
    base: Color32::from_rgb(32, 32, 32),
    layer: Color32::from_rgb(39, 39, 39),
    hover: Color32::from_rgb(50, 50, 50),
    selected: Color32::from_rgb(56, 56, 56),
    stroke: Color32::from_rgb(61, 61, 61),
    text: Color32::WHITE,
    soft: Color32::from_rgb(200, 200, 200),
    accent: Color32::from_rgb(96, 205, 255),
    on_accent: Color32::BLACK,
    error: Color32::from_rgb(68, 39, 38),
};

const LIGHT: Palette = Palette {
    base: Color32::from_rgb(243, 243, 243),
    layer: Color32::from_rgb(251, 251, 251),
    hover: Color32::from_rgb(238, 238, 238),
    selected: Color32::from_rgb(230, 230, 230),
    stroke: Color32::from_rgb(222, 222, 222),
    text: Color32::from_rgb(27, 27, 27),
    soft: Color32::from_rgb(93, 93, 93),
    accent: Color32::from_rgb(0, 95, 184),
    on_accent: Color32::WHITE,
    error: Color32::from_rgb(253, 231, 233),
};

pub fn palette(visuals: &Visuals) -> &'static Palette {
    if visuals.dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn semibold(size: f32) -> FontId {
    if SEMIBOLD.load(Ordering::Relaxed) {
        FontId::new(size, FontFamily::Name("semibold".into()))
    } else {
        FontId::proportional(size)
    }
}

pub fn strong(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(semibold(size))
}

pub fn install(ctx: &egui::Context) {
    #[cfg(any(windows, web))]
    install_fonts(ctx);
    for (theme, p) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
        ctx.set_visuals_of(theme, visuals(theme, p));
    }
    ctx.all_styles_mut(|style| {
        for (kind, size) in [
            (TextStyle::Small, 12.),
            (TextStyle::Body, 14.),
            (TextStyle::Button, 14.),
            (TextStyle::Heading, 20.),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
        style.spacing.interact_size.y = 32.;
        style.spacing.button_padding = Vec2::new(12., 6.);
        style.spacing.item_spacing = Vec2::new(8., 8.);
    });
}

/// Windows ships these fonts, so the app loads them instead of embedding copies.
#[cfg(windows)]
fn font(file: &str) -> Option<Vec<u8>> {
    let folder = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
    std::fs::read(folder.join(file)).ok()
}

/// Selawik has the measurements of Segoe UI and may be embedded.
#[cfg(web)]
fn font(file: &str) -> Option<Vec<u8>> {
    Some(match file {
        "segoeui.ttf" => include_bytes!("../assets/fonts/selawk.ttf").to_vec(),
        _ => include_bytes!("../assets/fonts/selawksb.ttf").to_vec(),
    })
}

#[cfg(any(windows, web))]
fn install_fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions};
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let mut add = |file: &str, family: FontFamily| {
        let Some(bytes) = font(file) else {
            return false;
        };
        fonts
            .font_data
            .insert(file.into(), FontData::from_owned(bytes).into());
        let mut names = vec![file.to_owned()];
        names.extend(fallback.iter().cloned());
        fonts.families.insert(family, names);
        true
    };
    add("segoeui.ttf", FontFamily::Proportional);
    let semibold = add("seguisb.ttf", FontFamily::Name("semibold".into()));
    ctx.set_fonts(fonts);
    SEMIBOLD.store(semibold, Ordering::Relaxed);
}

fn visuals(theme: Theme, p: &Palette) -> Visuals {
    let mut v = theme.default_visuals();
    let radius = CornerRadius::same(4);
    v.override_text_color = Some(p.text);
    v.panel_fill = p.base;
    v.window_fill = p.layer;
    v.window_stroke = Stroke::new(1_f32, p.stroke);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = p.base;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1_f32, p.accent);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, p.layer),
        (&mut v.widgets.inactive, p.layer),
        (&mut v.widgets.hovered, p.hover),
        (&mut v.widgets.active, p.selected),
        (&mut v.widgets.open, p.hover),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1_f32, p.stroke);
        w.fg_stroke = Stroke::new(1_f32, p.text);
        w.corner_radius = radius;
        w.expansion = 0.;
    }
    v
}
