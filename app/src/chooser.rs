use super::*;
use std::{collections::HashMap, ops::Range, sync::LazyLock};
use theme::{palette, strong};

pub(super) struct Chooser {
    groups: Vec<Group>,
    pending: Option<usize>,
    directory: Option<PathBuf>,
}

struct Group {
    options: Vec<usize>,
    preferred: usize,
    /// Position in `FAMILIES`.
    family: usize,
}

pub(super) fn title(m: &Model) -> &'static str {
    match m.name {
        "fx-CG50 series" => "fx-CG50",
        name => name,
    }
}

/// Checks that a model passes in the `verify` tests, or 0 when it is not verified.
pub(super) fn checks(id: &str) -> usize {
    static CHECKS: LazyLock<HashMap<&str, usize>> = LazyLock::new(|| {
        include_str!("verify/verified.csv")
            .lines()
            .skip(1)
            .map(|line| {
                let (id, checks) = line.split_once(',').expect("id,checks");
                (id, checks.parse().expect("a number"))
            })
            .collect()
    });
    CHECKS.get(id).copied().unwrap_or(0)
}

/// A short tag and an explanation for skins that are not the model's own artwork.
pub(super) fn skin(m: &Model) -> Option<(&'static str, &'static str)> {
    const DRAWN: &str = "Recreated skin";
    let id = m.id;
    Some(match m.guest {
        Profile::Vintage(_) if id.starts_with("hp-") => (
            DRAWN,
            "This skin is assembled from Nonpareil simulator images.",
        ),
        Profile::Vintage("ti-57" | "ti-58" | "ti-58c" | "ti-59") => (
            DRAWN,
            "This skin was drawn for the app. Key positions are approximate.",
        ),
        Profile::Vintage(_) if id.starts_with("sr-") => (
            DRAWN,
            "This skin was drawn for the app. Key positions are approximate.",
        ),
        Profile::Graph(_) if id.starts_with("ti-") => (
            DRAWN,
            "This skin was drawn for the app. It is not the original artwork.",
        ),
        Profile::Graph("hp-48s" | "hp-48s-j") => ("HP 48SX skin", "Shown with the HP 48SX skin."),
        Profile::Graph("hp-48g-plus") => ("HP 48GX skin", "Shown with the HP 48GX skin."),
        Profile::ClassPad(version)
            if version.starts_with("02.01.") && version != "02.01.7003.0000" =>
        {
            ("fx-CP400 skin", "Shown with the fx-CP400 skin.")
        }
        Profile::ClassWiz(ex_machine::Guest::Ti30xPrio | ex_machine::Guest::Ti30xPro) => (
            "TI-30X Plus skin",
            "Shown with the TI-30X Plus MathPrint skin.",
        ),
        Profile::Color { board: "810F", .. } => ("fx-CG50 skin", "Shown with the fx-CG50 skin."),
        Profile::Color { .. } if id.starts_with("fx-9860g") && !id.starts_with("fx-9860gi") => {
            ("fx-9860GII SD skin", "Shown with the fx-9860GII SD skin.")
        }
        Profile::Color { .. }
            if id.starts_with("fx-9860gii")
                && !id.starts_with("fx-9860giii")
                && !id.starts_with("fx-9860gii-sd") =>
        {
            ("fx-9860GII SD skin", "Shown with the fx-9860GII SD skin.")
        }
        _ => return None,
    })
}

fn disc(m: &Model) -> Option<&'static str> {
    match m.guest {
        Profile::Plus(id) if id.ends_with("-30d") => Some("3.0d"),
        Profile::Plus(id) if id.ends_with("-330") => Some("330"),
        _ => None,
    }
}

pub(super) fn label(m: &Model) -> String {
    if let Some(source) = disc(m) {
        let face = if m.id.contains("-black-") {
            " · Black"
        } else if m.id.contains("-white-") {
            " · White"
        } else {
            ""
        };
        let revision = plus_machine::MODELS
            .lines()
            .find_map(|line| {
                let mut fields = line.split(',');
                (fields.next()? == m.id).then(|| fields.next()).flatten()
            })
            .unwrap_or(m.id);
        format!("{revision}{face} · Disc {source}")
    } else {
        m.edition().to_owned()
    }
}

