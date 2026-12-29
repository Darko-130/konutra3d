//! Konutra3D: window and assembly of the modules.

mod camera;
mod document;
mod language;
mod motion;
mod scene;
mod sculpt;
mod ui;

use bevy::prelude::*;
use bevy_egui::{EguiGlobalSettings, EguiPlugin};

fn main() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Konutra3D".into(),
                name: Some("konutra3d".into()),
                resolution: (1280, 800).into(),
                ..default()
            }),
            // `document` asks about unsaved changes first.
            close_when_requested: false,
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .insert_resource(EguiGlobalSettings {
            // The user interface gets its own camera, see `ui`.
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins((
            scene::ScenePlugin,
            sculpt::SculptPlugin,
            motion::MotionPlugin,
            camera::CameraPlugin,
            document::DocumentPlugin,
            language::LanguagePlugin,
            ui::UiPlugin,
        ))
        .run()
}
