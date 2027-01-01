//! What the player drops on the window: each file is known by what it has, never by its name, and what is known is
//! copied to the folder of the ROMs. The player's own file is left as it was, and nothing is overwritten.

use crate::{
    catalog::{Game, GameFile, Place, games, places},
    library::{self, Fit, Has, LARGEST_HASHED, Library, Status},
    pack::Pack,
};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};
use zip::ZipArchive;

/// What became of a dropped file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Kept(Place),
    /// It was there before.
    Already(Place),
    /// It is this arcade set, but it lacks some of its files.
    Incomplete(Place),
    /// It is this one, whose name is taken by another file.
    Taken(Place),
    /// It is the data of Sonic 1 or of Sonic 2, and it does not say which.
    Unclear,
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
    given: Sender<(Vec<PathBuf>, Option<usize>)>,
    done: Receiver<Vec<Dropped>>,
}

impl Keeper {
    pub fn new(roms: PathBuf) -> Self {
        let (given, work) = mpsc::channel::<(Vec<PathBuf>, _)>();
        let (send, done) = mpsc::channel();
        thread::spawn(move || {
            let games = games();
            let mut library = Library::new(roms);
            for (paths, game) in work {
                let dropped = paths.iter().map(|path| look(&games, &mut library, path, game)).collect();
                if send.send(dropped).is_err() {
                    break;
                }
            }
        });
        Self { given, done }
    }

    /// `game` is the one that the player says they are of, if any.
    pub fn give(&self, paths: Vec<PathBuf>, game: Option<usize>) -> bool {
        self.given.send((paths, game)).is_ok()
    }

    pub fn done(&self) -> Option<Vec<Dropped>> {
        self.done.try_recv().ok()
    }
}

fn look(games: &[Game], library: &mut Library, path: &Path, game: Option<usize>) -> Dropped {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    library.look();
    let outcome = keep(games, library, path, game).unwrap_or_else(|error| Outcome::Failed(error.to_string()));
    Dropped { name, outcome }
}

fn keep(games: &[Game], library: &Library, path: &Path, game: Option<usize>) -> io::Result<Outcome> {
    let has = Has::of(path)?;
    if has == Has::Pack(Pack::Either) {
        let is_it = |(place, file): &(Place, &GameFile)| Some(place.game) == game && file.pack.is_some();
        let Some((place, wanted)) = places(games).find(is_it) else { return Ok(Outcome::Unclear) };
        if matches!(wanted.pack, Some(Pack::SonicCd | Pack::Mania | Pack::Sonic3K)) {
            return Ok(Outcome::Unclear);
        }
        if let Status::Ready(_) = library.status(games, wanted) {
            return Ok(Outcome::Already(place));
        }
        // Its name is all that says what it is.
        let new = library.folder.join(&wanted.file);
        if fs::symlink_metadata(&new).is_ok() {
            return Ok(Outcome::Taken(place));
        }
        write(&new, |part| fs::copy(path, part).map(drop))?;
        return Ok(Outcome::Kept(place));
    }
    // A cartridge can be alone in a `.zip`, and is kept without it.
    let mut inside = None;
    let mut found = best(games, &has);
    if let (None, Has::Zip(_), Some(mut zip)) = (found, &has, library::zip(path)?)
        && let Some(data) = alone(&mut zip)?
    {
        found = best(games, &Has::of_data(&data));
        inside = Some(data);
    }
    let Some((place, fit)) = found else { return Ok(Outcome::Unknown) };
    if fit == Fit::Incomplete {
        return Ok(Outcome::Incomplete(place));
    }
    let wanted = place.of(games);
    match library.status(games, wanted) {
        Status::Ready(_) => return Ok(Outcome::Already(place)),
        // The same again. With its key inside, it is better than the one there is.
        Status::NoKey(_) if fit == Fit::NoKey => return Ok(Outcome::Already(place)),
        _ => {}
    }
    write(&free_name(&library.folder, &wanted.file), |part| match &inside {
        Some(data) => fs::write(part, data),
        None => fs::copy(path, part).map(drop),
    })?;
    Ok(Outcome::Kept(place))
}