fn rank(m: &Model) -> Vec<u32> {
    // The 3.0d disc carries the later PLUS guest revisions (plus/models.csv).
    match m.guest {
        Profile::Plus(id) => vec![u32::from(id.ends_with("-2") || disc(m) == Some("3.0d"))],
        Profile::Color { version, .. } => numbers(version),
        // HP names its versions by letters.
        Profile::Graph(id) if id.starts_with("hp-") => m.edition().chars().map(u32::from).collect(),
        // TI counts versions as decimals: 1.3007 is older than 1.40.
        Profile::Graph(_) => m
            .edition()
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .enumerate()
            .filter_map(|(i, s)| {
                if i == 1 {
                    format!("{s:0<4}").parse().ok()
                } else {
                    s.parse().ok()
                }
            })
            .collect(),
        _ => numbers(m.edition()),
    }
}

fn numbers(s: &str) -> Vec<u32> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse().ok())
        .collect()
}

fn preference(dir: &Path, m: &Model) -> PathBuf {
    dir.join(search_text(title(m)))
}

impl Default for Chooser {
    fn default() -> Self {
        Self::load(saves::folder().map(|dir| dir.join("choices")))
    }
}

impl Chooser {
    fn load(directory: Option<PathBuf>) -> Self {
        let mut groups: Vec<Group> = Vec::new();
        for (i, m) in MODELS.iter().enumerate() {
            if let Some(group) = groups
                .iter_mut()
                .find(|g| title(&MODELS[g.preferred]) == title(m))
            {
                group.options.push(i);
            } else {
                groups.push(Group {
                    preferred: i,
                    options: vec![i],
                    family: family(m),
                });
            }
        }
        // The sort is stable, so models without a year keep the catalog order.
        groups.sort_by_key(|g| (g.family, std::cmp::Reverse(year(&MODELS[g.preferred]))));
        for g in groups.iter_mut().filter(|g| g.options.len() > 1) {
            g.options
                .sort_by_cached_key(|&i| std::cmp::Reverse(rank(&MODELS[i])));
            let saved = directory
                .as_ref()
                .and_then(|dir| fs::read_to_string(preference(dir, &MODELS[g.preferred])).ok());
            g.preferred = g
                .options
                .iter()
                .copied()
                .find(|&i| Some(MODELS[i].id) == saved.as_deref())
                .unwrap_or(g.options[0]);
        }
        Self {
            groups,
            pending: None,
            directory,
        }
    }

    /// The model whose versions are shown.
    #[cfg(web)]
    pub(super) fn pending(&self) -> Option<usize> {
        self.pending
    }

    #[cfg(web)]
    pub(super) fn set_pending(&mut self, model: Option<usize>) {
        self.pending = model;
    }

    fn remember(&mut self, i: usize) {
        let g = self
            .groups
            .iter_mut()
            .find(|g| g.options.contains(&i))
            .unwrap();
        g.preferred = i;
        if let Some(dir) = &self.directory {
            if let Err(e) = fs::create_dir_all(dir)
                .and_then(|_| fs::write(preference(dir, &MODELS[i]), MODELS[i].id))
            {
                eprintln!("Could not save calculator choice: {e}");
            }
        }
    }
}

impl Group {
    fn matching(&self, search: &str) -> Option<usize> {
        let matches = |&i: &usize| {
            let m = &MODELS[i];
            if search.is_empty() {
                return true;
            }
            let text = search_text(&format!(
                "{} {} {} {} {} {}",
                title(m),
                label(m),
                m.name,
                m.id,
                m.series(),
                m.shared()
            ));
            search
                .split_whitespace()
                .all(|word| text.contains(&search_text(word)))
        };
        // "48GX ROM P" names one version, although every HP name contains a P.
        let named = |&i: &usize| {
            let label = search_text(&label(&MODELS[i]));
            !label.is_empty() && search_text(search).ends_with(&label) && matches(&i)
        };
        let options = || std::iter::once(self.preferred).chain(self.options.iter().copied());
        options().find(named).or_else(|| options().find(matches))
    }
}

#[cfg(test)]
fn target(ctx: &egui::Context, key: impl std::hash::Hash) -> Pos2 {
    ctx.data(|d| d.get_temp(egui::Id::new(("chooser", key))))
        .unwrap()
}

/// Companies and families in display order: most recent first.
const FAMILIES: &[(&str, &str)] = &[
    ("Casio", "ClassWiz CW"),
    ("Casio", "Color graphing"),
    ("Casio", "ClassWiz EX and X"),
    ("Casio", "Graphing"),
    ("Casio", "ClassPad"),
    ("Casio", "ES and ES PLUS"),
    ("Casio", "Programmable"),
    ("Texas Instruments", "MathPrint"),
    ("Texas Instruments", "Graphing"),
    ("Texas Instruments", "LED classics"),
    ("HP", "Graphing"),
    ("HP", "Classics"),
    ("Sinclair", "Classics"),
];

