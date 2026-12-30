//! Undo, saving, loading, export and the question about unsaved changes.

use crate::{
    language::UiLanguage,
    library::{Library, stem},
    scene::{Figure, Shaper},
};
use bevy::{
    input::keyboard::Key,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::{PrimaryWindow, WindowCloseRequested},
};
use bevy_egui::input::EguiWantsInput;
use character_core::{
    Character, History, Language, Morpher,
    file::{self, FileError},
};
use std::path::{Path, PathBuf};

#[derive(Message, Clone, Debug, PartialEq)]
pub enum Action {
    Undo,
    Redo,
    New,
    Open,
    Save,
    SaveAs,
    Export,
    ExportGodot,
    /// Shows or hides the library.
    Library,
    /// Adds figures from elsewhere to the library.
    Add,
    OpenFile(PathBuf),
    Rename(PathBuf, String),
    Duplicate(PathBuf),
    /// Only takes the figure off the library.
    Forget(PathBuf),
    Trash(PathBuf),
    /// Asks for a new name.
    AskName(PathBuf),
    /// Answers to the question for a name when saving.
    SaveNamed(String),
    SaveElsewhere,
    /// Answers to the question.
    SaveFirst,
    Discard,
    Cancel,
}

/// What discards the figure and therefore needs a question.
#[derive(Clone, Debug, PartialEq)]
pub enum Leave {
    New,
    Open,
    OpenFile(PathBuf),
    Quit,
}

/// What the asked name is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Naming {
    Save,
    Rename(PathBuf),
}

enum Picked {
    Add(Vec<PathBuf>),
    Open(PathBuf),
    Save(PathBuf),
    Export(PathBuf),
    ExportGodot(PathBuf),
}

#[derive(Clone, Copy)]
enum Purpose {
    Add,
    Open,
    Save,
    Export,
    ExportGodot,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LoadError {
    Io(String),
    File(FileError),
}

impl LoadError {
    pub fn text(&self, language: Language) -> String {
        match self {
            Self::Io(error) => error.clone(),
            Self::File(error) => error.text(language),
        }
    }
}

/// Feedback on the last action. Kept as data so that it follows the language.
pub enum Message {
    NewFigure,
    Loaded(String),
    LoadFailed(LoadError),
    Saved(String),
    SaveFailed(String),
    Exported(String),
    ExportedForGodot {
        file: String,
        new_settings: bool,
    },
    ExportFailed(String),
    Renamed(String),
    Duplicated(String),
    Trashed(String),
    /// Something in the library did not work.
    LibraryFailed(String),
    /// An AI agent used the tool of this name.
    Agent(String),
}

impl Message {
    fn is_error(&self) -> bool {
        matches!(
            self,
            Self::LoadFailed(_)
                | Self::SaveFailed(_)
                | Self::ExportFailed(_)
                | Self::LibraryFailed(_)
        )
    }

    pub fn text(&self, language: Language) -> String {
        let with =
            |english, german, detail: &str| format!("{}: {detail}", language.pick(english, german));
        let credit = language.pick(
            "\nPlease credit Konutra3D when you publish the figure.",
            "\nBitte nenne Konutra3D in den Credits, wenn du die Figur veröffentlichst.",
        );
        match self {
            Self::NewFigure => language.pick("New figure", "Neue Figur").into(),
            Self::Loaded(file) => with("Loaded", "Geladen", file),
            Self::LoadFailed(error) => with(
                "Loading failed",
                "Laden fehlgeschlagen",
                &error.text(language),
            ),
            Self::Saved(file) => with("Saved", "Gespeichert", file),
            Self::SaveFailed(error) => with("Saving failed", "Speichern fehlgeschlagen", error),
            Self::Exported(file) => with("Exported", "Exportiert", file) + credit,
            Self::ExportedForGodot { file, new_settings } => {
                let mut text = with("Exported for Godot", "Für Godot exportiert", file);
                if !new_settings {
                    text += language.pick(
                        ". Existing import settings were kept.",
                        ". Vorhandene Importeinstellungen bleiben.",
                    );
                }
                text + credit
            }
            Self::ExportFailed(error) => with("Export failed", "Export fehlgeschlagen", error),
            Self::Renamed(name) => with("Renamed", "Umbenannt", name),
            Self::Duplicated(name) => with("Duplicated", "Dupliziert", name),
            Self::Trashed(name) => with("Moved to the trash", "In den Papierkorb gelegt", name),
            Self::LibraryFailed(error) => with("Not possible", "Nicht möglich", error),
            Self::Agent(tool) => with("AI agent", "KI-Agent", tool),
        }
    }
}

#[derive(Resource, Default)]
pub struct Document {
    pub history: History,
    /// Feedback on the last action.
    pub message: Option<Message>,
    /// Open question before changes are lost.
    pub question: Option<Leave>,
    /// Open question for a name.
    pub naming: Option<Naming>,
    /// How to continue after saving succeeded.
    after_save: Option<Leave>,
    path: Option<PathBuf>,
    saved: Character,
    dialog: Option<Task<Option<Picked>>>,
}

pub struct DocumentPlugin;

impl Plugin for DocumentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Document>()
            .init_resource::<Library>()
            .add_message::<Action>()
            .add_systems(
                Update,
                (
                    shortcuts,
                    commit,
                    close_requested,
                    run_actions,
                    finish_dialog,
                    remember,
                    show_title,
                )
                    .chain(),
            );
    }
}

