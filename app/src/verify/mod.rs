//! One test per calculator, run through the app's own key and display code.
//!
//! A calculation passes when its answer looks exactly like the answer of the number it must
//! equal, typed on the same calculator. No screen has to be approved by eye.
//! `verified.csv` lists the models that pass everything; each test keeps its own row honest.

use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

mod cases;
mod models;
mod screen;
use cases::Kind;
use screen::Screen;

/// Counts the bytes each test thread holds.
struct Counting;
thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
}
fn count(bytes: isize) {
    let _ = LIVE.try_with(|live| live.set(live.get() + bytes));
}
fn live() -> isize {
    LIVE.with(Cell::get)
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        System.alloc_zeroed(layout)
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        System.dealloc(at, layout)
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size as isize - layout.size() as isize);
        System.realloc(at, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Memory a session may gain or leave behind before it counts as a leak.
const SLACK: isize = 64 << 10;

type Check = Result<(), String>;

struct Bench {
    app: SuperCalculator,
    model: &'static Model,
    kind: Kind,
    now: Instant,
    /// Error screens, which must never count as an answer.
    errors: Vec<Option<Screen>>,
    /// The answer seen for each expected number.
    seen: Vec<(String, Screen)>,
    ctx: egui::Context,
}

impl Bench {
    fn open(index: usize) -> Result<Self, String> {
        let mut app = SuperCalculator::default();
        app.open_model(index);
        Self::with(app, index)
    }

    /// The model on its own thread, used with the mouse as in the app.
    fn open_live(index: usize) -> Result<Self, String> {
        let mut app = SuperCalculator::default();
        app.launch(&egui::Context::default(), index);
        Self::with(app, index)
    }

    fn with(mut app: SuperCalculator, index: usize) -> Result<Self, String> {
        let model = &MODELS[index];
        if let Some(error) = app.error.take() {
            return Err(error);
        }
        let mut bench = Self {
            app,
            model,
            kind: Kind::of(model),
            now: Instant::now(),
            errors: Vec::new(),
            seen: Vec::new(),
            ctx: egui::Context::default(),
        };
        bench.start()?;
        Ok(bench)
    }

    /// Reach the calculation screen from power-on.
    fn start(&mut self) -> Check {
        self.run(self.kind.boot_time())?;
        let keys = self.kind.boot_keys(self.model);
        for key in keys.split_whitespace() {
            self.tap(key)?;
            self.run(self.kind.answer_time())?;
        }
        if self.kind == Kind::Vintage {
            let text = self.text();
            if ["Error", "Pr Error", "MEMORY LOST"].contains(&text.as_str()) {
                self.tap("clear")?;
            }
        }
        Ok(())
    }

    /// Draw the calculator once, with these mouse events.
    fn frame(&mut self, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(WINDOW),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let _ = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| app.panel(ui, Instant::now()));
        });
    }

    /// Click a point of the skin, faster than one frame.
    fn click(&mut self, [x, y]: [f32; 2]) {
        let (origin, scale) = fit_panel(self.model, WINDOW);
        let pos = origin + Vec2::new(x, y) * scale;
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(pos), button(true), button(false)]);
        self.frame(Vec::new());
    }

    /// Wait until the calculator thread has nothing left to do.
    fn wait(&mut self) -> Check {
        let limit = Instant::now() + Duration::from_secs(120);
        while self.app.error.is_none() {
            let Some(Session::Live(live)) = &self.app.machine else {
                break;
            };
            if !live.busy() {
                break;
            }
            if Instant::now() > limit {
                return Err("still busy after two minutes".into());
            }
            std::thread::sleep(Duration::from_millis(2));
            self.app.run_machine(Instant::now());
        }
        self.app.error.clone().map_or(Ok(()), Err)
    }

    fn run(&mut self, seconds: f64) -> Check {
        if let Some(Session::Live(_)) = &self.app.machine {
            return self.wait();
        }
        if let Some(Session::Color(m)) = &mut self.app.machine {
            m.run((seconds * color_machine::IPS as f64) as u64)
                .map_err(|e| format!("stopped at {:08x}: {e:?}", m.cpu.pc))?;
            // A busy calculator can miss keys, so wait until it sleeps.
            for _ in 0..60 {
                if m.cpu.sleeping {
                    break;
                }
                m.run(color_machine::IPS / 20)
                    .map_err(|e| format!("stopped at {:08x}: {e:?}", m.cpu.pc))?;
            }
        } else {
            for _ in 0..(seconds / 0.016).ceil() as u32 {
                self.now += Duration::from_millis(16);
                // These two finish inside the key press, and idling only blinks the cursor.
                if !matches!(
                    self.app.machine,
                    Some(Session::Plus(_) | Session::ClassPad(_))
                ) {
                    self.app.run_machine(self.now);
                }
            }
        }
        self.app.error.clone().map_or(Ok(()), Err)
    }

    fn press(&mut self, code: u16) -> Check {
        if let Some(Session::Live(_)) = &self.app.machine {
            // No pause: the next key follows at once.
            let key = self.model.keys().iter().find(|k| k.code == code);
            let [x, y, w, h] = key.ok_or("no such key")?.rect;
            self.click([x + w / 2., y + h / 2.]);
            return Ok(());
        }
        self.app.apply_key_diff(&BTreeSet::from([code]));
        self.run(self.kind.hold_time())?;
        self.app.apply_key_diff(&BTreeSet::new());
        self.run(self.kind.key_time())
    }

    fn tap(&mut self, token: &str) -> Check {
        let codes = self
            .kind
            .codes(self.model, token)
            .ok_or_else(|| format!("no key for {token}"))?;
        for code in codes {
            self.press(code)?;
        }
        Ok(())
    }

    fn keys(&mut self, tokens: &str) -> Check {
        tokens.split_whitespace().try_for_each(|t| self.tap(t))
    }

    fn has(&self, tokens: &str) -> bool {
        tokens
            .split_whitespace()
            .all(|t| self.kind.codes(self.model, t).is_some())
    }

    fn text(&self) -> String {
        match &self.app.machine {
            Some(Session::Vintage(m)) => m.text(),
            _ => String::new(),
        }
    }

    fn screen(&mut self) -> Screen {
        self.app.sync_lcd_texture();
        let lcd = &self.app.last_lcd;
        let size = match &self.app.machine {
            Some(Session::Vintage(m)) => m.size(),
            Some(Session::Graph(m)) => m.size(),
            Some(Session::ClassPad(m)) => [m.board.panel.width, m.board.panel.height],
            _ => match lcd.len() {
                38400 => [160, 240],
                307200 => [320, 240],
                675840 => [320, 528],
                3072 => [96, 32],
                12288 => [192, 64],
                8192 => [128, 64],
                _ => [384, 216],
            },
        };
        Screen::new(size, lcd)
    }

    /// Type an expression and return the picture of its answer.
    fn eval(&mut self, expression: &str) -> Result<Option<Screen>, String> {
        self.keys(self.kind.clear())?;
        self.keys(expression)?;
        self.keys(self.kind.enter())?;
        self.run(self.kind.answer_time())?;
        let window = self.kind.window(self.model);
        Ok(self.screen().answer(window))
    }

    fn save(&mut self, name: &str) {
        let screen = self.screen();
        screen.save(&format!("{}-{name}", self.model.id));
    }

    fn same(&mut self, name: &str, expression: &str, expected: &str) -> Check {
        let result = self.compare(name, expression, expected);
        if result.is_err() {
            self.keys(self.kind.recover())?;
        }
        result
    }

    fn compare(&mut self, name: &str, expression: &str, expected: &str) -> Check {
        let got = self.eval(expression)?;
        self.save(&format!("{name}-got"));
        let want = self.eval(expected)?;
        self.save(&format!("{name}-want"));
        if got.is_some() && self.errors.contains(&got) {
            return Err(format!("{expression}: error screen"));
        }
        match (got, want) {
            (Some(got), Some(want)) if got == want => {
                let twin = self.seen.iter().find(|(e, s)| e != expected && *s == got);
                if let Some((other, _)) = twin {
                    return Err(format!("{expected} looks like {other}"));
                }
                self.seen.push((expected.to_owned(), got));
                Ok(())
            }
            (None, _) => Err(format!("{expression}: no answer on the screen")),
            _ => Err(format!("{expression} is not {expected}")),
        }
    }

    fn differs(&mut self, a: &str, b: &str) -> Check {
        if self.eval(a)? == self.eval(b)? {
            return Err(format!("{a} and {b} look the same"));
        }
        Ok(())
    }

    /// Every printed key can be pressed without stopping the calculator, which still
    /// calculates when it is opened again.
    fn every_key(&mut self) -> Check {
        for (i, key) in self.model.keys().iter().enumerate() {
            self.press(key.code)
                .map_err(|e| format!("key {}: {e}", self.model.label(i)))?;
        }
        self.app.reset(&egui::Context::default());
        self.app.error.clone().map_or(Ok(()), Err)?;
        // Mode switches and storage keep their state, so calculate on a fresh one.
        let index = self.app.selected;
        *self = Self::open(index)?;
        self.sum()
    }

    /// Division by zero must give no number, and show what an error looks like.
    fn learn_errors(&mut self) -> Check {
        let (zero, plain) = self.kind.divide_by_zero();
        let error = self.eval(zero)?;
        self.save("zero");
        self.keys(self.kind.recover())?;
        if error == self.eval(plain)? {
            return Err(format!("{zero} and {plain} look the same"));
        }
        self.errors.push(error);
        let bad = self.kind.bad_syntax();
        if !bad.is_empty() {
            let error = self.eval(bad)?;
            self.save("syntax");
            self.errors.push(error);
            self.keys(self.kind.recover())?;
        }
        self.sum()
    }

    fn sum(&mut self) -> Check {
        if self.kind == Kind::Vintage {
            return self.vintage_sum();
        }
        let (sum, three, four) = self.kind.sum();
        self.same("sum", sum, three)?;
        self.differs(sum, four)
    }

    /// Repeating a calculation must not make the session grow.
    fn growth(&mut self) -> Result<isize, String> {
        let sum = if self.kind == Kind::Vintage {
            "1 + 2 ="
        } else {
            self.kind.sum().0
        };
        let keys = if self.has(sum) { sum } else { "1 2 3" };
        let round = |bench: &mut Self| {
            bench.keys(bench.kind.clear())?;
            bench.keys(keys)?;
            bench.keys(bench.kind.enter())?;
            bench.app.sync_lcd_texture();
            Ok::<(), String>(())
        };
        for _ in 0..5 {
            round(self)?;
        }
        let before = live();
        for _ in 0..25 {
            round(self)?;
        }
        Ok(live() - before)
    }

    fn vintage(&mut self, labels: &str) -> Result<String, String> {
        self.keys(labels)?;
        self.run(4.)?;
        Ok(self.text())
    }

    fn vintage_sum(&mut self) -> Check {
        let labels = cases::vintage_sum(self.model.id);
        let text = self.vintage(labels)?;
        match cases::number(&text) {
            Some(3.) => Ok(()),
            _ if text == "3 d" && self.model.id == "hp-16c" => Ok(()),
            _ => Err(format!("{labels} shows {text}")),
        }
    }

    /// y = x² must draw a curve that is its own mirror image.
    fn parabola(&mut self, keys: &str) -> Check {
        for key in keys.split_whitespace() {
            self.tap(key)?;
            self.run(self.kind.answer_time())?;
        }
        self.run(4. * self.kind.answer_time())?;
        self.save("plot");
        let window = self.kind.plot_window();
        self.screen().is_mirrored(window)
    }

    /// A saved calculator comes back the same, and both copies then behave alike.
    fn saved(&mut self) -> Check {
        self.keys(self.kind.clear())?;
        self.keys("1 2")?;
        let index = self.app.selected;
        let mut twin = open_fresh(index)?;
        let fresh = saves::reference(index, &mut twin);
        let session = self.app.machine.as_mut().ok_or("no machine")?;
        let started = Instant::now();
        let data = fresh.save(session);
        let took = started.elapsed();
        fresh.load(&mut twin, &data)?;
        if fresh.save(&mut twin) != data {
            return Err("saved again, it differs".into());
        }
        let folder = screen::FOLDER;
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let row = format!("{},{},{}\n", self.model.id, data.len(), took.as_millis());
        fs::write(format!("{folder}/{}-state.txt", self.model.id), row)
            .map_err(|e| e.to_string())?;

        let clock = (self.now, self.app.last_run);
        self.keys("3")?;
        let shown = self.screen();
        let original = self.app.machine.replace(twin);
        (self.now, self.app.last_run) = clock;
        self.app.last_lcd.clear();
        self.keys("3")?;
        if self.screen() != shown {
            return Err("the restored copy shows something else".into());
        }
        // The first family follows host time, so its copies drift apart.
        let host_time = matches!(original, Some(Session::ClassWiz(_)));
        let mut original = original.ok_or("no machine")?;
        let copy = self.app.machine.as_mut().ok_or("no machine")?;
        if !host_time && fresh.save(&mut original) != fresh.save(copy) {
            return Err("the restored copy remembers something else".into());
        }
        // Finish the typed number, or the sum would continue it.
        self.keys(self.kind.enter())?;
        self.keys(self.kind.recover())?;
        if self.kind == Kind::Vintage {
            // Some clear one digit at a time.
            self.keys("clear clear clear")?;
        }
        self.sum()
    }

    /// The Menu icon below the display opens the menu, and Main leads back.
    fn icon_strip(&mut self) -> Check {
        // Icon centers on the skin.
        let (menu, main) = if self.model.size()[0] > 300. {
            ([133., 616.], [178., 616.])
        } else {
            ([77., 313.], [103., 313.])
        };
        let mut screens = Vec::new();
        for (name, icon) in [("before", None), ("menu", Some(menu)), ("main", Some(main))] {
            if let Some(icon) = icon {
                self.click(icon);
                self.wait()?;
            }
            screens.push(self.screen());
            screen::save_picture(
                &format!("{}-strip-{name}", self.model.id),
                &self.app.last_lcd,
            );
        }
        if screens[0] == screens[1] {
            return Err("Menu changed nothing".into());
        }
        // The menu fills the display. A message box would leave the lower part empty.
        if screens[1].answer([0.1, 0.65, 0.9, 0.88]).is_none() {
            return Err("Menu did not open".into());
        }
        if screens[1] == screens[2] {
            return Err("Main changed nothing".into());
        }
        Ok(())
    }

    /// A stored number survives other work, and switching off and on.
    fn storage(&mut self, store: &str, recall: &str, sum: &str, power: &str) -> Check {
        self.keys(self.kind.clear())?;
        self.keys(store)?;
        self.run(self.kind.answer_time())?;
        self.same("recall", recall, sum)?;
        if !power.is_empty() {
            for (step, key) in power.split_whitespace().enumerate() {
                for code in self.kind.codes(self.model, key).ok_or(key)? {
                    // A sleeping calculator needs a normal, longer press.
                    self.app.apply_key_diff(&BTreeSet::from([code]));
                    self.run(0.15)?;
                    self.app.apply_key_diff(&BTreeSet::new());
                }
                self.run(0.3)?;
                self.save(&format!("power{step}-{key}"));
                // Waking up shows a start screen that ignores keys.
                self.run(5.)?;
            }
            // Known limit: Casio graphing models ignore the first keys after switching off,
            // so press on as a person would. See docs/verification.md.
            let attempts = if matches!(self.kind, Kind::Color | Kind::Mono) {
                3
            } else {
                1
            };
            for attempt in 1..=attempts {
                let result = self.same("recall after power off", recall, sum);
                if result.is_ok() || attempt == attempts {
                    return result;
                }
            }
        }
        Ok(())
    }
}

