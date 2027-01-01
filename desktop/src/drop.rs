//! What the player drops on the window: each file is known by what it has, never by its name, and what is known is
//! copied to the folder of the ROMs. The player's own file is left as it was, and nothing is overwritten.

use crate::{
    catalog::{Game, GameFile, games},
    files::{self, LARGEST_HASHED, Status},
};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};
use zip::ZipArchive;

/// A file of a game: their places in the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub game: usize,
    pub file: usize,
}

/// What became of a dropped file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Kept(Place),
    /// It was there before.
    Already(Place),
    /// It is this arcade set, but it lacks some of its files.
    Incomplete(Place),
    /// It is this set, whose name is taken by another file.
    Taken(Place),
    Unknown,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    pub name: String,
    pub outcome: Outcome,
}

/// Looks at the files in a thread of its own, in order, so that the picture does not stop.
pub struct Keeper {
    given: Sender<Vec<PathBuf>>,
    done: Receiver<Vec<Dropped>>,
}

impl Keeper {
    pub fn new(roms: PathBuf) -> Self {
        let (given, work) = mpsc::channel::<Vec<PathBuf>>();
        let (send, done) = mpsc::channel();
        thread::spawn(move || {
            let games = games();
            for paths in work {
                let dropped = paths.iter().map(|path| look(&games, &roms, path)).collect();
                if send.send(dropped).is_err() {
                    break;
                }
            }
        });
        Self { given, done }
    }

    pub fn give(&self, paths: Vec<PathBuf>) -> bool {
        self.given.send(paths).is_ok()
    }

    pub fn done(&self) -> Option<Vec<Dropped>> {
        self.done.try_recv().ok()
    }
}

fn look(games: &[Game], roms: &Path, path: &Path) -> Dropped {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    let outcome = keep(games, roms, path).unwrap_or_else(|error| Outcome::Failed(error.to_string()));
    Dropped { name, outcome }
}

/// What a file is.
enum Known {
    /// A cartridge, and its data.
    Cartridge(Place, Vec<u8>),
    Set(Place),
    Incomplete(Place),
    Nothing,
}

fn keep(games: &[Game], roms: &Path, path: &Path) -> io::Result<Outcome> {
    let wanted = |place: Place| &games[place.game].files[place.file];
    Ok(match know(games, path)? {
        Known::Nothing => Outcome::Unknown,
        Known::Incomplete(place) => Outcome::Incomplete(place),
        Known::Cartridge(place, data) => {
            let wanted = wanted(place);
            if let Status::Ready(_) = files::find(wanted, roms) {
                return Ok(Outcome::Already(place));
            }
            write(&free_name(roms, &wanted.file), |part| fs::write(part, &data))?;
            Outcome::Kept(place)
        }
        Known::Set(place) => {
            let wanted = wanted(place);
            // The name is what counts for a set, so it cannot have another one.
            if let Status::Ready(there) = files::find(wanted, roms) {
                let same = zip(&there)?.is_some_and(|mut zip| lacks(wanted, &contents(&mut zip)) == 0);
                return Ok(if same { Outcome::Already(place) } else { Outcome::Taken(place) });
            }
            let new = roms.join(&wanted.file);
            if fs::symlink_metadata(&new).is_ok() {
                return Ok(Outcome::Taken(place));
            }
            write(&new, |part| fs::copy(path, part).map(drop))?;
            Outcome::Kept(place)
        }
    })
}

