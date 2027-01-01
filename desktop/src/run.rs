//! Starts a game's program, and waits for it. Each game is a process of its own: if it breaks, the launcher stays.

use crate::{
    catalog::{Language, Run, Version},
    files::Folders,
};
use std::{
    fs::{self, File},
    io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

/// What a game has to end by itself when it is asked to, before it is killed.
const PATIENCE: Duration = Duration::from_secs(3);

/// How to start a version of a game, with everything it needs in its place. `found` has its files, each in the place of the catalog's.
pub fn command(
    slug: &str,
    version: &Version,
    found: &[Option<PathBuf>],
    folders: &Folders,
    programs: &Path,
    screen: Option<(u32, u32)>,
    language: Language,
) -> io::Result<Command> {
    let home = folders.engine(&version.engine);
    match &version.run {
        Run::RsdkAir { game, files, .. } => {
            // It looks for the files in a folder of its own, by its own names.
            let data = home.join(slug);
            fs::create_dir_all(data.join("roms"))?;
            for (wanted, file) in version.files.iter().zip(found) {
                if let Some(name) = files.get(&wanted.file) {
                    link(file.as_deref(), &data.join("roms").join(name))?;
                }
            }
            let mut command = program(programs, "rsdk-air")?;
            command.args(["--game", game, "--data-root"]).arg(&data);
            // Only the Mega Drive's games are told where to open. The others end if they are, and have it in their
            // settings: it is written before their first start, and from then on it is the player's.
            let settings = match game.as_str() {
                "sonic1md" | "sonic2md" => None,
                // It is a program of its own, whose saved games would be out of our folder. On a Mac they are.
                "s3air" => {
                    command.env("XDG_DATA_HOME", &data);
                    Some(("Sonic3AIR/settings.json", "{ \"Fullscreen\": 1 }\n"))
                }
                "mania" => Some(("Settings.ini", "[Video]\nwindowed=n\nexclusiveFS=n\n")),
                _ => Some(("settings.ini", "[Window]\nFullScreen=true\n")),
            };
            match (screen, settings) {
                (Some((width, height)), None) => {
                    command.args(["--", "--window", &format!("0,0,{width},{height},full")]);
                }
                (Some(_), Some((name, text))) => {
                    let place = if game == "s3air" { data } else { data.join("saves").join(game) };
                    first(&place.join(name), text)?;
                }
                (None, _) => {}
            }
            Ok(command)
        }
        Run::Fightnow => {
            // SDL gives it `$XDG_DATA_HOME/fightnow/fightnow`: with that its settings are ours, not those of the
            // fightnow that the player may have.
            let settings = home.join("fightnow/fightnow/settings.txt");
            // On a Mac it does not look there, and has the player's own.
            if screen.is_some() && !cfg!(target_os = "macos") {
                first(&settings, "fullscreen=1\n")?;
            }
            let mut command = program(programs, "fightnow")?;
            // The first one is the set. Its key, if it is apart, is found next to it.
            command.args(found.iter().flatten().next()).env("XDG_DATA_HOME", home);
            Ok(command)
        }
        Run::Gng => {
            let data = home.join(slug);
            if screen.is_some() {
                first(&data.join("settings.txt"), "fullscreen=1\n")?;
            }
            let mut command = program(programs, "gng")?;
            command.arg("--data").arg(data).args(["--lang", language.pick("en", "es")]);
            command.args(found.iter().flatten().next());
            Ok(command)
        }
    }
}

/// Writes a program's settings if it does not have them yet.
fn first(settings: &Path, text: &str) -> io::Result<()> {
    if settings.exists() {
        return Ok(());
    }
    fs::create_dir_all(settings.parent().unwrap_or(settings))?;
    fs::write(settings, text)
}

pub fn program(programs: &Path, name: &str) -> io::Result<Command> {
    let folder = programs.join(name);
    let path = folder.join(name);
    if !path.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} is missing", path.display())));
    }
    let mut command = Command::new(path);
    command.current_dir(folder);
    Ok(command)
}