/// The window that live models are drawn in.
const WINDOW: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1000., 1000.));

/// Clicks without pauses on a model that runs on its own thread, and taps on a touchscreen.
fn live_checks(index: usize, report: &mut Report) {
    let id = MODELS[index].id;
    let started = Instant::now();
    let mut bench = match Bench::open_live(index) {
        Ok(bench) => bench,
        Err(e) => return report.add("quick clicks", Err(e)),
    };
    let opened = started.elapsed();
    let sum = Instant::now();
    let result = bench.sum();
    report.add("quick clicks", result);
    let sum = sum.elapsed();
    if bench.kind == Kind::ClassPad {
        let result = bench.icon_strip();
        report.add("icon strip", result);
    }
    let row = format!(
        "{id},{:.2},{:.2}\n",
        opened.as_secs_f32(),
        sum.as_secs_f32()
    );
    fs::create_dir_all(screen::FOLDER).unwrap();
    fs::write(format!("{}/{id}-live.txt", screen::FOLDER), row).unwrap();
}

struct Report {
    passed: Vec<String>,
    failed: Vec<String>,
}

impl Report {
    fn add(&mut self, name: &str, result: Check) {
        match result {
            Ok(()) => self.passed.push(name.to_owned()),
            Err(e) => self.failed.push(format!("{name}: {e}")),
        }
    }
}

