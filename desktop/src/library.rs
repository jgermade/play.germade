//! Which of the player's files are in the folder of the ROMs. Each is known by what it has, and its name does not matter.

use crate::{
    catalog::{Game, GameFile, Place, Version, places},
    pack::{self, Pack},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};
use zip::ZipArchive;

/// No cartridge is larger. What is larger is not read whole only to know that it is another thing.
pub const LARGEST_HASHED: u64 = 16 << 20;

/// What tells one file from another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Has {
    /// The CRC-32 of each file in a `.zip`, that it says itself.
    Zip(HashSet<String>),
    Pack(Pack),
    /// Anything else that is not too large.
    Data {
        sha256: String,
        crc32: String,
    },
    Other,
}

impl Has {
    pub fn of(path: &Path) -> io::Result<Self> {
        let about = fs::metadata(path)?;
        if !about.is_file() {
            return Ok(Self::Other);
        }
        if let Some(mut zip) = zip(path)? {
            let count = zip.len();
            let crc = |i| zip.by_index_raw(i).ok().map(|one| format!("{:08x}", one.crc32()));
            return Ok(Self::Zip((0..count).filter_map(crc).collect()));
        }
        if let Some(pack) = pack::of(path)? {
            return Ok(Self::Pack(pack));
        }
        if about.len() > LARGEST_HASHED {
            return Ok(Self::Other);
        }
        Ok(Self::of_data(&fs::read(path)?))
    }

    pub fn of_data(data: &[u8]) -> Self {
        if pack::is_sonic_3k(data) {
            return Self::Pack(Pack::Sonic3K);
        }
        let sha256 = Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect();
        Self::Data { sha256, crc32: format!("{:08x}", crc32(data)) }
    }
}

/// `None` if it is not a `.zip`.
pub fn zip(path: &Path) -> io::Result<Option<ZipArchive<File>>> {
    let mut start = [0; 2];
    let is_one = File::open(path)?.read_exact(&mut start).is_ok() && start == *b"PK";
    if !is_one {
        return Ok(None);
    }
    ZipArchive::new(File::open(path)?).map(Some).map_err(io::Error::other)
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| if crc & 1 == 1 { crc >> 1 ^ 0xedb8_8320 } else { crc >> 1 })
    })
}

/// How a file is for what is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Right,
    /// It is the arcade set, but its key is not in it.
    NoKey,
    /// It is the set, without some of its files.
    Incomplete,
    Not,
}

/// `keys` are all those that are known, to tell a key from any other file that a set lacks.
pub fn fit(wanted: &GameFile, has: &Has, keys: &HashSet<&str>) -> Fit {
    let right = match has {
        Has::Pack(pack) => wanted.pack == Some(*pack),
        Has::Data { sha256, crc32 } => wanted.sha256.as_ref() == Some(sha256) || wanted.keys.contains(crc32),
        Has::Zip(inside) => {
            let fits = wanted.sets.iter().map(|set| {
                let lacks: Vec<_> = set.iter().filter(|crc| !inside.contains(*crc)).collect();
                match lacks.len() {
                    0 => Fit::Right,
                    _ if lacks.iter().all(|crc| keys.contains(crc.as_str())) => Fit::NoKey,
                    count if count * 2 < set.len() => Fit::Incomplete,
                    _ => Fit::Not,
                }
            });
            return fits.min_by_key(|fit| *fit as u8).unwrap_or(Fit::Not);
        }
        Has::Other => false,
    };
    if right { Fit::Right } else { Fit::Not }
}

/// The CRC-32 of all the keys of the catalog.
pub fn all_keys(games: &[Game]) -> HashSet<&str> {
    places(games).flat_map(|(_, file)| &file.keys).map(String::as_str).collect()
}

/// Whether a file that is wanted is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Ready(PathBuf),
    /// This set is right, but for its key.
    NoKey(PathBuf),
    /// This one has the name, or almost all of the set, but it is not right.
    Wrong(PathBuf),
    Missing,
}

/// The folder of the ROMs, as it was the last time that it was looked at.
#[derive(Debug)]
pub struct Library {
    pub folder: PathBuf,
    files: BTreeMap<PathBuf, (u64, Option<SystemTime>, Has)>,
}

impl Library {
    pub fn new(folder: PathBuf) -> Self {
        let mut library = Self { folder, files: BTreeMap::new() };
        library.look();
        library
    }