/// `at` becomes another name of `file`, or goes if there is none. Only what this made before is replaced.
fn link(file: Option<&Path>, at: &Path) -> io::Result<()> {
    match fs::symlink_metadata(at) {
        Ok(there) if there.is_symlink() => fs::remove_file(at)?,
        Ok(_) if file.is_some() => return Err(io::Error::other(format!("{} is in the way", at.display()))),
        _ => {}
    }
    file.map_or(Ok(()), |file| std::os::unix::fs::symlink(file, at))
}

/// What the program starts is of its group: rsdk-air plays some games with another program, and downloads with others.
pub fn as_group(command: &mut Command) {
    command.process_group(0);
}

/// Sends a signal to a program and to all it started. Whether there was any of them. 0 only looks.
pub fn signal(group: u32, signal: i32) -> bool {
    // SAFETY: it only takes numbers. The group is that of a child that `as_group` made.
    unsafe { libc::killpg(group as i32, signal) == 0 }
}

/// How a game ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    Well,
    /// Why, and where what it said is.
    Badly {
        why: String,
        log: PathBuf,
    },
}

/// A game that is being played.
#[derive(Debug)]
pub struct Running {
    child: Child,
    log: PathBuf,
    pub since: Instant,
    /// When it was asked to end.
    asked: Option<Instant>,
}

impl Running {
    /// What it says goes to a file, that only has the last time.
    pub fn start(mut command: Command, log: PathBuf) -> io::Result<Self> {
        let output = File::create(&log)?;
        command.stdin(Stdio::null()).stdout(output.try_clone()?).stderr(output);
        as_group(&mut command);
        Ok(Self { child: command.spawn()?, log, since: Instant::now(), asked: None })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Asks it to end. It is the launcher that is being closed.
    pub fn stop(&mut self) {
        if self.asked.is_none() {
            self.asked = Some(Instant::now());
            signal(self.child.id(), libc::SIGTERM);
        }
    }

    /// How it ended, if it has.
    pub fn ending(&mut self) -> io::Result<Option<Ending>> {
        let waits = self.asked.map(|asked| asked.elapsed() <= PATIENCE);
        if waits == Some(false) {
            signal(self.child.id(), libc::SIGKILL);
        }
        let Some(status) = self.child.try_wait()? else { return Ok(None) };
        // rsdk-air can go before the program that it started, which may be saving the game.
        if waits == Some(true) && signal(self.child.id(), 0) {
            return Ok(None);
        }
        // Asked to end, any way of doing it is right.
        let well = status.success() || self.asked.is_some();
        Ok(Some(if well { Ending::Well } else { Ending::Badly { why: reason(status), log: self.log.clone() } }))
    }
}

fn reason(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("code {code}"),
        (None, Some(signal)) => format!("signal {signal}"),
        (None, None) => "?".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::games, files::tests::Temporary, library::tests::version};
    use std::{ffi::OsStr, os::unix::fs::PermissionsExt, thread::sleep};

    fn shell(script: &str, folder: &Temporary) -> Running {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        Running::start(command, folder.0.join("log")).unwrap()
    }

    fn wait(running: &mut Running) -> Ending {
        for _ in 0..1000 {
            if let Some(ending) = running.ending().unwrap() {
                return ending;
            }
            sleep(Duration::from_millis(10));
        }
        panic!("it does not end");
    }

    #[test]
    fn it_tells_how_a_game_ended() {
        let folder = Temporary::new();
        assert_eq!(wait(&mut shell("exit 0", &folder)), Ending::Well);
        let badly = |why: &str| Ending::Badly { why: why.into(), log: folder.0.join("log") };
        assert_eq!(wait(&mut shell("echo sorry >&2; exit 65", &folder)), badly("code 65"));
        assert_eq!(fs::read_to_string(folder.0.join("log")).unwrap(), "sorry\n");
        assert_eq!(wait(&mut shell("kill -SEGV $$", &folder)), badly("signal 11"));
    }

    #[test]
    fn a_game_is_asked_to_end_and_then_killed() {
        let folder = Temporary::new();
        let mut kind = shell("sleep 60", &folder);
        assert_eq!(kind.ending().unwrap(), None);
        kind.stop();
        assert_eq!(wait(&mut kind), Ending::Well);

        let mut stubborn = shell("trap '' TERM; echo ready; while :; do sleep 0.1; done", &folder);
        while fs::read_to_string(folder.0.join("log")).unwrap().is_empty() {
            sleep(Duration::from_millis(5));
        }
        let start = Instant::now();
        stubborn.stop();
        assert_eq!(wait(&mut stubborn), Ending::Well);
        assert!(start.elapsed() >= PATIENCE);
    }

