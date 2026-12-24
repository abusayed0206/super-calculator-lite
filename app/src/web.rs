//! The app in a browser. Everything else runs unchanged; this module replaces files,
//! threads and windows, which a page does not have.

use super::live::{Input, Picture, Shared};
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{RecvError, RecvTimeoutError};
use std::thread::JoinHandle;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/web/glue.js")]
extern "C" {
    fn store(name: &str, bytes: &[u8]);
    fn erase(name: &str);
    #[wasm_bindgen(catch)]
    async fn stored(name: &str) -> Result<JsValue, JsValue>;
    async fn settings() -> JsValue;
    #[wasm_bindgen(catch)]
    async fn download(path: &str) -> Result<JsValue, JsValue>;
    fn downloaded() -> f32;
    fn leaving(save: &JsValue);
    fn on_move(callback: &JsValue);
    pub fn has_moved() -> bool;
    fn step() -> i32;
    fn set_step(versions: i32);
    fn show_tab(address: &str, width: f32, height: f32) -> bool;
    fn room() -> Vec<f32>;
    pub fn resize(width: f32, height: f32);
    fn this_tab() -> String;

    type Calculator;
    #[wasm_bindgen(constructor, catch)]
    fn new(
        index: usize,
        name: &str,
        guest: js_sys::Uint8Array,
        saved: JsValue,
        report: &JsValue,
    ) -> Result<Calculator, JsValue>;
    #[wasm_bindgen(method)]
    fn send(this: &Calculator, input: i32);
    #[wasm_bindgen(method)]
    fn close(this: &Calculator);
    #[wasm_bindgen(method)]
    fn end(this: &Calculator);

    fn connect(ring: &JsValue);
    fn receive(ms: f64) -> i32;
    fn post(kind: u32, data: &JsValue, a: u32, b: u32, flag: u32);
}

const PICTURE: u32 = 0;
const DONE: u32 = 1;
const ERROR: u32 = 2;
const SAVED: u32 = 3;
const PROGRESS: u32 = 5;

thread_local! {
    /// Files of the open calculators, and the settings.
    static DISK: RefCell<HashMap<String, Vec<u8>>> = RefCell::default();
    static WORKER: Cell<bool> = const { Cell::new(false) };
    /// Whether the files of this tab arrived.
    static READY: RefCell<Option<Result<(), String>>> = RefCell::default();
    /// Pictures by path, or None while one is loading.
    static PICTURES: RefCell<HashMap<String, Option<TextureHandle>>> = RefCell::default();
}

fn text(error: JsValue) -> String {
    error
        .as_string()
        .unwrap_or_else(|| format!("Unexpected error: {error:?}"))
}

pub fn decode_png(png: &[u8]) -> image::ImageResult<egui::IconData> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)?.into_rgba8();
    Ok(egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

/// The parts of `std::fs` that the app uses, on the browser's storage.
pub mod fs {
    use super::*;
    use std::io::{Error, ErrorKind, Result};

    fn name(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        DISK.with_borrow(|d| d.get(&name(path.as_ref())).cloned())
            .ok_or_else(|| Error::from(ErrorKind::NotFound))
    }

    pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
        String::from_utf8(read(path)?).map_err(|_| Error::from(ErrorKind::InvalidData))
    }

    pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result<()> {
        let (name, data) = (name(path.as_ref()), data.as_ref());
        if WORKER.get() {
            post(SAVED, &js_sys::Uint8Array::from(data).into(), 0, 0, 0);
        } else {
            store(&name, data);
        }
        DISK.with_borrow_mut(|d| d.insert(name, data.to_vec()));
        Ok(())
    }

    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
        // A worker only hands over its saved memory; the page keeps the files.
        if !WORKER.get() {
            write(to, read(from.as_ref())?)?;
        }
        remove_file(from)
    }

    pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
        let name = name(path.as_ref());
        if !WORKER.get() {
            erase(&name);
        }
        DISK.with_borrow_mut(|d| d.remove(&name));
        Ok(())
    }

    pub fn create_dir_all(_: impl AsRef<Path>) -> Result<()> {
        Ok(())
    }
}

pub fn guest_path(index: usize) -> String {
    format!("roms/{}/guest.bin", MODELS[index].id)
}