/// Checks characters, not key positions: Z and Y are swapped on German
/// keyboards.
fn shortcuts(
    keys: Res<ButtonInput<Key>>,
    codes: Res<ButtonInput<KeyCode>>,
    egui: Res<EguiWantsInput>,
    document: Res<Document>,
    library: Res<Library>,
    mut actions: MessageWriter<Action>,
) {
    let ctrl = codes.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let asking = document.question.is_some() || document.naming.is_some();
    if !ctrl || egui.wants_keyboard_input() || asking {
        return;
    }
    let shift = codes.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for key in keys.get_just_pressed() {
        let Key::Character(text) = key else { continue };
        let text = text.to_lowercase();
        // It covers the figure, so nothing should happen to it.
        if library.open && text != "l" {
            continue;
        }
        actions.write(match (text.as_str(), shift) {
            ("l", _) => Action::Library,
            ("z", false) => Action::Undo,
            ("z", true) | ("y", _) => Action::Redo,
            ("n", _) => Action::New,
            ("o", _) => Action::Open,
            ("e", _) => Action::Export,
            ("g", _) => Action::ExportGodot,
            ("s", false) => Action::Save,
            ("s", true) => Action::SaveAs,
            _ => continue,
        });
    }
}

/// A whole mouse drag or a finished text input is one step.
fn commit(
    figure: Res<Figure>,
    buttons: Res<ButtonInput<MouseButton>>,
    egui: Res<EguiWantsInput>,
    mut document: ResMut<Document>,
) {
    let busy = buttons.get_pressed().len() > 0 || egui.wants_keyboard_input();
    if !busy && figure.0 != *document.history.current() {
        document.history.commit(&figure.0);
    }
}

/// Bevy does not close the window itself, see `main`.
fn close_requested(
    mut requests: MessageReader<WindowCloseRequested>,
    mut document: ResMut<Document>,
    mut figure: ResMut<Figure>,
    mut exit: MessageWriter<AppExit>,
) {
    if requests.read().count() > 0 {
        document.leave(Leave::Quit, &mut figure, &mut exit);
    }
}

