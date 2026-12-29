//! Motions as glTF animations.

use crate::{Buffers, FLOAT, relative, rig::Rig};
use character_core::animation::{Animator, Motion};
use glam::{Quat, Vec3};
use serde_json::{Value, json};

const FRAMES_PER_SECOND: f32 = 30.0;

/// Smaller deviations from the rest pose are rounding errors.
const STILL: f32 = 1e-5;

pub fn all(
    animator: &Animator,
    rig: &Rig,
    frames: &[(Vec3, Quat)],
    loop_suffix: &str,
    buffers: &mut Buffers,
) -> Vec<Value> {
    Motion::ALL
        .into_iter()
        .map(|motion| {
            let suffix = if motion.loops() { loop_suffix } else { "" };
            let name = format!("{}{suffix}", motion.id());
            animation(animator, motion, &name, rig, frames, buffers)
        })
        .collect()
}

fn animation(
    animator: &Animator,
    motion: Motion,
    name: &str,
    rig: &Rig,
    frames: &[(Vec3, Quat)],
    buffers: &mut Buffers,
) -> Value {
    let duration = animator.duration(motion);
    let steps = (duration * FRAMES_PER_SECOND).ceil() as usize;
    let phases: Vec<f32> = (0..=steps).map(|i| i as f32 / steps as f32).collect();

    // For each point in time, every bone's placement in the space of its
    // parent.
    let samples: Vec<Vec<(Vec3, Quat)>> = phases
        .iter()
        .map(|&phase| {
            let pose = animator.pose(motion, phase);
            let global: Vec<(Vec3, Quat)> = rig
                .bones
                .iter()
                .zip(frames)
                .map(|(bone, &(origin, rotation))| match bone.source {
                    Some(source) => (pose.point(source, origin), pose.rotation(source) * rotation),
                    None => (origin, rotation),
                })
                .collect();
            locals(rig, &global)
        })
        .collect();
    let rest = locals(rig, frames);

    let times: Vec<[f32; 1]> = phases.iter().map(|phase| [phase * duration]).collect();
    let input = buffers.add(
        "SCALAR",
        FLOAT,
        None,
        times.len(),
        &crate::float_bytes(&times),
    );
    buffers.accessors[input]["min"] = json!([0.0]);
    buffers.accessors[input]["max"] = json!([duration]);

    let mut samplers = Vec::new();
    let mut channels = Vec::new();
    let mut add = |bone: usize, path: &str, output: usize| {
        channels.push(json!({
            "sampler": samplers.len(),
            "target": { "node": bone, "path": path },
        }));
        samplers.push(json!({ "input": input, "output": output }));
    };
    for (bone, &(origin, rotation)) in rest.iter().enumerate() {
        let moves = |sample: &Vec<(Vec3, Quat)>| sample[bone].0.distance(origin) > STILL;
        if samples.iter().any(moves) {
            let values: Vec<_> = samples.iter().map(|s| s[bone].0.to_array()).collect();
            let bytes = crate::float_bytes(&values);
            let output = buffers.add("VEC3", FLOAT, None, values.len(), &bytes);
            add(bone, "translation", output);
        }
        let turns = |sample: &Vec<(Vec3, Quat)>| sample[bone].1.dot(rotation).abs() < 1.0 - STILL;
        if samples.iter().any(turns) {
            let mut last = rotation;
            let values: Vec<_> = samples
                .iter()
                .map(|sample| {
                    // q and −q are the same rotation; stay close to the
                    // previous one.
                    let q = sample[bone].1;
                    last = if q.dot(last) < 0.0 { -q } else { q };
                    last.to_array()
                })
                .collect();
            let bytes = crate::float_bytes(&values);
            let output = buffers.add("VEC4", FLOAT, None, values.len(), &bytes);
            add(bone, "rotation", output);
        }
    }
    json!({ "name": name, "samplers": samplers, "channels": channels })
}

fn locals(rig: &Rig, global: &[(Vec3, Quat)]) -> Vec<(Vec3, Quat)> {
    rig.bones
        .iter()
        .zip(global)
        .map(|(bone, &placed)| relative(placed, bone.parent.map(|parent| global[parent])))
        .collect()
}