/// Position in `FAMILIES`.
fn family(m: &Model) -> usize {
    use ex_machine::Guest;
    let (company, name) = match m.guest {
        Profile::ClassWiz(Guest::Cw991 | Guest::CnCw991) => ("Casio", "ClassWiz CW"),
        Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => {
            ("Texas Instruments", "MathPrint")
        }
        Profile::ClassWiz(Guest::Fx5800) => ("Casio", "Programmable"),
        Profile::ClassWiz(Guest::Es570 | Guest::Es82A) | Profile::Plus(_) => {
            ("Casio", "ES and ES PLUS")
        }
        Profile::ClassWiz(_) => ("Casio", "ClassWiz EX and X"),
        Profile::ClassPad(_) => ("Casio", "ClassPad"),
        Profile::Color { board, .. }
            if ["755", "810", "875"].iter().any(|b| board.starts_with(b)) =>
        {
            ("Casio", "Color graphing")
        }
        Profile::Color { .. } => ("Casio", "Graphing"),
        #[cfg(feature = "mono")]
        Profile::Mono(_) => ("Casio", "Graphing"),
        Profile::Graph(id) if id.starts_with("hp-") => ("HP", "Graphing"),
        Profile::Graph(_) => ("Texas Instruments", "Graphing"),
        Profile::Vintage(id) if id.starts_with("hp-") => ("HP", "Classics"),
        Profile::Vintage("sinclair-scientific") => ("Sinclair", "Classics"),
        Profile::Vintage(_) => ("Texas Instruments", "LED classics"),
    };
    FAMILIES.iter().position(|f| *f == (company, name)).unwrap()
}

/// Approximate release year, used only to sort a family. Zero keeps the catalog order.
fn year(m: &Model) -> u16 {
    match title(m) {
        "fx-CG100" | "GRAPH MATH+" | "fx-1AU GRAPH" => 2024,
        "fx-9860GIII" | "fx-9750GIII" | "GRAPH 35+E II" => 2020,
        "fx-CG50" | "GRAPH 90+E" | "GRAPH 75+E" => 2017,
        "fx-CP400" | "ClassPad II" => 2013,
        "GRAPH 75+" | "fx-9860G AU+" => 2012,
        "fx-CG10/20" => 2011,
        "fx-9860GII SD" | "fx-9860GII" | "fx-9860GIIs" | "fx-9860G AU" | "GRAPH 95"
        | "GRAPH 75" => 2009,
        "TI-84 Plus" | "TI-84 Plus Silver Edition" | "TI-89 Titanium" => 2004,
        "Voyage 200" => 2002,
        "HP 39G" | "HP 40G" => 2000,
        "HP 49G" => 1999,
        "TI-89" | "TI-92 Plus" | "HP 48G+" => 1998,
        "HP 38G" => 1995,
        "HP 48G" | "HP 48GX" => 1993,
        "HP 48S" => 1991,
        "HP 48SX" => 1990,
        "HP-41CX" => 1983,
        "HP-10C" | "HP-15C" | "HP-16C" => 1982,
        "HP-11C" | "HP-12C" => 1981,
        "HP-41CV" => 1980,
        "HP-33C" | "HP-34C" | "HP-38C" | "HP-41C" | "TI-58C" => 1979,
        "HP-31E" | "HP-32E" | "HP-33E" | "HP-37E" | "HP-38E" => 1978,
        "HP-29C" | "TI-42 MBA" | "TI-55" | "TI-57" | "TI-58" | "TI-59" => 1977,
        "HP-27" | "SR-51-II" | "SR-56" => 1976,
        "HP-21" | "HP-22" | "HP-25" | "HP-55" | "SR-50A" | "SR-51" | "SR-51A" | "SR-52" => 1975,
        "HP-70" | "SR-50" => 1974,
        "HP-45" | "HP-80" => 1973,
        "HP-35" | "TI Datamath" => 1972,
        _ => 0,
    }
}

/// Navigation entries: everything, then each company and its families.
fn navigation() -> Vec<(&'static str, Range<usize>, bool)> {
    let mut nav = vec![("All calculators", 0..FAMILIES.len(), false)];
    let mut start = 0;
    for group in FAMILIES.chunk_by(|a, b| a.0 == b.0) {
        nav.push((group[0].0, start..start + group.len(), false));
        if group.len() > 1 {
            for (i, f) in group.iter().enumerate() {
                nav.push((f.1, start + i..start + i + 1, true));
            }
        }
        start += group.len();
    }
    nav
}

