//! Casio graphing calculators, ClassPads and the TI-84 Evo on their own thread.
//!
//! They execute far more code per key than the other models, so the window only sends them
//! input and shows the last finished picture. Input waits in a queue and is never dropped.

use super::*;
use std::collections::VecDeque;
use std::sync::mpsc::RecvTimeoutError;

#[cfg(not(web))]
pub use thread::Live;
#[cfg(not(web))]
use thread::{Output, Receiver};
#[cfg(web)]
pub use web::Live;
#[cfg(web)]
use web::{Output, Receiver};

/// Size, pixels and scaling. The pixels are RGBA, or one byte each on two-shade displays.
pub type Picture = ([usize; 2], Vec<u8>, TextureOptions);

pub enum Input {
    Key(u16, bool),
    /// Pen position in display pixels, or None when lifted.
    Pen(Option<(u16, u16)>),
    Reset,
    /// Finish the waiting keys, then save and end.
    Close,
    /// Finish the waiting keys and save, because the page may go away.
    #[cfg(web)]
    Save,
}

#[derive(Default)]
pub struct Shared {
    pub picture: Option<Picture>,
    pub ready: bool,
    /// When to give up on a calculation, once the window is closed.
    #[cfg(not(web))]
    closed: Option<Instant>,
    pub error: Option<String>,
    /// Inputs sent, and inputs the calculator has finished with.
    pub sent: u64,
    pub done: Option<u64>,
    /// How far the start is, from 0 to 1.
    #[cfg(web)]
    pub progress: Option<f32>,
}

/// Why a calculator stopped running.
enum End {
    /// It cannot be saved.
    Lost,
    Closed,
    /// It goes on after saving.
    #[cfg(web)]
    Saving,
}

/// Open a calculator and run it until its window closes.
pub fn run(
    load: impl FnOnce() -> Result<saves::Opened, String>,
    inbox: &Receiver<Input>,
    out: Output,
) {
    let out = std::rc::Rc::new(std::cell::RefCell::new(out));
    let mut opened = match load() {
        Ok(opened) => opened,
        Err(error) => return out.borrow().stop(error),
    };
    let mut inputs = 0;
    loop {
        let restored = opened.restored;
        let end = match &mut opened.session {
            Session::Color(m) => timed(
                &mut **m,
                restored,
                inbox,
                &mut out.borrow_mut(),
                &mut inputs,
            ),
            Session::Graph(m) => timed(
                &mut **m,
                restored,
                inbox,
                &mut out.borrow_mut(),
                &mut inputs,
            ),
            Session::ClassPad(m) => {
                let end = classpad(m, inbox, &out, &mut inputs);
                m.watch = None;
                end
            }
            _ => {
                let error = "This model does not run on its own thread";
                return out.borrow().stop(error.into());
            }
        };
        if matches!(end, End::Lost) {
            return;
        }
        if let Some(keep) = &opened.keep {
            keep.save(&mut opened.session);
        }
        if matches!(end, End::Closed) {
            return;
        }
        opened.restored = true;
    }
}

#[cfg(not(web))]
mod thread {
    use super::*;
    pub use std::sync::mpsc::Receiver;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
    use std::thread::JoinHandle;

    pub struct Live {
        input: Sender<Input>,
        shared: Arc<Mutex<Shared>>,
        thread: Option<JoinHandle<()>>,
    }

    fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
        shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl Live {
        pub fn open(
            ctx: &egui::Context,
            window: egui::ViewportId,
            load: impl FnOnce() -> Result<saves::Opened, String> + Send + 'static,
        ) -> Self {
            let (input, inbox) = channel();
            let shared = Arc::<Mutex<Shared>>::default();
            let out = Output {
                shared: shared.clone(),
                ctx: ctx.clone(),
                window,
                last: Vec::new(),
                next: Instant::now(),
            };
            let thread = std::thread::spawn(move || run(load, &inbox, out));
            Self {
                input,
                shared,
                thread: Some(thread),
            }
        }

        /// Save and end. The calculator gets a few seconds to finish what it is doing; after that
        /// the last saved state stays as it is.
        pub fn close(mut self) -> Option<JoinHandle<()>> {
            lock(&self.shared).closed = Some(Instant::now() + Duration::from_secs(5));
            self.send(Input::Close);
            self.thread.take()
        }

        pub fn send(&self, input: Input) {
            lock(&self.shared).sent += 1;
            // The thread only ends after an error, which is already on the screen.
            let _ = self.input.send(input);
        }

        /// The newest picture, once.
        pub fn picture(&self) -> Option<Picture> {
            lock(&self.shared).picture.take()
        }

        pub fn error(&self) -> Option<String> {
            lock(&self.shared).error.take()
        }

        /// Whether the calculator is still starting or working on its input.
        pub fn busy(&self) -> bool {
            let shared = lock(&self.shared);
            shared.done != Some(shared.sent)
        }

        /// Whether the calculator has shown anything yet.
        pub fn ready(&self) -> bool {
            lock(&self.shared).ready
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            // Without Close nothing is saved, so stop at once.
            lock(&self.shared).closed.get_or_insert_with(Instant::now);
        }
    }

    pub struct Output {
        shared: Arc<Mutex<Shared>>,
        ctx: egui::Context,
        /// The calculator's own window, as the catalog may be minimized.
        window: egui::ViewportId,
        last: Vec<u8>,
        next: Instant,
    }

    impl Output {
        pub fn show(&mut self, picture: Picture) {
            if picture.1 == self.last {
                return;
            }
            self.last.clone_from(&picture.1);
            let mut shared = lock(&self.shared);
            // A display that is still one plain color has nothing to show.
            shared.ready |= picture.1.chunks(4).any(|p| p != &picture.1[..4]);
            shared.picture = Some(picture);
            drop(shared);
            self.ctx.request_repaint_of(self.window);
        }

        pub fn finish(&mut self, inputs: u64) {
            lock(&self.shared).done = Some(inputs);
        }

        /// True at most sixty times a second.
        pub fn due(&mut self) -> bool {
            let now = Instant::now();
            let due = now >= self.next;
            if due {
                self.next = now + Duration::from_millis(16);
            }
            due
        }

        pub fn stop(&self, error: String) {
            lock(&self.shared).error = Some(error);
            self.ctx.request_repaint_of(self.window);
        }

        /// Whether to give up on a calculation, because the window has been closed for a while.
        pub fn expired(&self) -> bool {
            let closed = lock(&self.shared).closed;
            closed.is_some_and(|limit| Instant::now() >= limit)
        }
    }
}

fn rgba(pixels: impl Iterator<Item = u16>) -> Vec<u8> {
    let part = |v: u16, bits: u32| (u32::from(v) * 255 / ((1 << bits) - 1)) as u8;
    pixels
        .flat_map(|p| [part(p >> 11, 5), part(p >> 5 & 63, 6), part(p & 31, 5), 255])
        .collect()
}

pub fn color_picture(m: &color_machine::Machine) -> Picture {
    if let Some(pixels) = m.mono_frame() {
        return ([128, 64], pixels, TextureOptions::NEAREST);
    }
    let [x, y, w, h] = color_machine::panel::VISIBLE;
    let rows = m.frame().chunks(color_machine::WIDTH).skip(y).take(h);
    let pixels = rgba(rows.flat_map(|row| &row[x..x + w]).copied());
    ([w, h], pixels, TextureOptions::LINEAR)
}

pub fn classpad_picture(panel: &classpad::Panel) -> Picture {
    let size = [panel.width, panel.height];
    if panel.width == 160 {
        let ink = |&p: &u16| if p == 0 { 255 } else { 0 };
        let pixels = panel.pixels.iter().map(ink).collect();
        return (size, pixels, TextureOptions::NEAREST);
    }
    let pixels = rgba(panel.pixels.iter().copied());
    (size, pixels, TextureOptions::LINEAR)
}

pub fn graph_picture(m: &dyn graph::Machine) -> Picture {
    let size = m.size();
    let options = if size == [320, 240] {
        TextureOptions::LINEAR
    } else {
        TextureOptions::NEAREST
    };
    (size, m.frame(), options)
}

