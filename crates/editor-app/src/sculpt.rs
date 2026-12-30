//! Direct shaping: drag the body instead of moving sliders.

use crate::{
    camera::{OrbitCamera, pointer_in_view},
    motion::Playback,
    scene::{Editing, Figure, Highlight, Shape, Shaper, Zones, side_of},
    ui::Tab,
};
use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*, window::PrimaryWindow};
use bevy_egui::input::EguiWantsInput;
use character_core::{Param, pick, zones::ZONES};

/// Minimum number of pixels per slider unit, so that small shapes can be
/// dragged with precision too.
const MIN_PIXELS_PER_UNIT: f32 = 150.0;

#[derive(Clone, Copy, Debug)]
struct Grab {
    zone: usize,
    position: usize,
}

/// What is under the pointer or being dragged.
#[derive(Resource, Default)]
pub struct Sculpt {
    hover: Option<Grab>,
    active: Option<Grab>,
    /// Sliders for horizontal and vertical dragging in the current view.
    pub params: Option<[Param; 2]>,
    /// While a picture is taken, nothing is highlighted.
    pub hidden: bool,
}

impl Sculpt {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }
}

pub struct SculptPlugin;

impl Plugin for SculptPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sculpt>().add_systems(
            Update,
            (find_grab, drag, highlight).chain().in_set(SculptSet),
        );
    }
}

/// Runs before the camera, which would otherwise handle the same mouse clicks.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SculptSet;

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn find_grab(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    egui: Res<EguiWantsInput>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    shaper: Res<Shaper>,
    shape: Res<Shape>,
    zones: Res<Zones>,
    playback: Res<Playback>,
    tab: Res<Tab>,
    mut sculpt: ResMut<Sculpt>,
) {
    let (camera, transform) = *camera;
    if sculpt.active.is_some() {
        if !buttons.pressed(MouseButton::Left) {
            sculpt.active = None;
        }
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let camera_moves = buttons.any_pressed([MouseButton::Right, MouseButton::Middle])
        || (buttons.pressed(MouseButton::Left) && !buttons.just_pressed(MouseButton::Left));
    // While moving, the body is not where `Shape` knows it to be.
    // Expressions are not for shaping the face.
    let fixed = playback.active || *tab == Tab::Expression;
    let free = !(fixed || sculpt.hidden || shift || camera_moves)
        && pointer_in_view(&window, camera, &egui);

    sculpt.hover = window
        .cursor_position()
        .filter(|_| free)
        .and_then(|cursor| camera.viewport_to_world(transform, cursor).ok())
        .and_then(|ray| {
            pick::raycast(
                shaper.0.base(),
                &shape.positions,
                ray.origin.to_array(),
                ray.direction.to_array(),
            )
        })
        .and_then(|hit| {
            Some(Grab {
                zone: zones.0.at(hit.position)?,
                position: hit.position,
            })
        });
    if buttons.just_pressed(MouseButton::Left) {
        sculpt.active = sculpt.hover;
    }
    sculpt.params = sculpt.hover.map(|grab| {
        let handles = &ZONES[grab.zone].handles;
        [handles[sideways_axis(transform)].param, handles[1].param]
    });
}

/// Spatial axis that is closest to horizontal on the screen.
fn sideways_axis(camera: &GlobalTransform) -> usize {
    let right = camera.right();
    if right.x.abs() >= right.z.abs() { 0 } else { 2 }
}

fn drag(
    sculpt: Res<Sculpt>,
    motion: Res<AccumulatedMouseMotion>,
    camera: Single<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    shaper: Res<Shaper>,
    shape: Res<Shape>,
    editing: Res<Editing>,
    mut figure: ResMut<Figure>,
) {
    let Some(grab) = sculpt.active else { return };
    if motion.delta == Vec2::ZERO {
        return;
    }
    let (camera, transform) = *camera;
    let zone = &ZONES[grab.zone];
    let position = shape.positions[grab.position];
    let side = side_of(position);
    let influences = shaper.0.influences(&figure.0, grab.position, shape.ground);

    let sideways = sideways_axis(transform);
    let pixels_per_metre = pixels_per_metre(camera, transform, Vec3::from(position));
    let right = transform.right();
    let mut edited = figure.0.clone();
    // Dragging upwards lowers the pixel coordinate.
    for (axis, pixels) in [
        (sideways, motion.delta.x * right[sideways].signum()),
        (1, -motion.delta.y),
    ] {
        let param = zone.handles[axis].param;
        let moved = influences
            .iter()
            .find(|i| i.param == param)
            .map_or([0.0; 3], |i| i.motion);
        let pixels_per_unit = (moved[axis].abs() * pixels_per_metre).max(MIN_PIXELS_PER_UNIT);
        let change = pixels / pixels_per_unit * zone.direction(axis, moved, position);
        let value = edited.get(param, side) + change;
        editing.set(&mut edited, param, side, value);
    }
    if edited != figure.0 {
        figure.0 = edited;
    }
}

fn pixels_per_metre(camera: &Camera, transform: &GlobalTransform, at: Vec3) -> f32 {
    let screen = |p| camera.world_to_viewport(transform, p).ok();
    screen(at)
        .zip(screen(at + transform.right() * 0.01))
        .map_or(0.0, |(a, b)| a.distance(b) * 100.0)
}

/// The colour gets in the way while dragging, so show it only before the click.
fn highlight(
    sculpt: Res<Sculpt>,
    shape: Res<Shape>,
    editing: Res<Editing>,
    mut highlight: ResMut<Highlight>,
) {
    let target = sculpt.hover.filter(|_| !sculpt.is_active()).map(|grab| {
        let paired = ZONES[grab.zone].handles.iter().any(|h| h.param.has_sides());
        let one_side = paired && !editing.symmetric;
        (
            grab.zone,
            one_side.then(|| side_of(shape.positions[grab.position])),
        )
    });
    highlight.set_if_neq(Highlight(target));
}
