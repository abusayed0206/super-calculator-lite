//! Saves and restores everything a machine remembers.
//!
//! One function per type, `sync`, walks its fields for both directions, so saving and loading
//! cannot disagree. Large memories are compared page by page with a machine fresh from its
//! image, and only changed pages are stored.

use std::collections::{BTreeMap, VecDeque};

const PAGE: usize = 4096;
/// More elements than any machine has, to refuse a damaged length before allocating it.
const MOST: usize = 1 << 26;
const MAGIC: &[u8; 8] = b"SCSTATE1";

pub trait State {
    fn sync(&mut self, s: &mut Stream);

    fn sync_all(items: &mut [Self], s: &mut Stream)
    where
        Self: Sized,
    {
        for item in items {
            item.sync(s);
        }
    }
}

enum Mode {
    /// Remember what a fresh machine looks like.
    Scan(Vec<u64>),
    Save(Vec<u8>),
    Load {
        data: Vec<u8>,
        at: usize,
        failed: bool,
    },
}

pub struct Stream<'a> {
    mode: Mode,
    fresh: &'a [u64],
    page: usize,
    /// A hash of the visited types and field names, which changes when the code does.
    shape: u64,
}

fn hash(seed: u64, bytes: &[u8]) -> u64 {
    let mix = |h: u64, w: u64| (h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    let (words, rest) = bytes.as_chunks::<8>();
    let h = words
        .iter()
        .fold(seed, |h, w| mix(h, u64::from_le_bytes(*w)));
    let tail = rest.iter().fold(h, |h, b| mix(h, u64::from(*b)));
    mix(tail, bytes.len() as u64)
}

impl Stream<'_> {
    pub fn tag(&mut self, name: &str) {
        self.shape = hash(self.shape, name.as_bytes());
    }

    pub fn loading(&self) -> bool {
        matches!(self.mode, Mode::Load { .. })
    }

    pub fn fail(&mut self) {
        if let Mode::Load { failed, .. } = &mut self.mode {
            *failed = true;
        }
    }

    fn raw(&mut self, bytes: &mut [u8]) {
        match &mut self.mode {
            Mode::Scan(_) => {}
            Mode::Save(out) => out.extend_from_slice(bytes),
            Mode::Load { data, at, failed } => match data.get(*at..*at + bytes.len()) {
                Some(saved) if !*failed => {
                    bytes.copy_from_slice(saved);
                    *at += bytes.len();
                }
                _ => *failed = true,
            },
        }
    }

    fn large(&mut self, bytes: &mut [u8]) {
        for page in bytes.chunks_mut(PAGE) {
            if let Mode::Scan(pages) = &mut self.mode {
                pages.push(hash(0, page));
                continue;
            }
            let mut changed =
                !self.loading() && self.fresh.get(self.page) != Some(&hash(0, page));
            self.page += 1;
            changed.sync(self);
            if changed {
                self.raw(page);
            }
        }
    }

    fn length(&mut self, now: usize) -> usize {
        let mut length = now;
        length.sync(self);
        if length > MOST {
            self.fail();
            return now;
        }
        length
    }
}

/// A machine fresh from `image`, as reference for saving and loading the same model.
pub struct Fresh {
    pages: Vec<u64>,
    shape: u64,
}

impl Fresh {
    pub fn of(machine: &mut dyn State, image: &[u8]) -> Self {
        let mut s = Stream {
            mode: Mode::Scan(Vec::new()),
            fresh: &[],
            page: 0,
            shape: 0,
        };
        machine.sync(&mut s);
        let Mode::Scan(pages) = s.mode else {
            unreachable!()
        };
        // Pages of another image must not be mixed with this one.
        let shape = hash(s.shape, image);
        let shape = pages.iter().fold(shape, |h, p| hash(h, &p.to_le_bytes()));
        Self { pages, shape }
    }

    pub fn save(&self, machine: &mut dyn State) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(self.shape.to_le_bytes());
        let mut s = Stream {
            mode: Mode::Save(out),
            fresh: &self.pages,
            page: 0,
            shape: 0,
        };
        machine.sync(&mut s);
        let Mode::Save(mut out) = s.mode else {
            unreachable!()
        };
        let sum = hash(0, &out);
        out.extend(sum.to_le_bytes());
        out
    }

    /// Restore into a fresh machine. After an error the machine must not be used.
    pub fn load(&self, machine: &mut dyn State, saved: &[u8]) -> Result<(), String> {
        let (data, sum) = saved.split_last_chunk::<8>().ok_or("The file is too short")?;
        if hash(0, data).to_le_bytes() != *sum {
            return Err("The file is damaged".into());
        }
        let head = [&MAGIC[..], &self.shape.to_le_bytes()].concat();
        let data = data
            .strip_prefix(&head[..])
            .ok_or("The file is from another version")?;
        let mut s = Stream {
            mode: Mode::Load {
                data: data.to_vec(),
                at: 0,
                failed: false,
            },
            fresh: &self.pages,
            page: 0,
            shape: 0,
        };
        machine.sync(&mut s);
        match s.mode {
            Mode::Load {
                data,
                at,
                failed: false,
            } if at == data.len() => Ok(()),
            _ => Err("The file does not fit the calculator".into()),
        }
    }
}

macro_rules! numbers {
    ($($t:ty)*) => {$(
        impl State for $t {
            fn sync(&mut self, s: &mut Stream) {
                let mut bytes = self.to_le_bytes();
                s.raw(&mut bytes);
                *self = Self::from_le_bytes(bytes);
            }
        }
    )*};
}
numbers!(i8 u16 i16 u32 i32 u64 i64 f32 f64);

impl State for u8 {
    fn sync(&mut self, s: &mut Stream) {
        s.raw(std::slice::from_mut(self));
    }