/// Calculator time is counted in cycles of the Casio processor, also for the TI-84 Evo.
const IPS: u64 = color_machine::IPS;
const MS: u64 = IPS / 1000;

/// Keys waiting for the calculator, in its own time.
#[derive(Default)]
struct Keys {
    queue: VecDeque<(u16, bool)>,
    /// Time before the next change may follow.
    hold: u64,
    waited: u64,
}

impl Keys {
    /// The change to make now, if any.
    fn next(&mut self, idle: bool) -> Option<(u16, bool)> {
        let &(_, down) = self.queue.front()?;
        // A busy calculator misses keys. After half a second they go through anyway, because
        // AC must be able to stop a program.
        if self.hold > 0 || (down && !idle && self.waited < 500 * MS) {
            return None;
        }
        self.hold = if down { 60 * MS } else { 30 * MS };
        self.waited = 0;
        self.queue.pop_front()
    }

    fn pass(&mut self, cycles: u64) {
        self.hold = self.hold.saturating_sub(cycles);
        if !self.queue.is_empty() {
            self.waited += cycles;
        }
    }
}

/// A calculator that runs by the clock, also while nobody presses a key.
trait Timed {
    /// How long it takes to start.
    fn boot(&self) -> u64;
    fn restart(&mut self);
    fn key(&mut self, code: u16, down: bool);
    fn run(&mut self, cycles: u64) -> Result<(), String>;
    fn resting(&self) -> bool;
    /// Whether it notices a key pressed now.
    fn listening(&self) -> bool;
    fn picture(&self) -> Picture;
}

impl Timed for color_machine::Machine {
    fn boot(&self) -> u64 {
        if self.mono_frame().is_some() {
            6 * IPS
        } else {
            14 * IPS
        }
    }
    fn restart(&mut self) {
        self.restart()
    }
    fn key(&mut self, code: u16, down: bool) {
        self.key(code as u8, down)
    }
    fn run(&mut self, cycles: u64) -> Result<(), String> {
        self.run(cycles)
            .map(drop)
            .map_err(|e| format!("Stopped at {:08X}: {e:?}", self.cpu.pc))
    }
    fn resting(&self) -> bool {
        self.cpu.sleeping
    }
    fn listening(&self) -> bool {
        self.cpu.sleeping
    }
    fn picture(&self) -> Picture {
        color_picture(self)
    }
}

impl Timed for dyn graph::Machine {
    fn boot(&self) -> u64 {
        4 * IPS
    }
    fn restart(&mut self) {
        self.reset()
    }
    fn key(&mut self, code: u16, down: bool) {
        graph::Machine::key(self, code, down)
    }
    fn run(&mut self, cycles: u64) -> Result<(), String> {
        graph::Machine::run(self, cycles as f64 / IPS as f64);
        Ok(())
    }
    fn resting(&self) -> bool {
        graph::Machine::resting(self)
    }
    fn listening(&self) -> bool {
        // TI's OS remembers keys while it works.
        true
    }
    fn picture(&self) -> Picture {
        graph_picture(self)
    }
}

