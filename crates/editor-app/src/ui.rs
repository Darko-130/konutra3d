//! User interface (egui).

use crate::{
    agents::{self, Agents},
    camera::{OrbitCamera, ViewPreset},
    document::{Action, Document, Leave},
    language::UiLanguage,
    library_ui,
    motion::Playback,
    scene::{Editing, Figure, FigureHeight, Visible},
    sculpt::Sculpt,
};
use bevy::{
    camera::{CameraOutputMode, Viewport, visibility::RenderLayers},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::render_resource::BlendState,
    window::PrimaryWindow,
};
use bevy_egui::{
    EguiContexts, EguiPrimaryContextPass, PrimaryEguiContext,
    egui::{self, containers::menu::MenuButton},
};
use character_core::{
    Character, Detail, Details, Eyes, Garment, Language, Look, Outfit, Param, Region, Side, Slot,
    Style,
    animation::Motion,
    expression::EXPRESSIONS,
    features::{Feature, SHAPES, Shape},
    look::{EyeKind, SKIN_TONES},
    presets::PRESETS,
};
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

const PANEL_WIDTH: f32 = 340.0;
const NAME_WIDTH: f32 = 100.0;
/// Side of the pictures of ready-made shapes, in points.
const SHAPE_SIZE: f32 = 72.0;
/// Weakest ready-made expression.
const LEAST_STRENGTH: f32 = 0.1;

/// Which group of sliders the panel shows.
#[derive(Resource, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Body,
    Face,
    Look,
    Outfit,
    Expression,
    Motion,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .init_resource::<Tab>()
            .add_systems(Startup, spawn_ui_camera)
            .add_systems(
                EguiPrimaryContextPass,
                (
                    side_panel,
                    pointer_hint,
                    library_ui::window,
                    unsaved_question,
                    library_ui::name_question,
                )
                    .chain(),
            );
    }
}

