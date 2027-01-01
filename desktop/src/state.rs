//! What the launcher shows, and what each action does to it.

use crate::{
    browse::{self, Browser},
    catalog::{Game, Language, Place, Version},
    drop::{Dropped, Outcome},
    input::Action,
    library::{Library, Status},
    package::{Ended, Package, Progress},
    ui::Click,
};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// What fills the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// The games that can be played.
    Home,
    /// All of them, with the files that each one needs.
    Install,
    /// To choose a file.
    Browse(Browser),
}

/// What is over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// Whether to quit. `true`: it is on "Quit".
    Quit(bool),
    /// Whether to delete these files of a version of a game.
    Uninstall {
        game: usize,
        version: usize,
        files: Vec<PathBuf>,
        yes: bool,
    },
    /// Whether to download the program of a game.
    Download {
        game: usize,
        yes: bool,
    },
    Notice {
        title: String,
        text: String,
    },
}

/// What the state asks from whoever has the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Play {
        game: usize,
        version: usize,
    },
    /// Looks at a file that was chosen, for this game.
    Keep(PathBuf, usize),
    /// Another version of a game was chosen.
    Remember,
    /// Downloads the program of this game, and stops doing it.
    Download(usize),
    StopDownload,
    Quit,
}

/// What can be done with a game in the view to install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Download,
    StopDownload,
    Choose,
    Uninstall(usize),
}

/// How much of a game is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    All,
    Some,
    /// Nothing that can be played, but there is a file that is not right.
    Wrong,
    No,
}

/// Files that a notice tells of, one by one.
const TOLD: usize = 6;

#[derive(Debug)]
pub struct State {
    pub games: Vec<Game>,
    pub library: Library,
    /// The program of the only game that has it apart. None if there is none for this system.
    pub package: Option<Package>,
    /// How far its installation is.
    pub installing: Option<Progress>,
    pub language: Language,
    pub screen: Screen,
    /// The games that are shown at home.
    pub shown: Vec<usize>,
    /// Which of them is chosen. After the last one is the tile that opens the view to install.
    pub focus: usize,
    /// The version of each game that was played or chosen last.
    pub versions: BTreeMap<String, String>,
    /// The game that is chosen in the view to install, and which of its buttons.
    pub listed: usize,
    pub button: usize,
    pub dialog: Option<Dialog>,
    /// The game that is being opened or played.
    pub playing: Option<usize>,
    /// The hints are those of a pad, and not of the keyboard.
    pub pad: bool,
    /// Where the last file was chosen.
    folder: Option<PathBuf>,
    /// Files are being dragged over the window.
    pub dragging: bool,
    /// How many times files were given that are not kept yet.
    pub keeping: usize,
}

impl State {
    /// Without any game, it starts where they are installed.
    pub fn new(
        games: Vec<Game>,
        roms: PathBuf,
        package: Option<Package>,
        language: Language,
        versions: BTreeMap<String, String>,
    ) -> Self {
        let mut state = Self {
            games,
            library: Library::new(roms),
            package,
            installing: None,
            language,
            screen: Screen::Home,
            shown: Vec::new(),
            focus: 0,
            versions,
            listed: 0,
            button: 0,
            dialog: None,
            playing: None,
            pad: false,
            folder: None,
            dragging: false,
            keeping: 0,
        };
        state.look();
        state.focus = 0;
        if state.shown.is_empty() {
            state.screen = Screen::Install;
        }
        state
    }

    /// Looks again at which files are there. It stays on the same game.
    pub fn look(&mut self) {
        self.library.look();
        let before = self.chosen();
        self.shown = (0..self.games.len()).filter(|game| !self.installed(*game).is_empty()).collect();
        self.focus = match before {
            Some(game) => self.shown.iter().position(|one| *one == game).unwrap_or(self.focus),
            None => self.shown.len(),
        };
        self.focus = self.focus.min(self.shown.len());
        self.button = self.button.min(self.buttons().len() - 1);
    }

    /// The game that is chosen at home. None on the last tile.
    pub fn chosen(&self) -> Option<usize> {
        self.shown.get(self.focus).copied()
    }

    /// The versions of a game that can be played.
    pub fn installed(&self, game: usize) -> Vec<usize> {
        let versions = self.games[game].versions.iter().enumerate();
        let can_play = |version: &Version| self.has_program(version) && self.library.is_installed(&self.games, version);
        versions.filter(|(_, version)| can_play(version)).map(|(i, _)| i).collect()
    }

