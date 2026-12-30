//! Orbit camera with view presets.

use crate::{
    lighting::StudioLight,
    scene::FigureHeight,
    sculpt::{Sculpt, SculptSet},
};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::input::EguiWantsInput;
use character_core::Language;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// For the first frame only; after that the measured height counts.
const START_HEIGHT: f32 = 1.7;
const FOV: f32 = 30.0 * PI / 180.0;
const DISTANCE: std::ops::RangeInclusive<f32> = 0.25..=8.0;
const PITCH_LIMIT: f32 = 85.0 * PI / 180.0;
const ROTATE_PER_PIXEL: f32 = 0.006;
const ZOOM_PER_LINE: f32 = 0.12;
const PIXELS_PER_LINE: f32 = 40.0;
/// How fast the view follows its goal (1/s).
const FOLLOW_RATE: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewPreset {
    Body,
    Face,
    Torso,
    Legs,
    Side,
    Back,
    Profile,
}

impl ViewPreset {
    pub const ALL: [(Self, KeyCode); 7] = [
        (Self::Body, KeyCode::Digit1),
        (Self::Face, KeyCode::Digit2),
        (Self::Torso, KeyCode::Digit3),
        (Self::Legs, KeyCode::Digit4),
        (Self::Side, KeyCode::Digit5),
        (Self::Back, KeyCode::Digit6),
        (Self::Profile, KeyCode::Digit7),
    ];

    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::Body => ("Full body", "Ganzer Körper"),
            Self::Face => ("Face", "Gesicht"),
            Self::Torso => ("Upper body", "Oberkörper"),
            Self::Legs => ("Legs", "Beine"),
            Self::Side => ("Side", "Seite"),
            Self::Back => ("Back", "Rücken"),
            Self::Profile => ("Face profile", "Gesichtsprofil"),
        };
        language.pick(english, german)
    }

    /// Name for AI agents.
    pub fn id(self) -> &'static str {
        match self {
            Self::Body => "Body",
            Self::Face => "Face",
            Self::Torso => "Torso",
            Self::Legs => "Legs",
            Self::Side => "Side",
            Self::Back => "Back",
            Self::Profile => "Profile",
        }
    }

    /// Where a camera stands to show a figure of the given height.
    pub fn transform(self, height: f32) -> Transform {
        self.view(height).transform()
    }

    /// View of a figure of the given height.
    fn view(self, height: f32) -> View {
        // Centre and height of the frame as a fraction of the body height.
        let (yaw, centre, extent) = match self {
            Self::Body => (0.0, 0.5, 1.15),
            Self::Face => (0.0, 0.925, 0.21),
            Self::Torso => (0.0, 0.72, 0.62),
            Self::Legs => (0.0, 0.26, 0.6),
            Self::Side => (FRAC_PI_2, 0.5, 1.15),
            Self::Back => (PI, 0.5, 1.15),
            Self::Profile => (FRAC_PI_2, 0.925, 0.21),
        };
        View {
            target: Vec3::Y * centre * height,
            yaw,
            pitch: 0.0,
            distance: extent * height / (2.0 * (FOV / 2.0).tan()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl View {
    fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    fn transform(&self) -> Transform {
        let rotation = self.rotation();
        Transform::from_translation(self.target + rotation * Vec3::Z * self.distance)
            .with_rotation(rotation)
    }

    fn rotate(&mut self, pixels: Vec2) {
        self.yaw -= pixels.x * ROTATE_PER_PIXEL;
        self.pitch = (self.pitch - pixels.y * ROTATE_PER_PIXEL).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Pans so that the focused point stays under the mouse pointer.
    fn pan(&mut self, pixels: Vec2, viewport_height: f32, figure_height: f32) {
        let metres_per_pixel = 2.0 * self.distance * (FOV / 2.0).tan() / viewport_height;
        let offset = Vec3::new(-pixels.x, pixels.y, 0.0) * metres_per_pixel;
        self.target = (self.target + self.rotation() * offset).clamp(
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, figure_height, 1.0),
        );
    }

    fn zoom(&mut self, lines: f32) {
        self.zoom_by((-lines * ZOOM_PER_LINE).exp());
    }

    fn zoom_by(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(*DISTANCE.start(), *DISTANCE.end());
    }

    /// Approaches `goal` independently of the frame rate.
    fn follow(&mut self, goal: &Self, seconds: f32) {
        let t = 1.0 - (-FOLLOW_RATE * seconds).exp();
        self.target = self.target.lerp(goal.target, t);
        self.yaw += (goal.yaw - self.yaw) * t;
        self.pitch += (goal.pitch - self.pitch) * t;
        self.distance += (goal.distance - self.distance) * t;
    }
}

/// Current view and the goal it follows smoothly.
#[derive(Component)]
pub struct OrbitCamera {
    current: View,
    goal: View,
    figure_height: f32,
}

impl OrbitCamera {
    fn new(figure_height: f32) -> Self {
        let view = ViewPreset::Body.view(figure_height);
        Self {
            current: view,
            goal: view,
            figure_height,
        }
    }

    fn set_figure_height(&mut self, height: f32) {
        let ratio = height / self.figure_height;
        self.goal.target.y *= ratio;
        self.goal.zoom_by(ratio);
        self.figure_height = height;
    }

    /// Skips the smooth way to the goal.
    pub fn jump(&mut self) {
        self.current = self.goal;
    }

    pub fn show(&mut self, preset: ViewPreset) {
        self.goal = preset.view(self.figure_height);
        // Turn the short way, even after several full turns.
        let turn = (self.goal.yaw - self.current.yaw + PI).rem_euclid(TAU) - PI;
        self.goal.yaw = self.current.yaw + turn;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Rotate,
    Pan,
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(
            Update,
            (track_height, keyboard, mouse, follow)
                .chain()
                .after(SculptSet),
        );
    }
}

pub fn perspective() -> Projection {
    PerspectiveProjection {
        fov: FOV,
        near: 0.02,
        ..default()
    }
    .into()
}

fn spawn_camera(mut commands: Commands, light: Res<StudioLight>) {
    let orbit = OrbitCamera::new(START_HEIGHT);
    commands.spawn((
        Camera3d::default(),
        light.camera(),
        perspective(),
        orbit.current.transform(),
        orbit,
    ));
}

/// Views always relate to the current body height. The active view moves along,
/// so that the face stays in the frame, for example.
fn track_height(
    height: Res<FigureHeight>,
    sculpt: Res<Sculpt>,
    mut camera: Single<&mut OrbitCamera>,
) {
    // The view has to stay still while the body is dragged.
    if !sculpt.is_active() && height.0 > 0.0 && height.0 != camera.figure_height {
        camera.set_figure_height(height.0);
    }
}

fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    egui: Res<EguiWantsInput>,
    mut camera: Single<&mut OrbitCamera>,
) {
    if egui.wants_keyboard_input() {
        return;
    }
    for (preset, key) in ViewPreset::ALL {
        if keys.just_pressed(key) {
            camera.show(preset);
        }
    }
}

/// Whether the pointer is in the 3D view and not over the user interface.
///
/// egui does not count a docked panel as an area under the pointer, so the
/// viewport is checked as well.
pub fn pointer_in_view(window: &Window, camera: &Camera, egui: &EguiWantsInput) -> bool {
    window
        .cursor_position()
        .zip(camera.logical_viewport_rect())
        .is_some_and(|(cursor, view)| view.contains(cursor))
        && !egui.wants_any_pointer_input()
}

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    egui: Res<EguiWantsInput>,
    sculpt: Res<Sculpt>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut drag: Local<Option<Drag>>,
    camera: Single<(&Camera, &mut OrbitCamera)>,
) {
    let (camera, mut orbit) = camera.into_inner();
    let in_view = pointer_in_view(&window, camera, &egui);

    // A drag continues even if the pointer moves over the panel.
    let rotate = [MouseButton::Left, MouseButton::Right];
    let pan = MouseButton::Middle;
    if sculpt.is_active() || !buttons.any_pressed([rotate[0], rotate[1], pan]) {
        *drag = None;
    } else if in_view && buttons.any_just_pressed([rotate[0], rotate[1], pan]) {
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        *drag = Some(if shift || buttons.pressed(pan) {
            Drag::Pan
        } else {
            Drag::Rotate
        });
    }

    let figure_height = orbit.figure_height;
    match *drag {
        Some(Drag::Rotate) if motion.delta != Vec2::ZERO => orbit.goal.rotate(motion.delta),
        Some(Drag::Pan) if motion.delta != Vec2::ZERO => {
            if let Some(size) = camera.logical_viewport_size() {
                orbit.goal.pan(motion.delta, size.y, figure_height);
            }
        }
        _ => {}
    }

    if in_view && scroll.delta.y != 0.0 {
        orbit.goal.zoom(match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_LINE,
        });
    }
}

