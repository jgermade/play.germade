//! What the launcher shows, and what each action does to it.

use crate::{
    catalog::{Game, Language},
    files::{self, Status},
    input::Action,
};
use std::path::{Path, PathBuf};

/// What is over the covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    /// Whether to quit. `true`: it is on "Quit".
    Quit(bool),
    Notice {
        title: String,
        text: String,
    },
}

/// What the state asks from whoever has the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Play { game: usize, rom: PathBuf },
    Quit,
}

#[derive(Debug)]
pub struct State {
    pub games: Vec<Game>,
    pub statuses: Vec<Status>,
    pub roms: PathBuf,
    pub language: Language,
    pub focus: usize,
    pub dialog: Option<Dialog>,
    /// The game that is being opened or played.
    pub playing: Option<usize>,
    /// The hints are those of a pad, and not of the keyboard.
    pub pad: bool,
}

impl State {
    /// It starts on the first game that can be played.
    pub fn new(games: Vec<Game>, roms: PathBuf, language: Language) -> Self {
        let mut state =
            Self { games, statuses: Vec::new(), roms, language, focus: 0, dialog: None, playing: None, pad: false };
        state.look();
        let ready = |status: &Status| matches!(status, Status::Ready(_));
        state.focus = state.statuses.iter().position(ready).unwrap_or(0);
        state
    }

    /// Looks again at which files are there.
    pub fn look(&mut self) {
        self.statuses = self.games.iter().map(|game| files::status(game, &self.roms)).collect();
    }

    pub fn act(&mut self, action: Action) -> Option<Request> {
        if self.playing.is_some() {
            return None;
        }
        match (&mut self.dialog, action) {
            (Some(Dialog::Quit(on_quit)), Action::Left | Action::Right) => *on_quit = action == Action::Right,
            (Some(Dialog::Quit(true)), Action::Accept) => return Some(Request::Quit),
            (Some(Dialog::Notice { .. }), Action::Left | Action::Right) => {}
            (Some(_), _) => self.dialog = None,
            (None, Action::Left) => self.focus = self.focus.saturating_sub(1),
            (None, Action::Right) => self.focus = (self.focus + 1).min(self.games.len() - 1),
            (None, Action::Back) => self.dialog = Some(Dialog::Quit(false)),
            (None, Action::Accept) => return self.play(),
        }
        None
    }

    fn play(&mut self) -> Option<Request> {
        // The file may have been copied a moment ago.
        self.look();
        if let Status::Ready(rom) = &self.statuses[self.focus] {
            return Some(Request::Play { game: self.focus, rom: rom.clone() });
        }
        let game = &self.games[self.focus];
        self.dialog = Some(Dialog::Notice { title: game.title.clone(), text: self.needs(self.focus) });
        None
    }

    /// What is missing to play a game.
    pub fn needs(&self, index: usize) -> String {
        let (wanted, roms) = (self.games[index].main_file(), short(&self.roms));
        let label = wanted.label.get(self.language);
        match (&self.statuses[index], self.language) {
            (Status::Ready(_), _) => String::new(),
            (Status::Wrong(_), Language::English) => {
                format!("{} in {roms} is another version. It needs: {label}.", wanted.file)
            }
            (Status::Wrong(_), Language::Spanish) => {
                format!("{} en {roms} es otra versión. Necesita: {label}.", wanted.file)
            }
            (Status::Missing, Language::English) => format!("Copy it to {roms}: {label}."),
            (Status::Missing, Language::Spanish) => format!("Cópialo en {roms}: {label}."),
        }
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
fn short(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if home.is_absolute() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::games, files::tests::Temporary};
    use std::fs;

    fn state(folder: &Temporary) -> State {
        State::new(games(), folder.0.clone(), Language::English)
    }

    #[test]
    fn it_starts_on_what_can_be_played_and_stops_at_the_ends() {
        let folder = Temporary::new();
        assert_eq!(state(&folder).focus, 0);
        fs::write(folder.0.join("sf2.zip"), "").unwrap();
        let mut state = state(&folder);
        assert_eq!(state.games[state.focus].slug, "sf2");
        for _ in 0..9 {
            state.act(Action::Right);
        }
        assert_eq!(state.focus, state.games.len() - 1);
        for _ in 0..9 {
            state.act(Action::Left);
        }
        assert_eq!(state.focus, 0);
    }

    #[test]
    fn a_game_without_its_file_says_what_it_needs() {
        let folder = Temporary::new();
        let mut state = state(&folder);
        assert_eq!(state.act(Action::Accept), None);
        let Some(Dialog::Notice { text, .. }) = &state.dialog else { panic!() };
        assert!(text.contains("revision 01"), "{text}");
        // The first press only closes it.
        assert_eq!(state.act(Action::Accept), None);
        assert_eq!(state.dialog, None);
        fs::write(folder.0.join("sonic2.bin"), "other").unwrap();
        state.act(Action::Accept);
        assert!(state.needs(0).contains("another version"));
    }

    #[test]
    fn a_file_copied_later_is_seen_on_play() {
        let folder = Temporary::new();
        let mut state = state(&folder);
        state.focus = state.games.iter().position(|game| game.slug == "sf2").unwrap();
        fs::write(folder.0.join("sf2.zip"), "").unwrap();
        let play = Request::Play { game: state.focus, rom: folder.0.join("sf2.zip") };
        assert_eq!(state.act(Action::Accept), Some(play));
    }

    #[test]
    fn quitting_is_asked_first_and_no_is_the_default() {
        let folder = Temporary::new();
        let mut state = state(&folder);
        state.act(Action::Back);
        assert_eq!(state.act(Action::Accept), None);
        assert_eq!(state.dialog, None);
        state.act(Action::Back);
        state.act(Action::Right);
        assert_eq!(state.act(Action::Accept), Some(Request::Quit));
    }

    #[test]
    fn nothing_moves_while_a_game_is_played() {
        let folder = Temporary::new();
        let mut state = state(&folder);
        state.playing = Some(0);
        for action in [Action::Right, Action::Back, Action::Accept] {
            assert_eq!(state.act(action), None);
        }
        assert_eq!((state.focus, state.dialog), (0, None));
    }
}