    /// Whether the program of a version is there. Most are in ours.
    fn has_program(&self, version: &Version) -> bool {
        version.run.package().is_none() || self.package.as_ref().is_some_and(Package::is_installed)
    }

    /// Whether the program of this game has to be downloaded.
    pub fn is_apart(&self, game: usize) -> bool {
        self.games[game].versions.iter().any(|version| version.run.package().is_some())
    }

    pub fn how_installed(&self, game: usize) -> Installed {
        let (there, versions) = (self.installed(game).len(), &self.games[game].versions);
        let is_wrong = |version: &Version| {
            let wrong = |file| matches!(self.library.status(&self.games, file), Status::Wrong(_) | Status::NoKey(_));
            // Of its program and its files, only one of them.
            let half = version.run.package().is_some()
                && self.has_program(version) != self.library.is_installed(&self.games, version);
            half || version.files.iter().any(wrong)
        };
        match there {
            0 if versions.iter().any(is_wrong) => Installed::Wrong,
            0 => Installed::No,
            _ if there == versions.len() => Installed::All,
            _ => Installed::Some,
        }
    }

    /// The version of a game that is played: the last one that was chosen, if it is there.
    pub fn version(&self, game: usize) -> usize {
        let there = self.installed(game);
        let of = |version: &usize| &self.games[game].versions[*version].id;
        let last = self.versions.get(&self.games[game].slug);
        there.iter().copied().find(|one| Some(of(one)) == last).or(there.first().copied()).unwrap_or(0)
    }

    pub fn buttons(&self) -> Vec<Button> {
        let game = self.listed;
        let mut buttons = Vec::new();
        let mut uninstall = self.installed(game);
        if self.is_apart(game) {
            match (&self.package, self.installing) {
                (_, Some(Progress::Starting | Progress::Downloading(_))) => buttons.push(Button::StopDownload),
                (_, Some(_)) | (None, None) => {}
                (Some(package), None) if package.is_installed() => uninstall = vec![0],
                (Some(_), None) => buttons.push(Button::Download),
            }
        }
        buttons.push(Button::Choose);
        buttons.extend(uninstall.into_iter().map(Button::Uninstall));
        buttons
    }

    pub fn act(&mut self, action: Action) -> Option<Request> {
        if self.playing.is_some() {
            return None;
        }
        if self.dialog.is_some() {
            return self.answer(action);
        }
        match self.screen {
            Screen::Home => self.at_home(action),
            Screen::Install => self.at_install(action),
            Screen::Browse(_) => self.at_browse(action),
        }
    }

    pub fn click(&mut self, click: Click) -> Option<Request> {
        match click {
            Click::Tile(tile) => self.focus = tile,
            Click::Version(version) => return self.choose_version(version),
            Click::Listed(game) => self.list(game),
            Click::Press(button) => {
                self.button = button;
                return self.act(Action::Accept);
            }
            Click::Entry(entry) => {
                let Screen::Browse(browser) = &mut self.screen else { return None };
                browser.focus = entry;
                return self.act(Action::Accept);
            }
            Click::Answer(right) => {
                self.act(if right { Action::Right } else { Action::Left });
                return self.act(Action::Accept);
            }
            Click::Act(action) => return self.act(action),
        }
        None
    }

    fn answer(&mut self, action: Action) -> Option<Request> {
        match (self.dialog.as_mut()?, action) {
            (_, Action::Up | Action::Down | Action::Version | Action::Install) => {}
            (
                Dialog::Quit(yes) | Dialog::Uninstall { yes, .. } | Dialog::Download { yes, .. },
                Action::Left | Action::Right,
            ) => {
                *yes = action == Action::Right;
            }
            (Dialog::Notice { .. }, Action::Left | Action::Right) => {}
            (Dialog::Quit(true), Action::Accept) => return Some(Request::Quit),
            (Dialog::Download { game, yes: true }, Action::Accept) => {
                let game = *game;
                self.dialog = None;
                self.installing = Some(Progress::Starting);
                return Some(Request::Download(game));
            }
            (Dialog::Uninstall { files, yes: true, .. }, Action::Accept) => {
                let files = std::mem::take(files);
                self.dialog = None;
                self.delete(&files);
            }
            (_, Action::Accept | Action::Back) => self.dialog = None,
        }
        None
    }

