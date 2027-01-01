//! The official program of a game that is not in ours. rsdk-air says which one it is, and downloads, checks and unpacks it.

use crate::run;
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub version: String,
    /// Bytes to download.
    pub size: u64,
    /// Only the package is in it, whatever its version. The saved games are in another place.
    pub folder: PathBuf,
    program: PathBuf,
}

impl Package {
    /// `data` is the folder that rsdk-air is given for that game.
    pub fn of(programs: &Path, game: &str, data: &Path) -> io::Result<Self> {
        let output = command(programs, "--package", game, data)?.output()?;
        if !output.status.success() {
            return Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_owned()));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        // It is deleted whole when it is uninstalled.
        Self::parse(&text)
            .filter(|package| package.folder != data && package.folder.starts_with(data))
            .ok_or_else(|| io::Error::other(format!("not understood: {text}")))
    }

    fn parse(text: &str) -> Option<Self> {
        let value = |name: &str| text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(' '));
        Some(Self {
            version: value("version")?.into(),
            size: value("size")?.parse().ok()?,
            folder: value("folder")?.into(),
            program: value("program")?.into(),
        })
    }

    pub fn is_installed(&self) -> bool {
        self.program.is_file()
    }
}

fn command(programs: &Path, action: &str, game: &str, data: &Path) -> io::Result<Command> {
    let mut command = run::program(programs, "rsdk-air")?;
    command.args([action, game, "--data-root"]).arg(data).stdin(Stdio::null());
    // It uses the system's curl and tar, that may not work with the libraries that Steam gives to games.
    command.env_remove("LD_LIBRARY_PATH").env_remove("LD_PRELOAD");
    Ok(command)
}

/// How far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Starting,
    /// The bytes that are there.
    Downloading(u64),
    Checking,
    Unpacking,
}

impl Progress {
    fn parse(line: &str) -> Option<Self> {
        let mut words = line.split(' ');
        match words.next()? {
            "downloading" => words.next()?.parse().ok().map(Self::Downloading),
            "verifying" => Some(Self::Checking),
            "unpacking" => Some(Self::Unpacking),
            _ => None,
        }
    }
}

/// How an installation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Well,
    Stopped,
    Badly(String),
}

/// A package that is being installed.
#[derive(Debug)]
pub struct Installing {
    child: Child,
    lines: Receiver<Progress>,
    pub progress: Progress,
    log: PathBuf,
    stopped: bool,
}

impl Installing {
    pub fn start(programs: &Path, game: &str, data: &Path, log: PathBuf) -> io::Result<Self> {
        let mut command = command(programs, "--install", game, data)?;
        command.stdout(Stdio::piped()).stderr(File::create(&log)?);
        run::as_group(&mut command);
        let mut child = command.spawn()?;
        let (send, lines) = mpsc::channel();
        if let Some(output) = child.stdout.take() {
            thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    if let Some(progress) = Progress::parse(&line)
                        && send.send(progress).is_err()
                    {
                        break;
                    }
                }
            });
        }
        Ok(Self { child, lines, progress: Progress::Starting, log, stopped: false })
    }

    /// Only while it downloads: what comes later is a moment, and on a Mac it has a disk image open.
    pub fn stop(&mut self) {
        if matches!(self.progress, Progress::Starting | Progress::Downloading(_)) && !self.stopped {
            self.stopped = true;
            run::signal(self.child.id(), libc::SIGTERM);
        }
    }

    pub fn ended(&mut self) -> io::Result<Option<Ended>> {
        if let Some(last) = self.lines.try_iter().last() {
            self.progress = last;
        }
        let Some(status) = self.child.try_wait()? else { return Ok(None) };
        Ok(Some(match status.success() {
            true => Ended::Well,
            false if self.stopped => Ended::Stopped,
            // The last thing it says is why.
            false => {
                let said = fs::read_to_string(&self.log).unwrap_or_default();
                let why = said.lines().rev().find(|line| !line.trim().is_empty()).map(str::to_owned);
                Ended::Badly(why.unwrap_or_else(|| status.to_string()))
            }
        }))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::files::tests::Temporary;
    use std::{
        os::unix::fs::PermissionsExt,
        thread::sleep,
        time::{Duration, Instant},
    };

    /// One whose program is there or not.
    pub fn package(folder: &Path, is_there: bool) -> Package {
        let (folder, program) = (folder.join("apps/sonic3air"), folder.join("apps/sonic3air/1/program"));
        if is_there {
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            fs::write(&program, "").unwrap();
        }
        Package { version: "1".into(), size: 20_000_000, folder, program }
    }

    /// An rsdk-air that does that.
    fn programs(folder: &Temporary, script: &str) -> PathBuf {
        let programs = folder.0.join("engines");
        fs::create_dir_all(programs.join("rsdk-air")).unwrap();
        let program = programs.join("rsdk-air/rsdk-air");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
        programs
    }

    fn wait(installing: &mut Installing) -> Ended {
        loop {
            match installing.ended().unwrap() {
                Some(ended) => return ended,
                None => sleep(Duration::from_millis(5)),
            }
        }
    }

    #[test]
    fn rsdk_air_says_which_it_is() {
        let folder = Temporary::new();
        let data = folder.0.join("da ta");
        let say = |place: &str| {
            let script = format!(
                "[ \"$1 $2 $3\" = '--package s3air --data-root' ] || exit 3
                 printf 'version 1.2\\nsize 34\\nurl x\\nfolder %s{place}\\nprogram %s{place}/1.2/a b\\n' \"$4\" \"$4\""
            );
            Package::of(&programs(&folder, &script), "s3air", &data)
        };
        let package = say("/apps/x").unwrap();
        assert_eq!((package.version.as_str(), package.size), ("1.2", 34));
        assert_eq!(package.folder, data.join("apps/x"));
        assert!(!package.is_installed());
        fs::create_dir_all(data.join("apps/x/1.2")).unwrap();
        fs::write(data.join("apps/x/1.2/a b"), "").unwrap();
        assert!(package.is_installed());
        // What would be deleted is not only the package.
        assert!(say("").is_err());
    }

    #[test]
    fn an_old_rsdk_air_has_none() {
        let folder = Temporary::new();
        let programs = programs(&folder, "echo 'unknown argument: --package' >&2; exit 2");
        let error = Package::of(&programs, "s3air", &folder.0).unwrap_err();
        assert_eq!(error.to_string(), "unknown argument: --package");
    }

    #[test]
    fn it_tells_how_far_it_is_and_how_it_ends() {
        let folder = Temporary::new();
        let start = |script: &str| {
            Installing::start(&programs(&folder, script), "s3air", &folder.0, folder.0.join("log")).unwrap()
        };
        let mut good = start("echo downloading 0 9; echo downloading 7 9; echo verifying; echo unpacking; echo done");
        assert_eq!(good.progress, Progress::Starting);
        assert_eq!(wait(&mut good), Ended::Well);

        let mut slow = start("echo downloading 7 9; read x < /dev/null; sleep 60");
        while slow.progress != Progress::Downloading(7) {
            assert_eq!(slow.ended().unwrap(), None);
            sleep(Duration::from_millis(5));
        }
        // The program that downloads goes with it.
        let begun = Instant::now();
        slow.stop();
        assert_eq!(wait(&mut slow), Ended::Stopped);
        assert!(begun.elapsed() < Duration::from_secs(10));

        let mut bad = start("echo 'curl: no' >&2; echo 'download failed: no' >&2; echo >&2; exit 7");
        assert_eq!(wait(&mut bad), Ended::Badly("download failed: no".into()));
    }
}