fn run_actions(
    mut actions: MessageReader<Action>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut document: ResMut<Document>,
    mut library: ResMut<Library>,
    mut figure: ResMut<Figure>,
    mut exit: MessageWriter<AppExit>,
) {
    for action in actions.read().cloned() {
        // In the middle of a drag a step would be lost.
        if buttons.get_pressed().len() > 0 && matches!(action, Action::Undo | Action::Redo) {
            continue;
        }
        let document = &mut *document;
        match action {
            Action::Undo => {
                if let Some(character) = document.history.undo() {
                    figure.0 = character.clone();
                }
            }
            Action::Redo => {
                if let Some(character) = document.history.redo() {
                    figure.0 = character.clone();
                }
            }
            Action::New => document.leave(Leave::New, &mut figure, &mut exit),
            Action::Open => document.leave(Leave::Open, &mut figure, &mut exit),
            Action::Save => document.save_or_ask(&figure.0, &library),
            Action::SaveAs => document.ask_name(&library),
            Action::SaveNamed(name) => {
                if let Some(path) = library.path_of(&name) {
                    // Saving reports what is wrong with the folder.
                    let _ = library.prepare();
                    document.save(&path, &figure.0);
                }
                document.naming = None;
            }
            Action::SaveElsewhere => {
                document.naming = None;
                document.ask(Purpose::Save);
            }
            Action::Export => document.ask(Purpose::Export),
            Action::ExportGodot => document.ask(Purpose::ExportGodot),
            Action::SaveFirst => {
                document.after_save = document.question.take();
                document.save_or_ask(&figure.0, &library);
            }
            Action::Discard => {
                if let Some(leave) = document.question.take() {
                    document.proceed(leave, &mut figure, &mut exit);
                }
            }
            Action::Cancel => {
                document.question = None;
                document.naming = None;
            }
            Action::Library => {
                library.open = !library.open;
                if library.open {
                    library.refresh();
                }
            }
            Action::Add => document.ask(Purpose::Add),
            Action::OpenFile(path) => {
                library.open = false;
                document.leave(Leave::OpenFile(path), &mut figure, &mut exit);
            }
            Action::AskName(path) => document.naming = Some(Naming::Rename(path)),
            Action::Rename(path, name) => {
                let new = library.rename(&path, &name);
                if let Ok(new) = &new
                    && document.path.as_ref() == Some(&path)
                {
                    document.path = Some(new.clone());
                }
                document.naming = None;
                document.tell(&mut library, new.map(|path| Message::Renamed(stem(&path))));
            }
            Action::Duplicate(path) => {
                let new = library.duplicate(&path);
                document.tell(
                    &mut library,
                    new.map(|path| Message::Duplicated(stem(&path))),
                );
            }
            Action::Forget(path) => {
                if let Err(error) = library.forget(&path) {
                    document.message = Some(Message::LibraryFailed(error));
                }
                library.refresh();
            }
            Action::Trash(path) => {
                let done = library.trash(&path);
                if done.is_ok() && document.path.as_ref() == Some(&path) {
                    // The figure on the screen is not stored any more.
                    document.path = None;
                    document.saved = Character::default();
                }
                document.tell(&mut library, done.map(|()| Message::Trashed(stem(&path))));
            }
        }
        document.continue_after_save(&mut figure, &mut exit);
    }
}

fn finish_dialog(
    mut document: ResMut<Document>,
    mut library: ResMut<Library>,
    mut figure: ResMut<Figure>,
    shaper: Res<Shaper>,
    mut exit: MessageWriter<AppExit>,
) {
    // Without a running dialog, do not mark anything as changed.
    if document.dialog.is_none() {
        return;
    }
    let document = &mut *document;
    let Some(picked) = document.dialog.as_mut().and_then(check_ready) else {
        return;
    };
    document.dialog = None;
    match picked {
        Some(Picked::Add(paths)) => {
            if let Err(error) = library.add(&paths) {
                document.message = Some(Message::LibraryFailed(error));
            }
            library.refresh();
        }
        Some(Picked::Open(path)) => {
            if let Some(character) = document.open(path) {
                figure.0 = character;
            }
        }
        Some(Picked::Save(path)) => document.save(&with_extension(path, "json"), &figure.0),
        Some(Picked::Export(path)) => {
            document.export(&with_extension(path, "glb"), &figure.0, &shaper.0);
        }
        Some(Picked::ExportGodot(path)) => {
            document.export_godot(&with_extension(path, "glb"), &figure.0, &shaper.0);
        }
        None => {}
    }
    document.continue_after_save(&mut figure, &mut exit);
}

/// Opened and saved figures belong to the library, wherever they are.
fn remember(document: Res<Document>, library: Res<Library>, mut known: Local<Option<PathBuf>>) {
    if document.path == *known {
        return;
    }
    known.clone_from(&document.path);
    if let Some(path) = &document.path
        && let Err(error) = library.add(std::slice::from_ref(path))
    {
        warn!("could not add the figure to the library: {error}");
    }
}

