//! The games, as the web's catalog has them (`scripts/export-desktop-catalog.mjs`).

use crate::pack::Pack;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Spanish,
}

impl Language {
    /// From the value of `LANG` and its like: `es_ES.UTF-8`.
    pub fn of_locale(locale: &str) -> Self {
        let name = locale.split(['_', '.', '@', '-']).next().unwrap_or_default();
        if name.eq_ignore_ascii_case("es") { Self::Spanish } else { Self::English }
    }

    /// The system's. The first of the variables that says something counts, as everywhere.
    pub fn of_system() -> Self {
        let said = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty());
        Self::of_locale(&said.unwrap_or_default())
    }

    pub fn pick<'a>(self, english: &'a str, spanish: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::Spanish => spanish,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Text {
    en: String,
    es: String,
}

impl Text {
    pub fn get(&self, language: Language) -> &str {
        language.pick(&self.en, &self.es)
    }
}

/// A file that the player brings. One of `sha256`, `sets`, `keys` and `pack` says how it is known.
#[derive(Debug, Clone, Deserialize)]
pub struct GameFile {
    pub file: String,
    pub accept: Vec<String>,
    pub sha256: Option<String>,
    /// Of an arcade set, the CRC-32 of each file that has to be in the `.zip`, as `0a1b2c3d`, in each of the ways that it can be. The keys of
    /// the encrypted ones can be in another file.
    #[serde(default)]
    pub sets: Vec<Vec<String>>,
    /// The CRC-32 of a key. Any of them does.
    #[serde(default)]
    pub keys: Vec<String>,
    /// Whose data it is.
    pub pack: Option<Pack>,
    pub label: Text,
    pub optional: bool,
}

/// The program that plays it, and what that program needs to be told.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "program", rename_all = "kebab-case")]
pub enum Run {
    /// Its name of the game, and the name it wants for each file.
    RsdkAir {
        game: String,
        files: BTreeMap<String, String>,
        /// It plays it with the official program of the game, that is downloaded apart.
        #[serde(default)]
        package: bool,
    },
    Fightnow,
    Gng,
}

impl Run {
    /// rsdk-air's name of the game whose program is downloaded apart, if it is.
    pub fn package(&self) -> Option<&str> {
        match self {
            Self::RsdkAir { game, package: true, .. } => Some(game),
            _ => None,
        }
    }
}

/// A way to play a game: with that engine, and those files.
#[derive(Debug, Clone, Deserialize)]
pub struct Version {
    pub id: String,
    /// Empty when there is no other.
    pub label: String,
    pub description: Text,
    pub engine: String,
    pub files: Vec<GameFile>,
    pub run: Run,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Game {
    pub slug: String,
    pub title: String,
    pub year: u32,
    pub cover: String,
    pub accent: String,
    pub versions: Vec<Version>,
}

impl Game {
    /// Its colour, `#rrggbb`.
    pub fn accent(&self) -> [u8; 3] {
        let digits = self.accent.trim_start_matches('#');
        let [_, r, g, b] = u32::from_str_radix(digits, 16).unwrap_or(0x33_41_55).to_be_bytes();
        [r, g, b]
    }
}

/// A file of a game: their places in the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub game: usize,
    pub version: usize,
    pub file: usize,
}

impl Place {
    pub fn of(self, games: &[Game]) -> &GameFile {
        &games[self.game].versions[self.version].files[self.file]
    }
}

/// Every file of every game. Two versions can want the same one.
pub fn places(games: &[Game]) -> impl Iterator<Item = (Place, &GameFile)> {
    games.iter().enumerate().flat_map(|(game, one)| {
        one.versions.iter().enumerate().flat_map(move |(version, one)| {
            one.files.iter().enumerate().map(move |(file, one)| (Place { game, version, file }, one))
        })
    })
}

pub fn games() -> Vec<Game> {
    serde_json::from_str(include_str!("../catalog.json")).expect("catalog.json is made by a script")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_can_be_read() {
        let games = games();
        assert!(!games.is_empty());
        for version in games.iter().flat_map(|game| &game.versions) {
            assert!(version.files.iter().any(|file| !file.optional), "{}", version.id);
            assert!(!version.description.get(Language::Spanish).is_empty());
        }
        for (place, file) in places(&games) {
            assert_eq!(place.of(&games).file, file.file);
            assert!(!file.label.get(Language::Spanish).is_empty());
        }
    }

    #[test]
    fn the_language_is_that_of_the_system() {
        for (locale, language) in [
            ("es_ES.UTF-8", Language::Spanish),
            ("es", Language::Spanish),
            ("est_EE", Language::English),
            ("en_US.UTF-8", Language::English),
            ("C", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(Language::of_locale(locale), language, "{locale}");
        }
    }
}
