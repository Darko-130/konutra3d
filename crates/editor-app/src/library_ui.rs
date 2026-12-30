//! Window of the library and the question for a name.

use crate::{
    document::{Action, Document, Naming},
    language::UiLanguage,
    library::{Entry, Library, is_name, renamed, stem},
    studio::{Pictures, SIZE, VIEWS},
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{
        self,
        containers::menu::MenuButton,
        text::{CCursor, CCursorRange},
    },
};
use character_core::Language;
use std::{cmp::Reverse, path::PathBuf};

const PICTURE_WIDTH: f32 = 150.0;
const PICTURE_HEIGHT: f32 = PICTURE_WIDTH * SIZE.y as f32 / SIZE.x as f32;
const NAME_HEIGHT: f32 = 26.0;
const GAP: f32 = 10.0;
/// Between the library and the edge of the window.
const MARGIN: f32 = 32.0;

/// How the library shows the figures.
#[derive(Default)]
pub struct Show {
    search: String,
    by_name: bool,
    /// Index in `VIEWS`.
    view: usize,
}

pub fn window(
    mut contexts: EguiContexts,
    library: Res<Library>,
    document: Res<Document>,
    language: Res<UiLanguage>,
    mut pictures: ResMut<Pictures>,
    mut show: Local<Show>,
    mut actions: MessageWriter<Action>,
) -> Result {
    if !library.open {
        // Next time, all figures should be there again.
        show.search.clear();
        return Ok(());
    }
    let lang = language.0;
    let ctx = contexts.ctx_mut()?;
    let size = ctx.viewport_rect().size() - egui::Vec2::splat(2.0 * MARGIN);
    let modal = egui::Modal::new("library".into()).show(ctx, |ui| {
        ui.set_min_size(size);
        ui.set_max_size(size);
        ui.horizontal(|ui| {
            ui.heading(lang.pick("Library", "Bibliothek"));
            if let Some(message) = &document.message {
                ui.weak(message.text(lang).replace('\n', " · "));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(lang.pick("Close", "Schließen")).clicked() {
                    actions.write(Action::Library);
                }
            });
        });
        ui.add_space(4.0);
        controls(ui, lang, &mut show, &mut actions);
        ui.separator();
        let entries = chosen(&library.entries, &show);
        if entries.is_empty() {
            empty(ui, lang, &library);
            return;
        }
        let columns = (ui.available_width() / (PICTURE_WIDTH + GAP))
            .floor()
            .max(1.0) as usize;
        ui.spacing_mut().item_spacing = egui::Vec2::splat(GAP);
        let rows = entries.len().div_ceil(columns);
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            PICTURE_HEIGHT + NAME_HEIGHT,
            rows,
            |ui, visible| {
                for row in visible {
                    ui.horizontal(|ui| {
                        for entry in entries.iter().skip(row * columns).take(columns) {
                            let current = document.path() == Some(&entry.path);
                            card(
                                ui,
                                lang,
                                entry,
                                current,
                                show.view,
                                &mut pictures,
                                &mut actions,
                            );
                        }
                    });
                }
            },
        );
    });
    // Questions on top of the library take the key first.
    let asking = document.naming.is_some() || document.question.is_some();
    if modal.should_close() && !asking {
        actions.write(Action::Library);
    }
    Ok(())
}

fn controls(
    ui: &mut egui::Ui,
    lang: Language,
    show: &mut Show,
    actions: &mut MessageWriter<Action>,
) {
    ui.horizontal(|ui| {
        let hint = lang.pick("Search", "Suchen");
        ui.add(
            egui::TextEdit::singleline(&mut show.search)
                .hint_text(hint)
                .desired_width(180.0),
        );
        ui.separator();
        for (by_name, name) in [
            (false, lang.pick("Newest first", "Neueste zuerst")),
            (true, lang.pick("By name", "Nach Name")),
        ] {
            ui.selectable_value(&mut show.by_name, by_name, name);
        }
        ui.separator();
        for (index, view) in VIEWS.into_iter().enumerate() {
            ui.selectable_value(&mut show.view, index, view.label(lang));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let add = ui.button(lang.pick("Add figures …", "Figuren hinzufügen …"));
            let add = add.on_hover_text(lang.pick(
                "Shows figures from other folders here too. The files stay where they are.",
                "Zeigt auch Figuren aus anderen Ordnern. Die Dateien bleiben, wo sie sind.",
            ));
            if add.clicked() {
                actions.write(Action::Add);
            }
        });
    });
}