    #[test]
    fn what_a_game_started_ends_with_it() {
        let folder = Temporary::new();
        let gone = folder.0.join("gone");
        let other = format!(
            "trap 'sleep 0.3; echo > \"{}\"; exit' TERM; echo ready; while :; do sleep 0.05; done",
            gone.display()
        );
        let mut game = shell(&format!("sh -c '{}' & wait", other.replace('\'', "'\\''")), &folder);
        while fs::read_to_string(folder.0.join("log")).unwrap().is_empty() {
            sleep(Duration::from_millis(5));
        }
        game.stop();
        assert_eq!(wait(&mut game), Ending::Well);
        assert!(gone.exists());
        assert!(!signal(game.id(), 0));
    }

    /// Programs that do nothing, in their places.
    fn setup(folder: &Temporary) -> (Folders, PathBuf, PathBuf) {
        let programs = folder.0.join("engines");
        for name in ["rsdk-air", "fightnow", "gng"] {
            fs::create_dir_all(programs.join(name)).unwrap();
            let program = programs.join(name).join(name);
            fs::write(&program, "#!/bin/sh\n").unwrap();
            fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let folders = Folders::at(folder.0.join("data")).unwrap();
        let rom = folders.roms().join("a rom.md");
        fs::write(&rom, "abc").unwrap();
        (folders, programs, rom)
    }

    fn of(slug: &str, id: &str) -> Version {
        let games = games();
        let (game, one) = version(&games, slug, id);
        games[game].versions[one].clone()
    }

    #[test]
    fn rsdk_air_gets_the_files_by_its_names() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let data = folders.root.join("hedge/sonic2");
        let start = |found: [Option<PathBuf>; 2]| {
            command(
                "sonic2",
                &of("sonic2", "megadrive"),
                &found,
                &folders,
                &programs,
                Some((1920, 1080)),
                Language::English,
            )
            .unwrap()
        };
        // The second time the links are there already.
        for _ in 0..2 {
            let command = start([Some(rom.clone()), Some(rom.clone())]);
            let expected =
                ["--game", "sonic2md", "--data-root", data.to_str().unwrap(), "--", "--window", "0,0,1920,1080,full"];
            assert!(command.get_args().eq(expected.map(OsStr::new)));
            for name in ["Sonic2.md", "SonicDefinitive.md"] {
                assert_eq!(fs::read_to_string(data.join("roms").join(name)).unwrap(), "abc");
            }
        }
        // What is not there any more goes.
        start([Some(rom.clone()), None]);
        assert!(fs::symlink_metadata(data.join("roms/SonicDefinitive.md")).is_err());
        assert!(data.join("roms/Sonic2.md").exists());
    }