/// A separate camera for the whole window, so that the 3D view only takes the
/// space next to the panel.
fn spawn_ui_camera(mut commands: Commands) {
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn side_panel(
    mut contexts: EguiContexts,
    diagnostics: Res<DiagnosticsStore>,
    window: Single<&Window, With<PrimaryWindow>>,
    height: Res<FigureHeight>,
    mut figure: ResMut<Figure>,
    mut editing: ResMut<Editing>,
    document: Res<Document>,
    mut actions: MessageWriter<Action>,
    mut playback: ResMut<Playback>,
    mut language: ResMut<UiLanguage>,
    mut visible: ResMut<Visible>,
    mut tab: ResMut<Tab>,
    mut agents: ResMut<Agents>,
    camera: Single<(&mut Camera, &mut OrbitCamera)>,
) -> Result {
    let (mut camera, mut orbit) = camera.into_inner();
    let lang = language.0;
    let ctx = contexts.ctx_mut()?;
    let mut root = egui::Ui::new(
        ctx.clone(),
        "root".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    let panel = egui::Panel::left("panel")
        .resizable(false)
        .exact_size(PANEL_WIDTH)
        .show(&mut root, |ui| {
            egui::Panel::bottom("status").show(ui, |ui| {
                ui.add_space(4.0);
                if let Some(message) = &document.message {
                    ui.label(message.text(lang));
                }
                ui.weak(match *tab {
                    Tab::Motion => lang.pick(
                        "Drag: rotate · Space: pause",
                        "Ziehen: drehen · Leertaste: anhalten",
                    ),
                    Tab::Expression => lang.pick("Drag: rotate", "Ziehen: drehen"),
                    Tab::Body | Tab::Face | Tab::Look | Tab::Outfit => lang.pick(
                        "Drag the body: shape · beside it: rotate",
                        "Am Körper ziehen: formen · daneben: drehen",
                    ),
                });
                ui.weak(lang.pick(
                    "Shift + drag: pan · Wheel: zoom",
                    "Umschalt + ziehen: verschieben · Mausrad: zoomen",
                ));
                ui.weak(lang.pick(
                    "Double-click a slider name: reset",
                    "Doppelklick auf Reglernamen: Standard",
                ));
                ui.horizontal(|ui| {
                    for choice in Language::ALL {
                        let button = egui::Button::selectable(choice == lang, choice.name());
                        if ui.add(button).clicked() && choice != lang {
                            language.0 = choice;
                        }
                    }
                    if let Some(fps) = diagnostics
                        .get(&FrameTimeDiagnosticsPlugin::FPS)
                        .and_then(|fps| fps.smoothed())
                    {
                        ui.weak(format!("{fps:.0} FPS"));
                    }
                    agent_menu(ui, lang, &mut agents);
                });
            });
            ui.add_space(8.0);
            document_buttons(ui, lang, &document, &mut actions);
            ui.separator();
            view_buttons(ui, lang, &mut orbit);
            ui.add_space(4.0);
            templates(ui, lang, &mut figure);
            ui.separator();
            tabs(ui, lang, &mut tab, &mut orbit);
            if playback.active != (*tab == Tab::Motion) {
                playback.active = *tab == Tab::Motion;
                playback.phase = 0.0;
            }
            ui.spacing_mut().slider_width = 130.0;
            if *tab == Tab::Motion {
                motion_controls(ui, lang, &mut playback);
            } else {
                let name = lang.pick("Height", "Körpergröße");
                ui.horizontal(|ui| {
                    ui.label(format!("{name}: {:.0} cm", height.0 * 100.0));
                    let mut wanted = *visible;
                    let hint = lang.pick(
                        "Only for this view. Exports always include everything.",
                        "Nur für diese Ansicht. Exporte enthalten immer alles.",
                    );
                    ui.checkbox(&mut wanted.colors, lang.pick("Colours", "Farben"))
                        .on_hover_text(hint);
                    if figure.0.outfit.is_dressed() {
                        ui.checkbox(&mut wanted.clothes, lang.pick("Clothes", "Kleidung"))
                            .on_hover_text(hint);
                    }
                    visible.set_if_neq(wanted);
                });
            }
            let regions = match *tab {
                Tab::Body => Region::BODY,
                Tab::Face => Region::FACE,
                Tab::Look | Tab::Outfit => &[],
                Tab::Expression => Region::EXPRESSION,
                Tab::Motion => Region::MOTION,
            };
            egui::ScrollArea::vertical()
                .id_salt(*tab as u8)
                .auto_shrink(false)
                .show(ui, |ui| {
                    // Report real changes only, otherwise every frame would be
                    // reshaped.
                    let mut edited = figure.0.clone();
                    match *tab {
                        Tab::Body | Tab::Face => symmetry(ui, lang, &mut editing, &mut edited),
                        Tab::Outfit => {
                            let put_on = slots(ui, lang, &mut edited.outfit, &Slot::CLOTHES);
                            if put_on && !visible.clothes {
                                visible.clothes = true;
                            }
                            take_off_button(ui, lang, &mut edited.outfit);
                            let worn = edited.outfit.worn();
                            credits(ui, lang, worn.filter_map(Garment::credit).collect());
                        }
                        Tab::Look => {
                            look_controls(ui, lang, &mut edited);
                            let changed = [&edited, &figure.0].map(|c| (c.look, c.outfit));
                            if changed[0] != changed[1] && !visible.colors {
                                visible.colors = true;
                            }
                        }
                        Tab::Expression => {
                            expressions(ui, lang, &mut edited);
                            symmetry(ui, lang, &mut editing, &mut edited);
                        }
                        Tab::Motion => {}
                    }
                    for &region in regions {
                        region_sliders(ui, lang, &mut edited, &editing, region);
                    }
                    if edited != figure.0 {
                        figure.0 = edited;
                    }
                });
        });

    let left = (panel.response.rect.width() * window.scale_factor()).round() as u32;
    let size = window.physical_size();
    // A minimised or very narrow window would leave no space.
    if size.x > left && size.y > 0 {
        let viewport = Viewport {
            physical_position: UVec2::new(left, 0),
            physical_size: UVec2::new(size.x - left, size.y),
            ..default()
        };
        let unchanged = camera.viewport.as_ref().is_some_and(|v| {
            v.physical_position == viewport.physical_position
                && v.physical_size == viewport.physical_size
        });
        if !unchanged {
            camera.viewport = Some(viewport);
        }
    }
    Ok(())
}

fn document_buttons(
    ui: &mut egui::Ui,
    lang: Language,
    document: &Document,
    actions: &mut MessageWriter<Action>,
) {
    let rows = [
        [
            (lang.pick("New", "Neu"), "Ctrl+N", Action::New, true),
            (
                lang.pick("Library", "Bibliothek"),
                "Ctrl+L",
                Action::Library,
                true,
            ),
            (lang.pick("Save", "Speichern"), "Ctrl+S", Action::Save, true),
        ],
        [
            (
                lang.pick("Undo", "Rückgängig"),
                "Ctrl+Z",
                Action::Undo,
                document.history.can_undo(),
            ),
            (
                lang.pick("Redo", "Wiederholen"),
                "Ctrl+Shift+Z / Ctrl+Y",
                Action::Redo,
                document.history.can_redo(),
            ),
            (
                lang.pick("Save as …", "Speichern als …"),
                "Ctrl+Shift+S",
                Action::SaveAs,
                true,
            ),
        ],
    ];
    for row in rows {
        ui.columns(3, |columns| {
            for (ui, (name, shortcut, action, enabled)) in columns.iter_mut().zip(row) {
                let hint = match lang {
                    Language::English => shortcut.into(),
                    Language::German => shortcut
                        .replace("Ctrl", "Strg")
                        .replace("Shift", "Umschalt"),
                };
                action_button(ui, name, &hint, enabled).then(|| actions.write(action));
            }
        });
    }
    let exports = [
        (
            lang.pick("Export GLB …", "GLB exportieren …"),
            lang.pick(
                "Ctrl+E: all 163 bones, for Blender for example",
                "Strg+E: alle 163 Knochen, etwa für Blender",
            ),
            Action::Export,
        ),
        (
            lang.pick("For Godot …", "Für Godot …"),
            lang.pick(
                "Ctrl+G: 56 bones matching Godot's humanoid profile.\n\
                 Best saved straight into the project folder.",
                "Strg+G: 56 Knochen nach Godots Humanoid-Profil.\n\
             Am besten direkt ins Projektverzeichnis speichern.",
            ),
            Action::ExportGodot,
        ),
    ];
    ui.columns(2, |columns| {
        for (ui, (name, hint, action)) in columns.iter_mut().zip(exports) {
            action_button(ui, name, hint, true).then(|| actions.write(action));
        }
    });
}

/// Presets and random figures. Both can be undone.
fn templates(ui: &mut egui::Ui, lang: Language, figure: &mut ResMut<Figure>) {
    ui.columns(2, |columns| {
        menu(
            &mut columns[0],
            lang.pick("Presets ⏷", "Vorlagen ⏷"),
            |ui| {
                for preset in PRESETS {
                    if ui.button(preset.name(lang)).clicked() {
                        let mut character = preset.character();
                        character.outfit = figure.0.outfit;
                        character.look = figure.0.look;
                        character.age_skin();
                        figure.0 = character;
                    }
                }
            },
        );
        menu(
            &mut columns[1],
            lang.pick("Random ⏷", "Zufall ⏷"),
            |ui| {
                let whole = [Region::BODY, Region::FACE].concat();
                for (name, regions) in [
                    (lang.pick("Whole figure", "Ganze Figur"), whole.as_slice()),
                    (lang.pick("Body only", "Nur Körper"), Region::BODY),
                    (lang.pick("Face only", "Nur Gesicht"), Region::FACE),
                ] {
                    if ui.button(name).clicked() {
                        figure.0.randomize(regions, seed());
                        if regions.len() == whole.len() {
                            figure.0.randomize_look(seed());
                        }
                    }
                }
                if ui
                    .button(lang.pick("Expression only", "Nur Gesichtsausdruck"))
                    .clicked()
                {
                    figure.0.randomize_expression(seed());
                }
                if ui
                    .button(lang.pick("Skin and eyes only", "Nur Haut und Augen"))
                    .clicked()
                {
                    figure.0.randomize_look(seed());
                }
                if ui
                    .button(lang.pick("Clothes only", "Nur Kleidung"))
                    .clicked()
                {
                    figure.0.randomize_outfit(seed());
                }
            },
        );
    });
}

fn menu(ui: &mut egui::Ui, name: &str, content: impl FnOnce(&mut egui::Ui)) {
    let button = egui::Button::new(name).min_size(egui::vec2(ui.available_width(), 26.0));
    MenuButton::from_button(button).ui(ui, content);
}

/// Lets AI agents in and shows how they connect.
fn agent_menu(ui: &mut egui::Ui, lang: Language, agents: &mut ResMut<Agents>) {
    let name = lang.pick("AI agents", "KI-Agenten");
    let mut text = egui::RichText::new(format!("{name} ⏶"));
    if agents.is_on() {
        text = text.color(egui::Color32::LIGHT_GREEN);
    }
    // Stay open while something is switched or copied.
    let config = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    MenuButton::new(text).config(config).ui(ui, |ui| {
        ui.set_width(300.0);
        let mut on = agents.is_on();
        let label = lang.pick("Allow AI agents", "KI-Agenten erlauben");
        if ui.checkbox(&mut on, label).changed() {
            agents.switch(on);
        }
        ui.weak(lang.pick(
            "Programs on this computer can then change the figure, take pictures of \
             it and open, save and export files. Ends when the window closes.",
            "Programme auf diesem Computer können dann die Figur ändern, Bilder von \
             ihr machen und Dateien öffnen, speichern und exportieren. Endet mit dem \
             Schließen des Fensters.",
        ));
        if let Some(error) = &agents.error {
            let failed = lang.pick("Not possible", "Nicht möglich");
            ui.colored_label(ui.visuals().error_fg_color, format!("{failed}: {error}"));
        }
        ui.separator();
        ui.label(agents::address());
        for (name, text) in [
            (
                lang.pick("Copy address", "Adresse kopieren"),
                agents::address(),
            ),
            (
                lang.pick(
                    "Copy command for Claude Code",
                    "Befehl für Claude Code kopieren",
                ),
                agents::claude_command(),
            ),
            (
                lang.pick(
                    "Copy configuration for other apps",
                    "Konfiguration für andere Apps kopieren",
                ),
                agents::configuration(),
            ),
        ] {
            if ui.button(name).clicked() {
                ui.copy_text(text);
            }
        }
    });
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64)
}

/// Question before unsaved changes are lost.
fn unsaved_question(
    mut contexts: EguiContexts,
    document: Res<Document>,
    language: Res<UiLanguage>,
    mut actions: MessageWriter<Action>,
) -> Result {
    let lang = language.0;
    let Some(leave) = &document.question else {
        return Ok(());
    };
    let discard = match leave {
        Leave::New | Leave::Open | Leave::OpenFile(_) => lang.pick("Discard", "Verwerfen"),
        Leave::Quit => lang.pick("Quit without saving", "Ohne Speichern beenden"),
    };
    let modal = egui::Modal::new("unsaved".into()).show(contexts.ctx_mut()?, |ui| {
        ui.set_width(380.0);
        ui.heading(lang.pick("Save changes?", "Änderungen speichern?"));
        ui.add_space(6.0);
        ui.label(lang.pick(
            "The figure has changes that are not saved yet.",
            "Die Figur hat Änderungen, die noch nicht gespeichert sind.",
        ));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            for (name, action) in [
                (lang.pick("Save", "Speichern"), Action::SaveFirst),
                (discard, Action::Discard),
                (lang.pick("Cancel", "Abbrechen"), Action::Cancel),
            ] {
                if ui.button(name).clicked() {
                    actions.write(action);
                }
            }
        });
    });
    if modal.should_close() {
        actions.write(Action::Cancel);
    }
    Ok(())
}