const TILE: f32 = 144.;
const TILE_HEIGHT: f32 = 260.;
const FACE_HEIGHT: f32 = 160.;

/// The largest rectangle with the shape of `size`, centered in `space`.
fn contain(size: Vec2, space: Rect) -> Rect {
    let scale = (space.width() / size.x).min(space.height() / size.y);
    Rect::from_center_size(space.center(), size * scale)
}

fn paint_face(ui: &egui::Ui, face: Option<&TextureHandle>, m: &Model, space: Rect) {
    match face {
        Some(face) => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
            ui.painter().image(
                face.id(),
                contain(face.size_vec2(), space),
                uv,
                Color32::WHITE,
            );
        }
        None => {
            let p = palette(ui.visuals());
            let rect = contain(m.size().into(), space);
            ui.painter().rect_filled(rect, 6., p.selected);
        }
    }
}

/// A check mark and text from the left center.
fn paint_verified(painter: &egui::Painter, left: Pos2, text: &str, color: Color32) {
    // Drawn, because few system fonts have a check mark.
    let points = [(0., 0.5), (3.5, 4.), (10., -3.5)].map(|(x, y)| left + Vec2::new(x, y));
    painter.add(egui::Shape::line(
        points.to_vec(),
        egui::Stroke::new(1.5_f32, color),
    ));
    let font = FontId::proportional(12.);
    painter.text(
        left + Vec2::new(15., 0.),
        Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
}

/// A Fluent list row: subtle fill, and an accent bar when selected.
fn row(ui: &mut egui::Ui, height: f32, selected: bool, name: &str) -> egui::Response {
    let p = palette(ui.visuals());
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, name)
    });
    if selected {
        ui.painter().rect_filled(rect, 4., p.selected);
        let bar = Rect::from_center_size(
            rect.left_center() + Vec2::new(1.5, 0.),
            Vec2::new(3., (height * 0.45).max(16.)),
        );
        ui.painter().rect_filled(bar, 1.5, p.accent);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 4., p.hover);
    }
    focus_ring(ui, &response);
    response
}

fn focus_ring(ui: &egui::Ui, response: &egui::Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            4.,
            (2., palette(ui.visuals()).text),
            egui::StrokeKind::Inside,
        );
    }
}