fn state_path(index: usize) -> String {
    saves::path(index)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Fetch the image and the saved memory of a model. The result appears in `ready`.
fn load(ctx: &egui::Context, index: usize) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let result = async {
            let (guest, state) = (guest_path(index), state_path(index));
            let bytes = download(&guest).await.map_err(text)?;
            let saved = stored(&state).await.map_err(text)?;
            DISK.with_borrow_mut(|d| {
                d.insert(guest, js_sys::Uint8Array::new(&bytes).to_vec());
                if !saved.is_undefined() {
                    d.insert(state, js_sys::Uint8Array::new(&saved).to_vec());
                }
            });
            Ok(())
        }
        .await;
        READY.set(Some(result));
        ctx.request_repaint();
    });
}

/// How much of the image has arrived, if its size is known.
pub fn download_progress() -> Option<f32> {
    Some(downloaded()).filter(|&d| d >= 0.)
}

pub fn ready() -> Option<Result<(), String>> {
    READY.take()
}

/// Models with the same id differ in name, so later ones also have a number.
fn address(index: usize) -> String {
    let id = MODELS[index].id;
    match MODELS[..index].iter().filter(|m| m.id == id).count() {
        0 => format!("/?open={id}"),
        n => format!("/?open={id}&n={n}"),
    }
}

/// The model whose versions this step of the browser's history shows.
pub fn versions_step() -> Option<usize> {
    usize::try_from(step()).ok().filter(|&i| i < MODELS.len())
}

pub fn set_versions_step(model: Option<usize>) {
    set_step(model.map_or(-1, |i| i as i32));
}

/// Whether calculators open in windows instead of tabs, kept between visits.
pub fn in_windows(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| *d.get_persisted_mut_or(egui::Id::new("open in windows"), false))
}

/// The switch between tabs and windows.
pub fn window_switch(ui: &mut egui::Ui) {
    let before = in_windows(ui.ctx());
    let mut windows = before;
    ui.selectable_value(&mut windows, true, "Window")
        .on_hover_text("Open calculators in windows of their usual size.");
    ui.selectable_value(&mut windows, false, "Tab")
        .on_hover_text("Open calculators in browser tabs.");
    if windows != before {
        ui.data_mut(|d| d.insert_persisted(egui::Id::new("open in windows"), windows));
    }
}

/// The same size as a new window has on the desktop.
pub fn page_size(ctx: &egui::Context, index: usize, real_size: bool) -> Vec2 {
    let model = &MODELS[index];
    let [w, h] = model.size();
    let points_per_mm = points_per_mm(ctx, ctx.pixels_per_point());
    let real = Vec2::new(w, h) * (model.height_mm() * points_per_mm / h);
    let screen = room();
    let bar = SuperCalculator::BAR;
    let space = Vec2::new(screen[0], screen[1]) - Vec2::new(40., 90. + bar);
    window_size(real, space, real_size) + Vec2::new(0., bar)
}

/// Open a model in its own tab or window, or go to the one it has.
pub fn open_tab(ctx: &egui::Context, index: usize) -> Result<(), String> {
    let size = if in_windows(ctx) {
        page_size(ctx, index, false)
    } else {
        Vec2::ZERO
    };
    show_tab(&address(index), size.x, size.y)
        .then_some(())
        .ok_or_else(|| {
            "The browser blocked the new tab or window. Allow pop-ups for this page.".into()
        })
}

/// A picture from the server, once it is there.
pub fn picture(
    ctx: &egui::Context,
    path: String,
    decode: impl FnOnce(&[u8]) -> Result<ColorImage, String> + 'static,
) -> Option<TextureHandle> {
    if let Some(found) = PICTURES.with_borrow(|p| p.get(&path).cloned()) {
        return found;
    }
    PICTURES.with_borrow_mut(|p| p.insert(path.clone(), None));
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let image = download(&path)
            .await
            .map_err(text)
            .and_then(|bytes| decode(&js_sys::Uint8Array::new(&bytes).to_vec()));
        match image {
            Ok(image) => {
                let texture = load_face(&ctx, &path, image);
                PICTURES.with_borrow_mut(|p| p.insert(path, Some(texture)));
                ctx.request_repaint();
            }
            Err(e) => web_sys::console::warn_2(&path.into(), &e.into()),
        }
    });
    None
}

pub fn face_path(index: usize) -> String {
    format!("roms/{}/face.png", MODELS[index].face_id())
}

/// Drop the full-size pictures of all other models.
pub fn keep_faces(model: Option<usize>) {
    let used = model.map(face_path);
    PICTURES
        .with_borrow_mut(|p| p.retain(|k, _| !k.starts_with("roms/") || Some(k) == used.as_ref()));
}

/// A calculator in a worker, with the same interface as one on its own thread.
pub struct Live {
    worker: Option<Calculator>,
    shared: Rc<RefCell<Shared>>,
    _report: Closure<dyn FnMut(u32, JsValue, u32, u32, u32)>,
}