fn action_button(ui: &mut egui::Ui, name: &str, hint: &str, enabled: bool) -> bool {
    let button = egui::Button::new(name).min_size(egui::vec2(ui.available_width(), 24.0));
    ui.add_enabled(enabled, button)
        .on_hover_text(hint)
        .clicked()
}

fn symmetry(
    ui: &mut egui::Ui,
    lang: Language,
    editing: &mut ResMut<Editing>,
    character: &mut Character,
) {
    let mut symmetric = editing.symmetric;
    let mut side = editing.side;
    ui.horizontal(|ui| {
        ui.checkbox(&mut symmetric, lang.pick("Symmetric", "Symmetrisch"))
            .on_hover_text(lang.pick(
                "Off: shape arms, legs, eyes, cheeks and ears per side.\n\
                 Turning it on copies the chosen side to the other.",
                "Aus: Arme, Beine, Augen, Wangen und Ohren je Seite formen.\n\
                 Beim Einschalten übernimmt die Figur die gewählte Seite.",
            ));
        if !symmetric {
            ui.selectable_value(&mut side, Side::Left, lang.pick("Left", "Links"));
            ui.selectable_value(&mut side, Side::Right, lang.pick("Right", "Rechts"))
                .on_hover_text(lang.pick("From the figure's point of view", "Aus Sicht der Figur"));
        }
    });
    if symmetric && !editing.symmetric {
        character.mirror_from(side);
    }
    if symmetric != editing.symmetric || side != editing.side {
        editing.symmetric = symmetric;
        editing.side = side;
    }
}

