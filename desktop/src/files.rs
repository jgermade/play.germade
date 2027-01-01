//! Where everything is kept, and which of the player's files are there.

use crate::catalog::{Game, GameFile};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// No cartridge is larger. What is larger is not read whole only to know that it is another thing.
pub const LARGEST_HASHED: u64 = 16 << 20;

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

    /// The settings and saves of an engine.
    pub fn engine(&self, engine: &str) -> PathBuf {
        self.root.join(engine)
    }
}

/// Whether a game can be played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// With this file.
    Ready(PathBuf),
    /// This one has the name, but it is another version.
    Wrong(PathBuf),
    Missing,
}

pub fn status(game: &Game, roms: &Path) -> Status {
    find(game.main_file(), roms)
}

/// With a known hash any name does, as long as it is of a kind that is accepted. Without it, the name is what counts.
pub fn find(wanted: &GameFile, roms: &Path) -> Status {
    let mut files: Vec<PathBuf> = fs::read_dir(roms)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    let lower = |path: &Path| path.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    let named = files.iter().find(|path| lower(path) == wanted.file.to_lowercase()).cloned();
    let Some(hash) = &wanted.sha256 else {
        return named.map_or(Status::Missing, Status::Ready);
    };
    let accepted = |path: &&PathBuf| wanted.accept.iter().any(|end| lower(path).ends_with(end));
    let right = |path: &&PathBuf| sha256(path).is_ok_and(|one| one == *hash);
    match files.iter().filter(accepted).find(right) {
        Some(path) => Status::Ready(path.clone()),
        None => named.map_or(Status::Missing, Status::Wrong),
    }
}

fn sha256(path: &Path) -> io::Result<String> {
    if fs::metadata(path)?.len() > LARGEST_HASHED {
        return Err(io::Error::other("too large"));
    }
    Ok(hash(&fs::read(path)?))
}

/// The SHA-256 of some data, as the catalog writes it.
pub fn hash(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::catalog::games;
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

    fn wanted(sha256: Option<&str>) -> GameFile {
        let mut file = games()[0].main_file().clone();
        (file.file, file.accept) = ("game.bin".into(), vec![".bin".into(), ".md".into()]);
        file.sha256 = sha256.map(Into::into);
        file
    }

    /// Of `abc`.
    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn a_file_with_a_hash_is_found_by_any_name() {
        let folder = Temporary::new();
        let find = |hash| find(&wanted(hash), &folder.0);
        assert_eq!(find(Some(HASH)), Status::Missing);
        fs::write(folder.0.join("game.bin"), "other").unwrap();
        assert_eq!(find(Some(HASH)), Status::Wrong(folder.0.join("game.bin")));
        // Of a kind that is not accepted.
        fs::write(folder.0.join("right.txt"), "abc").unwrap();
        assert_eq!(find(Some(HASH)), Status::Wrong(folder.0.join("game.bin")));
        fs::write(folder.0.join("Whatever (World).MD"), "abc").unwrap();
        assert_eq!(find(Some(HASH)), Status::Ready(folder.0.join("Whatever (World).MD")));
    }

    #[test]
    fn a_file_without_a_hash_is_found_by_its_name() {
        let folder = Temporary::new();
        fs::write(folder.0.join("other.bin"), "abc").unwrap();
        fs::create_dir(folder.0.join("game.bin")).unwrap();
        assert_eq!(find(&wanted(None), &folder.0), Status::Missing);
        // For a Mac, both names are the same.
        fs::remove_dir(folder.0.join("game.bin")).unwrap();
        fs::write(folder.0.join("GAME.BIN"), "abc").unwrap();
        assert_eq!(find(&wanted(None), &folder.0), Status::Ready(folder.0.join("GAME.BIN")));
    }

    #[test]
    fn without_the_folder_nothing_is_there() {
        assert_eq!(find(&wanted(None), Path::new("/nowhere/at/all")), Status::Missing);
    }
}
