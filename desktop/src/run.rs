//! Starts a game's program, and waits for it. Each game is a process of its own: if it breaks, the launcher stays.

use crate::{
    catalog::{Game, Run},
    files::Folders,
};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

/// What a game has to end by itself when it is asked to, before it is killed.
const PATIENCE: Duration = Duration::from_secs(3);

/// How to start a game, with everything it needs in its place.
pub fn command(
    game: &Game,
    rom: &Path,
    folders: &Folders,
    programs: &Path,
    screen: Option<(u32, u32)>,
) -> io::Result<Command> {
    let home = folders.engine(&game.engine);
    match &game.run {
        Run::RsdkAir { game: id, rom: name } => {
            // It looks for the ROM in a folder of its own, by its own name.
            let data = home.join(&game.slug);
            fs::create_dir_all(data.join("roms"))?;
            link(rom, &data.join("roms").join(name))?;
            let mut command = program(programs, "rsdk-air")?;
            command.args(["--game", id, "--data-root"]).arg(data);
            if let Some((width, height)) = screen {
                command.args(["--", "--window", &format!("0,0,{width},{height},full")]);
            }
            Ok(command)
        }
        Run::Fightnow => {
            // SDL gives it `$XDG_DATA_HOME/fightnow/fightnow`: with that its settings are ours, not those of the
            // fightnow that the player may have.
            let settings = home.join("fightnow/fightnow/settings.txt");
            // On a Mac it does not look there, and has the player's own.
            if screen.is_some() && !cfg!(target_os = "macos") && !settings.exists() {
                fs::create_dir_all(home.join("fightnow/fightnow"))?;
                fs::write(&settings, "fullscreen=1\n")?;
            }
            let mut command = program(programs, "fightnow")?;
            command.arg(rom).env("XDG_DATA_HOME", home);
            Ok(command)
        }
    }
}

fn program(programs: &Path, name: &str) -> io::Result<Command> {
    let folder = programs.join(name);
    let path = folder.join(name);
    if !path.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} is missing", path.display())));
    }
    let mut command = Command::new(path);
    command.current_dir(folder);
    Ok(command)
}

/// `at` becomes another name of `file`. Only what this made before is replaced.
fn link(file: &Path, at: &Path) -> io::Result<()> {
    match fs::symlink_metadata(at) {
        Ok(there) if there.is_symlink() => fs::remove_file(at)?,
        Ok(_) => return Err(io::Error::other(format!("{} is in the way", at.display()))),
        Err(_) => {}
    }
    std::os::unix::fs::symlink(file, at)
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
        Ok(Self { child: command.spawn()?, log, since: Instant::now(), asked: None })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Asks it to end. It is the launcher that is being closed.
    pub fn stop(&mut self) {
        if self.asked.is_none() {
            self.asked = Some(Instant::now());
            // The standard library only knows how to kill.
            let _ = Command::new("kill").arg(self.child.id().to_string()).status();
        }
    }

    /// How it ended, if it has.
    pub fn ending(&mut self) -> io::Result<Option<Ending>> {
        if self.asked.is_some_and(|asked| asked.elapsed() > PATIENCE) {
            self.child.kill()?;
        }
        let Some(status) = self.child.try_wait()? else { return Ok(None) };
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
    use crate::{catalog::games, files::tests::Temporary};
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

    /// Programs that do nothing, in their places.
    fn setup(folder: &Temporary) -> (Folders, PathBuf, PathBuf) {
        let programs = folder.0.join("engines");
        for name in ["rsdk-air", "fightnow"] {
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

    fn game(slug: &str) -> Game {
        games().into_iter().find(|game| game.slug == slug).unwrap()
    }

    #[test]
    fn rsdk_air_gets_the_rom_by_its_name() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        // The second time the link is there already.
        for _ in 0..2 {
            let command = command(&game("sonic2"), &rom, &folders, &programs, Some((1920, 1080))).unwrap();
            let data = folders.root.join("hedge/sonic2");
            let expected =
                ["--game", "sonic2md", "--data-root", data.to_str().unwrap(), "--", "--window", "0,0,1920,1080,full"];
            assert!(command.get_args().eq(expected.map(OsStr::new)));
            assert_eq!(fs::read_to_string(data.join("roms/Sonic2.md")).unwrap(), "abc");
        }
    }

    #[test]
    fn a_file_of_the_player_is_never_replaced_by_a_link() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let place = folders.root.join("hedge/sonic2/roms");
        fs::create_dir_all(&place).unwrap();
        fs::write(place.join("Sonic2.md"), "mine").unwrap();
        assert!(command(&game("sonic2"), &rom, &folders, &programs, None).is_err());
        assert_eq!(fs::read_to_string(place.join("Sonic2.md")).unwrap(), "mine");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn fightnow_starts_in_full_screen_only_the_first_time() {
        let folder = Temporary::new();
        let (folders, programs, rom) = setup(&folder);
        let start = || command(&game("sf2"), &rom, &folders, &programs, Some((1280, 720))).unwrap();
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
    fn a_program_that_is_not_there_is_an_error() {
        let folder = Temporary::new();
        let (folders, _, rom) = setup(&folder);
        let error = command(&game("sf2"), &rom, &folders, &folder.0, None).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