    fn at_home(&mut self, action: Action) -> Option<Request> {
        match action {
            Action::Left => self.focus = self.focus.saturating_sub(1),
            Action::Right => self.focus = (self.focus + 1).min(self.shown.len()),
            Action::Up | Action::Down => {}
            Action::Back => self.dialog = Some(Dialog::Quit(false)),
            Action::Install => self.open_install(),
            Action::Version => {
                let game = self.chosen()?;
                let there = self.installed(game);
                let at = there.iter().position(|one| *one == self.version(game))?;
                return self.choose_version(there[(at + 1) % there.len()]);
            }
            Action::Accept => {
                let Some(game) = self.chosen() else {
                    self.open_install();
                    return None;
                };
                // The files may have gone a moment ago.
                self.look();
                if self.chosen() == Some(game) {
                    let version = self.version(game);
                    return Some(Request::Play { game, version });
                }
            }
        }
        None
    }

    /// Of the game that is chosen at home.
    pub fn choose_version(&mut self, version: usize) -> Option<Request> {
        let game = &self.games[self.chosen()?];
        self.versions.insert(game.slug.clone(), game.versions.get(version)?.id.clone());
        Some(Request::Remember)
    }

    /// The view to install, on the game that was chosen, or on the first one that is not there.
    fn open_install(&mut self) {
        let first = (0..self.games.len()).find(|game| !self.shown.contains(game));
        let game = self.chosen().or(first).unwrap_or(0);
        self.list(game);
        self.screen = Screen::Install;
    }

    /// Chooses a game in the view to install.
    pub fn list(&mut self, game: usize) {
        (self.listed, self.button) = (game, 0);
    }

    fn at_install(&mut self, action: Action) -> Option<Request> {
        match action {
            Action::Up => self.list(self.listed.saturating_sub(1)),
            Action::Down => self.list((self.listed + 1).min(self.games.len() - 1)),
            Action::Left => self.button = self.button.saturating_sub(1),
            Action::Right => self.button = (self.button + 1).min(self.buttons().len() - 1),
            Action::Version => {}
            Action::Back | Action::Install => {
                self.look();
                if !self.shown.is_empty() {
                    if let Some(at) = self.shown.iter().position(|game| *game == self.listed) {
                        self.focus = at;
                    }
                    self.screen = Screen::Home;
                } else if action == Action::Back {
                    self.dialog = Some(Dialog::Quit(false));
                }
            }
            Action::Accept => match self.buttons()[self.button] {
                Button::Download => self.dialog = Some(Dialog::Download { game: self.listed, yes: true }),
                Button::StopDownload => return Some(Request::StopDownload),
                Button::Choose => self.open_browser(),
                Button::Uninstall(version) => self.ask_uninstall(version),
            },
        }
        None
    }

    fn open_browser(&mut self) {
        let files = self.games[self.listed].versions.iter().flat_map(|version| &version.files);
        let mut accept: Vec<String> = files.flat_map(|file| file.accept.clone()).collect();
        // A cartridge can be in one.
        accept.push(".zip".into());
        let last = self.folder.take().and_then(|folder| Browser::new(folder, accept.clone()).ok());
        match last.map_or_else(|| Browser::new(browse::home(), accept), Ok) {
            Ok(browser) => self.screen = Screen::Browse(browser),
            Err(error) => self.cannot_open(&error),
        }
    }

    fn at_browse(&mut self, action: Action) -> Option<Request> {
        let Screen::Browse(browser) = &mut self.screen else { return None };
        let done = match action {
            Action::Up => {
                browser.focus = browser.focus.saturating_sub(1);
                Ok(None)
            }
            Action::Down => {
                browser.focus = (browser.focus + 1).min(browser.entries.len().saturating_sub(1));
                Ok(None)
            }
            Action::Left => browser.up().map(|()| None),
            Action::Accept => browser.choose(),
            Action::Back | Action::Install => {
                self.screen = Screen::Install;
                return None;
            }
            Action::Right | Action::Version => Ok(None),
        };
        match done {
            Ok(None) => None,
            Ok(Some(path)) => {
                self.folder = path.parent().map(Path::to_path_buf);
                self.screen = Screen::Install;
                Some(Request::Keep(path, self.listed))
            }
            Err(error) => {
                self.cannot_open(&error);
                None
            }
        }
    }

    fn cannot_open(&mut self, error: &io::Error) {
        let title = self.language.pick("This folder cannot be opened", "No se puede abrir esta carpeta");
        self.dialog = Some(Dialog::Notice { title: title.into(), text: error.to_string() });
    }

    /// The name of a version, with that of its game.
    pub fn name(&self, game: usize, version: usize) -> String {
        let game = &self.games[game];
        match game.versions[version].label.as_str() {
            "" => game.title.clone(),
            label => format!("{} ({label})", game.title),
        }
    }

