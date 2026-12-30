//! Bones for the export: the full skeleton or Godot's humanoid skeleton.

use character_core::{
    mesh::Part,
    skeleton::{Bone, BoneFrame, INFLUENCES, Skeleton, Weights},
};
use std::collections::HashMap;

pub struct RigBone {
    pub name: String,
    /// Always comes before its children in the list.
    pub parent: Option<usize>,
    /// Source bone that this one follows in motions.
    pub source: Option<usize>,
    /// `None`: on the floor below the figure.
    joints: Option<Bone>,
}

impl RigBone {
    pub fn frame(&self, joints: &[[f32; 3]]) -> BoneFrame {
        match &self.joints {
            Some(bone) => bone.frame(joints),
            None => BoneFrame {
                origin: [0.0; 3],
                axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            },
        }
    }
}

pub struct Rig {
    pub bones: Vec<RigBone>,
    /// For each bone of the source skeleton the one that replaces it.
    targets: Vec<usize>,
}

impl Rig {
    pub fn full(skeleton: &Skeleton) -> Self {
        let bones = skeleton.bones.iter().enumerate().map(|(id, bone)| RigBone {
            source: Some(id),
            name: bone.name.clone(),
            parent: bone.parent.map(usize::from),
            joints: Some(bone.clone()),
        });
        Self {
            bones: bones.collect(),
            targets: (0..skeleton.bones.len()).collect(),
        }
    }

    /// Bones with the names and structure of Godot's `SkeletonProfileHumanoid`.
    pub fn humanoid(skeleton: &Skeleton) -> Self {
        let ids: HashMap<&str, usize> = skeleton
            .bones
            .iter()
            .enumerate()
            .map(|(id, bone)| (bone.name.as_str(), id))
            .collect();
        let mut bones = vec![RigBone {
            name: "Root".into(),
            parent: None,
            source: None,
            joints: None,
        }];
        // Which source bone belongs to which new one.
        let mut targets = vec![None; skeleton.bones.len()];
        for entry in humanoid_bones() {
            let parent = bones.iter().position(|bone| bone.name == entry.parent);
            let first = &skeleton.bones[ids[entry.first.as_str()]];
            let last = &skeleton.bones[ids[entry.last.as_str()]];
            targets[ids[entry.first.as_str()]] = Some(bones.len());
            bones.push(RigBone {
                name: entry.name,
                parent,
                source: Some(ids[entry.first.as_str()]),
                joints: Some(Bone {
                    tail: last.tail,
                    ..first.clone()
                }),
            });
        }
        let hips = 1;
        let owners = ["root", "pelvis.L", "pelvis.R"].map(|name| ids[name]);
        for id in owners {
            targets[id] = Some(hips);
        }
        // Everything else follows the closest ancestor that is kept.
        for (id, bone) in skeleton.bones.iter().enumerate() {
            if targets[id].is_none() {
                targets[id] = bone.parent.and_then(|parent| targets[usize::from(parent)]);
            }
        }
        let toes = |side: &str| bones.iter().position(|b| b.name == format!("{side}Toes"));
        for (id, bone) in skeleton.bones.iter().enumerate() {
            if bone.name.starts_with("toe") {
                targets[id] = toes(if bone.name.ends_with(".L") {
                    "Left"
                } else {
                    "Right"
                });
            }
        }
        let targets = targets.into_iter();
        Self {
            bones,
            targets: targets.map(|t| t.expect("root is assigned")).collect(),
        }
    }

    /// Translates weights of the source skeleton.
    pub fn weights(&self, source: &[Weights]) -> Vec<Weights> {
        let merged = source.iter().map(|w| merge(w, |bone| self.targets[bone]));
        merged.collect()
    }
}

struct Entry {
    name: String,
    parent: String,
    /// The bone reaches from the start of `first` to the end of `last`.
    first: String,
    last: String,
}