    fn sync_all(items: &mut [u8], s: &mut Stream) {
        if items.len() < PAGE {
            s.raw(items);
        } else {
            s.large(items);
        }
    }
}

impl State for usize {
    fn sync(&mut self, s: &mut Stream) {
        let mut wide = *self as u64;
        wide.sync(s);
        *self = wide as usize;
    }
}

impl State for bool {
    fn sync(&mut self, s: &mut Stream) {
        let mut byte = u8::from(*self);
        byte.sync(s);
        *self = byte != 0;
    }
}

impl<T: State, const N: usize> State for [T; N] {
    fn sync(&mut self, s: &mut Stream) {
        T::sync_all(self, s);
    }
}

impl<T: State> State for Box<[T]> {
    fn sync(&mut self, s: &mut Stream) {
        T::sync_all(self, s);
    }
}

impl<T: State> State for Box<T> {
    fn sync(&mut self, s: &mut Stream) {
        (**self).sync(s);
    }
}

impl<T: State + Default + Clone> State for Vec<T> {
    fn sync(&mut self, s: &mut Stream) {
        let length = s.length(self.len());
        if length != self.len() {
            // Large memories have a fixed size, or their pages would not match.
            if length.max(self.len()) * size_of::<T>() >= PAGE && size_of::<T>() == 1 {
                s.fail();
                return;
            }
            self.resize(length, T::default());
        }
        T::sync_all(self, s);
    }
}

impl<T: State + Default + Clone> State for VecDeque<T> {
    fn sync(&mut self, s: &mut Stream) {
        let length = s.length(self.len());
        self.resize(length, T::default());
        for item in self {
            item.sync(s);
        }
    }
}

impl<T: State + Default> State for Option<T> {
    fn sync(&mut self, s: &mut Stream) {
        let mut some = self.is_some();
        some.sync(s);
        if !some {
            *self = None;
        } else {
            self.get_or_insert_with(T::default).sync(s);
        }
    }
}

impl<A: State, B: State> State for (A, B) {
    fn sync(&mut self, s: &mut Stream) {
        self.0.sync(s);
        self.1.sync(s);
    }
}

impl<K: State + Default + Clone + Ord, V: State + Default + Clone> State for BTreeMap<K, V> {
    fn sync(&mut self, s: &mut Stream) {
        let mut pairs: Vec<(K, V)> = std::mem::take(self).into_iter().collect();
        pairs.sync(s);
        self.extend(pairs);
    }
}

/// `state!(Type { fields } skip { fields })` saves the first list. Every field must be in one
/// of the two, so a new field cannot be forgotten. `state!(enum Type { Variants })` is for
/// enums without data.
#[macro_export]
macro_rules! state {
    (enum $t:ident { $($v:ident),* $(,)? }) => {
        impl $crate::State for $t {
            fn sync(&mut self, s: &mut $crate::Stream) {
                let all = [$($t::$v),*];
                let mut at = match self { $($t::$v => $t::$v as u8),* };
                $crate::State::sync(&mut at, s);
                match all.into_iter().find(|v| *v as u8 == at) {
                    Some(v) => *self = v,
                    None => s.fail(),
                }
            }
        }
    };
    ($t:ident { $($f:ident),* $(,)? } $(skip { $($(#[$m:meta])* $k:ident),* $(,)? })?) => {
        impl $crate::State for $t {
            fn sync(&mut self, s: &mut $crate::Stream) {
                let Self { $($f,)* $($($(#[$m])* $k: _,)*)? } = self;
                s.tag(concat!(stringify!($t) $(, " ", stringify!($f))*));
                $($crate::State::sync($f, s);)*
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Mode {
        Off,
        On,
    }
    state!(enum Mode { Off, On });

    #[derive(Clone, PartialEq, Debug)]
    struct Machine {
        rom: u8,
        ram: Vec<u8>,
        keys: VecDeque<(u16, bool)>,
        regs: BTreeMap<u32, u8>,
        mode: Mode,
        time: f64,
        next: Option<u16>,
    }
    state!(Machine { ram, keys, regs, mode, time, next } skip { rom });

    fn new() -> Machine {
        Machine {
            rom: 7,
            ram: vec![9; 100_000],
            keys: VecDeque::new(),
            regs: BTreeMap::new(),
            mode: Mode::Off,
            time: 0.,
            next: None,
        }
    }

    #[test]
    fn a_machine_comes_back_and_only_changes_are_stored() {
        let fresh = Fresh::of(&mut new(), b"rom");
        let mut used = new();
        used.ram[50_000] = 1;
        used.keys.extend([(3, true), (3, false)]);
        used.regs.insert(0xffff_0000, 5);
        used.mode = Mode::On;
        used.time = 1.5;
        used.next = Some(4);
        let saved = fresh.save(&mut used);
        assert!(saved.len() < 2 * PAGE, "{}", saved.len());
        let mut back = new();
        fresh.load(&mut back, &saved).unwrap();
        assert_eq!(back, used);
        assert_eq!(fresh.save(&mut back), saved);
    }

    #[test]
    fn damaged_and_foreign_files_are_refused() {
        let fresh = Fresh::of(&mut new(), b"rom");
        let saved = fresh.save(&mut new());
        for cut in [0, 5, saved.len() - 1] {
            assert!(fresh.load(&mut new(), &saved[..cut]).is_err());
        }
        for at in [0, 20, saved.len() - 1] {
            let mut bad = saved.clone();
            bad[at] ^= 1;
            assert!(fresh.load(&mut new(), &bad).is_err());
        }
        // The same model with another image.
        let other = Fresh::of(&mut new(), b"another");
        assert!(other.load(&mut new(), &saved).is_err());
    }
}