/// Shows next to the mouse pointer what a drag changes.
fn pointer_hint(
    mut contexts: EguiContexts,
    sculpt: Res<Sculpt>,
    language: Res<UiLanguage>,
    window: Single<&Window, With<PrimaryWindow>>,
) -> Result {
    let (Some([sideways, up]), Some(cursor)) = (sculpt.params, window.cursor_position()) else {
        return Ok(());
    };
    let lang = language.0;
    let name = |param: Param| format!("{}: {}", param.region().label(lang), param.label(lang));
    egui::Area::new("hint".into())
        .fixed_pos(egui::pos2(cursor.x + 18.0, cursor.y + 18.0))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .show(contexts.ctx_mut()?, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(260.0);
                ui.label(format!("↔ {}", name(sideways)));
                ui.label(format!("↕ {}", name(up)));
            });
        });
    Ok(())
}

fn view_buttons(ui: &mut egui::Ui, lang: Language, orbit: &mut OrbitCamera) {
    ui.columns(2, |columns| {
        for (index, (preset, _)) in ViewPreset::ALL.into_iter().enumerate() {
            let ui = &mut columns[index % 2];
            let button = egui::Button::new(preset.label(lang))
                .shortcut_text(egui::RichText::new((index + 1).to_string()).strong())
                .min_size(egui::vec2(ui.available_width(), 26.0));
            if ui.add(button).clicked() {
                orbit.show(preset);
            }
        }
    });
}

