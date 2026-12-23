//! What each calculator remembers between runs: one file per model, written when its window
//! closes and read when it opens again.

use super::*;
use state::{Fresh, State, Stream};

/// The app's own folder. Tests have none, so they never touch the user's files.
pub fn folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    if cfg!(web) {
        return Some(PathBuf::new());
    }
    env::var_os("LOCALAPPDATA")
        .or_else(|| env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .filter(|p| p.is_absolute())
        .map(|p| p.join("super-calculator"))
}

pub fn path(index: usize) -> Option<PathBuf> {
    let file = format!("{}.state", MODELS[index].id);
    folder().map(|dir| dir.join("memory").join(file))
}

impl State for Session {
    fn sync(&mut self, s: &mut Stream) {
        match self {
            Self::ClassPad(m) => m.sync(s),
            Self::ClassWiz(m) => m.sync(s),
            Self::Vintage(m) => m.sync(s),
            Self::Graph(m) => (**m).sync(s),
            Self::Plus(m) => m.sync(s),
            Self::Color(m) => m.sync(s),
            // These run in another process image, which cannot be captured.
            #[cfg(feature = "mono")]
            Self::Mono(_) => {}
            Self::Live(_) => {}
        }
    }
}

/// Where and against what a calculator is saved.
pub struct Keep {
    fresh: Fresh,
    path: PathBuf,
}

impl Keep {
    pub fn save(&self, session: &mut Session) {
        let data = self.fresh.save(session);
        // The browser stores a file as a whole.
        #[cfg(web)]
        let _ = fs::write(&self.path, &data);
        #[cfg(not(web))]
        self.write(data);
    }

    #[cfg(not(web))]
    fn write(&self, data: Vec<u8>) {
        // Write beside the old file, so that a crash cannot leave half a file.
        let new = self.path.with_extension("new");
        let folder = self.path.parent().unwrap_or(Path::new("."));
        if let Err(e) = fs::create_dir_all(folder)
            .and_then(|_| fs::write(&new, data))
            .and_then(|_| fs::rename(&new, &self.path))
        {
            eprintln!("Could not save {}: {e}", self.path.display());
        }
    }
}

pub struct Opened {
    pub session: Session,
    pub keep: Option<Keep>,
    /// It continues from a saved state, so it is already started.
    pub restored: bool,
}

pub fn reference(index: usize, session: &mut Session) -> Fresh {
    let model = &MODELS[index];
    #[cfg(feature = "bundled")]
    let image = model.image;
    #[cfg(not(feature = "bundled"))]
    let image = model.id.as_bytes();
    Fresh::of(session, image)
}

/// Open a model where it was left, or new when there is no usable file at `path`.
pub fn open(index: usize, path: Option<PathBuf>) -> Result<Opened, String> {
    let mut session = open_fresh(index)?;
    let mut keep = None;
    let mut restored = false;
    if let Some(path) = path {
        let fresh = reference(index, &mut session);
        if let Ok(saved) = fs::read(&path) {
            match fresh.load(&mut session, &saved) {
                Ok(()) => restored = true,
                Err(e) => {
                    eprintln!("{} starts new. {e}: {}", MODELS[index].name, path.display());
                    // Keep the file, in case another version of the app can read it.
                    let _ = fs::rename(&path, path.with_extension("old"));
                    session = open_fresh(index)?;
                }
            }
        }
        keep = Some(Keep { fresh, path });
    }
    if !restored {
        MODELS[index].guest.setup(&mut session)?;
    }
    Ok(Opened {
        session,
        keep,
        restored,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_calculator_continues_where_it_was() {
        let dir = env::temp_dir().join(format!("super-calculator-memory-{}", std::process::id()));
        let index = MODELS.iter().position(|m| m.id == "hp-25").unwrap();
        let path = dir.join("hp-25.state");
        let text = |session: &Session| match session {
            Session::Vintage(m) => m.text(),
            _ => panic!("wrong family"),
        };
        let mut first = open(index, Some(path.clone())).unwrap();
        assert!(!first.restored);
        let key = code_for_keyboard(&MODELS[index], EKey::Num7, false).unwrap();
        if let Session::Vintage(m) = &mut first.session {
            m.run(2.);
            m.key(key, true);
            m.key(key, false);
            m.run(2.);
        }
        let shown = text(&first.session);
        assert!(shown.contains('7'), "{shown}");
        first.keep.unwrap().save(&mut first.session);

        let mut second = open(index, Some(path.clone())).unwrap();
        assert!(second.restored);
        if let Session::Vintage(m) = &mut second.session {
            m.run(0.5);
        }
        assert_eq!(text(&second.session), shown);

        fs::write(&path, b"damaged").unwrap();
        assert!(!open(index, Some(path.clone())).unwrap().restored);
        assert!(path.with_extension("old").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