    #[test]
    fn each_engine_has_its_own_folder() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        for (slug, game, link) in [
            ("sonic1", "sonic1", "rsdkv4/sonic1/roms/Sonic1.rsdk"),
            ("soniccd", "soniccd", "rsdkv3/soniccd/roms/SonicCD.rsdk"),
            ("sonicmania", "mania", "rsdkv5/sonicmania/roms/SonicMania.rsdk"),
        ] {
            let command =
                command(slug, &of(slug, "rsdk"), &[Some(rom.clone())], &folders, &programs, None, Language::English)
                    .unwrap();
            assert_eq!(command.get_args().nth(1), Some(OsStr::new(game)));
            assert_eq!(fs::read_link(folders.root.join(link)).unwrap(), rom);
        }
    }

    /// The engines of these end if they are told where to open: with `--window`, none of them could be played.
    #[test]
    fn the_games_of_rsdk_start_in_full_screen_by_their_settings() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        for (slug, settings, text) in [
            ("sonic1", "rsdkv4/sonic1/saves/sonic1/settings.ini", "FullScreen=true"),
            ("sonic2", "rsdkv4/sonic2/saves/sonic2/settings.ini", "FullScreen=true"),
            ("soniccd", "rsdkv3/soniccd/saves/soniccd/settings.ini", "FullScreen=true"),
            ("sonicmania", "rsdkv5/sonicmania/saves/mania/Settings.ini", "windowed=n"),
        ] {
            let (version, settings) = (of(slug, "rsdk"), folders.root.join(settings));
            let start = |screen| {
                command(slug, &version, &[Some(rom.clone())], &folders, &programs, screen, Language::English).unwrap()
            };
            start(None);
            assert!(!settings.exists());
            let command = start(Some((1280, 720)));
            assert!(!command.get_args().any(|one| one == "--"));
            assert!(fs::read_to_string(&settings).unwrap().contains(text));
            // What the player chose later stays.
            fs::write(&settings, "mine").unwrap();
            start(Some((1280, 720)));
            assert_eq!(fs::read_to_string(&settings).unwrap(), "mine");
        }
    }

    #[test]
    fn sonic_3_air_keeps_its_things_in_our_folder() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let data = folders.root.join("sonic3air/sonic3air");
        let found = [Some(rom.clone())];
        let command = command(
            "sonic3air",
            &of("sonic3air", "air"),
            &found,
            &folders,
            &programs,
            Some((1280, 720)),
            Language::English,
        )
        .unwrap();
        assert!(command.get_args().eq(["--game", "s3air", "--data-root", data.to_str().unwrap()].map(OsStr::new)));
        assert!(command.get_envs().eq([(OsStr::new("XDG_DATA_HOME"), Some(data.as_os_str()))]));
        assert_eq!(fs::read_link(data.join("roms/Sonic3K.md")).unwrap(), rom);
        assert!(fs::read_to_string(data.join("Sonic3AIR/settings.json")).unwrap().contains("\"Fullscreen\": 1"));
    }

    #[test]
    fn a_file_of_the_player_is_never_replaced_by_a_link() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let place = folders.root.join("hedge/sonic2/roms");
        fs::create_dir_all(&place).unwrap();
        for name in ["Sonic2.md", "SonicDefinitive.md"] {
            fs::write(place.join(name), "mine").unwrap();
        }
        let version = of("sonic2", "megadrive");
        assert!(command("sonic2", &version, &[Some(rom), None], &folders, &programs, None, Language::English).is_err());
        assert!(command("sonic2", &version, &[None, None], &folders, &programs, None, Language::English).is_ok());
        for name in ["Sonic2.md", "SonicDefinitive.md"] {
            assert_eq!(fs::read_to_string(place.join(name)).unwrap(), "mine");
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn fightnow_starts_in_full_screen_only_the_first_time() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let found = [Some(rom.clone()), None];
        let start = || {
            command("ssf2", &of("ssf2", "arcade"), &found, &folders, &programs, Some((1280, 720)), Language::English)
                .unwrap()
        };
        let settings = folders.root.join("fightnow/fightnow/fightnow/settings.txt");
        let command = start();
        assert!(command.get_args().eq([rom.as_os_str()]));
        assert_eq!(fs::read_to_string(&settings).unwrap(), "fullscreen=1\n");
        // What the player chose later stays.
        fs::write(&settings, "fullscreen=0\n").unwrap();
        start();
        assert_eq!(fs::read_to_string(&settings).unwrap(), "fullscreen=0\n");
    }

    #[test]
    fn gng_has_all_in_our_folder() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let version = of("ghoulsnghosts", "arcade");
        let screen = Some((1280, 720));
        let command =
            command("ghoulsnghosts", &version, &[Some(rom.clone())], &folders, &programs, screen, Language::Spanish)
                .unwrap();
        let data = folders.root.join("gng/ghoulsnghosts");
        let expected = ["--data".as_ref(), data.as_os_str(), "--lang".as_ref(), "es".as_ref(), rom.as_os_str()];
        assert!(command.get_args().eq(expected));
        assert_eq!(fs::read_to_string(data.join("settings.txt")).unwrap(), "fullscreen=1\n");
    }

    #[test]
    fn a_program_that_is_not_there_is_an_error() {
        let folder = Temporary::new();
        let (folders, _, rom) = setup(&folder);
        let version = of("sf2", "world-warrior");
        let error = command("sf2", &version, &[Some(rom)], &folders, &folder.0, None, Language::English).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
