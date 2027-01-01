//! The games, as the web's catalog has them (`scripts/export-desktop-catalog.mjs`).

use serde::Deserialize;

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

/// A file that the player brings.
#[derive(Debug, Clone, Deserialize)]
pub struct GameFile {
    pub file: String,
    pub accept: Vec<String>,
    pub sha256: Option<String>,
    /// Of an arcade set, the CRC-32 of each file that has to be in the `.zip`, as `0a1b2c3d`.
    #[serde(default)]
    pub crc32: Vec<String>,
    pub label: Text,
    pub optional: bool,
}

/// The program that plays it, and what that program needs to be told.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "program", rename_all = "kebab-case")]
pub enum Run {
    /// Its name of the game, and the name it wants for the ROM.
    RsdkAir {
        game: String,
        rom: String,
    },
    Fightnow,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Game {
    pub slug: String,
    pub title: String,
    pub year: u32,
    pub description: Text,
    pub cover: String,
    pub accent: String,
    pub engine: String,
    pub files: Vec<GameFile>,
    pub run: Run,
}

impl Game {
    /// The file it cannot do without.
    pub fn main_file(&self) -> &GameFile {
        self.files.iter().find(|file| !file.optional).unwrap_or(&self.files[0])
    }

    /// Its colour, `#rrggbb`.
    pub fn accent(&self) -> [u8; 3] {
        let digits = self.accent.trim_start_matches('#');
        let [_, r, g, b] = u32::from_str_radix(digits, 16).unwrap_or(0x33_41_55).to_be_bytes();
        [r, g, b]
    }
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
        for game in games {
            assert!(!game.main_file().optional, "{}", game.slug);
            assert!(!game.main_file().label.get(Language::Spanish).is_empty());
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