fn timed<M: Timed + ?Sized>(
    m: &mut M,
    restored: bool,
    inbox: &Receiver<Input>,
    out: &mut Output,
    inputs: &mut u64,
) -> End {
    // Starting takes this long on the calculator. It runs as fast as the computer can.
    let boot = m.boot();
    let mut keys = Keys::default();
    let mut started = if restored { boot } else { 0 };
    let mut closing = None;
    let mut last = Instant::now();
    let mut stopped = false;
    #[cfg(web)]
    let mut saving = false;
    // How long the calculator has been waiting for something to do.
    let mut idle = 0;
    loop {
        let hurry = !stopped && (started < boot || !keys.queue.is_empty());
        let wait = Duration::from_millis(if hurry { 0 } else { 4 });
        let mut input = inbox.recv_timeout(wait);
        loop {
            *inputs += u64::from(input.is_ok());
            match input {
                Ok(Input::Key(code, down)) => keys.queue.push_back((code, down)),
                Ok(Input::Reset) => {
                    m.restart();
                    keys = Keys::default();
                    started = 0;
                    stopped = false;
                }
                Ok(Input::Pen(_)) => {}
                Ok(Input::Close) => closing = Some(Instant::now() + Duration::from_secs(3)),
                #[cfg(web)]
                Ok(Input::Save) => saving = true,
                // After Close the window is gone, which is expected.
                Err(RecvTimeoutError::Disconnected) if closing.is_none() => return End::Lost,
                Err(_) => break,
            }
            input = inbox.recv_timeout(Duration::ZERO);
        }
        let now = Instant::now();
        let elapsed = (now - last).as_micros() as u64 * IPS / 1_000_000;
        last = now;
        if let Some(limit) = closing {
            let done = keys.queue.is_empty() && keys.hold == 0;
            if stopped || done || now >= limit {
                return if stopped { End::Lost } else { End::Closed };
            }
        }
        #[cfg(web)]
        if saving && !stopped && started >= boot && keys.queue.is_empty() && keys.hold == 0 {
            return End::Saving;
        }
        if stopped {
            continue;
        }
        let mut left = if hurry { 8 * MS } else { elapsed.min(40 * MS) };
        started += left;
        while left > 0 {
            if let Some((code, down)) = keys.next(m.listening()) {
                m.key(code, down);
                idle = 0;
            }
            let cycles = left.min(2 * MS);
            if let Err(e) = m.run(cycles) {
                out.stop(e);
                stopped = true;
                break;
            }
            keys.pass(cycles);
            left -= cycles;
            idle = if m.resting() { idle + cycles } else { 0 };
        }
        let settled = started >= boot && keys.queue.is_empty() && idle >= 100 * MS;
        if out.due() {
            #[cfg(web)]
            out.progress(started as f32 / boot as f32);
            out.show(m.picture());
            if settled {
                out.finish(*inputs);
            }
        }
    }
}

fn classpad(
    m: &mut classpad::Machine,
    inbox: &Receiver<Input>,
    out: &std::rc::Rc<std::cell::RefCell<Output>>,
    inputs: &mut u64,
) -> End {
    out.borrow_mut().show(classpad_picture(&m.board.panel));
    out.borrow_mut().finish(*inputs);
    let screen = out.clone();
    m.watch = Some(Box::new(move |panel| {
        let mut out = screen.borrow_mut();
        if out.due() {
            out.show(classpad_picture(panel));
        }
        !out.expired()
    }));
    let mut down = false;
    loop {
        // A resting pen is sampled again and again, which is how the OS sees a drag or hold.
        let input = if down {
            inbox.recv_timeout(Duration::from_millis(8))
        } else {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        *inputs += u64::from(input.is_ok());
        let done = match input {
            Ok(Input::Key(code, true)) => m.press(code),
            Ok(Input::Pen(point)) => {
                down = point.is_some();
                m.pen(point)
            }
            Ok(Input::Key(_, false) | Input::Reset) => Ok(()),
            Err(RecvTimeoutError::Timeout) => m.pen_step().map(drop),
            Ok(Input::Close) if !down || m.pen(None).is_ok() => return End::Closed,
            #[cfg(web)]
            Ok(Input::Save) if !down => return End::Saving,
            #[cfg(web)]
            Ok(Input::Save) => Ok(()),
            Ok(Input::Close) | Err(RecvTimeoutError::Disconnected) => return End::Lost,
        };
        let mut out = out.borrow_mut();
        if let Err(error) = done {
            out.stop(error);
            return End::Lost;
        }
        out.show(classpad_picture(&m.board.panel));
        out.finish(*inputs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_click_is_held_and_waits_for_a_busy_calculator() {
        let mut keys = Keys::default();
        keys.queue.extend([(1, true), (1, false), (2, true)]);
        assert_eq!(keys.next(false), None);
        assert_eq!(keys.next(true), Some((1, true)));
        assert_eq!(keys.next(true), None);
        keys.pass(60 * MS);
        assert_eq!(keys.next(false), Some((1, false)));
        keys.pass(30 * MS);
        assert_eq!(keys.next(false), None);
        // A program that never rests can still be interrupted.
        keys.pass(500 * MS);
        assert_eq!(keys.next(false), Some((2, true)));
    }
}