/// On a change the camera moves to the matching view.
fn tabs(ui: &mut egui::Ui, lang: Language, tab: &mut Tab, orbit: &mut OrbitCamera) {
    ui.columns(3, |columns| {
        for (index, (target, name, view)) in [
            (Tab::Body, lang.pick("Body", "Körper"), ViewPreset::Body),
            (Tab::Face, lang.pick("Face", "Gesicht"), ViewPreset::Face),
            (Tab::Look, "Look", ViewPreset::Face),
            (
                Tab::Outfit,
                lang.pick("Clothes", "Kleidung"),
                ViewPreset::Body,
            ),
            (
                Tab::Expression,
                lang.pick("Expression", "Mimik"),
                ViewPreset::Face,
            ),
            (
                Tab::Motion,
                lang.pick("Motion", "Bewegung"),
                ViewPreset::Body,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let ui = &mut columns[index % 3];
            let button = egui::Button::selectable(*tab == target, name)
                .min_size(egui::vec2(ui.available_width(), 26.0));
            if ui.add(button).clicked() && *tab != target {
                *tab = target;
                orbit.show(view);
            }
        }
    });
}

/// Who has to be named when the figure is published.
fn credits(ui: &mut egui::Ui, lang: Language, credits: Vec<String>) {
    if credits.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.weak(lang.pick(
        "Please name the author when you publish the figure:",
        "Bitte beim Veröffentlichen der Figur den Urheber nennen:",
    ));
    for credit in credits {
        ui.weak(credit);
    }
}

/// Skin, lips, eyes, eyebrows and eyelashes.
fn look_controls(ui: &mut egui::Ui, lang: Language, character: &mut Character) {
    let look = &mut character.look;
    ui.add_space(4.0);
    ui.label(lang.pick("Skin tone", "Hautton"));
    ui.horizontal(|ui| {
        for tone in SKIN_TONES {
            let [r, g, b] = tone;
            let button = egui::Button::new("")
                .fill(egui::Color32::from_rgb(r, g, b))
                .min_size(egui::vec2(31.0, 26.0))
                .selected(false);
            let button = if look.skin == tone {
                button.stroke(egui::Stroke::new(2.0, egui::Color32::WHITE))
            } else {
                button
            };
            if ui.add(button).clicked() {
                let Look { skin, lips, .. } = Look::with_skin(tone);
                (look.skin, look.lips) = (skin, lips);
            }
        }
    });
    let custom = look.eyes == Eyes::Custom;
    egui::Grid::new("colors")
        .num_columns(4)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            ui.label(lang.pick("Skin", "Haut"));
            ui.color_edit_button_srgb(&mut look.skin);
            ui.label(lang.pick("Lips", "Lippen"));
            ui.color_edit_button_srgb(&mut look.lips);
        });
    ui.add_space(4.0);
    egui::Grid::new("eyes")
        .num_columns(3)
        .min_col_width(64.0)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            ui.label(lang.pick("Eyes", "Augen"));
            egui::ComboBox::from_id_salt("eyes")
                .width(160.0)
                .height(420.0)
                .selected_text(look.eyes.label(lang))
                .show_ui(ui, |ui| {
                    for kind in EyeKind::ALL {
                        ui.weak(kind.label(lang));
                        for &eyes in Eyes::ALL.iter().filter(|eyes| eyes.kind() == kind) {
                            ui.selectable_value(&mut look.eyes, eyes, eyes.label(lang));
                        }
                    }
                });
            if custom {
                ui.color_edit_button_srgb(&mut look.iris);
            }
            ui.end_row();
        });
    credits(ui, lang, look.eyes.credit().into_iter().collect());
    slots(ui, lang, &mut character.outfit, &Slot::FACE);
    for (makeup, name) in [
        (false, lang.pick("Skin details", "Hautdetails")),
        (true, lang.pick("Make-up", "Make-up")),
    ] {
        egui::CollapsingHeader::new(egui::RichText::new(name).strong())
            .id_salt(("details", makeup))
            .default_open(true)
            .show(ui, |ui| {
                details(ui, lang, &mut character.look.details, makeup);
            });
    }
}