/// Runs everything that applies to one model, and returns its memory use as well.
fn examine(index: usize) -> (Report, [isize; 3]) {
    let model = &MODELS[index];
    let id = model.id;
    let kind = Kind::of(model);
    let mut report = Report {
        passed: Vec::new(),
        failed: Vec::new(),
    };
    // Key tables are built once and kept, so build them before measuring.
    for model in MODELS {
        let _ = (model.keys().len(), model.label(0));
    }
    let before = live();
    let mut memory = [0; 3];
    match Bench::open(index) {
        Err(e) => report.add("start", Err(e)),
        Ok(mut bench) => {
            report.add("start", Ok(()));
            let result = bench.sum();
            report.add("sum", result);
            bench.save("sum");
            if kind != Kind::Vintage {
                let result = bench.learn_errors();
                report.add("divide by zero", result);
            }
            for (name, expression, expected) in kind.cases(model) {
                if bench.has(expression) && bench.has(expected) {
                    let result = bench.same(name, expression, expected);
                    report.add(name, result);
                }
            }
            if kind == Kind::Vintage {
                for (labels, want) in cases::vintage(id) {
                    let result = Bench::open(index).and_then(|mut fresh| {
                        let text = fresh.vintage(labels)?;
                        if want.matches(&text) {
                            Ok(())
                        } else {
                            Err(format!("shows {text}, not {want:?}"))
                        }
                    });
                    report.add(labels, result);
                }
            }
            if let Some([store, recall, sum, power]) = kind.storage(model) {
                if bench.has(store) && bench.has(recall) {
                    let result = bench.storage(store, recall, sum, power);
                    report.add("stored number", result);
                }
            }
            if let Some(keys) = kind.plot(model) {
                let result = Bench::open(index).and_then(|mut fresh| fresh.parabola(keys));
                report.add("plot", result);
            }
            memory[0] = live() - before;
            let result = bench.saved();
            report.add("saved memory", result);
            let result = bench.every_key();
            report.add("every key", result);
            memory[1] = memory[1].max(live() - before);
            let result = bench.growth().and_then(|bytes| {
                memory[2] = bytes;
                if bytes > SLACK {
                    return Err(format!("grew by {bytes} bytes"));
                }
                Ok(())
            });
            report.add("steady memory", result);
            memory[1] = memory[1].max(live() - before);
            bench.app.close();
            drop(bench);
            let left = live() - before;
            let result = if left > SLACK {
                Err(format!("{left} bytes left after closing"))
            } else {
                Ok(())
            };
            report.add("memory freed", result);
        }
    }
    // These need a thread, which a browser has not.
    if cfg!(not(web))
        && matches!(
            kind,
            Kind::Color | Kind::Color100 | Kind::Mono | Kind::ClassPad | Kind::Evo
        )
    {
        live_checks(index, &mut report);
    }
    (report, memory)
}

