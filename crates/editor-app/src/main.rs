//! Konutra3D: window and assembly of the modules.
//!
//! `--mcp` connects an AI agent through standard input and output instead,
//! `--allow-agents` opens the window with the connection for agents switched on.

mod agents;
mod camera;
mod document;
mod folders;
mod language;
mod library;
mod library_ui;
mod lighting;
mod motion;
mod scene;
mod sculpt;
mod skin;
mod studio;
mod ui;

use bevy::{prelude::*, render::RenderPlugin};
use bevy_egui::{EguiGlobalSettings, EguiPlugin};

fn main() -> AppExit {
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--mcp") {
        return agents::bridge();
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(RenderPlugin {
                    // Never show or photograph a figure with parts still missing.
                    synchronous_pipeline_compilation: true,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Konutra3D".into(),
                        name: Some("konutra3d".into()),
                        resolution: (1280, 800).into(),
                        ..default()
                    }),
                    // `document` asks about unsaved changes first.
                    close_when_requested: false,
                    ..default()
                }),
        )
        .add_plugins(EguiPlugin::default())
        .insert_resource(EguiGlobalSettings {
            // The user interface gets its own camera, see `ui`.
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins((
            lighting::LightingPlugin,
            skin::SkinPlugin,
            scene::ScenePlugin,
            sculpt::SculptPlugin,
            motion::MotionPlugin,
            camera::CameraPlugin,
            document::DocumentPlugin,
            language::LanguagePlugin,
            studio::StudioPlugin,
            ui::UiPlugin,
            agents::AgentPlugin {
                on: mode.as_deref() == Some(agents::ALLOW),
            },
        ))
        .run()
}