    /// Only the files that changed are read again.
    pub fn look(&mut self) {
        let mut before = std::mem::take(&mut self.files);
        for path in fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
            let Ok(about) = fs::metadata(&path) else { continue };
            // A copy that is being made.
            if !about.is_file() || path.extension().is_some_and(|end| end == "part") {
                continue;
            }
            let (size, when) = (about.len(), about.modified().ok());
            let has = match before.remove(&path) {
                Some((old_size, old_when, has)) if (old_size, old_when) == (size, when) => has,
                _ => Has::of(&path).unwrap_or(Has::Other),
            };
            self.files.insert(path, (size, when, has));
        }
    }

    pub fn status(&self, games: &[Game], wanted: &GameFile) -> Status {
        let keys = all_keys(games);
        let fits: Vec<_> = self.files.iter().map(|(path, (_, _, has))| (path, fit(wanted, has, &keys))).collect();
        let first = |wanted| fits.iter().find(|(_, fit)| *fit == wanted).map(|(path, _)| (*path).clone());
        if let Some(path) = first(Fit::Right) {
            return Status::Ready(path);
        }
        if let Some(path) = first(Fit::NoKey) {
            // Any that is apart is seen by the program, and it only takes the right one.
            let there = self.has_key(wanted, &path);
            return if there { Status::Ready(path) } else { Status::NoKey(path) };
        }
        let named = self.files.iter().find(|(path, _)| {
            path.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(&wanted.file))
        });
        match named {
            // The player says which one it is, as it does not say it itself.
            Some((path, (_, _, Has::Pack(Pack::Either)))) if wanted.pack.is_some() => Status::Ready(path.clone()),
            Some((path, _)) => Status::Wrong(path.clone()),
            None => first(Fit::Incomplete).map_or(Status::Missing, Status::Wrong),
        }
    }

    /// Whether what a set lacks is apart, in the folder.
    fn has_key(&self, wanted: &GameFile, path: &Path) -> bool {
        let Some((_, _, Has::Zip(inside))) = self.files.get(path) else { return false };
        // fightnow reads those with this end.
        let apart = |crc: &String| {
            self.files.iter().any(|(path, (_, _, has))| {
                path.extension().is_some_and(|end| end == "key")
                    && matches!(has, Has::Data { crc32, .. } if crc32 == crc)
            })
        };
        wanted.sets.iter().any(|set| set.iter().all(|crc| inside.contains(crc) || apart(crc)))
    }

    /// The files that a version has, each in its place.
    pub fn found(&self, games: &[Game], version: &Version) -> Vec<Option<PathBuf>> {
        let found = |file| match self.status(games, file) {
            Status::Ready(path) => Some(path),
            _ => None,
        };
        version.files.iter().map(found).collect()
    }

    /// Whether everything that a version cannot do without is there.
    pub fn is_installed(&self, games: &[Game], version: &Version) -> bool {
        version.files.iter().zip(self.found(games, version)).all(|(file, found)| file.optional || found.is_some())
    }

    /// What goes if a version is taken away: its files, all the copies, but for those that another one that is installed uses.
    pub fn only_of(&self, games: &[Game], (game, version): (usize, usize)) -> Vec<PathBuf> {
        let used = |path: &PathBuf, ours: bool| {
            let has = &self.files[path].2;
            let keys = all_keys(games);
            places(games).any(|(Place { game: g, version: v, .. }, file)| {
                let one = &games[g].versions[v];
                ((g, v) == (game, version)) == ours
                    && (ours || self.is_installed(games, one))
                    && (matches!(fit(file, has, &keys), Fit::Right | Fit::NoKey)
                        || self.status(games, file) == Status::Ready(path.clone()))
            })
        };
        self.files.keys().filter(|path| used(path, true) && !used(path, false)).cloned().collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        catalog::games,
        files::tests::Temporary,
        pack::tests::{fourth, third},
    };
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    /// The games, with others in the place of the real files. Sonic 1's cartridge is `one` and Sonic 2's is `two`; `hack` is the one that both can
    /// use. The sets of Street Fighter II are `1` to `5` and `5` to `8`. That of Super Street Fighter II is `a` to `e`, or `a` to `d` and the key `key`.
    pub fn made_up() -> Vec<Game> {
        let mut games = games();
        let sha = |text: &str| match Has::of_data(text.as_bytes()) {
            Has::Data { sha256, .. } => Some(sha256),
            _ => None,
        };
        let crcs = |texts: &[&str]| texts.iter().map(|text| crc(text)).collect::<Vec<_>>();
        for file in games.iter_mut().flat_map(|game| &mut game.versions).flat_map(|version| &mut version.files) {
            match file.file.as_str() {
                "sonic1.bin" => file.sha256 = sha("one"),
                "sonic2.bin" => file.sha256 = sha("two"),
                "definitive.bin" => file.sha256 = sha("hack"),
                "sf2.zip" => file.sets = vec![crcs(&["1", "2", "3", "4", "5"])],
                "sf2ce.zip" => file.sets = vec![crcs(&["5", "6", "7", "8"])],
                "ssf2.zip" => file.sets = vec![crcs(&["a", "b", "c", "d", "e"]), crcs(&["a", "b", "c", "d", "key"])],
                "ssf2.key" => file.keys = crcs(&["key"]),
                _ => {}
            }
        }
        games
    }

    fn crc(text: &str) -> String {
        format!("{:08x}", crc32(text.as_bytes()))
    }

    /// A `.zip` with a file for each text.
    pub fn set(path: &Path, texts: &[&str]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (i, text) in texts.iter().enumerate() {
            zip.start_file(i.to_string(), SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    /// A version by its game's name, and its own.
    pub fn version(games: &[Game], slug: &str, id: &str) -> (usize, usize) {
        let game = games.iter().position(|game| game.slug == slug).unwrap();
        (game, games[game].versions.iter().position(|version| version.id == id).unwrap())
    }

    fn installed(folder: &Temporary) -> Vec<String> {
        let (games, library) = (made_up(), Library::new(folder.0.clone()));
        let all = games.iter().flat_map(|game| game.versions.iter().map(move |version| (game, version)));
        let there = all.filter(|(_, version)| library.is_installed(&games, version));
        there.map(|(game, version)| format!("{} {}", game.slug, version.id)).collect()
    }

    #[test]
    fn the_crc_is_that_of_the_zips() {
        assert_eq!(crc("123456789"), "cbf43926");
        let folder = Temporary::new();
        let path = folder.0.join("x");
        set(&path, &["123456789"]);
        assert_eq!(Has::of(&path).unwrap(), Has::Zip(HashSet::from(["cbf43926".into()])));
    }

    #[test]
    fn what_is_installed_is_known_by_what_the_files_have() {
        let folder = Temporary::new();
        let file = |name: &str, data: &[u8]| fs::write(folder.0.join(name), data).unwrap();
        assert!(installed(&folder).is_empty());
        file("sonic1.bin", b"another");
        file("sf2.zip", b"");
        fs::create_dir(folder.0.join("sonic2.bin")).unwrap();
        assert!(installed(&folder).is_empty());
        file("Whatever (World).smth", b"two");
        file("one.rsdk", &fourth("Sonic 1", true));
        file("other.rsdk", &third());
        set(&folder.0.join("x.zip"), &["5", "6", "7", "8", "more"]);
        assert_eq!(installed(&folder), ["sonic1 rsdk", "sonic2 megadrive", "soniccd rsdk", "sf2 champion-edition"]);
    }

    #[test]
    fn a_pack_that_does_not_say_whose_it_is_goes_by_its_name() {
        let folder = Temporary::new();
        fs::write(folder.0.join("Data.rsdk"), fourth("", false)).unwrap();
        assert!(installed(&folder).is_empty());
        fs::rename(folder.0.join("Data.rsdk"), folder.0.join("SONIC2.rsdk")).unwrap();
        assert_eq!(installed(&folder), ["sonic2 rsdk"]);
        fs::write(folder.0.join("SONIC2.rsdk"), third()).unwrap();
        assert_eq!(installed(&folder), ["soniccd rsdk"]);
    }

    #[test]
    fn the_key_of_a_set_can_be_in_it_or_apart() {
        let folder = Temporary::new();
        let (path, games) = (folder.0.join("ssf2.zip"), made_up());
        let (game, version) = version(&games, "ssf2", "arcade");
        let status = || Library::new(folder.0.clone()).status(&games, &games[game].versions[version].files[0]);
        for whole in [["a", "b", "c", "d", "e"], ["a", "b", "c", "d", "key"]] {
            set(&path, &whole);
            assert_eq!(status(), Status::Ready(path.clone()));
        }
        set(&path, &["a", "b", "c", "d"]);
        assert_eq!(status(), Status::NoKey(path.clone()));
        fs::write(folder.0.join("any.key"), "other").unwrap();
        assert_eq!(status(), Status::NoKey(path.clone()));
        fs::write(folder.0.join("any.key"), "key").unwrap();
        assert_eq!(status(), Status::Ready(path.clone()));
        // Without more things than the key.
        set(&path, &["a", "b", "c"]);
        assert_eq!(status(), Status::Wrong(path));
    }

    #[test]
    fn a_file_that_changes_is_read_again() {
        let folder = Temporary::new();
        let (games, path) = (made_up(), folder.0.join("x"));
        let (game, version) = version(&games, "sonic1", "megadrive");
        let mut library = Library::new(folder.0.clone());
        for (text, there) in [("one", true), ("other", false), ("one", true)] {
            fs::write(&path, text).unwrap();
            library.look();
            assert_eq!(library.is_installed(&games, &games[game].versions[version]), there);
        }
    }

    #[test]
    fn what_another_game_uses_does_not_go() {
        let folder = Temporary::new();
        let games = made_up();
        let [one, two] = ["sonic1", "sonic2"].map(|slug| version(&games, slug, "megadrive"));
        let path = |name: &str| folder.0.join(name);
        for (name, text) in [("a", "one"), ("b", "one"), ("c", "two"), ("hack", "hack"), ("mine.txt", "mine")] {
            fs::write(path(name), text).unwrap();
        }
        let library = Library::new(folder.0.clone());
        assert_eq!(library.only_of(&games, one), [path("a"), path("b")]);
        assert_eq!(library.only_of(&games, two), [path("c")]);
        // With the other one gone, nobody else uses it.
        fs::remove_file(path("c")).unwrap();
        assert_eq!(Library::new(folder.0.clone()).only_of(&games, one), [path("a"), path("b"), path("hack")]);
    }
}
