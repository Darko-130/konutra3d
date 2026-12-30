//! Remembers the chosen language between sessions.

use crate::folders;
use bevy::prelude::*;
use character_core::Language;
use std::{io, path::PathBuf};

/// Language of the user interface.
#[derive(Resource)]
pub struct UiLanguage(pub Language);

pub struct LanguagePlugin;

impl Plugin for LanguagePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(UiLanguage(load().unwrap_or_default()))
            .add_systems(
                Update,
                store.run_if(
                    resource_changed::<UiLanguage>.and_then(not(resource_added::<UiLanguage>)),
                ),
            );
    }
}

fn settings_file() -> Option<PathBuf> {
    Some(folders::config()?.join("language"))
}

fn load() -> Option<Language> {
    let code = std::fs::read_to_string(settings_file()?).ok()?;
    Language::from_code(code.trim())
}

fn store(language: Res<UiLanguage>) {
    let write = |path: PathBuf| -> io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, language.0.code())
    };
    // The switch still works for this session.
    if let Some(Err(error)) = settings_file().map(write) {
        warn!("could not remember the language: {error}");
    }
}