/// The result of one model as text: its id, the number of passed checks, and what failed.
#[cfg(web)]
pub fn summary(index: usize) -> String {
    let (report, _) = examine(index);
    let (id, passed) = (MODELS[index].id, report.passed.len());
    format!("{id},{passed},{}", report.failed.join("; "))
}

#[cfg(not(web))]
fn verify(id: &str) {
    let index = MODELS.iter().position(|m| m.id == id).expect(id);
    let started = Instant::now();
    let (report, memory) = examine(index);
    let passed = report.failed.is_empty();
    let row = format!(
        "{id},{},{},{},{:.1},{},{}\n",
        if passed { "pass" } else { "FAIL" },
        memory[0] >> 10,
        memory[1] >> 10,
        started.elapsed().as_secs_f32(),
        report.passed.len(),
        report.failed.join("; ").replace(['\n', ','], " "),
    );
    fs::create_dir_all(screen::FOLDER).unwrap();
    fs::write(format!("{}/{id}.csv", screen::FOLDER), &row).unwrap();
    println!("{row}{}", report.passed.join("; "));
    assert_eq!(
        passed,
        chooser::checks(id) > 0,
        "{id}: verified.csv is out of date\n{}",
        report.failed.join("\n")
    );
    if passed {
        assert_eq!(report.passed.len(), chooser::checks(id), "{id}: checks run");
    }
}