/// Entries that match the search, in the chosen order.
fn chosen<'a>(entries: &'a [Entry], show: &Show) -> Vec<&'a Entry> {
    let wanted = show.search.trim().to_lowercase();
    let mut chosen: Vec<_> = entries
        .iter()
        .filter(|entry| entry.name.to_lowercase().contains(&wanted))
        .collect();
    if show.by_name {
        chosen.sort_by_cached_key(|entry| entry.name.to_lowercase());
    } else {
        chosen.sort_by_key(|entry| Reverse(entry.modified));
    }
    chosen
}

fn empty(ui: &mut egui::Ui, lang: Language, library: &Library) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        if !library.entries.is_empty() {
            ui.label(lang.pick(
                "No figure has a name like this.",
                "Keine Figur hat so einen Namen.",
            ));
            return;
        }
        ui.label(lang.pick(
            "There are no figures here yet.",
            "Hier sind noch keine Figuren.",
        ));
        ui.weak(lang.pick(
            "“Save” puts the current figure here. “Add figures …” brings in \
             figures you saved earlier.",
            "„Speichern“ legt die aktuelle Figur hier ab. „Figuren hinzufügen …“ holt \
             Figuren dazu, die du früher gespeichert hast.",
        ));
    });
}

fn card(
    ui: &mut egui::Ui,
    lang: Language,
    entry: &Entry,
    current: bool,
    view: usize,
    pictures: &mut Pictures,
    actions: &mut MessageWriter<Action>,
) {
    let size = egui::vec2(PICTURE_WIDTH, PICTURE_HEIGHT + NAME_HEIGHT);
    let (rect, card) = ui.allocate_exact_size(size, egui::Sense::click());
    let (above, below) = rect.split_top_bottom_at_y(rect.top() + PICTURE_HEIGHT);
    let visuals = ui.style().interact_selectable(&card, current);
    ui.painter().rect_filled(rect, 4.0, visuals.weak_bg_fill);

    match &entry.figure {
        Ok(character) => {
            if let Some(texture) = pictures.get(entry.picture, character) {
                let width = 1.0 / VIEWS.len() as f32;
                let left = view as f32 * width;
                let part =
                    egui::Rect::from_min_max(egui::pos2(left, 0.0), egui::pos2(left + width, 1.0));
                let above = above.shrink(2.0);
                ui.painter()
                    .image(texture.id(), above, part, egui::Color32::WHITE);
            } else {
                ui.put(above, egui::Spinner::new());
            }
        }
        Err(error) => {
            let text = lang.pick("Cannot be read", "Nicht lesbar");
            let text = format!("{text}:\n{}", error.text(lang));
            let color = ui.visuals().error_fg_color;
            let label = egui::Label::new(egui::RichText::new(text).color(color));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(above.shrink(8.0))
                    .layout(egui::Layout::top_down(egui::Align::Center)),
                |ui| ui.add(label.wrap().selectable(false)),
            );
        }
    }
    let (name, more) = below.split_left_right_at_x(below.right() - NAME_HEIGHT);
    let label = egui::Label::new(egui::RichText::new(&entry.name).color(visuals.text_color()));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(name.shrink2(egui::vec2(6.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| ui.add(label.truncate().selectable(false)),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(more)
            .layout(egui::Layout::centered_and_justified(
                egui::Direction::LeftToRight,
            )),
        |ui| MenuButton::new("…").ui(ui, |ui| menu(ui, lang, entry, actions)),
    );
    card.context_menu(|ui| menu(ui, lang, entry, actions));
    let card = card.on_hover_text(entry.path.display().to_string());
    if card.clicked() && entry.figure.is_ok() {
        actions.write(Action::OpenFile(entry.path.clone()));
    }
}

type FileAction = fn(PathBuf) -> Action;

fn menu(ui: &mut egui::Ui, lang: Language, entry: &Entry, actions: &mut MessageWriter<Action>) {
    let path = || entry.path.clone();
    let mut choices: Vec<(&str, FileAction)> = Vec::new();
    if entry.figure.is_ok() {
        choices.push((lang.pick("Open", "Öffnen"), Action::OpenFile));
        choices.push((lang.pick("Duplicate", "Duplizieren"), Action::Duplicate));
    }
    choices.push((lang.pick("Rename …", "Umbenennen …"), Action::AskName));
    if entry.elsewhere {
        let name = lang.pick("Remove from the library", "Aus der Bibliothek nehmen");
        choices.push((name, Action::Forget));
    }
    let name = lang.pick("Move to the trash", "In den Papierkorb legen");
    choices.push((name, Action::Trash));
    for (name, action) in choices {
        if ui.button(name).clicked() {
            actions.write(action(path()));
        }
    }
}

pub struct Typed {
    naming: Naming,
    name: String,
    /// Whether the keyboard has reached the text.
    ready: bool,
}

/// Asks for a name when saving or renaming.
pub fn name_question(
    mut contexts: EguiContexts,
    document: Res<Document>,
    library: Res<Library>,
    language: Res<UiLanguage>,
    mut typed: Local<Option<Typed>>,
    mut actions: MessageWriter<Action>,
) -> Result {
    let lang = language.0;
    let Some(naming) = &document.naming else {
        *typed = None;
        return Ok(());
    };
    if typed.as_ref().is_none_or(|typed| typed.naming != *naming) {
        let old = match naming {
            Naming::Save => document.path().map(stem),
            Naming::Rename(path) => Some(stem(path)),
        };
        *typed = Some(Typed {
            naming: naming.clone(),
            name: old.unwrap_or_default(),
            ready: false,
        });
    }
    let Some(Typed { name, ready, .. }) = &mut *typed else {
        return Ok(());
    };
    let modal = egui::Modal::new("name".into()).show(contexts.ctx_mut()?, |ui| {
        ui.set_width(380.0);
        ui.heading(match naming {
            Naming::Save => lang.pick("Save in the library", "In der Bibliothek speichern"),
            Naming::Rename(_) => lang.pick("Rename figure", "Figur umbenennen"),
        });
        ui.add_space(6.0);
        let hint = lang.pick("Name of the figure", "Name der Figur");
        let mut output = egui::TextEdit::singleline(name)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .show(ui);
        let input = &output.response.response;
        let entered = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !*ready {
            // In its first frame, a window cannot take the keyboard yet.
            *ready = input.has_focus();
            input.request_focus();
            let all = CCursorRange::two(CCursor::new(0), CCursor::new(name.chars().count()));
            output.state.cursor.set_char_range(Some(all));
            output.state.store(ui.ctx(), input.id);
        }

        let target = match naming {
            Naming::Save => library.path_of(name),
            Naming::Rename(path) => Some(renamed(path, name)),
        };
        let valid = is_name(name);
        let own = match naming {
            Naming::Save => document.path(),
            Naming::Rename(path) => Some(path.as_path()),
        };
        let taken = valid && target.is_some_and(|path| path.exists() && Some(&*path) != own);
        let replaces = taken && *naming == Naming::Save;
        let problem = if taken {
            lang.pick(
                "There is already a figure with this name.",
                "Es gibt schon eine Figur mit diesem Namen.",
            )
        } else if !valid && !name.trim().is_empty() {
            lang.pick(
                "A name cannot be very long, contain “/” or start with a dot.",
                "Ein Name darf nicht sehr lang sein, kein „/“ enthalten und nicht mit \
                 einem Punkt beginnen.",
            )
        } else {
            ""
        };
        ui.colored_label(ui.visuals().warn_fg_color, problem);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let done = match naming {
                Naming::Save if replaces => lang.pick("Replace", "Ersetzen"),
                Naming::Save => lang.pick("Save", "Speichern"),
                Naming::Rename(_) => lang.pick("Rename", "Umbenennen"),
            };
            let possible = valid && (!taken || replaces);
            let clicked = ui.add_enabled(possible, egui::Button::new(done)).clicked();
            // Replacing takes a deliberate click.
            if clicked || entered && possible && !replaces {
                let name = name.trim().to_owned();
                actions.write(match naming {
                    Naming::Save => Action::SaveNamed(name),
                    Naming::Rename(path) => Action::Rename(path.clone(), name),
                });
            } else if entered {
                input.request_focus();
            }
            if *naming == Naming::Save {
                let elsewhere = lang.pick("Other folder …", "Anderer Ordner …");
                if ui.button(elsewhere).clicked() {
                    actions.write(Action::SaveElsewhere);
                }
            }
            if ui.button(lang.pick("Cancel", "Abbrechen")).clicked() {
                actions.write(Action::Cancel);
            }
        });
    });
    if modal.should_close() {
        actions.write(Action::Cancel);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::LoadError;
    use std::time::{Duration, SystemTime};

    #[test]
    fn search_and_order_work_together() {
        let entry = |name: &str, age: u64| Entry {
            path: name.into(),
            name: name.into(),
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(age),
            figure: Err(LoadError::Io(String::new())),
            picture: 0,
            elsewhere: false,
        };
        let entries = [entry("ben", 3), entry("Anna", 1), entry("Hanna", 2)];
        let names = |search: &str, by_name| {
            let show = Show {
                search: search.into(),
                by_name,
                view: 0,
            };
            let chosen = chosen(&entries, &show).into_iter();
            chosen.map(|e| e.name.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(names("", false), ["ben", "Hanna", "Anna"]);
        assert_eq!(names("", true), ["Anna", "ben", "Hanna"]);
        assert_eq!(names(" ANNA", true), ["Anna", "Hanna"]);
        assert!(names("x", true).is_empty());
    }
}