/// Strength and colour of each detail of the skin.
fn details(ui: &mut egui::Ui, lang: Language, details: &mut Details, makeup: bool) {
    let shown = || Detail::ALL.iter().filter(|d| d.is_makeup() == makeup);
    // Leaves room for the colour.
    ui.spacing_mut().slider_width = 88.0;
    egui::Grid::new(("details", makeup))
        .num_columns(3)
        .min_col_width(NAME_WIDTH)
        .show(ui, |ui| {
            for &detail in shown() {
                let amount = details.get_mut(detail);
                let name = egui::Label::new(detail.label(lang))
                    .selectable(false)
                    .sense(egui::Sense::click());
                let name = ui
                    .add(name)
                    .on_hover_text(lang.pick("Double-click: reset", "Doppelklick: zurücksetzen"));
                if name.double_clicked() {
                    *amount = Details::default().get(detail);
                }
                ui.add(egui::Slider::new(&mut amount.strength, 0..=100));
                if detail.default_color().is_some() {
                    ui.color_edit_button_srgb(&mut amount.color)
                        .on_hover_text(lang.pick("Colour", "Farbe"));
                }
                ui.end_row();
            }
        });
    let plain = shown().all(|&d| details.get(d).strength == 0);
    let reset = egui::Button::new(lang.pick("Remove all", "Alles entfernen"));
    if ui.add_enabled(!plain, reset).clicked() {
        for &detail in shown() {
            details.get_mut(detail).strength = 0;
        }
    }
}

/// Choice and colour for each slot. Returns whether something was put on.
fn slots(ui: &mut egui::Ui, lang: Language, outfit: &mut Outfit, slots: &[Slot]) -> bool {
    let mut put_on = false;
    ui.add_space(4.0);
    egui::Grid::new("outfit")
        .num_columns(3)
        .min_col_width(64.0)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for &slot in slots {
                ui.label(slot.label(lang));
                let nothing = match slot {
                    // Those of the body, which the others replace.
                    Slot::Teeth => lang.pick("Simple", "Einfach"),
                    _ => lang.pick("None", "Nichts"),
                };
                let current = outfit.get(slot);
                egui::ComboBox::from_id_salt(slot.id())
                    .width(160.0)
                    .height(320.0)
                    .selected_text(current.map_or(nothing, |garment| garment.label(lang)))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(current.is_none(), nothing).clicked() {
                            outfit.take_off(slot);
                        }
                        let sorted = Garment::of(slot).any(|g| g.style() != Style::Everyone);
                        for style in Style::ALL {
                            let mut garments = Garment::of(slot)
                                .filter(|garment| garment.style() == style)
                                .peekable();
                            if sorted && garments.peek().is_some() {
                                ui.weak(style.label(lang));
                            }
                            for garment in garments {
                                let chosen = current == Some(garment);
                                if ui.selectable_label(chosen, garment.label(lang)).clicked() {
                                    outfit.wear(garment);
                                    put_on = true;
                                }
                            }
                        }
                    });
                let mut color = outfit.color(slot);
                ui.color_edit_button_srgb(&mut color)
                    .on_hover_text(lang.pick("Colour", "Farbe"));
                if color != outfit.color(slot) {
                    outfit.set_color(slot, color);
                }
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    put_on
}

fn take_off_button(ui: &mut egui::Ui, lang: Language, outfit: &mut Outfit) {
    if ui
        .add_enabled(
            outfit.is_dressed(),
            egui::Button::new(lang.pick("Take everything off", "Alles ausziehen")),
        )
        .clicked()
    {
        *outfit = outfit.undressed();
    }
}

