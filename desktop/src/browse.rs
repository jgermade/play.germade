//! A list of folders and files of our own: in game mode there is no other, and a pad can use this one.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    pub folder: PathBuf,
    pub entries: Vec<Entry>,
    pub focus: usize,
    /// How the names of the files that are shown end.
    accept: Vec<String>,
}

impl Browser {
    pub fn new(folder: PathBuf, accept: Vec<String>) -> io::Result<Self> {
        let mut browser = Self { folder: PathBuf::new(), entries: Vec::new(), focus: 0, accept };
        browser.open(folder)?;
        Ok(browser)
    }

    /// Nothing changes if it cannot be read.
    fn open(&mut self, folder: PathBuf) -> io::Result<()> {
        let mut entries = Vec::new();
        for path in fs::read_dir(&folder)?.flatten().map(|entry| entry.path()) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let is_folder = path.is_dir();
            let ends = || self.accept.iter().any(|end| name.to_lowercase().ends_with(end));
            if !name.starts_with('.') && (is_folder || path.is_file() && ends()) {
                entries.push(Entry { name, path, is_folder });
            }
        }
        entries.sort_by_cached_key(|entry| (!entry.is_folder, entry.name.to_lowercase()));
        let up = folder.parent().map(|path| Entry { name: "..".into(), path: path.into(), is_folder: true });
        entries.splice(0..0, up);
        // Coming back from a folder, it stays on it. Else, the first thing that is not the way up.
        let from = entries.iter().position(|entry| entry.path == self.folder && entry.name != "..");
        self.focus = from.unwrap_or(1).min(entries.len().saturating_sub(1));
        (self.folder, self.entries) = (folder, entries);
        Ok(())
    }

    /// Opens the folder that it is on, or gives the file.
    pub fn choose(&mut self) -> io::Result<Option<PathBuf>> {
        let Some(entry) = self.entries.get(self.focus).cloned() else { return Ok(None) };
        if !entry.is_folder {
            return Ok(Some(entry.path));
        }
        self.open(entry.path)?;
        Ok(None)
    }

    pub fn up(&mut self) -> io::Result<()> {
        self.folder.parent().map(Path::to_path_buf).map_or(Ok(()), |folder| self.open(folder))
    }
}

/// Where it starts: the player's folder.
pub fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).filter(|path| path.is_dir()).unwrap_or_else(|| "/".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::Temporary;

    #[test]
    fn it_shows_folders_first_and_only_the_files_that_can_be() {
        let folder = Temporary::new();
        for name in ["b", "A", ".hidden"] {
            fs::create_dir(folder.0.join(name)).unwrap();
        }
        for name in ["z.BIN", "c.zip", "photo.jpg", ".x.zip", "b/in.zip"] {
            fs::write(folder.0.join(name), "").unwrap();
        }
        let mut browser = Browser::new(folder.0.clone(), vec![".bin".into(), ".zip".into()]).unwrap();
        let names = |browser: &Browser| browser.entries.iter().map(|one| one.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&browser), ["..", "A", "b", "c.zip", "z.BIN"]);
        assert_eq!(browser.focus, 1);
        browser.focus = 2;
        assert_eq!(browser.choose().unwrap(), None);
        assert_eq!(names(&browser), ["..", "in.zip"]);
        assert_eq!(browser.choose().unwrap(), Some(folder.0.join("b/in.zip")));
        // Back to the folder it was in.
        browser.up().unwrap();
        assert_eq!(browser.entries[browser.focus].name, "b");
    }

    #[test]
    fn a_folder_that_cannot_be_read_changes_nothing() {
        let folder = Temporary::new();
        fs::create_dir(folder.0.join("x")).unwrap();
        let mut browser = Browser::new(folder.0.clone(), Vec::new()).unwrap();
        let before = browser.clone();
        fs::remove_dir(folder.0.join("x")).unwrap();
        assert!(browser.choose().is_err());
        assert_eq!(browser, before);
        assert!(Browser::new("/nowhere/at/all".into(), Vec::new()).is_err());
        // An empty one only has the way up.
        let empty = Browser::new(folder.0.clone(), Vec::new()).unwrap();
        assert_eq!((empty.entries.len(), empty.focus), (1, 0));
    }
}
