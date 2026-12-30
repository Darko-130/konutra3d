//! The library: every figure in its own folder and those added from elsewhere.

use crate::{
    document::{LoadError, load, store},
    folders,
};
use bevy::prelude::*;
use character_core::{Character, file};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// File systems allow 255 bytes, some of them are needed for endings.
const LONGEST_NAME: usize = 200;

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub modified: SystemTime,
    pub figure: Result<Character, LoadError>,
    /// Figures that look the same share a picture.
    pub picture: u64,
    /// Outside of the library's folder.
    pub elsewhere: bool,
}

#[derive(Resource)]
pub struct Library {
    /// Whether the window shows it.
    pub open: bool,
    /// As of the last `refresh`.
    pub entries: Vec<Entry>,
    folder: Option<PathBuf>,
    /// File with the paths of figures from elsewhere.
    list: Option<PathBuf>,
}

impl Default for Library {
    fn default() -> Self {
        Self::new(
            folders::figures(),
            folders::config().map(|folder| folder.join("library.json")),
        )
    }
}

impl Library {
    fn new(folder: Option<PathBuf>, list: Option<PathBuf>) -> Self {
        Self {
            open: false,
            entries: Vec::new(),
            folder,
            list,
        }
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Creates the folder if it is missing.
    pub fn prepare(&self) -> io::Result<()> {
        self.folder().map_or(Ok(()), std::fs::create_dir_all)
    }

    /// File of a figure with this name.
    pub fn path_of(&self, name: &str) -> Option<PathBuf> {
        Some(self.folder()?.join(format!("{}.json", name.trim())))
    }

    /// Reads all figures again.
    pub fn refresh(&mut self) {
        let entry = |path: PathBuf| {
            let modified = path.metadata().and_then(|data| data.modified());
            let figure = load(&path);
            Entry {
                name: stem(&path),
                modified: modified.unwrap_or(SystemTime::UNIX_EPOCH),
                picture: figure.as_ref().map_or(0, picture_id),
                figure,
                elsewhere: !self.is_inside(&path),
                path,
            }
        };
        self.entries = self.files().into_iter().map(entry).collect();
    }

    /// Existing files, sorted by path.
    pub fn files(&self) -> Vec<PathBuf> {
        let inside = self.folder().and_then(|f| std::fs::read_dir(f).ok());
        let inside = inside.into_iter().flatten().flatten().map(|e| e.path());
        let mut files: Vec<_> = inside
            .filter(|path| path.extension().is_some_and(|e| e == "json"))
            .chain(self.added())
            .filter(|path| path.is_file())
            .collect();
        files.sort_unstable();
        files.dedup();
        files
    }

    fn is_inside(&self, path: &Path) -> bool {
        path.parent().is_some() && path.parent() == self.folder()
    }

    /// Read every time: another window may have changed it.
    fn added(&self) -> Vec<PathBuf> {
        let text = self.list.as_ref().and_then(|l| std::fs::read(l).ok());
        text.and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    fn change_added(&self, change: impl FnOnce(&mut Vec<PathBuf>)) -> Result<(), String> {
        let Some(list) = &self.list else {
            return Ok(());
        };
        let old = self.added();
        let mut new = old.clone();
        change(&mut new);
        if new == old {
            return Ok(());
        }
        if let Some(folder) = list.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_vec_pretty(&new).map_err(|e| e.to_string())?;
        store(list, &text)
    }

    /// Remembers figures that are stored elsewhere.
    pub fn add(&self, paths: &[PathBuf]) -> Result<(), String> {
        self.change_added(|added| {
            for path in paths {
                if !self.is_inside(path) && !added.contains(path) {
                    added.push(path.clone());
                }
            }
        })
    }

    /// Leaves the file where it is.
    pub fn forget(&self, path: &Path) -> Result<(), String> {
        self.change_added(|added| added.retain(|p| p != path))
    }

    /// Returns the new path. Never replaces another file.
    pub fn rename(&self, path: &Path, name: &str) -> Result<PathBuf, String> {
        let new = renamed(path, name);
        if new == path {
            return Ok(new);
        }
        if new.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists).to_string());
        }
        std::fs::rename(path, &new).map_err(|e| e.to_string())?;
        self.change_added(|added| {
            for entry in added.iter_mut().filter(|p| *p == path) {
                entry.clone_from(&new);
            }
        })?;
        Ok(new)
    }

    /// Copies a figure right next to it.
    pub fn duplicate(&self, path: &Path) -> Result<PathBuf, String> {
        let new = (2..)
            .map(|number| renamed(path, &format!("{} {number}", stem(path))))
            .find(|path| !path.exists())
            .ok_or("no free name")?;
        std::fs::copy(path, &new).map_err(|e| e.to_string())?;
        self.add(std::slice::from_ref(&new))?;
        Ok(new)
    }

    /// Moves the file to the trash of the desktop.
    pub fn trash(&self, path: &Path) -> Result<(), String> {
        trash::delete(path).map_err(|e| e.to_string())?;
        self.forget(path)
    }
}

