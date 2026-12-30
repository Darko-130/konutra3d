//! Where the editor keeps its files, following the XDG Base Directory Specification.

use std::path::{Path, PathBuf};

/// Settings.
pub fn config() -> Option<PathBuf> {
    base("XDG_CONFIG_HOME", ".config")
}

/// Files that can be computed again.
pub fn cache() -> Option<PathBuf> {
    base("XDG_CACHE_HOME", ".cache")
}

/// Figures of the library. Among the documents, where people look for their work
/// and backups include it.
pub fn figures() -> Option<PathBuf> {
    let home = absolute("HOME")?;
    let settings = absolute("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let settings = std::fs::read_to_string(settings.join("user-dirs.dirs")).unwrap_or_default();
    let documents = documents(&settings, &home).unwrap_or_else(|| {
        let usual = home.join("Documents");
        if usual.is_dir() { usual } else { home }
    });
    Some(documents.join("Konutra3D"))
}

fn base(variable: &str, below_home: &str) -> Option<PathBuf> {
    let base = absolute(variable).or_else(|| Some(absolute("HOME")?.join(below_home)))?;
    Some(base.join("konutra3d"))
}

fn absolute(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(variable)?);
    path.is_absolute().then_some(path)
}

/// The desktop stores the folder in the user's language, such as `Dokumente`.
fn documents(settings: &str, home: &Path) -> Option<PathBuf> {
    let line = |line: &str| -> Option<PathBuf> {
        let value = line.trim().strip_prefix("XDG_DOCUMENTS_DIR=")?;
        let value = value.trim().trim_matches('"');
        let path = match value.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_matches('/')),
            None => value.into(),
        };
        path.is_absolute().then_some(path)
    };
    settings.lines().rev().find_map(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documents_folder_follows_the_desktop() {
        let folder = |settings: &str| documents(settings, Path::new("/home/a"));
        let german =
            "# comment\nXDG_MUSIC_DIR=\"$HOME/Musik\"\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\n";
        assert_eq!(folder(german), Some("/home/a/Dokumente".into()));
        let elsewhere = "XDG_DOCUMENTS_DIR=\"/data/My files\"";
        assert_eq!(folder(elsewhere), Some("/data/My files".into()));
        let switched_off = "XDG_DOCUMENTS_DIR=\"$HOME/\"";
        assert_eq!(folder(switched_off), Some("/home/a/".into()));
        for unusable in ["", "#XDG_DOCUMENTS_DIR=\"/x\"", "XDG_DOCUMENTS_DIR=\"x\""] {
            assert_eq!(folder(unusable), None, "{unusable}");
        }
    }
}