/// Ready-made expressions and how strong they are.
fn expressions(ui: &mut egui::Ui, lang: Language, character: &mut Character) {
    let current = character.expression();
    ui.add_space(4.0);
    ui.columns(3, |columns| {
        let mut button = |index: usize, name: &str, chosen: bool| {
            let ui = &mut columns[index % 3];
            let button = egui::Button::selectable(chosen, name)
                .min_size(egui::vec2(ui.available_width(), 26.0));
            ui.add(button).clicked()
        };
        if button(0, lang.pick("Neutral", "Neutral"), character.is_relaxed()) {
            character.relax();
        }
        for (index, expression) in EXPRESSIONS.iter().enumerate() {
            let chosen = current.is_some_and(|(found, _)| found == expression);
            if button(index + 1, expression.label(lang), chosen) {
                character.express(expression, current.map_or(1.0, |(_, strength)| strength));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(lang.pick("Strength", "Stärke"));
        let (expression, mut strength) = current.unzip();
        let mut percent = strength.get_or_insert(1.0).max(LEAST_STRENGTH) * 100.0;
        // At 0 nothing would be left to make stronger again.
        let range = LEAST_STRENGTH * 100.0..=100.0;
        let slider = egui::Slider::new(&mut percent, range)
            .integer()
            .suffix(" %");
        let slider = ui.add_enabled(expression.is_some(), slider);
        if let Some(expression) = expression.filter(|_| slider.changed()) {
            character.express(expression, percent / 100.0);
        }
    });
}

fn motion_controls(ui: &mut egui::Ui, lang: Language, playback: &mut Playback) {
    ui.add_space(4.0);
    ui.columns(3, |columns| {
        for (index, motion) in Motion::ALL.into_iter().enumerate() {
            let ui = &mut columns[index % 3];
            let button = egui::Button::selectable(playback.motion == motion, motion.label(lang))
                .min_size(egui::vec2(ui.available_width(), 26.0));
            if ui.add(button).clicked() {
                playback.motion = motion;
                playback.phase = 0.0;
                playback.playing = true;
            }
        }
    });
    ui.horizontal(|ui| {
        let label = if playback.playing { "⏸" } else { "▶" };
        let button = egui::Button::new(label).min_size(egui::vec2(28.0, 24.0));
        if ui
            .add(button)
            .on_hover_text(lang.pick("Space", "Leertaste"))
            .clicked()
        {
            playback.playing = !playback.playing;
        }
        ui.spacing_mut().slider_width = ui.available_width() - 8.0;
        let slider = egui::Slider::new(&mut playback.phase, 0.0..=1.0).show_value(false);
        if ui.add(slider).dragged() {
            playback.playing = false;
        }
    });
    ui.checkbox(&mut playback.blink, lang.pick("Blink", "Blinzeln"))
        .on_hover_text(lang.pick(
            "Only in the editor. In a game, use the shape key “Blink”.",
            "Nur im Editor. Im Spiel geht es mit dem Formschlüssel „Blink“.",
        ));
    let name = lang.pick("Duration", "Dauer");
    let mut text = format!("{name}: {:.2} s", playback.duration);
    if playback.speed > 0.0 {
        let name = lang.pick("Speed", "Tempo");
        text += &format!(" · {name}: {:.1} m/s", playback.speed);
    }
    if lang == Language::German {
        text = text.replace('.', ",");
    }
    ui.label(text).on_hover_text(lang.pick(
        "The figure moves on the spot. Moved at this speed\n\
         in a game, its feet do not slide.",
        "Die Figur bewegt sich auf der Stelle. Mit diesem Tempo\n\
         bewegt, rutschen im Spiel die Füße nicht.",
    ));
}

fn region_sliders(
    ui: &mut egui::Ui,
    lang: Language,
    character: &mut Character,
    editing: &Editing,
    region: Region,
) {
    egui::CollapsingHeader::new(egui::RichText::new(region.label(lang)).strong())
        .id_salt(region as u8)
        .default_open(matches!(
            region,
            Region::General | Region::Head | Region::Gaze | Region::Lips | Region::Motion
        ))
        .show(ui, |ui| {
            if let Some(feature) = Feature::of(region) {
                shapes(ui, lang, character, feature);
            }
            egui::Grid::new(region as u8)
                .num_columns(2)
                .min_col_width(NAME_WIDTH)
                .show(ui, |ui| {
                    for &param in Param::ALL.iter().filter(|p| p.region() == region) {
                        if param == Param::Gender {
                            gender(ui, lang, character);
                        } else {
                            slider(ui, lang, character, editing, param);
                        }
                        ui.end_row();
                    }
                });
            let changed = !character.is_region_default(region);
            if ui
                .add_enabled(
                    changed,
                    egui::Button::new(lang.pick("Reset section", "Bereich zurücksetzen")),
                )
                .clicked()
            {
                character.reset_region(region);
            }
        });
}

/// Ready-made shapes of a feature. The sliders below refine them.
fn shapes(ui: &mut egui::Ui, lang: Language, character: &mut Character, feature: Feature) {
    let shapes: Vec<_> = feature.shapes().collect();
    egui::Grid::new(("shapes", feature.id()))
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            for row in shapes.chunks(4) {
                for shape in row {
                    if shape_button(ui, lang, shape, shape.is_on(character)).clicked() {
                        shape.apply(character);
                    }
                }
                ui.end_row();
            }
        });
    ui.add_space(4.0);
}

fn shape_button(ui: &mut egui::Ui, lang: Language, shape: &Shape, on: bool) -> egui::Response {
    let picture = egui::Image::new(egui::load::SizedTexture::new(
        shape_picture(ui.ctx(), shape),
        [SHAPE_SIZE; 2],
    ));
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.spacing_mut().button_padding = egui::Vec2::ZERO;
        let button = ui.add(egui::Button::image(picture).corner_radius(4.0));
        if on {
            let stroke = egui::Stroke::new(2.0, ui.visuals().selection.stroke.color);
            let inside = egui::StrokeKind::Inside;
            ui.painter().rect_stroke(button.rect, 4.0, stroke, inside);
        }
        let mut name = egui::RichText::new(shape.label(lang)).size(11.0);
        if on {
            name = name.strong();
        }
        let name = egui::Label::new(name)
            .selectable(false)
            .sense(egui::Sense::click());
        let name = ui.allocate_ui([SHAPE_SIZE, 0.0].into(), |ui| {
            ui.vertical_centered(|ui| ui.add(name)).inner
        });
        button | name.inner
    })
    .inner
}