impl SuperCalculator {
    fn choose_version(&mut self, ui: &mut egui::Ui, mut i: usize) {
        let p = palette(ui.visuals());
        let options = self
            .chooser
            .groups
            .iter()
            .find(|g| g.options.contains(&i))
            .unwrap()
            .options
            .clone();
        // Keys act on the page unless Tab has moved to a control.
        let free = ui.memory(|m| m.focused().is_none());
        let (mut back, mut open, step) = ui.input(|input| {
            let pressed = |key| free && input.key_pressed(key);
            let step = i32::from(pressed(EKey::ArrowDown)) - i32::from(pressed(EKey::ArrowUp));
            (
                input.key_pressed(EKey::Escape),
                pressed(EKey::Enter),
                step as isize,
            )
        });
        if step != 0 {
            let at = options.iter().position(|&o| o == i).unwrap();
            let last = options.len() - 1;
            i = options[at.saturating_add_signed(step).min(last)];
        }
        let mut selected = i;
        // One preview is enough when every version has the same skin.
        let alike = options.iter().all(|&o| self.same_face(o, options[0]));
        let newest = rank(&MODELS[options[0]]) > rank(&MODELS[options[1]]);
        let face = self.full_face(ui.ctx(), i);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.layer).inner_margin(24))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    back |= ui.button("Back").clicked();
                    ui.add_space(8.);
                    ui.label(strong(title(&MODELS[i]), 28.));
                    ui.add_space(8.);
                    ui.label(RichText::new(format!("{} versions", options.len())).color(p.soft));
                });
                ui.add_space(16.);
                let wide = ui.available_width() >= 640.;
                let area = ui.available_rect_before_wrap();
                // Side by side when there is room, otherwise the preview goes on top.
                let (list, preview) = if wide {
                    let most = if alike { 320. } else { 420. };
                    let split = area.left() + (area.width() * 0.45).min(most);
                    (area.with_max_x(split - 12.), area.with_min_x(split + 12.))
                } else {
                    let split = area.top() + (area.height() * 0.6).min(480.);
                    (area.with_min_y(split + 12.), area.with_max_y(split - 12.))
                };
                ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("versions", title(&MODELS[i])))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 4.;
                            for &index in &options {
                                let latest = newest && index == options[0];
                                let response = self.version(ui, index, index == i, !alike, latest);
                                if step != 0 && index == i {
                                    response.scroll_to_me(None);
                                }
                                if response.clicked() {
                                    // A click on the version already shown opens it.
                                    open |= index == i;
                                    selected = index;
                                }
                            }
                        });
                });
                ui.scope_builder(egui::UiBuilder::new().max_rect(preview), |ui| {
                    let m = &MODELS[i];
                    let mut notes = vec![label(m)];
                    let checks = checks(m.id);
                    if checks > 0 {
                        notes.push(format!("Verified. {checks} automatic checks pass."));
                    }
                    if let Some((_, about)) = skin(m) {
                        notes.push(about.to_owned());
                    }
                    if let Some(disc) = disc(m) {
                        notes.push(format!("From the ClassPad Utilities {disc} disc."));
                    }
                    let footer = 56. + 24. * notes.len() as f32;
                    let picture = preview.with_max_y(preview.bottom() - footer);
                    let response = ui
                        .allocate_rect(picture, Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    response.widget_info(|| {
                        let name = format!("Open {} {}", title(m), label(m));
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
                    });
                    if response.hovered() {
                        ui.painter().rect_filled(picture, 4., p.hover);
                    }
                    paint_face(ui, face.as_ref(), m, picture.shrink(8.));
                    focus_ring(ui, &response);
                    #[cfg(test)]
                    ui.data_mut(|d| {
                        d.insert_temp(egui::Id::new(("chooser", "preview")), picture.center())
                    });
                    open |= response.clicked();
                    ui.vertical_centered(|ui| {
                        for note in notes {
                            ui.add(egui::Label::new(RichText::new(note).color(p.soft)).truncate());
                        }
                        let button = ui.add(
                            egui::Button::new(RichText::new("Open calculator").color(p.on_accent))
                                .fill(p.accent)
                                .min_size(Vec2::new(180., 32.)),
                        );
                        #[cfg(test)]
                        ui.data_mut(|d| {
                            d.insert_temp(egui::Id::new(("chooser", "open")), button.rect.center())
                        });
                        open |= button.clicked();
                    });
                });
            });
        if back {
            self.chooser.pending = None;
            return;
        }
        self.chooser.pending = Some(selected);
        if open {
            self.open_window(ui.ctx(), selected);
            if self.error.is_none() {
                self.chooser.remember(selected);
            }
        }
    }

    /// One row of the version list.
    fn version(
        &self,
        ui: &mut egui::Ui,
        index: usize,
        selected: bool,
        picture: bool,
        latest: bool,
    ) -> egui::Response {
        let p = palette(ui.visuals());
        let m = &MODELS[index];
        let verified = checks(m.id) > 0;
        let name = label(m);
        let spoken = [
            name.as_str(),
            if latest { ", latest" } else { "" },
            if verified { ", verified" } else { "" },
        ]
        .concat();
        let response = row(ui, if picture { 72. } else { 44. }, selected, &spoken);
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::new(("chooser", index)), response.rect.center()));
        if !ui.is_rect_visible(response.rect) {
            return response;
        }
        let rect = response.rect.shrink2(Vec2::new(12., 8.));
        let mut left = rect.left();
        if picture {
            let area = rect.with_max_x(left + 52.);
            let thumb = self.thumb(ui.ctx(), index);
            paint_face(ui, thumb.as_ref(), m, area);
            left = area.right() + 12.;
        }
        let right = rect.right() - if verified { 76. } else { 0. };
        let text = ui
            .painter()
            .layout(name, theme::semibold(14.), p.text, right - left);
        let size = text.size();
        let top = Pos2::new(left, rect.center().y - size.y / 2.);
        ui.painter().galley(top, text, p.text);
        if latest {
            let after = Pos2::new(left + size.x + 8., rect.center().y);
            let font = FontId::proportional(12.);
            ui.painter()
                .text(after, Align2::LEFT_CENTER, "Latest", font, p.soft);
        }
        if verified {
            let at = Pos2::new(right + 8., rect.center().y);
            paint_verified(ui.painter(), at, "Verified", p.accent);
        }
        response
    }

    pub(super) fn catalog(&mut self, ui: &mut egui::Ui) {
        if let Some(i) = self.chooser.pending {
            self.choose_version(ui, i);
            return;
        }
        let p = palette(ui.visuals());
        let nav = navigation();
        let wide = ui.available_width() >= 720.;
        if wide {
            egui::SidePanel::left("companies")
                .exact_width(240.)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::NONE.inner_margin(8))
                .show_inside(ui, |ui| self.sidebar(ui, &nav));
        }
        let corner = CornerRadius {
            nw: if wide { 8 } else { 0 },
            ..CornerRadius::ZERO
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.layer)
                    .corner_radius(corner)
                    .inner_margin(if wide { 24 } else { 16 }),
            )
            .show_inside(ui, |ui| self.grid(ui, &nav, wide));
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, nav: &[(&'static str, Range<usize>, bool)]) {
        let p = palette(ui.visuals());
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                for (i, (name, families, child)) in nav.iter().enumerate() {
                    let count = self
                        .chooser
                        .groups
                        .iter()
                        .filter(|g| families.contains(&g.family))
                        .count();
                    if !child && i > 0 {
                        ui.add_space(8.);
                    }
                    let response = row(ui, 36., self.filter == i, name);
                    let rect = response.rect;
                    let font = if *child {
                        FontId::proportional(14.)
                    } else {
                        theme::semibold(14.)
                    };
                    ui.painter().text(
                        rect.left_center() + Vec2::new(if *child { 28. } else { 12. }, 0.),
                        Align2::LEFT_CENTER,
                        name,
                        font,
                        p.text,
                    );
                    ui.painter().text(
                        rect.right_center() - Vec2::new(12., 0.),
                        Align2::RIGHT_CENTER,
                        count,
                        FontId::proportional(12.),
                        p.soft,
                    );
                    if response.clicked() {
                        self.filter = i;
                    }
                }
            });
    }

    fn grid(&mut self, ui: &mut egui::Ui, nav: &[(&'static str, Range<usize>, bool)], wide: bool) {
        let p = palette(ui.visuals());
        let (name, families, child) = nav[self.filter].clone();
        let heading = if child {
            format!("{} {name}", FAMILIES[families.start].0)
        } else {
            name.to_owned()
        };
        if wide {
            ui.horizontal(|ui| {
                let size = if ui.available_width() < 660. {
                    20.
                } else {
                    28.
                };
                ui.label(strong(heading, size));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.search_box(ui, 260.);
                    #[cfg(web)]
                    web::window_switch(ui);
                });
            });
        } else {
            let width = ui.available_width();
            egui::ComboBox::from_id_salt("companies")
                .width(width)
                .selected_text(heading)
                .show_ui(ui, |ui| {
                    for (i, (name, _, child)) in nav.iter().enumerate() {
                        let text = if *child {
                            format!("    {name}")
                        } else {
                            (*name).to_owned()
                        };
                        ui.selectable_value(&mut self.filter, i, text);
                    }
                });
            self.search_box(ui, width);
            #[cfg(web)]
            ui.horizontal(web::window_switch);
        }
        #[cfg(not(faces))]
        ui.collapsing("Open guest file", |ui| {
            ui.horizontal(|ui| {
                let path = ui.add(
                    egui::TextEdit::singleline(&mut self.firmware_path)
                        .desired_width(ui.available_width() - 76.)
                        .hint_text("Guest image path"),
                );
                if ui.button("Open").clicked()
                    || (path.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter)))
                {
                    let path = PathBuf::from(&self.firmware_path);
                    self.add_window(ui.ctx(), |c| c.start(&path));
                }
            });
        });

        // Groups are sorted by family, so each family is one run.
        let matches: Vec<_> = self
            .chooser
            .groups
            .iter()
            .filter(|g| families.contains(&g.family))
            .filter_map(|g| Some((g.matching(&self.search)?, g.options.len(), g.family)))
            .collect();
        ui.add_space(8.);
        if matches.is_empty() {
            ui.label(format!("No calculators match “{}”.", self.search.trim()));
            if ui.button("Clear search").clicked() {
                self.search.clear();
            }
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("grid", self.filter, search_text(&self.search)))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let gap = 8.;
                let width = ui.available_width() - 12.;
                let columns = (((width + gap) / (TILE + gap)).floor() as usize).max(1);
                let tile = Vec2::new((width + gap) / columns as f32 - gap, TILE_HEIGHT);
                ui.spacing_mut().item_spacing.y = gap;
                let mut company = "";
                for section in matches.chunk_by(|a, b| a.2 == b.2) {
                    let (maker, name) = FAMILIES[section[0].2];
                    if families.len() > 1 {
                        if self.filter == 0 && maker != company {
                            if !company.is_empty() {
                                ui.add_space(16.);
                            }
                            ui.label(strong(maker, 20.));
                        }
                        company = maker;
                        ui.label(strong(name, 14.).color(p.soft));
                    }
                    for tiles in section.chunks(columns) {
                        let (bounds, _) =
                            ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), Sense::hover());
                        for (column, &(i, count, _)) in tiles.iter().enumerate() {
                            let left = column as f32 * (tile.x + gap);
                            let rect = Rect::from_min_size(bounds.min + Vec2::new(left, 0.), tile);
                            self.tile(ui, rect, i, count);
                        }
                    }
                    ui.add_space(16.);
                }
            });
    }

    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let soft = palette(ui.visuals()).soft;
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text(RichText::new("Search models").color(soft))
                .desired_width(width - 20.)
                .margin(egui::Margin::symmetric(10, 7)),
        );
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, EKey::F)) {
            response.request_focus();
        }
    }

    fn tile(&mut self, ui: &mut egui::Ui, rect: Rect, i: usize, count: usize) {
        let p = palette(ui.visuals());
        let m = &MODELS[i];
        let name = title(m);
        let subtitle = if count > 1 {
            format!("{count} versions")
        } else {
            label(m)
        };
        let passed = MODELS
            .iter()
            .filter(|other| title(other) == name && checks(other.id) > 0)
            .count();
        let verified = match passed {
            0 => None,
            _ if passed == count => Some("Verified".to_owned()),
            _ => Some(format!("{passed} of {count} verified")),
        };
        let response = ui.interact(rect, egui::Id::new(("calculator", name)), Sense::click());
        response.widget_info(|| {
            let spoken = [name, &subtitle, verified.as_deref().unwrap_or("")].join(" ");
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, spoken.trim())
        });
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            if count == 1 {
                self.open_window(ui.ctx(), i);
            } else {
                self.chooser.pending = Some(i);
            }
            // This frame still shows the grid.
            ui.ctx().request_repaint();
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        if response.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, 4., p.selected);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 4., p.hover);
        }
        focus_ring(ui, &response);
        let inner = rect.shrink(12.);
        let picture = inner.with_max_y(inner.top() + FACE_HEIGHT);
        let face = self.thumb(ui.ctx(), i);
        paint_face(ui, face.as_ref(), m, picture);
        let mut y = picture.bottom() + 8.;
        if skin(m).is_some_and(|(tag, _)| tag.starts_with("Recreated")) {
            let font = FontId::proportional(11.);
            let text = ui
                .painter()
                .layout_no_wrap("Recreated".to_owned(), font, p.text);
            let size = text.size() + Vec2::new(10., 4.);
            let chip = Rect::from_min_size(picture.right_bottom() - size, size);
            ui.painter().rect_filled(chip, 4., p.layer);
            ui.painter()
                .galley(chip.min + Vec2::new(5., 2.), text, p.text);
        }
        for (text, font, color) in [
            (name.to_owned(), theme::semibold(14.), p.text),
            (subtitle, FontId::proportional(12.), p.soft),
        ] {
            if text.is_empty() {
                continue;
            }
            let mut job = egui::text::LayoutJob::simple(text, font, color, inner.width());
            job.halign = egui::Align::Center;
            let text = ui.painter().layout_job(job);
            let height = text.size().y;
            ui.painter_at(rect)
                .galley(Pos2::new(inner.center().x, y), text, color);
            y += height + 1.;
        }
        if let Some(text) = verified {
            let left = inner.center().x - if passed == count { 32. } else { 48. };
            paint_verified(
                &ui.painter_at(rect),
                Pos2::new(left, y + 9.),
                &text,
                p.accent,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_one_card_and_a_distinct_choice() {
        let chooser = Chooser::default();
        let mut seen = BTreeSet::new();
        let mut names = BTreeSet::new();
        for group in &chooser.groups {
            let name = title(&MODELS[group.preferred]);
            assert!(names.insert(search_text(name)));
            let mut labels = BTreeSet::new();
            for &i in &group.options {
                let m = &MODELS[i];
                assert_eq!(title(m), name);
                assert!(seen.insert((name, m.id)));
                assert!(labels.insert(label(m)));
                assert!(!label(m).contains("trial"));
                assert_eq!(group.matching(&label(m)).map(|j| MODELS[j].id), Some(m.id));
            }
        }
        assert_eq!(seen.len(), MODELS.len());
        eprintln!("{} cards, {} choices", names.len(), seen.len());
    }

    #[test]
    fn newer_versions_rank_higher() {
        let rank = |id: &str| rank(MODELS.iter().find(|m| m.id == id).expect(id));
        for (new, old) in [
            ("ti-73", "ti-73-13007"),
            ("ti-73-13007", "ti-73-12017"),
            ("ti-85", "ti-85-90"),
            ("ti-89-205200008", "ti-89-205200007"),
            ("hp-48sx-j", "hp-48sx"),
            ("hp-48gx", "hp-48gx-p"),
        ] {
            assert!(rank(new) > rank(old), "{new} {old}");
        }
    }

    #[test]
    fn skins_and_checks_match_the_catalog() {
        let tag = |id: &str| skin(MODELS.iter().find(|m| m.id == id).expect(id)).map(|s| s.0);
        for (id, expected) in [
            ("sr-50", Some("Recreated skin")),
            ("hp-35", Some("Recreated skin")),
            ("ti-84-plus", Some("Recreated skin")),
            ("fx-9860g", Some("fx-9860GII SD skin")),
            ("fx-9860giis", Some("fx-9860GII SD skin")),
            ("fx-9860gii-sd-493a", None),
            ("ti-55", None),
            ("hp-48sx", None),
            ("fx-991ex", None),
        ] {
            assert_eq!(tag(id), expected, "{id}");
        }
        for line in include_str!("verify/verified.csv").lines().skip(1) {
            let id = line.split(',').next().unwrap();
            assert!(MODELS.iter().any(|m| m.id == id), "{id}");
        }
    }

    #[test]
    fn defaults_search_and_saved_choices() {
        let dir = env::temp_dir().join(format!("super-calculator-choices-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut chooser = Chooser::load(Some(dir.clone()));
        let find =
            |c: &Chooser, query: &str| c.groups.iter().find_map(|g| g.matching(query)).unwrap();
        for (name, expected) in [
            ("ClassPad 330 PLUS", "classpad-3103"),
            ("fx-CG50", "fx-cg50"),
            ("82es plus 2nd", "fx-82es-85es-350esplus-2"),
            ("810F 03.70", "cg-810f-370"),
            ("white 3.0d", "fx-82esplus-white-30d"),
        ] {
            assert_eq!(MODELS[find(&chooser, name)].id, expected);
        }
        for id in ["classpad-3102", "cg-810f-350"] {
            chooser.remember(find(&chooser, id));
        }
        let loaded = Chooser::load(Some(dir.clone()));
        for (name, id) in [
            ("ClassPad 330 PLUS", "classpad-3102"),
            ("fx-CG50", "cg-810f-350"),
        ] {
            let m = &MODELS[find(&loaded, name)];
            assert_eq!(m.id, id);
            let path = preference(&dir, m);
            fs::write(&path, "removed").unwrap();
            assert_ne!(MODELS[find(&Chooser::load(Some(dir.clone())), name)].id, id);
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}

#[cfg(test)]
pub(super) fn launch(app: &mut SuperCalculator, ctx: &egui::Context, i: usize) {
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(420., 60000.));
    let frame = |app: &mut SuperCalculator, click: Option<Pos2>| {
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
                    app.catalog(ui);
                });
        });
    };

    let m = &MODELS[i];
    assert!(app.machine.is_none());
    frame(app, None);
    frame(app, None);
    let card = ctx
        .read_response(egui::Id::new(("calculator", title(m))))
        .unwrap();
    assert!(screen.contains(card.rect.center()));
    frame(app, Some(card.rect.center()));
    if MODELS
        .iter()
        .filter(|other| title(other) == title(m))
        .count()
        > 1
    {
        frame(app, None);
        let shown = app.chooser.pending;
        frame(app, Some(target(ctx, i)));
        // A click on the version already shown opens it. Others are shown first.
        if shown != Some(i) {
            assert!(app.windows.is_empty());
            assert_eq!(app.chooser.pending, Some(i));
            frame(app, None);
            // Both ways to open must work, so alternate between them.
            frame(app, Some(target(ctx, ["open", "preview"][i % 2])));
        }
    }
    let window = app.windows.pop();
    *app = window.unwrap_or_else(|| panic!("{} {:?}", m.id, app.error));
    assert!(app.machine.is_some() && app.windows.is_empty());
    assert_eq!(app.selected, i, "{}", m.id);
}
