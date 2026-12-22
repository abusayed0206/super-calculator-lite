//! Graphing calculators whose machine crates share one interface.

use std::sync::LazyLock;

pub trait Machine: state::State {
    fn reset(&mut self);
    fn key(&mut self, code: u16, down: bool);
    fn run(&mut self, seconds: f64);
    fn size(&self) -> [usize; 2];
    /// RGBA pixels of the LCD.
    fn frame(&self) -> Vec<u8>;
    /// Whether it is waiting for a key.
    fn resting(&self) -> bool {
        true
    }
}

type Open = fn(&str, &[u8]) -> Result<Box<dyn Machine>, String>;

struct Family {
    models: &'static str,
    identify: fn(&[u8], Option<&str>) -> Option<&'static str>,
    open: Open,
    face: fn(&str) -> ([u16; 2], [u16; 4]),
    keys: fn(&str) -> Vec<ex_panel::Key>,
}

macro_rules! families {
    ($($krate:ident $($resting:ident)?),*) => {
        $(impl Machine for $krate::Machine {
            fn reset(&mut self) {
                self.reset()
            }
            fn key(&mut self, code: u16, down: bool) {
                self.key(code, down)
            }
            fn run(&mut self, seconds: f64) {
                self.run(seconds)
            }
            fn size(&self) -> [usize; 2] {
                self.size()
            }
            fn frame(&self) -> Vec<u8> {
                self.frame()
            }
            $(fn $resting(&self) -> bool {
                self.$resting()
            })?
        })*
        static FAMILIES: &[Family] = &[$(Family {
            models: $krate::MODELS,
            identify: $krate::identify,
            open: |id, guest| Ok(Box::new($krate::Machine::new(id, guest)?)),
            face: $krate::face,
            keys: |id| {
                $krate::keys(id)
                    .map(|k| ex_panel::Key {
                        label: k.label,
                        code: k.code,
                        rect: k.rect.map(f32::from),
                    })
                    .collect()
            },
        }),*];
    };
}
families!(
    saturn_machine,
    ti_z80_machine,
    ti_68k_machine,
    ti_evo_machine resting
);

/// The TI-84 Evo needs a processor core for itself while it works.
pub fn threaded(id: &str) -> bool {
    panel(id) == "ti-84-evo"
}

fn ids(models: &'static str) -> impl Iterator<Item = &'static str> {
    models
        .lines()
        .skip(1)
        .filter_map(|row| row.split(',').next())
}

/// The last two columns of every table: the version, and the model whose keys and face it shares.
fn tail(id: &str) -> [&'static str; 2] {
    let mut fields = family(id)
        .models
        .lines()
        .find(|row| row.split(',').next() == Some(id))
        .expect("a cataloged graphing model")
        .rsplit(',');
    let panel = fields.next().unwrap();
    [fields.next().unwrap(), panel]
}

pub fn version(id: &str) -> &'static str {
    tail(id)[0]
}

pub fn panel(id: &str) -> &'static str {
    tail(id)[1]
}

fn family(id: &str) -> &'static Family {
    FAMILIES
        .iter()
        .find(|f| ids(f.models).any(|i| i == id))
        .expect("a cataloged graphing model")
}

pub fn identify(guest: &[u8], preferred: Option<&str>) -> Option<&'static str> {
    FAMILIES.iter().find_map(|f| (f.identify)(guest, preferred))
}

pub fn open(id: &str, guest: &[u8]) -> Result<Box<dyn Machine>, String> {
    (family(id).open)(id, guest)
}

pub fn face(id: &str) -> ([f32; 2], [f32; 4]) {
    let (size, display) = (family(id).face)(id);
    (size.map(f32::from), display.map(f32::from))
}

pub fn keys(id: &str) -> &'static [ex_panel::Key] {
    static KEYS: LazyLock<Vec<(&str, Vec<ex_panel::Key>)>> = LazyLock::new(|| {
        FAMILIES
            .iter()
            .flat_map(|f| ids(f.models).map(|id| (id, (f.keys)(id))))
            .collect()
    });
    &KEYS.iter().find(|(i, _)| *i == id).unwrap().1
}

#[cfg(test)]
pub fn count() -> usize {
    FAMILIES.iter().map(|f| ids(f.models).count()).sum()
}