    fn ask_uninstall(&mut self, version: usize) {
        self.look();
        let game = self.listed;
        let mut files = self.library.only_of(&self.games, (game, version));
        let package = self.package.as_ref().filter(|package| self.is_apart(game) && package.is_installed());
        files.extend(package.map(|package| package.folder.clone()));
        if files.is_empty() {
            let text = self.language.pick(
                "Its files are also those of another game that is installed. Uninstall that one first.",
                "Sus archivos son también los de otro juego instalado. Desinstala antes ese.",
            );
            self.dialog = Some(Dialog::Notice { title: self.name(game, version), text: text.into() });
            return;
        }
        self.dialog = Some(Dialog::Uninstall { game, version, files, yes: false });
    }

    /// What is told before deleting files.
    pub fn about_uninstall(&self, files: &[PathBuf]) -> String {
        let pick = |english, spanish| self.language.pick(english, spanish);
        let folder = short(&self.library.folder);
        let (ours, others): (Vec<_>, Vec<_>) = files.iter().partition(|path| path.starts_with(&self.library.folder));
        let names: Vec<_> =
            ours.iter().filter_map(|path| path.file_name()).map(|name| name.to_string_lossy()).collect();
        let mut text = String::new();
        if !names.is_empty() {
            text = format!("{} {folder}: {}.\n\n", pick("This is deleted from", "Se borra de"), names.join(", "));
        }
        if !others.is_empty() {
            text += pick("The program that was downloaded is deleted.", "Se borra el programa descargado.");
            text += "\n\n";
        }
        text + pick("Your saved games and settings stay.", "Tus partidas guardadas y tus ajustes se quedan.")
    }