fn humanoid_bones() -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut add = |name: &str, parent: &str, first: &str, last: &str| {
        entries.push(Entry {
            name: name.into(),
            parent: parent.into(),
            first: first.into(),
            last: last.into(),
        });
    };
    add("Hips", "Root", "pelvis.L", "spine05");
    add("Spine", "Hips", "spine04", "spine03");
    add("Chest", "Spine", "spine02", "spine02");
    add("UpperChest", "Chest", "spine01", "spine01");
    add("Neck", "UpperChest", "neck01", "neck03");
    add("Head", "Neck", "head", "head");
    add("Jaw", "Head", "jaw", "jaw");
    for (side, s) in [("Left", "L"), ("Right", "R")] {
        let mut add = |name: &str, parent: &str, first: &str, last: &str| {
            let parent = match parent {
                "Hips" | "UpperChest" | "Head" => parent.into(),
                _ => format!("{side}{parent}"),
            };
            add(
                &format!("{side}{name}"),
                &parent,
                &format!("{first}.{s}"),
                &format!("{last}.{s}"),
            );
        };
        add("Eye", "Head", "eye", "eye");
        add("Shoulder", "UpperChest", "clavicle", "shoulder01");
        add("UpperArm", "Shoulder", "upperarm01", "upperarm02");
        add("LowerArm", "UpperArm", "lowerarm01", "lowerarm02");
        add("Hand", "LowerArm", "wrist", "metacarpal2");
        for (finger, number, parts) in [
            ("Thumb", 1, ["Metacarpal", "Proximal", "Distal"]),
            ("Index", 2, ["Proximal", "Intermediate", "Distal"]),
            ("Middle", 3, ["Proximal", "Intermediate", "Distal"]),
            ("Ring", 4, ["Proximal", "Intermediate", "Distal"]),
            ("Little", 5, ["Proximal", "Intermediate", "Distal"]),
        ] {
            let mut parent = "Hand".to_owned();
            for (part, index) in parts.into_iter().zip(1..) {
                let name = format!("{finger}{part}");
                let source = format!("finger{number}-{index}");
                add(&name, &parent, &source, &source);
                parent = name;
            }
        }
        add("UpperLeg", "Hips", "upperleg01", "upperleg02");
        add("LowerLeg", "UpperLeg", "lowerleg01", "lowerleg02");
        add("Foot", "LowerLeg", "foot", "foot");
        add("Toes", "Foot", "toe3-1", "toe3-3");
    }
    entries
}

/// Combines the weights of merged bones, strongest first.
fn merge(weights: &Weights, target: impl Fn(usize) -> usize) -> Weights {
    let mut merged: Vec<(u16, f32)> = Vec::with_capacity(INFLUENCES);
    for (&bone, &weight) in weights.bones.iter().zip(&weights.weights) {
        if weight == 0.0 {
            continue;
        }
        let bone = target(usize::from(bone)) as u16;
        match merged.iter_mut().find(|(other, _)| *other == bone) {
            Some((_, sum)) => *sum += weight,
            None => merged.push((bone, weight)),
        }
    }
    merged.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut result = Weights::default();
    for (i, (bone, weight)) in merged.into_iter().enumerate() {
        result.bones[i] = bone;
        result.weights[i] = weight;
    }
    result
}

/// Every part with its own material.
pub fn separate(parts: &[Part]) -> Vec<(&str, Vec<&Part>)> {
    parts
        .iter()
        .map(|part| (part.name.as_str(), vec![part]))
        .collect()
}

/// Only body, eyes and mouth: halves the draw calls.
pub fn grouped(parts: &[Part]) -> Vec<(&str, Vec<&Part>)> {
    let mut groups = vec![("body", vec![]), ("eyes", vec![]), ("mouth", vec![])];
    for part in parts {
        let group = match part.name.as_str() {
            "body" => 0,
            name if name.starts_with("eye") => 1,
            _ => 2,
        };
        groups[group].1.push(part);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use character_core::Morpher;

    #[test]
    fn humanoid_keeps_every_weight() {
        let morpher = Morpher::embedded().unwrap();
        let rig = Rig::humanoid(morpher.skeleton());
        assert_eq!(rig.bones.len(), 56);
        for (index, bone) in rig.bones.iter().enumerate() {
            assert_eq!(bone.parent.is_none(), index == 0, "{}", bone.name);
            assert!(bone.parent.is_none_or(|parent| parent < index));
        }
        let weights = rig.weights(&morpher.skeleton().weights);
        for w in &weights {
            assert!((w.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
        let mut used = vec![false; rig.bones.len()];
        for w in &weights {
            for (bone, weight) in w.bones.iter().zip(w.weights) {
                used[usize::from(*bone)] |= weight > 0.0;
            }
        }
        // Only the root bone on the floor moves nothing itself.
        assert_eq!(used.iter().filter(|used| !**used).count(), 1);
    }
}