impl Document {
    /// Reports what happened in the library and shows its new state.
    fn tell(&mut self, library: &mut Library, result: Result<Message, String>) {
        self.message = Some(result.unwrap_or_else(Message::LibraryFailed));
        library.refresh();
    }

    pub fn is_unsaved(&self, character: &Character) -> bool {
        *character != self.saved
    }

    /// Asks first if changes would be lost.
    fn leave(
        &mut self,
        leave: Leave,
        figure: &mut ResMut<Figure>,
        exit: &mut MessageWriter<AppExit>,
    ) {
        if self.is_unsaved(&figure.0) {
            self.question = Some(leave);
        } else {
            self.proceed(leave, figure, exit);
        }
    }

    fn proceed(
        &mut self,
        leave: Leave,
        figure: &mut ResMut<Figure>,
        exit: &mut MessageWriter<AppExit>,
    ) {
        match leave {
            Leave::New => {
                figure.0 = Character::default();
                self.saved = Character::default();
                self.path = None;
                self.message = Some(Message::NewFigure);
            }
            Leave::Open => self.ask(Purpose::Open),
            Leave::OpenFile(path) => {
                if let Some(character) = self.open(path) {
                    figure.0 = character;
                }
            }
            Leave::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }

    /// Continues with “New”, “Open” or quitting once saving has succeeded.
    /// After a cancel or an error everything stays as it is.
    fn continue_after_save(
        &mut self,
        figure: &mut ResMut<Figure>,
        exit: &mut MessageWriter<AppExit>,
    ) {
        if self.dialog.is_some() || self.naming.is_some() {
            return;
        }
        if let Some(leave) = self.after_save.take()
            && !self.is_unsaved(&figure.0)
        {
            self.proceed(leave, figure, exit);
        }
    }

    fn save_or_ask(&mut self, character: &Character, library: &Library) {
        match self.path.clone() {
            Some(path) => self.save(&path, character),
            None => self.ask_name(library),
        }
    }

    /// Without a folder for the library, only a file dialog helps.
    fn ask_name(&mut self, library: &Library) {
        if library.folder().is_some() {
            self.naming = Some(Naming::Save);
        } else {
            self.ask(Purpose::Save);
        }
    }

    /// Opens a file dialog without blocking the display.
    fn ask(&mut self, purpose: Purpose) {
        if self.dialog.is_some() {
            return;
        }
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(|| "character".into(), |stem| stem.to_string_lossy());
        let (filter, extension) = match purpose {
            Purpose::Add | Purpose::Open | Purpose::Save => ("Konutra3D", "json"),
            Purpose::Export | Purpose::ExportGodot => ("glTF (GLB)", "glb"),
        };
        let dialog = rfd::AsyncFileDialog::new().add_filter(filter, &[extension]);
        let file_name = format!("{name}.{extension}");
        self.dialog = Some(AsyncComputeTaskPool::get().spawn(async move {
            let file = match purpose {
                Purpose::Add => {
                    let files = dialog.pick_files().await?;
                    let paths = files.iter().map(|file| file.path().to_owned());
                    return Some(Picked::Add(paths.collect()));
                }
                Purpose::Open => dialog.pick_file().await?,
                Purpose::Save | Purpose::Export | Purpose::ExportGodot => {
                    dialog.set_file_name(file_name).save_file().await?
                }
            };
            let path = file.path().to_owned();
            Some(match purpose {
                Purpose::Add => Picked::Add(vec![path]),
                Purpose::Open => Picked::Open(path),
                Purpose::Save => Picked::Save(path),
                Purpose::Export => Picked::Export(path),
                Purpose::ExportGodot => Picked::ExportGodot(path),
            })
        }));
    }

    pub fn export(&mut self, path: &Path, character: &Character, morpher: &Morpher) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let glb = glb_export::to_glb(morpher, character, &name);
        self.message = Some(match store(path, &glb) {
            Ok(()) => Message::Exported(name_of(path)),
            Err(error) => Message::ExportFailed(error),
        });
    }

    pub fn export_godot(&mut self, path: &Path, character: &Character, morpher: &Morpher) {
        self.message = Some(match store_for_godot(path, character, morpher) {
            Ok(new_settings) => Message::ExportedForGodot {
                file: name_of(path),
                new_settings,
            },
            Err(error) => Message::ExportFailed(error),
        });
    }