    fn delete(&mut self, files: &[PathBuf]) {
        let is_package = |path: &PathBuf| self.package.as_ref().is_some_and(|package| package.folder == *path);
        let delete = |path| if is_package(path) { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        let fails = files.iter().filter_map(|path| Some(format!("{}: {}", short(path), delete(path).err()?)));
        let fails: Vec<_> = fails.collect();
        if !fails.is_empty() {
            let title = self.language.pick("It could not be deleted", "No se pudo borrar");
            self.dialog = Some(Dialog::Notice { title: title.into(), text: fails.join("\n") });
        }
        self.look();
    }

    /// The files that were given were looked at. It goes to the game of the first one that is there, and tells what is not plain.
    pub fn kept(&mut self, dropped: &[Dropped]) {
        self.keeping = self.keeping.saturating_sub(1);
        self.look();
        let there = dropped.iter().find_map(|one| match one.outcome {
            Outcome::Kept(place) | Outcome::Already(place) if !place.of(&self.games).optional => Some(place),
            _ => None,
        });
        if let Some(Place { game, version, .. }) = there.filter(|_| self.playing.is_none()) {
            let can_play = self.installed(game).contains(&version);
            match (&self.screen, self.shown.iter().position(|one| *one == game)) {
                (Screen::Home, Some(at)) if can_play => {
                    self.focus = at;
                    self.choose_version(version);
                }
                // There it says what it lacks.
                _ => {
                    self.list(game);
                    self.screen = Screen::Install;
                }
            }
        }
        // The screen already says that it is ready.
        let is_plain = |place: &Place| {
            let file = place.of(&self.games);
            !file.optional && matches!(self.library.status(&self.games, file), Status::Ready(_))
        };
        if dropped.is_empty() || matches!(dropped, [Dropped { outcome: Outcome::Kept(place), .. }] if is_plain(place)) {
            return;
        }
        let language = self.language;
        let mut lines: Vec<String> =
            dropped.iter().take(TOLD).map(|one| format!("{}: {}.", one.name, self.tell(&one.outcome))).collect();
        if dropped.len() > TOLD {
            lines.push(format!("{} {}…", language.pick("And more:", "Y más:"), dropped.len() - TOLD));
        }
        if dropped.iter().any(|one| one.outcome == Outcome::Unknown) {
            let text = language.pick(
                "\n\"Install games\" tells which files each game needs.",
                "\n«Instalar juegos» dice qué archivos necesita cada juego.",
            );
            lines.push(text.into());
        }
        self.dialog =
            Some(Dialog::Notice { title: language.pick("Your files", "Tus archivos").into(), text: lines.join("\n") });
    }

    fn tell(&self, outcome: &Outcome) -> String {
        let pick = |english: &str, spanish: &str| self.language.pick(english, spanish).to_owned();
        let of = |place: &Place| place.of(&self.games);
        let label = |place: &Place| of(place).label.get(self.language);
        match outcome {
            Outcome::Kept(place) if matches!(self.library.status(&self.games, of(place)), Status::NoKey(_)) => {
                format!("{}, {}", label(place), pick("kept, but its key is missing", "guardado, pero falta su clave"))
            }
            Outcome::Kept(place) => format!("{}, {}", label(place), pick("kept", "guardado")),
            Outcome::Already(place) => format!("{}, {}", label(place), pick("was already there", "ya estaba")),
            Outcome::Incomplete(place) => {
                format!("{}, {}", label(place), pick("but it lacks some files", "pero le faltan archivos"))
            }
            Outcome::Taken(place) => {
                let (name, roms) = (&of(place).file, short(&self.library.folder));
                match self.language {
                    Language::English => format!("{}, but {roms} has another {name}. Move it first", label(place)),
                    Language::Spanish => format!("{}, pero en {roms} hay otro {name}. Quítalo antes", label(place)),
                }
            }
            Outcome::Unclear => pick(
                "the data of Sonic 1 or 2, but it does not say which. Choose it from the page of its game, in \"Install games\"",
                "datos de Sonic 1 o 2, pero no dice de cuál. Elígelo desde la página de su juego, en «Instalar juegos»",
            ),
            Outcome::Unknown => pick("not known, and not kept", "no lo reconozco, y no lo guardo"),
            Outcome::Failed(why) => format!("{} ({why})", pick("could not be kept", "no se pudo guardar")),
        }
    }

    /// The program of a game was downloaded, or not. What was being seen stays.
    pub fn downloaded(&mut self, game: usize, ended: Ended) {
        self.installing = None;
        if let (Ended::Stopped, Some(package)) = (&ended, &self.package)
            && !package.is_installed()
        {
            // The half that was there. If it stays, it goes the next time.
            let _ = fs::remove_dir_all(&package.folder);
        }
        self.look();
        if let Ended::Badly(why) = ended {
            let title = self.games[game].title.clone();
            let what = match why.starts_with("download failed") {
                true => self
                    .language
                    .pick("It could not be downloaded. Is there a connection?", "No se pudo descargar. ¿Hay conexión?"),
                false => self.language.pick("It could not be installed.", "No se pudo instalar."),
            };
            let text = format!("{what}\n\n{why}");
            self.dialog = Some(Dialog::Notice { title, text });
        }
    }

    /// How the program of a game that is apart is, and whether it is there.
    pub fn about_package(&self) -> (bool, String) {
        let pick = |english, spanish| self.language.pick(english, spanish);
        let Some(package) = &self.package else {
            return (false, pick("there is none for this system", "no lo hay para este sistema").into());
        };
        let size = self.megabytes(package.size);
        let of = pick("of", "de");
        let text = match self.installing {
            None if package.is_installed() => return (true, pick("it is there", "está").into()),
            None => format!("{}, {size} MB", pick("to be downloaded", "por descargar")),
            Some(Progress::Starting) => pick("starting", "empezando").into(),
            Some(Progress::Downloading(done)) => {
                format!("{} {} {of} {size} MB", pick("downloading", "descargando"), self.megabytes(done))
            }
            Some(Progress::Checking) => pick("checking it", "comprobándolo").into(),
            Some(Progress::Unpacking) => pick("unpacking it", "desempaquetándolo").into(),
        };
        (false, text)
    }

    /// What is told before downloading it.
    pub fn about_download(&self) -> String {
        let Some(package) = &self.package else { return String::new() };
        let (version, size, place) = (&package.version, self.megabytes(package.size), short(&package.folder));
        match self.language {
            Language::English => format!(
                "Its official version {version}, by Eukaryot, is downloaded from github.com/Eukaryot/sonic3air: {size} MB. It is free \
                 software (GPL-3.0), and goes to {place}."
            ),
            Language::Spanish => format!(
                "Se descarga su versión oficial {version}, de Eukaryot, desde github.com/Eukaryot/sonic3air: {size} MB. Es software \
                 libre (GPL-3.0), y va a {place}."
            ),
        }
    }

    fn megabytes(&self, bytes: u64) -> String {
        let text = format!("{:.1}", bytes as f64 / 1e6);
        if self.language == Language::Spanish { text.replace('.', ",") } else { text }
    }

    pub fn failed(&mut self, game: usize, why: &str, log: &Path) {
        let (title, log) = (self.games[game].title.clone(), short(log));
        let text = match self.language {
            Language::English => format!("The game did not end well ({why}). What it said is in {log}"),
            Language::Spanish => format!("El juego no terminó bien ({why}). Lo que dijo está en {log}"),
        };
        self.dialog = Some(Dialog::Notice { title, text });
    }
}

/// A path as people write it.
pub fn short(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if home.is_absolute() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        files::tests::Temporary,
        library::tests::{made_up, set, version},
        pack::tests::sonic_3k,
        package::tests::package,
    };

