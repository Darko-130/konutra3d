//! Plays motions on the figure.

use crate::scene::{Figure, FigureMesh, Shape, ShapeSet, Shaper, Worn, set_shape};
use bevy::prelude::*;
use bevy_egui::input::EguiWantsInput;
use character_core::animation::{Animator, Motion};

/// Playback controls.
#[derive(Resource)]
pub struct Playback {
    /// Only in the “Motion” tab; otherwise the figure is in its rest pose.
    pub active: bool,
    pub playing: bool,
    pub motion: Motion,
    /// Position in the cycle, 0 to 1.
    pub phase: f32,
    /// Duration in seconds and ground speed in m/s, for display.
    pub duration: f32,
    pub speed: f32,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            active: false,
            playing: true,
            motion: Motion::Idle,
            phase: 0.0,
            duration: 0.0,
            speed: 0.0,
        }
    }
}

pub struct MotionPlugin;

impl Plugin for MotionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Playback>()
            .add_systems(Update, (play_pause, animate).chain().after(ShapeSet));
    }
}

fn play_pause(
    keys: Res<ButtonInput<KeyCode>>,
    egui: Res<EguiWantsInput>,
    mut playback: ResMut<Playback>,
) {
    if playback.active && keys.just_pressed(KeyCode::Space) && !egui.wants_keyboard_input() {
        playback.playing = !playback.playing;
    }
}

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn animate(
    time: Res<Time>,
    figure: Res<Figure>,
    shape: Res<Shape>,
    shaper: Res<Shaper>,
    mut playback: ResMut<Playback>,
    mut animator: Local<Option<Animator>>,
    mut shown: Local<Option<(Motion, f32)>>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    worn: Query<(&Worn, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let base = shaper.0.base();
    if !playback.active {
        // Back to the rest pose, once.
        if shown.take().is_some() {
            if let Some(mut mesh) = meshes.get_mut(&handle.0) {
                set_shape(&mut mesh, base, &shape.positions);
            }
            for (worn, handle) in &worn {
                if let Some(mut mesh) = meshes.get_mut(&handle.0) {
                    let garment = shaper.0.wardrobe().get(worn.garment);
                    set_shape(&mut mesh, &garment.mesh, &worn.positions);
                }
            }
        }
        *animator = None;
        return;
    }
    if animator.is_none() || shape.is_changed() {
        *animator = Some(Animator::new(shaper.0.skeleton(), &shape.joints, &figure.0));
        *shown = None;
    }
    let Some(animator) = &*animator else { return };
    playback.duration = animator.duration(playback.motion);
    playback.speed = animator.speed(playback.motion);
    if playback.playing {
        let step = time.delta_secs() / playback.duration;
        playback.phase = (playback.phase + step).fract();
    }
    let now = (playback.motion, playback.phase);
    if *shown == Some(now) {
        return;
    }
    let pose = animator.pose(playback.motion, playback.phase);
    let positions = pose.skin(&shaper.0.skeleton().weights, &shape.positions);
    if let Some(mut mesh) = meshes.get_mut(&handle.0) {
        set_shape(&mut mesh, base, &positions);
        *shown = Some(now);
    }
    for (worn, handle) in &worn {
        let garment = shaper.0.wardrobe().get(worn.garment);
        let positions = pose.skin(&garment.weights, &worn.positions);
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            set_shape(&mut mesh, &garment.mesh, &positions);
        }
    }
}