fn encode(input: Input) -> i32 {
    match input {
        Input::Key(code, down) => i32::from(down) << 16 | i32::from(code),
        Input::Pen(Some((x, y))) => 1 << 28 | i32::from(x) << 14 | i32::from(y),
        Input::Pen(None) => 2 << 28,
        Input::Reset => 3 << 28,
        Input::Close => 4 << 28,
        Input::Save => 5 << 28,
    }
}

fn decode(input: i32) -> Input {
    match input >> 28 {
        0 => Input::Key(input as u16, input >> 16 & 1 != 0),
        1 => Input::Pen(Some((
            (input >> 14 & 0x3fff) as u16,
            (input & 0x3fff) as u16,
        ))),
        2 => Input::Pen(None),
        3 => Input::Reset,
        4 => Input::Close,
        _ => Input::Save,
    }
}

impl Live {
    pub fn open(ctx: &egui::Context, index: usize) -> Self {
        let shared = Rc::<RefCell<Shared>>::default();
        let (state, ctx) = (shared.clone(), ctx.clone());
        let report = Closure::new(move |kind, data: JsValue, a: u32, b: u32, flag: u32| {
            let mut s = state.borrow_mut();
            match kind {
                PICTURE => {
                    let options = if flag & 1 != 0 {
                        TextureOptions::LINEAR
                    } else {
                        TextureOptions::NEAREST
                    };
                    let pixels = js_sys::Uint8Array::new(&data).to_vec();
                    s.ready |= flag & 2 != 0;
                    s.picture = Some(([a as usize, b as usize], pixels, options));
                }
                DONE => s.done = Some(u64::from(a)),
                ERROR => s.error = Some(text(data)),
                PROGRESS => s.progress = Some(a as f32 / 1000.),
                SAVED => {
                    let saved = js_sys::Uint8Array::new(&data).to_vec();
                    DISK.with_borrow_mut(|d| d.insert(state_path(index), saved));
                }
                _ => {}
            }
            ctx.request_repaint();
        });
        let bytes = |path: String| fs::read(path).map(|b| js_sys::Uint8Array::from(&b[..]));
        let guest = bytes(guest_path(index)).unwrap_or_default();
        let saved = bytes(state_path(index)).map_or(JsValue::UNDEFINED, Into::into);
        let worker = Calculator::new(
            index,
            &state_path(index),
            guest,
            saved,
            report.as_ref().unchecked_ref(),
        )
        .map_err(|e| shared.borrow_mut().error = Some(text(e)))
        .ok();
        Self {
            worker,
            shared,
            _report: report,
        }
    }

    pub fn close(mut self) -> Option<JoinHandle<()>> {
        if let Some(worker) = self.worker.take() {
            worker.close();
        }
        None
    }

    pub fn send(&self, input: Input) {
        self.shared.borrow_mut().sent += 1;
        if let Some(worker) = &self.worker {
            worker.send(encode(input));
        }
    }

    pub fn picture(&self) -> Option<Picture> {
        self.shared.borrow_mut().picture.take()
    }

    pub fn error(&self) -> Option<String> {
        self.shared.borrow_mut().error.take()
    }

    pub fn busy(&self) -> bool {
        let shared = self.shared.borrow();
        shared.done != Some(shared.sent)
    }

    pub fn ready(&self) -> bool {
        self.shared.borrow().ready
    }

    /// While it starts: how far it is, if that is known.
    pub fn starting(&self) -> Option<Option<f32>> {
        let shared = self.shared.borrow();
        match shared.progress {
            None => (!shared.ready).then_some(None),
            Some(done) => (done < 1.).then_some(Some(done)),
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if let Some(worker) = &self.worker {
            worker.end();
        }
    }
}

/// What a worker reports to the page.
pub struct Output {
    last: Vec<u8>,
    next: Instant,
    done: Option<u64>,
    progress: u32,
}

impl Output {
    /// Report how far the start is, from 0 to 1.
    pub fn progress(&mut self, share: f32) {
        let thousandths = (share.min(1.) * 1000.) as u32;
        if self.progress != thousandths {
            self.progress = thousandths;
            post(PROGRESS, &JsValue::NULL, thousandths, 0, 0);
        }
    }

    pub fn show(&mut self, (size, pixels, options): Picture) {
        if pixels == self.last {
            return;
        }
        let ready = pixels.chunks(4).any(|p| p != &pixels[..4]);
        let flag = u32::from(options == TextureOptions::LINEAR) | u32::from(ready) << 1;
        let data = js_sys::Uint8Array::from(&pixels[..]).into();
        post(PICTURE, &data, size[0] as u32, size[1] as u32, flag);
        self.last = pixels;
    }