    fn state(folder: &Temporary) -> State {
        State::new(made_up(), folder.0.clone(), None, Language::English, BTreeMap::new())
    }

    /// On the page of Sonic 3 A.I.R., whose program is there or not.
    fn air(folder: &Temporary, is_there: bool) -> (State, usize) {
        let roms = folder.0.join("roms");
        fs::create_dir_all(&roms).unwrap();
        let package = Some(package(&folder.0.join("data"), is_there));
        let mut state = State::new(made_up(), roms, package, Language::English, BTreeMap::new());
        let (game, _) = version(&state.games, "sonic3air", "air");
        state.list(game);
        state.screen = Screen::Install;
        (state, game)
    }

    #[test]
    fn the_program_of_a_game_is_downloaded_only_if_the_player_wants() {
        let folder = Temporary::new();
        let (mut state, game) = air(&folder, false);
        assert_eq!(
            (state.how_installed(game), state.buttons()),
            (Installed::No, vec![Button::Download, Button::Choose])
        );
        act(&mut state, &[Action::Accept]);
        assert!(state.about_download().contains("20.0 MB"));
        assert_eq!(act(&mut state, &[Action::Left, Action::Accept]), None);
        assert_eq!((state.dialog.clone(), state.installing), (None, None));
        assert_eq!(act(&mut state, &[Action::Accept, Action::Accept]), Some(Request::Download(game)));
        // While it does, it can be stopped, and the half goes.
        assert_eq!(state.buttons(), [Button::StopDownload, Button::Choose]);
        state.installing = Some(Progress::Downloading(5_000_000));
        assert_eq!(state.about_package(), (false, "downloading 5.0 of 20.0 MB".into()));
        assert_eq!(act(&mut state, &[Action::Accept]), Some(Request::StopDownload));
        let half = folder.0.join("data/apps/sonic3air/1.partial");
        fs::create_dir_all(&half).unwrap();
        state.downloaded(game, Ended::Stopped);
        assert!(!half.exists());
        assert_eq!((state.dialog.clone(), state.buttons()[0]), (None, Button::Download));
        state.installing = Some(Progress::Unpacking);
        assert_eq!(state.buttons(), [Button::Choose]);
        state.downloaded(game, Ended::Badly("no room".into()));
        assert!(matches!(&state.dialog, Some(Dialog::Notice { text, .. }) if text.contains("no room")));
    }

    #[test]
    fn a_game_with_its_program_apart_needs_both_things() {
        let folder = Temporary::new();
        let (mut state, game) = air(&folder, false);
        let rom = state.library.folder.join("x.bin");
        fs::write(&rom, sonic_3k()).unwrap();
        state.look();
        assert_eq!((state.how_installed(game), state.shown.len()), (Installed::Wrong, 0));
        package(&folder.0.join("data"), true);
        state.look();
        assert_eq!((state.how_installed(game), &state.shown), (Installed::All, &vec![game]));
        // Both go, and nothing else.
        let saves = folder.0.join("data/Sonic3AIR");
        fs::create_dir_all(&saves).unwrap();
        act(&mut state, &[Action::Right, Action::Accept]);
        let Some(Dialog::Uninstall { files, .. }) = &state.dialog else { panic!() };
        let text = state.about_uninstall(files);
        assert!(text.contains("x.bin") && text.contains("program") && !text.contains("sonic3air"));
        act(&mut state, &[Action::Right, Action::Accept]);
        assert!(!rom.exists() && !folder.0.join("data/apps/sonic3air").exists() && saves.exists());
        assert_eq!((state.how_installed(game), state.dialog), (Installed::No, None));
    }

    #[test]
    fn the_program_can_be_uninstalled_without_the_game() {
        let folder = Temporary::new();
        let (mut state, game) = air(&folder, true);
        assert_eq!(state.how_installed(game), Installed::Wrong);
        assert_eq!(state.buttons(), [Button::Choose, Button::Uninstall(0)]);
        // In a system without it there is nothing to do with it.
        state.package = None;
        assert_eq!(state.buttons(), [Button::Choose]);
        assert!(!state.about_package().0);
    }

