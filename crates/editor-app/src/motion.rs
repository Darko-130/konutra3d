//! Plays motions on the figure and lets it blink.

use crate::scene::{Figure, FigureMesh, Shape, ShapeSet, Shaper, Visible, Worn, set_shape, shown};
use bevy::prelude::*;
use bevy_egui::input::EguiWantsInput;
use character_core::{
    Param, Side, Slot,
    animation::{Animator, Motion},
};
use std::borrow::Cow;

/// Seconds until the eyes are closed and until they are open again.
const CLOSING: f32 = 0.08;
const OPEN_AGAIN: f32 = 0.24;
const LONGEST_STEP: f32 = 0.1;
/// Seconds between two blinks, at least and at most.
const PAUSE: [f32; 2] = [2.0, 6.0];

/// Closes the eyes now and then.
#[derive(Default)]
struct Blinking {
    /// Seconds since the last blink began, and until the next one.
    since: f32,
    pause: f32,
    /// How body and eyelashes move when the eyes close. Known from the first
    /// blink of a figure on.
    ways: Option<[Vec<[f32; 3]>; 2]>,
}

impl Blinking {
    /// How far the eyes are closed now, from 0 to 1.
    fn advance(&mut self, seconds: f32) -> f32 {
        // Slow computers would otherwise skip the blink.
        let blinking = self.since < OPEN_AGAIN;
        self.since += if blinking {
            seconds.min(LONGEST_STEP)
        } else {
            seconds
        };
        if self.since > self.pause.max(PAUSE[0]) {
            self.since = 0.0;
            // Looks random enough.
            let next = (self.pause * 7.31 + 0.37).fract();
            self.pause = PAUSE[0] + next * (PAUSE[1] - PAUSE[0]);
        }
        let opening = 1.0 - (self.since - CLOSING) / (OPEN_AGAIN - CLOSING);
        (self.since / CLOSING).min(opening).clamp(0.0, 1.0)
    }
}

/// Playback controls.
#[derive(Resource)]
pub struct Playback {
    /// Only in the “Motion” tab; otherwise the figure is in its rest pose.
    pub active: bool,
    pub playing: bool,
    /// Whether the figure closes its eyes now and then.
    pub blink: bool,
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
            blink: true,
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
    visible: Res<Visible>,
    shape: Res<Shape>,
    shaper: Res<Shaper>,
    mut playback: ResMut<Playback>,
    mut animator: Local<Option<Animator>>,
    mut current: Local<Option<(Motion, f32, f32)>>,
    mut blinking: Local<Blinking>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    worn: Query<(&Worn, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let base = shaper.0.base();
    if !playback.active {
        // Back to the rest pose, once.
        if current.take().is_some() {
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
        *current = None;
        blinking.ways = None;
    }
    let Some(animator) = &*animator else { return };
    playback.duration = animator.duration(playback.motion);
    playback.speed = animator.speed(playback.motion);
    if playback.playing {
        let step = time.delta_secs() / playback.duration;
        playback.phase = (playback.phase + step).fract();
    }
    let closed = if playback.playing && playback.blink {
        blinking.advance(time.delta_secs())
    } else {
        0.0
    };
    let now = (playback.motion, playback.phase, closed);
    if *current == Some(now) {
        return;
    }
    let (mut rest, mut lashes) = (Cow::Borrowed(&shape.positions), None);
    if closed > 0.0 {
        let worn = worn.iter().map(|(worn, _)| worn);
        let worn = worn.filter(|w| w.garment.slot() == Slot::Lashes).last();
        let [body, along] = blinking.ways.get_or_insert_with(|| {
            let mut character = shown(&figure, &visible);
            for side in Side::BOTH {
                // Lids that are squinted already would go too far.
                let most = 1.0 - character.get(Param::Squint, side) * 0.5;
                character.set_side(Param::Eyelids, side, -most);
            }
            let eyes_closed = shaper.0.figure(&character);
            let lashes = worn.map_or(Vec::new(), |worn| {
                let wardrobe = shaper.0.wardrobe();
                let fitted = wardrobe.fit(worn.garment, &character.outfit, &eyes_closed);
                ways(&worn.positions, &fitted)
            });
            [ways(&shape.positions, &eyes_closed.positions), lashes]
        });
        rest = Cow::Owned(along_ways(&shape.positions, body, closed));
        lashes = worn.map(|worn| along_ways(&worn.positions, along, closed));
    }
    let pose = animator.pose(playback.motion, playback.phase);
    let positions = pose.skin(&shaper.0.skeleton().weights, &rest);
    if let Some(mut mesh) = meshes.get_mut(&handle.0) {
        set_shape(&mut mesh, base, &positions);
        *current = Some(now);
    }
    for (worn, handle) in &worn {
        let garment = shaper.0.wardrobe().get(worn.garment);
        let lashes = lashes
            .as_ref()
            .filter(|_| worn.garment.slot() == Slot::Lashes);
        let positions = pose.skin(&garment.weights, lashes.unwrap_or(&worn.positions));
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            set_shape(&mut mesh, &garment.mesh, &positions);
        }
    }
}

fn ways(from: &[[f32; 3]], to: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let pairs = from.iter().zip(to);
    pairs
        .map(|(a, b)| std::array::from_fn(|axis| b[axis] - a[axis]))
        .collect()
}

fn along_ways(from: &[[f32; 3]], ways: &[[f32; 3]], share: f32) -> Vec<[f32; 3]> {
    let pairs = from.iter().zip(ways);
    pairs
        .map(|(p, way)| std::array::from_fn(|axis| p[axis] + way[axis] * share))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_close_briefly_and_not_too_regularly() {
        let mut blinking = Blinking::default();
        let step = 1.0 / 60.0;
        let mut blinks: Vec<f32> = Vec::new();
        let (mut closed_for, mut before) = (0.0, 0.0);
        for frame in 0..60 * 120 {
            let closed = blinking.advance(step);
            assert!((0.0..=1.0).contains(&closed));
            closed_for += if closed > 0.0 { step } else { 0.0 };
            if closed > 0.0 && before == 0.0 {
                blinks.push(frame as f32 * step);
            }
            before = closed;
        }
        assert!((20..60).contains(&blinks.len()), "{}", blinks.len());
        assert!(closed_for / (blinks.len() as f32) < 0.3);
        let pauses: Vec<f32> = blinks.windows(2).map(|w| w[1] - w[0]).collect();
        let longest = pauses.iter().copied().fold(0.0, f32::max);
        let shortest = pauses.iter().copied().fold(f32::MAX, f32::min);
        assert!(longest - shortest > 1.5, "{pauses:?}");
    }

    #[test]
    fn slow_computers_show_the_blink_too() {
        let mut blinking = Blinking::default();
        let most = (0..100).map(|_| blinking.advance(0.3)).fold(0.0, f32::max);
        assert!(most > 0.7);
    }
}