/// Loads the pictures of all shapes when the first one is shown.
fn shape_picture(ctx: &egui::Context, shape: &Shape) -> egui::TextureId {
    let id = egui::Id::new("shapes");
    let known = ctx.data(|data| data.get_temp::<Arc<Vec<egui::TextureHandle>>>(id));
    let pictures = known.unwrap_or_else(|| {
        let load = |shape: &Shape| {
            let picture = image::load_from_memory(shape.picture)
                .expect("embedded pictures are valid")
                .into_rgb8();
            let size = [picture.width() as usize, picture.height() as usize];
            let picture = egui::ColorImage::from_rgb(size, &picture);
            let name = format!("{}-{}", shape.feature.id(), shape.id);
            ctx.load_texture(name, picture, egui::TextureOptions::LINEAR)
        };
        let pictures = Arc::new(SHAPES.iter().map(load).collect::<Vec<_>>());
        ctx.data_mut(|data| data.insert_temp(id, pictures.clone()));
        pictures
    });
    let same = |other: &Shape| (other.feature, other.id) == (shape.feature, shape.id);
    let index = SHAPES.iter().position(same);
    pictures[index.expect("shapes come from the list")].id()
}

/// Woman or man. Figures without a choice, such as a new one, are in between.
fn gender(ui: &mut egui::Ui, lang: Language, character: &mut Character) {
    ui.label(Param::Gender.label(lang));
    let value = character.get(Param::Gender, Side::Left);
    ui.horizontal(|ui| {
        for (name, own) in [
            (lang.pick("Female", "Weiblich"), -1.0),
            (lang.pick("Male", "Männlich"), 1.0),
        ] {
            // Older files can hold any mixture.
            if ui.radio(value * own > 0.0, name).clicked() {
                character.set(Param::Gender, own);
            }
        }
    });
}

fn slider(
    ui: &mut egui::Ui,
    lang: Language,
    character: &mut Character,
    editing: &Editing,
    param: Param,
) {
    // In egui the slider itself only reacts to dragging, not to clicks.
    let name = ui
        .add(
            egui::Label::new(param.label(lang))
                .selectable(false)
                .sense(egui::Sense::click()),
        )
        .on_hover_text(lang.pick("Double-click: reset", "Doppelklick: zurücksetzen"));
    if name.double_clicked() {
        editing.set(character, param, editing.side, param.default_value());
    }
    let mut value = character.get(param, editing.side);
    let slider = egui::Slider::new(&mut value, param.lowest()..=1.0);
    let slider = match param {
        Param::Age => slider
            .custom_formatter(|v, _| format!("{:.0} {}", age_in_years(v), lang.pick("yrs", "J.")))
            .custom_parser(|text| Some(value_of_age(leading_number(text)?))),
        _ => slider
            .custom_formatter(|v, _| percent(v))
            .custom_parser(|text| Some(text.trim().parse::<f64>().ok()? / 100.0)),
    };
    if ui.add(slider).changed() {
        editing.set(character, param, editing.side, value);
    }
}

/// Reads a number with or without its unit.
fn leading_number(text: &str) -> Option<f64> {
    text.trim_end_matches(|c: char| !c.is_ascii_digit())
        .trim()
        .parse()
        .ok()
}

fn percent(value: f64) -> String {
    match (value * 100.0).round() as i32 {
        0 => "0".into(),
        n => format!("{n:+}"),
    }
}

/// MakeHuman's “young” and “old” shapes stand for 25 and 90 years.
fn age_in_years(value: f64) -> f64 {
    25.0 + (value + 1.0) / 2.0 * 65.0
}

fn value_of_age(years: f64) -> f64 {
    (years - 25.0) / 65.0 * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_optional_when_typing() {
        for text in ["47", "47 yrs", "47 J.", " 47 J. "] {
            assert_eq!(leading_number(text), Some(47.0), "{text}");
        }
        assert_eq!(leading_number("yrs"), None);
    }

    #[test]
    fn age_conversion_is_reversible() {
        assert_eq!(age_in_years(-1.0), 25.0);
        assert_eq!(age_in_years(1.0), 90.0);
        assert!((age_in_years(value_of_age(47.0)) - 47.0).abs() < 1e-9);
    }
}