    fn act(state: &mut State, actions: &[Action]) -> Option<Request> {
        actions.iter().map(|action| state.act(*action)).last().flatten()
    }

    fn slugs(state: &State) -> Vec<&str> {
        state.shown.iter().map(|game| state.games[*game].slug.as_str()).collect()
    }

    fn text(state: &mut State) -> String {
        let Some(Dialog::Notice { text, .. }) = state.dialog.take() else { panic!("{:?}", state.dialog) };
        text
    }

    /// Sonic 1, Sonic 2 and both versions of Street Fighter II.
    fn some(folder: &Temporary) {
        fs::write(folder.0.join("1.md"), "one").unwrap();
        fs::write(folder.0.join("2.md"), "two").unwrap();
        set(&folder.0.join("a.zip"), &["1", "2", "3", "4", "5"]);
        set(&folder.0.join("b.zip"), &["5", "6", "7", "8"]);
    }

    #[test]
    fn home_only_has_what_can_be_played_and_a_tile_to_install() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        assert_eq!((&state.screen, state.focus), (&Screen::Home, 0));
        assert_eq!(slugs(&state), ["sonic1", "sonic2", "sf2"]);
        act(&mut state, &[Action::Left]);
        assert_eq!(state.focus, 0);
        act(&mut state, &[Action::Right; 9]);
        assert_eq!((state.focus, state.chosen()), (3, None));
        assert_eq!(act(&mut state, &[Action::Accept]), None);
        // On the first one that is not there.
        assert_eq!((&state.screen, state.games[state.listed].slug.as_str()), (&Screen::Install, "soniccd"));
        act(&mut state, &[Action::Back]);
        assert_eq!(state.screen, Screen::Home);
    }

    #[test]
    fn without_games_it_opens_where_they_are_installed() {
        let folder = Temporary::new();
        let mut state = state(&folder);
        assert_eq!(state.screen, Screen::Install);
        act(&mut state, &[Action::Install]);
        assert_eq!((&state.screen, &state.dialog), (&Screen::Install, &None));
        act(&mut state, &[Action::Back]);
        assert_eq!(state.dialog, Some(Dialog::Quit(false)));
    }

    #[test]
    fn the_last_version_chosen_is_the_one_played() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        act(&mut state, &[Action::Right, Action::Right]);
        let game = state.chosen().unwrap();
        assert_eq!(act(&mut state, &[Action::Accept]), Some(Request::Play { game, version: 0 }));
        assert_eq!(act(&mut state, &[Action::Version]), Some(Request::Remember));
        assert_eq!(state.versions["sf2"], "champion-edition");
        assert_eq!(act(&mut state, &[Action::Accept]), Some(Request::Play { game, version: 1 }));
        // If it goes, the other one.
        fs::remove_file(folder.0.join("b.zip")).unwrap();
        assert_eq!(act(&mut state, &[Action::Accept]), Some(Request::Play { game, version: 0 }));
        act(&mut state, &[Action::Version]);
        assert_eq!(state.version(game), 0);
    }

    #[test]
    fn a_game_whose_file_went_is_not_played() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        fs::remove_file(folder.0.join("1.md")).unwrap();
        assert_eq!(act(&mut state, &[Action::Accept]), None);
        assert_eq!(slugs(&state), ["sonic2", "sf2"]);
    }

    #[test]
    fn a_game_is_uninstalled_after_asking() {
        let folder = Temporary::new();
        some(&folder);
        fs::write(folder.0.join("mine.txt"), "mine").unwrap();
        let mut state = state(&folder);
        act(&mut state, &[Action::Install]);
        assert_eq!(state.buttons(), [Button::Choose, Button::Uninstall(0)]);
        act(&mut state, &[Action::Right, Action::Right, Action::Accept]);
        let Some(Dialog::Uninstall { files, .. }) = &state.dialog else { panic!() };
        assert!(state.about_uninstall(files).contains("1.md"));
        // The first answer is no.
        act(&mut state, &[Action::Accept]);
        assert!(folder.0.join("1.md").exists());
        act(&mut state, &[Action::Accept, Action::Right, Action::Accept]);
        assert!(!folder.0.join("1.md").exists());
        for name in ["2.md", "a.zip", "mine.txt"] {
            assert!(folder.0.join(name).exists());
        }
        assert_eq!((state.dialog.take(), state.button), (None, 0));
        assert_eq!(slugs(&state), ["sonic2", "sf2"]);
    }

    #[test]
    fn a_file_is_chosen_from_a_list() {
        let folder = Temporary::new();
        let mut state = state(&folder);
        act(&mut state, &[Action::Accept]);
        assert!(matches!(state.screen, Screen::Browse(_)));
        let from = Temporary::new();
        fs::write(from.0.join("x.md"), "one").unwrap();
        fs::write(from.0.join("x.rom"), "one").unwrap();
        state.screen = Screen::Browse(Browser::new(from.0.clone(), vec![".md".into()]).unwrap());
        assert_eq!(act(&mut state, &[Action::Down, Action::Accept]), Some(Request::Keep(from.0.join("x.md"), 0)));
        assert_eq!(state.screen, Screen::Install);
        // The next time it starts there.
        act(&mut state, &[Action::Accept]);
        assert!(matches!(&state.screen, Screen::Browse(browser) if browser.folder == from.0));
        act(&mut state, &[Action::Back]);
        assert_eq!(state.screen, Screen::Install);
    }

    fn dropped(outcome: Outcome) -> Dropped {
        Dropped { name: "one.zip".into(), outcome }
    }

    fn place(slug: &str, id: &str, file: usize) -> Place {
        let (game, version) = version(&made_up(), slug, id);
        Place { game, version, file }
    }

    #[test]
    fn it_goes_to_the_game_of_a_file() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        state.keeping = 1;
        let champion = place("sf2", "champion-edition", 0);
        state.kept(&[dropped(Outcome::Kept(champion))]);
        assert_eq!((state.chosen(), state.keeping, &state.dialog), (Some(champion.game), 0, &None));
        assert_eq!(state.version(champion.game), champion.version);
        // In the view to install, it stays there.
        act(&mut state, &[Action::Install]);
        state.kept(&[dropped(Outcome::Kept(place("sonic1", "megadrive", 0)))]);
        assert_eq!((&state.screen, state.listed), (&Screen::Install, 0));
    }

    #[test]
    fn a_set_without_its_key_is_told_where_it_can_be_seen() {
        let folder = Temporary::new();
        some(&folder);
        set(&folder.0.join("ssf2.zip"), &["a", "b", "c", "d"]);
        let mut state = state(&folder);
        let place = place("ssf2", "arcade", 0);
        state.kept(&[dropped(Outcome::Kept(place))]);
        assert_eq!((&state.screen, state.listed), (&Screen::Install, place.game));
        assert_eq!(state.how_installed(place.game), Installed::Wrong);
        assert!(text(&mut state).contains("its key is missing"));
    }

    #[test]
    fn it_tells_what_is_not_plain() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        let place = place("sonic1", "megadrive", 1);
        let outcomes = [
            (Outcome::Kept(place), "kept"),
            (Outcome::Already(place), "already"),
            (Outcome::Incomplete(place), "lacks"),
            (Outcome::Taken(place), "another definitive.bin"),
            (Outcome::Unclear, "Sonic 1 or 2"),
            (Outcome::Unknown, "Install games"),
            (Outcome::Failed("why".into()), "(why)"),
        ];
        for (outcome, words) in outcomes {
            state.kept(&[dropped(outcome)]);
            let text = text(&mut state);
            assert!(text.contains(words), "{text}");
            assert_eq!((&state.screen, state.focus), (&Screen::Home, 0));
        }
        state.kept(&vec![dropped(Outcome::Unknown); TOLD + 3]);
        let text = text(&mut state);
        assert_eq!(text.matches("one.zip").count(), TOLD);
        assert!(text.contains("And more: 3"), "{text}");
    }

    #[test]
    fn quitting_is_asked_first_and_no_is_the_default() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        assert_eq!(act(&mut state, &[Action::Back, Action::Accept]), None);
        assert_eq!(state.dialog, None);
        assert_eq!(act(&mut state, &[Action::Back, Action::Right, Action::Accept]), Some(Request::Quit));
    }

    #[test]
    fn nothing_moves_while_a_game_is_played() {
        let folder = Temporary::new();
        some(&folder);
        let mut state = state(&folder);
        state.playing = Some(0);
        for action in [Action::Right, Action::Back, Action::Accept, Action::Install, Action::Version] {
            assert_eq!(state.act(action), None);
        }
        assert_eq!((state.focus, state.dialog, state.screen), (0, None, Screen::Home));
    }
}