    pub fn finish(&mut self, inputs: u64) {
        if self.done != Some(inputs) {
            self.done = Some(inputs);
            post(DONE, &JsValue::NULL, inputs as u32, 0, 0);
        }
    }

    pub fn due(&mut self) -> bool {
        let now = Instant::now();
        let due = now >= self.next;
        if due {
            self.next = now + Duration::from_millis(16);
        }
        due
    }

    pub fn stop(&self, error: String) {
        post(ERROR, &error.into(), 0, 0, 0);
    }

    /// The page ends a worker that takes too long.
    pub fn expired(&self) -> bool {
        false
    }
}

/// The worker's end of `Live::send`.
pub struct Receiver<T>(std::marker::PhantomData<T>);

impl Receiver<Input> {
    pub fn recv_timeout(&self, wait: Duration) -> Result<Input, RecvTimeoutError> {
        match receive(wait.as_secs_f64() * 1000.) {
            -1 => Err(RecvTimeoutError::Timeout),
            input => Ok(decode(input)),
        }
    }

    pub fn recv(&self) -> Result<Input, RecvError> {
        loop {
            if let input @ 0.. = receive(f64::INFINITY) {
                return Ok(decode(input));
            }
        }
    }
}

fn report_panics() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
    }));
}

#[wasm_bindgen]
pub fn run_calculator(index: usize, guest: Vec<u8>, saved: Option<Vec<u8>>, ring: JsValue) {
    report_panics();
    WORKER.set(true);
    connect(&ring);
    DISK.with_borrow_mut(|d| {
        d.insert(guest_path(index), guest);
        d.extend(saved.map(|s| (state_path(index), s)));
    });
    let out = Output {
        last: Vec::new(),
        next: Instant::now(),
        done: None,
        progress: 0,
    };
    let inbox = Receiver(std::marker::PhantomData);
    live::run(|| saves::open(index, saves::path(index)), &inbox, out);
}

/// Runs the automatic checks of one model in a worker.
#[cfg(feature = "check")]
#[wasm_bindgen]
pub fn check(index: usize, guest: Vec<u8>) -> String {
    report_panics();
    WORKER.set(true);
    DISK.with_borrow_mut(|d| d.insert(guest_path(index), guest));
    verify::summary(index)
}

/// The ids of all models, in order.
#[cfg(feature = "check")]
#[wasm_bindgen]
pub fn models() -> Vec<String> {
    MODELS.iter().map(|m| m.id.to_owned()).collect()
}

#[wasm_bindgen]
pub async fn start() -> Result<(), JsValue> {
    let files = js_sys::Array::from(&settings().await);
    DISK.with_borrow_mut(|d| {
        for i in (0..files.length()).step_by(2) {
            if let Some(name) = files.get(i).as_string() {
                d.insert(name, js_sys::Uint8Array::new(&files.get(i + 1)).to_vec());
            }
        }
    });
    let document = web_sys::window().and_then(|w| w.document());
    if let Some(index) = (0..MODELS.len()).find(|&i| address(i) == this_tab()) {
        let name = [
            chooser::title(&MODELS[index]),
            &chooser::label(&MODELS[index]),
        ]
        .join(" ");
        document.as_ref().inspect(|d| d.set_title(name.trim()));
    }
    let canvas = document
        .and_then(|d| d.get_element_by_id("app"))
        .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        .ok_or("The page has no canvas")?;
    let runner = eframe::WebRunner::new();
    runner
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| {
                let ctx = &cc.egui_ctx;
                theme::install(ctx);
                let repaint = ctx.clone();
                let moved = Closure::<dyn Fn()>::new(move || repaint.request_repaint());
                on_move(moved.as_ref());
                moved.forget();
                let mut app = SuperCalculator::default();
                app.only = (0..MODELS.len()).find(|&i| address(i) == this_tab());
                if let Some(index) = app.only {
                    app.selected = index;
                    app.lcd_texture = Some(ctx.load_texture(
                        "Calculator LCD",
                        ColorImage::new([LCD_W, LCD_H], LCD_BG),
                        TextureOptions::NEAREST,
                    ));
                    load(ctx, index);
                }
                Ok(Box::new(app))
            }),
        )
        .await?;
    let save = Closure::<dyn FnMut()>::new(move || {
        if let Some(mut app) = runner.app_mut::<SuperCalculator>() {
            app.save_all();
        }
    });
    leaving(save.as_ref());
    // The page calls it for as long as it exists.
    save.forget();
    Ok(())
}