    pub fn open(&mut self, path: PathBuf) -> Option<Character> {
        match load(&path) {
            Ok(character) => {
                self.message = Some(Message::Loaded(name_of(&path)));
                self.saved = character.clone();
                self.path = Some(path);
                Some(character)
            }
            Err(error) => {
                self.message = Some(Message::LoadFailed(error));
                None
            }
        }
    }

    /// Outcome of the last action in English.
    pub fn outcome(&self) -> Result<String, String> {
        let message = self.message.as_ref();
        let text = message.map_or_else(String::new, |m| m.text(Language::English));
        if message.is_some_and(Message::is_error) {
            Err(text)
        } else {
            Ok(text)
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn save(&mut self, path: &Path, character: &Character) {
        match store(path, file::to_json(character).as_bytes()) {
            Ok(()) => {
                self.message = Some(Message::Saved(name_of(path)));
                self.saved = character.clone();
                self.path = Some(path.to_owned());
            }
            Err(error) => self.message = Some(Message::SaveFailed(error)),
        }
    }
}

pub fn load(path: &Path) -> Result<Character, LoadError> {
    let text = std::fs::read_to_string(path).map_err(|e| LoadError::Io(e.to_string()))?;
    file::from_json(&text).map_err(LoadError::File)
}

/// Returns whether the import settings were written too. Existing ones are
/// kept: Godot stores the file's identifier and the user's changes in them.
fn store_for_godot(path: &Path, character: &Character, morpher: &Morpher) -> Result<bool, String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut settings = path.as_os_str().to_owned();
    settings.push(".import");
    let settings = PathBuf::from(settings);
    let new = !settings.exists();
    // Settings first, so that Godot never reads the figure without them.
    if new {
        store(
            &settings,
            glb_export::godot_import_settings(morpher).as_bytes(),
        )?;
    }
    store(path, &glb_export::to_godot_glb(morpher, character, &name))?;
    Ok(new)
}

/// Writes next to the file first and then swaps. This keeps the old file intact
/// if writing fails.
pub fn store(path: &Path, content: &[u8]) -> Result<(), String> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, content)
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|e| {
            // The remainder is worthless; the actual error is reported.
            let _ = std::fs::remove_file(&temporary);
            e.to_string()
        })
}

fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension(extension)
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn show_title(
    document: Res<Document>,
    figure: Res<Figure>,
    language: Res<UiLanguage>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    if !document.is_changed() && !figure.is_changed() && !language.is_changed() {
        return;
    }
    let name = document
        .path
        .as_deref()
        .map_or_else(|| language.0.pick("Untitled", "Unbenannt").into(), name_of);
    let mark = if figure.0 == document.saved {
        ""
    } else {
        "• "
    };
    let title = format!("{mark}{name} – Konutra3D");
    if window.title != title {
        window.title = title;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use character_core::Param;

    #[test]
    fn saved_files_load_again_and_leave_nothing_behind() {
        let folder = std::env::temp_dir().join(format!("konutra3d-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("figure.json");
        let mut character = Character::default();
        for weight in [0.1, 0.7] {
            character.set(Param::Weight, weight);
            store(&path, file::to_json(&character).as_bytes()).unwrap();
        }
        assert_eq!(load(&path).unwrap(), character);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert!(store(&folder.join("missing/figure.json"), b"").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn godot_settings_are_never_overwritten() {
        let folder = std::env::temp_dir().join(format!("konutra3d-godot-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("figure.glb");
        let settings = folder.join("figure.glb.import");
        let morpher = Morpher::embedded().unwrap();
        let store = || store_for_godot(&path, &Character::default(), &morpher);
        assert_eq!(store(), Ok(true));
        std::fs::write(&settings, "custom").unwrap();
        assert_eq!(store(), Ok(false));
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), "custom");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn names_get_an_extension() {
        assert_eq!(with_extension("a".into(), "glb"), PathBuf::from("a.glb"));
        assert_eq!(
            with_extension("a.json".into(), "json"),
            PathBuf::from("a.json")
        );
    }
}