/// Writes a file under another name first: a copy that stops halfway is not taken for the whole thing.
fn write(new: &Path, fill: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let mut part = new.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let done = fill(&part).and_then(|()| fs::rename(&part, new));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

/// `game.bin`, or `game (2).bin` if there is something with that name.
fn free_name(roms: &Path, name: &str) -> PathBuf {
    let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
    let names = (2..).map(|count| format!("{stem} ({count}).{end}"));
    let mut paths = std::iter::once(name.to_owned()).chain(names).map(|name| roms.join(name));
    paths.find(|path| fs::symlink_metadata(path).is_err()).expect("there is always another number")
}

fn know(games: &[Game], path: &Path) -> io::Result<Known> {
    if fs::metadata(path)?.is_dir() {
        return Ok(Known::Nothing);
    }
    if let Some(mut zip) = zip(path)? {
        let contents = contents(&mut zip);
        if let Some(set) = set(games, &contents) {
            return Ok(set);
        }
        return Ok(alone(&mut zip)?.map_or(Known::Nothing, |data| cartridge(games, data)));
    }
    if fs::metadata(path)?.len() > LARGEST_HASHED {
        return Ok(Known::Nothing);
    }
    Ok(cartridge(games, fs::read(path)?))
}

fn places(games: &[Game]) -> impl Iterator<Item = (Place, &GameFile)> {
    games
        .iter()
        .enumerate()
        .flat_map(|(game, one)| one.files.iter().enumerate().map(move |(file, wanted)| (Place { game, file }, wanted)))
}

fn cartridge(games: &[Game], data: Vec<u8>) -> Known {
    let hash = files::hash(&data);
    match places(games).find(|(_, wanted)| wanted.sha256.as_ref() == Some(&hash)) {
        Some((place, _)) => Known::Cartridge(place, data),
        None => Known::Nothing,
    }
}

/// The arcade set that has those files, whole or most of it: different sets share some.
fn set(games: &[Game], contents: &HashSet<String>) -> Option<Known> {
    let sets = places(games).filter(|(_, wanted)| !wanted.crc32.is_empty());
    let (place, wanted, lacks) =
        sets.map(|(place, wanted)| (place, wanted, lacks(wanted, contents))).min_by_key(|(_, _, lacks)| *lacks)?;
    match lacks {
        0 => Some(Known::Set(place)),
        _ if lacks * 2 < wanted.crc32.len() => Some(Known::Incomplete(place)),
        _ => None,
    }
}

/// How many files of a set are not there.
fn lacks(wanted: &GameFile, contents: &HashSet<String>) -> usize {
    wanted.crc32.iter().filter(|one| !contents.contains(*one)).count()
}

/// `None` if it is not a `.zip`.
fn zip(path: &Path) -> io::Result<Option<ZipArchive<File>>> {
    let mut start = [0; 2];
    let is_one = File::open(path)?.read_exact(&mut start).is_ok() && start == *b"PK";
    if !is_one {
        return Ok(None);
    }
    ZipArchive::new(File::open(path)?).map(Some).map_err(io::Error::other)
}

/// The CRC-32 of each file in it, that the `.zip` itself says.
fn contents(zip: &mut ZipArchive<File>) -> HashSet<String> {
    (0..zip.len()).filter_map(|i| zip.by_index_raw(i).ok().map(|one| format!("{:08x}", one.crc32()))).collect()
}

/// The only file in it, if it can be a cartridge.
fn alone(zip: &mut ZipArchive<File>) -> io::Result<Option<Vec<u8>>> {
    let mut found = Vec::new();
    for i in 0..zip.len() {
        let one = zip.by_index_raw(i).map_err(io::Error::other)?;
        // macOS adds a folder of its own.
        if !one.is_dir() && !one.name().is_ok_and(|name| name.starts_with("__MACOSX/")) {
            found.push((i, one.size()));
        }
    }
    let [(i, size)] = found[..] else { return Ok(None) };
    if size > LARGEST_HASHED {
        return Ok(None);
    }
    let mut data = Vec::new();
    // What it says of its size may not be true.
    zip.by_index(i).map_err(io::Error::other)?.take(LARGEST_HASHED + 1).read_to_end(&mut data)?;
    Ok((data.len() as u64 <= LARGEST_HASHED).then_some(data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::Temporary;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    const CARTRIDGE: Place = Place { game: 0, file: 0 };
    const SET: Place = Place { game: 1, file: 0 };
    const OTHER_SET: Place = Place { game: 1, file: 1 };
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// Two folders: what is dropped, and where it is kept.
    struct Try {
        from: Temporary,
        roms: Temporary,
        games: Vec<Game>,
    }

    impl Try {
        /// The cartridge is `abc`. The sets are `1` to `5` and `5` to `8`.
        fn new() -> Self {
            let mut games = games();
            let crcs = |texts: &[&str]| texts.iter().map(|text| crc(text)).collect();
            games[0].files[0].sha256 = Some(ABC.into());
            games[1].files[0].crc32 = crcs(&["1", "2", "3", "4", "5"]);
            games[1].files[1].crc32 = crcs(&["5", "6", "7", "8"]);
            Self { from: Temporary::new(), roms: Temporary::new(), games }
        }

        fn file(&self, name: &str, data: &[u8]) -> PathBuf {
            let path = self.from.0.join(name);
            fs::write(&path, data).unwrap();
            path
        }

        fn zip(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
            let path = self.from.0.join(name);
            let mut zip = ZipWriter::new(File::create(&path).unwrap());
            for (name, text) in files {
                zip.start_file(*name, SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            path
        }

        fn keep(&self, path: &Path) -> Outcome {
            look(&self.games, &self.roms.0, path).outcome
        }

        fn kept(&self) -> Vec<String> {
            let names = fs::read_dir(&self.roms.0).unwrap().map(|one| one.unwrap().file_name());
            let mut names: Vec<_> = names.map(|name| name.into_string().unwrap()).collect();
            names.sort();
            names
        }
    }

    fn crc(text: &str) -> String {
        let folder = Temporary::new();
        let path = folder.0.join("one.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        zip.start_file("one", SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
        zip.finish().unwrap();
        contents(&mut super::zip(&path).unwrap().unwrap()).into_iter().next().unwrap()
    }

    const WHOLE: [(&str, &str); 5] = [("a", "1"), ("b", "2"), ("c", "3"), ("d", "4"), ("e", "5")];

    #[test]
    fn a_cartridge_is_known_by_what_it_has() {
        let all = Try::new();
        let path = all.file("Whatever.smth", b"abc");
        assert_eq!(all.keep(&path), Outcome::Kept(CARTRIDGE));
        assert_eq!(all.kept(), ["sonic2.bin"]);
        assert!(path.exists());
        assert_eq!(all.keep(&path), Outcome::Already(CARTRIDGE));
        // One that is right, with another name, is enough.
        fs::rename(all.roms.0.join("sonic2.bin"), all.roms.0.join("mine.md")).unwrap();
        assert_eq!(all.keep(&path), Outcome::Already(CARTRIDGE));
        assert_eq!(all.kept(), ["mine.md"]);
    }

    #[test]
    fn a_cartridge_can_be_alone_in_a_zip() {
        let all = Try::new();
        let two = all.zip("two.zip", &[("game.md", "abc"), ("read me.txt", "hello")]);
        assert_eq!(all.keep(&two), Outcome::Unknown);
        let one = all.zip("one.zip", &[("game.md", "abc"), ("__MACOSX/._game.md", "")]);
        assert_eq!(all.keep(&one), Outcome::Kept(CARTRIDGE));
        assert_eq!(fs::read(all.roms.0.join("sonic2.bin")).unwrap(), b"abc");
    }

    #[test]
    fn another_file_with_the_name_is_not_overwritten() {
        let all = Try::new();
        fs::write(all.roms.0.join("sonic2.bin"), "another").unwrap();
        assert_eq!(all.keep(&all.file("x", b"abc")), Outcome::Kept(CARTRIDGE));
        assert_eq!(all.kept(), ["sonic2 (2).bin", "sonic2.bin"]);
        assert_eq!(fs::read(all.roms.0.join("sonic2.bin")).unwrap(), b"another");
        // The name of a set is what counts.
        fs::write(all.roms.0.join("sf2.zip"), "another").unwrap();
        assert_eq!(all.keep(&all.zip("x.zip", &WHOLE)), Outcome::Taken(SET));
        assert_eq!(fs::read(all.roms.0.join("sf2.zip")).unwrap(), b"another");
    }

    #[test]
    fn a_set_is_known_by_its_files() {
        let all = Try::new();
        // With more things, and other names.
        let more = [&WHOLE[..], &[("readme", "hello")]].concat();
        let path = all.zip("Street Fighter.zip", &more);
        assert_eq!(all.keep(&path), Outcome::Kept(SET));
        assert_eq!(all.kept(), ["sf2.zip"]);
        assert_eq!(all.keep(&path), Outcome::Already(SET));
        // The other one shares a file with it.
        let other = all.zip("sf2.zip", &[("a", "5"), ("b", "6"), ("c", "7"), ("d", "8")]);
        assert_eq!(all.keep(&other), Outcome::Kept(OTHER_SET));
        assert_eq!(all.kept(), ["sf2.zip", "sf2ce.zip"]);
    }

    #[test]
    fn what_lacks_something_or_is_not_known_is_not_kept() {
        let all = Try::new();
        assert_eq!(all.keep(&all.zip("sf2.zip", &WHOLE[1..])), Outcome::Incomplete(SET));
        assert_eq!(all.keep(&all.zip("sf2.zip", &WHOLE[3..])), Outcome::Unknown);
        assert_eq!(all.keep(&all.file("sonic2.bin", b"other")), Outcome::Unknown);
        assert_eq!(all.keep(&all.file("empty", b"")), Outcome::Unknown);
        assert_eq!(all.keep(&all.from.0), Outcome::Unknown);
        assert!(matches!(all.keep(&all.file("broken.zip", b"PK and no more")), Outcome::Failed(_)));
        assert!(matches!(all.keep(Path::new("/nowhere/at all")), Outcome::Failed(_)));
        assert!(all.kept().is_empty());
    }

    #[test]
    fn a_copy_that_fails_leaves_nothing() {
        let all = Try::new();
        let fail = |part: &Path| fs::write(part, "half").and(Err(io::Error::other("full")));
        assert!(write(&all.roms.0.join("x"), fail).is_err());
        assert!(all.kept().is_empty());
    }

    #[test]
    fn the_keeper_answers_in_order() {
        let roms = Temporary::new();
        let keeper = Keeper::new(roms.0.clone());
        assert!(keeper.give(vec!["/nowhere/a".into(), "/nowhere/b".into()]));
        let dropped = keeper.done.recv().unwrap();
        assert_eq!(dropped.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }
}