/// Path next to `path` with another name.
pub fn renamed(path: &Path, name: &str) -> PathBuf {
    path.with_file_name(format!("{}.json", name.trim()))
}

pub fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// Whether a file can have this name.
pub fn is_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && !name.starts_with('.')
        && !name.contains(|c: char| c == '/' || c.is_control())
}

/// A new version may draw the same figure differently.
fn picture_id(character: &Character) -> u64 {
    let mut hasher = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    file::to_json(character).hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use character_core::Param;

    fn with_library(name: &str, test: impl FnOnce(&Path, &mut Library)) {
        let root = std::env::temp_dir().join(format!("konutra3d-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("elsewhere")).unwrap();
        let list = root.join("settings/library.json");
        let mut library = Library::new(Some(root.join("figures")), Some(list));
        library.prepare().unwrap();
        test(&root, &mut library);
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn write(path: &Path, weight: f32) {
        let mut character = Character::default();
        character.set(Param::Weight, weight);
        std::fs::write(path, file::to_json(&character)).unwrap();
    }

    fn names(library: &mut Library) -> Vec<String> {
        library.refresh();
        let mut names: Vec<_> = library.entries.iter().map(|e| e.name.clone()).collect();
        names.sort();
        names
    }

    #[test]
    fn figures_from_everywhere_are_listed_once() {
        with_library("list", |root, library| {
            assert!(names(library).is_empty());
            write(&library.path_of(" Anna ").unwrap(), 0.1);
            std::fs::write(library.path_of("Broken").unwrap(), "{").unwrap();
            std::fs::write(root.join("figures/notes.txt"), "").unwrap();
            let outside = root.join("elsewhere/Ben.json");
            write(&outside, 0.1);
            let inside = library.path_of("Anna").unwrap();
            for _ in 0..2 {
                library.add(&[outside.clone(), inside.clone()]).unwrap();
            }
            assert_eq!(library.added(), std::slice::from_ref(&outside));
            assert_eq!(names(library), ["Anna", "Ben", "Broken"]);
            let entry = |name: &str| library.entries.iter().find(|e| e.name == name).unwrap();
            assert!(entry("Broken").figure.is_err());
            assert!(entry("Ben").elsewhere && !entry("Anna").elsewhere);
            assert_eq!(entry("Ben").picture, entry("Anna").picture);

            library.forget(&outside).unwrap();
            assert!(outside.exists());
            assert_eq!(names(library), ["Anna", "Broken"]);
        });
    }

    #[test]
    fn renaming_and_copying_never_replace_a_file() {
        with_library("rename", |root, library| {
            let outside = root.join("elsewhere/Ben.json");
            write(&outside, 0.1);
            write(&root.join("elsewhere/Eva.json"), 0.2);
            library.add(std::slice::from_ref(&outside)).unwrap();
            assert!(library.rename(&outside, "Eva").is_err());
            assert_eq!(library.rename(&outside, "Ben"), Ok(outside.clone()));
            let new = library.rename(&outside, "Dr. No").unwrap();
            assert_eq!(new, root.join("elsewhere/Dr. No.json"));
            assert!(new.exists() && !outside.exists());
            assert_eq!(names(library), ["Dr. No"]);

            let copies = [(); 2].map(|()| library.duplicate(&new).unwrap());
            assert_eq!(copies[1], root.join("elsewhere/Dr. No 3.json"));
            assert_eq!(load(&copies[0]).unwrap(), load(&new).unwrap());
            assert_eq!(names(library), ["Dr. No", "Dr. No 2", "Dr. No 3"]);
        });
    }

    #[test]
    fn names_fit_into_the_folder() {
        for good in ["Anna", " Zoë 2 ", "Dr. No", "女"] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", "  ", ".hidden", "..", "a/b", "a\nb", &"a".repeat(300)] {
            assert!(!is_name(bad), "{bad}");
        }
    }
}