fn follow(time: Res<Time>, camera: Single<(&mut OrbitCamera, &mut Transform)>) {
    let (mut orbit, mut transform) = camera.into_inner();
    let goal = orbit.goal;
    orbit.current.follow(&goal, time.delta_secs());
    *transform = orbit.current.transform();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_view_looks_at_the_face() {
        let transform = ViewPreset::Body.view(1.7).transform();
        assert!(transform.translation.z > 1.0);
        assert!(transform.forward().dot(Vec3::NEG_Z) > 0.999);
    }

    #[test]
    fn limits_hold_under_extreme_input() {
        let mut view = ViewPreset::Body.view(1.7);
        view.rotate(Vec2::new(0.0, 1e6));
        assert_eq!(view.pitch, -PITCH_LIMIT);
        view.zoom(1e4);
        assert_eq!(view.distance, *DISTANCE.start());
        view.zoom(-1e4);
        assert_eq!(view.distance, *DISTANCE.end());
        view.pan(Vec2::splat(1e6), 800.0, 1.7);
        assert!((0.0..=1.7).contains(&view.target.y));
    }

    #[test]
    fn view_keeps_its_body_part_when_height_changes() {
        let mut camera = OrbitCamera::new(1.6);
        camera.show(ViewPreset::Face);
        camera.set_figure_height(2.0);
        let expected = ViewPreset::Face.view(2.0);
        assert!((camera.goal.target.y - expected.target.y).abs() < 1e-4);
        assert!((camera.goal.distance - expected.distance).abs() < 1e-4);
    }

    #[test]
    fn presets_turn_the_short_way() {
        let mut camera = OrbitCamera::new(1.7);
        camera.current.yaw = 3.0 * TAU + 0.1;
        camera.show(ViewPreset::Body);
        assert!((camera.goal.yaw - 3.0 * TAU).abs() < 1e-4);
    }

    #[test]
    fn following_is_independent_of_frame_rate() {
        let goal = ViewPreset::Face.view(1.7);
        let mut slow = ViewPreset::Back.view(1.7);
        let mut fast = slow;
        slow.follow(&goal, 0.1);
        for _ in 0..10 {
            fast.follow(&goal, 0.01);
        }
        assert!((slow.yaw - fast.yaw).abs() < 1e-3);
        assert!((slow.distance - fast.distance).abs() < 1e-3);
    }
}
