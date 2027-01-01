//! Where everything is kept.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    versions: BTreeMap<String, String>,
}

/// `~/.local/share/play.germade`, or in `~/Library/Application Support` on a Mac: the player's files in `roms/`, and a folder for each engine.
#[derive(Debug, Clone)]
pub struct Folders {
    pub root: PathBuf,
}

impl Folders {
    pub fn of_system() -> io::Result<Self> {
        let absolute = |name| env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
        let usual = if cfg!(target_os = "macos") { "Library/Application Support" } else { ".local/share" };
        let data = absolute("XDG_DATA_HOME")
            .or_else(|| absolute("HOME").map(|home| home.join(usual)))
            .ok_or_else(|| io::Error::other("neither HOME nor XDG_DATA_HOME is set"))?;
        Self::at(data.join("play.germade"))
    }

    pub fn at(root: PathBuf) -> io::Result<Self> {
        let folders = Self { root };
        fs::create_dir_all(folders.roms())?;
        fs::create_dir_all(folders.logs())?;
        Ok(folders)
    }

    pub fn roms(&self) -> PathBuf {
        self.root.join("roms")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// What the launcher itself remembers.
    fn memory(&self) -> PathBuf {
        self.root.join("launcher.json")
    }

    /// The version of each game that was chosen last, by their names in the catalog. Without it, or if it is broken, none.
    pub fn versions(&self) -> BTreeMap<String, String> {
        fs::read(self.memory())
            .ok()
            .and_then(|data| serde_json::from_slice::<Memory>(&data).ok())
            .unwrap_or_default()
            .versions
    }

    pub fn remember(&self, versions: &BTreeMap<String, String>) -> io::Result<()> {
        fs::write(self.memory(), serde_json::to_vec_pretty(&Memory { versions: versions.clone() })?)
    }

    /// The settings and saves of an engine.
    pub fn engine(&self, engine: &str) -> PathBuf {
        self.root.join(engine)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder of its own for a test, that goes away with it.
    pub struct Temporary(pub PathBuf);

    impl Temporary {
        pub fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!("play-germade-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
            let path = env::temp_dir().join(name);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_versions_are_remembered() {
        let folder = Temporary::new();
        let folders = Folders::at(folder.0.clone()).unwrap();
        assert!(folders.versions().is_empty());
        let versions = BTreeMap::from([("sonic1".into(), "rsdk".into())]);
        folders.remember(&versions).unwrap();
        assert_eq!(folders.versions(), versions);
        fs::write(folders.memory(), "{").unwrap();
        assert!(folders.versions().is_empty());
    }
}