/// The file of the catalog that it is, if it is any. Different sets share some of their files.
fn best(games: &[Game], has: &Has) -> Option<(Place, Fit)> {
    let keys = library::all_keys(games);
    let fits = places(games).map(|(place, wanted)| (place, library::fit(wanted, has, &keys)));
    fits.min_by_key(|(_, fit)| *fit as u8).filter(|(_, fit)| *fit != Fit::Not)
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
    use crate::{
        files::tests::Temporary,
        library::tests::{made_up, set, version},
        pack::tests::fourth,
    };
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    /// Two folders: what is dropped, and where it is kept.
    struct Try {
        from: Temporary,
        roms: Temporary,
        games: Vec<Game>,
    }

    impl Try {
        fn new() -> Self {
            Self { from: Temporary::new(), roms: Temporary::new(), games: made_up() }
        }

        fn file(&self, name: &str, data: &[u8]) -> PathBuf {
            let path = self.from.0.join(name);
            fs::write(&path, data).unwrap();
            path
        }

        fn set(&self, name: &str, texts: &[&str]) -> PathBuf {
            let path = self.from.0.join(name);
            set(&path, texts);
            path
        }

        fn keep_of(&self, path: &Path, game: Option<usize>) -> Outcome {
            look(&self.games, &mut Library::new(self.roms.0.clone()), path, game).outcome
        }

        fn keep(&self, path: &Path) -> Outcome {
            self.keep_of(path, None)
        }

        fn place(&self, slug: &str, id: &str, file: usize) -> Place {
            let (game, version) = version(&self.games, slug, id);
            Place { game, version, file }
        }

        fn kept(&self) -> Vec<String> {
            let names = fs::read_dir(&self.roms.0).unwrap().map(|one| one.unwrap().file_name());
            let mut names: Vec<_> = names.map(|name| name.into_string().unwrap()).collect();
            names.sort();
            names
        }
    }

    const WHOLE: [&str; 5] = ["1", "2", "3", "4", "5"];

    #[test]
    fn a_cartridge_is_known_by_what_it_has() {
        let all = Try::new();
        let (path, place) = (all.file("Whatever.smth", b"two"), all.place("sonic2", "megadrive", 0));
        assert_eq!(all.keep(&path), Outcome::Kept(place));
        assert_eq!(all.kept(), ["sonic2.bin"]);
        assert!(path.exists());
        assert_eq!(all.keep(&path), Outcome::Already(place));
        // One that is right, with another name, is enough.
        fs::rename(all.roms.0.join("sonic2.bin"), all.roms.0.join("mine.md")).unwrap();
        assert_eq!(all.keep(&path), Outcome::Already(place));
        assert_eq!(all.kept(), ["mine.md"]);
        // That both games can use.
        assert_eq!(all.keep(&all.file("x", b"hack")), Outcome::Kept(all.place("sonic1", "megadrive", 1)));
        assert_eq!(all.kept(), ["definitive.bin", "mine.md"]);
    }

    #[test]
    fn a_cartridge_can_be_alone_in_a_zip() {
        let all = Try::new();
        assert_eq!(all.keep(&all.set("two.zip", &["two", "hello"])), Outcome::Unknown);
        let path = all.from.0.join("one.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        for (name, text) in [("game.md", "two"), ("__MACOSX/._game.md", "")] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        assert_eq!(all.keep(&path), Outcome::Kept(all.place("sonic2", "megadrive", 0)));
        assert_eq!(fs::read(all.roms.0.join("sonic2.bin")).unwrap(), b"two");
    }

    #[test]
    fn another_file_with_the_name_is_not_overwritten() {
        let all = Try::new();
        for name in ["sonic2.bin", "sf2.zip"] {
            fs::write(all.roms.0.join(name), "another").unwrap();
        }
        assert_eq!(all.keep(&all.file("x", b"two")), Outcome::Kept(all.place("sonic2", "megadrive", 0)));
        assert_eq!(all.keep(&all.set("x.zip", &WHOLE)), Outcome::Kept(all.place("sf2", "world-warrior", 0)));
        assert_eq!(all.kept(), ["sf2 (2).zip", "sf2.zip", "sonic2 (2).bin", "sonic2.bin"]);
        assert_eq!(fs::read(all.roms.0.join("sonic2.bin")).unwrap(), b"another");
    }

    #[test]
    fn a_set_is_known_by_its_files() {
        let all = Try::new();
        let place = all.place("sf2", "world-warrior", 0);
        let path = all.set("Street Fighter.zip", &[&WHOLE[..], &["hello"]].concat());
        assert_eq!(all.keep(&path), Outcome::Kept(place));
        assert_eq!(all.kept(), ["sf2.zip"]);
        assert_eq!(all.keep(&path), Outcome::Already(place));
        // The other one shares a file with it.
        let other = all.set("sf2.zip", &["5", "6", "7", "8"]);
        assert_eq!(all.keep(&other), Outcome::Kept(all.place("sf2", "champion-edition", 0)));
        assert_eq!(all.kept(), ["sf2.zip", "sf2ce.zip"]);
    }

    #[test]
    fn a_set_without_its_key_is_kept_and_so_is_the_key() {
        let all = Try::new();
        let [place, key] = [0, 1].map(|file| all.place("ssf2", "arcade", file));
        let path = all.set("x.zip", &["a", "b", "c", "d"]);
        assert_eq!(all.keep(&path), Outcome::Kept(place));
        assert_eq!(all.keep(&path), Outcome::Already(place));
        assert_eq!(all.keep(&all.file("any", b"key")), Outcome::Kept(key));
        assert_eq!(all.kept(), ["ssf2.key", "ssf2.zip"]);
        assert_eq!(all.keep(&all.set("y.zip", &["a", "b", "c", "d", "key"])), Outcome::Already(place));
    }

    #[test]
    fn the_data_of_the_engine_is_known_by_its_inside() {
        let all = Try::new();
        let path = all.file("Data.rsdk", &fourth("Sonic 2", true));
        assert_eq!(all.keep(&path), Outcome::Kept(all.place("sonic2", "rsdk", 0)));
        assert_eq!(all.kept(), ["Sonic2.rsdk"]);
        // One that does not say which it is needs the player to.
        let path = all.file("Data.rsdk", &fourth("", false));
        let place = all.place("sonic1", "rsdk", 0);
        assert_eq!(all.keep(&path), Outcome::Unclear);
        for slug in ["soniccd", "sf2"] {
            let game = all.games.iter().position(|game| game.slug == slug);
            assert_eq!(all.keep_of(&path, game), Outcome::Unclear);
        }
        fs::write(all.roms.0.join("Sonic1.rsdk"), "another").unwrap();
        assert_eq!(all.keep_of(&path, Some(place.game)), Outcome::Taken(place));
        fs::remove_file(all.roms.0.join("Sonic1.rsdk")).unwrap();
        assert_eq!(all.keep_of(&path, Some(place.game)), Outcome::Kept(place));
        assert_eq!(all.keep_of(&path, Some(place.game)), Outcome::Already(place));
        assert_eq!(all.kept(), ["Sonic1.rsdk", "Sonic2.rsdk"]);
    }

    #[test]
    fn what_lacks_something_or_is_not_known_is_not_kept() {
        let all = Try::new();
        let place = all.place("sf2", "world-warrior", 0);
        assert_eq!(all.keep(&all.set("sf2.zip", &WHOLE[1..])), Outcome::Incomplete(place));
        assert_eq!(all.keep(&all.set("sf2.zip", &WHOLE[3..])), Outcome::Unknown);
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
        assert!(keeper.give(vec!["/nowhere/a".into(), "/nowhere/b".into()], None));
        let dropped = keeper.done.recv().unwrap();
        assert_eq!(dropped.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }
}
