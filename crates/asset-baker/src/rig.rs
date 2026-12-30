//! Reads MakeHuman's skeleton (`.mhskel`) and weights (`.mhw`).

use crate::{
    obj::Obj,
    target::{Offsets, pack},
};
use character_core::{
    morph::Target,
    skeleton::{Bone, INFLUENCES, Skeleton, Weights},
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

/// A joint is the centre of several positions in `base.obj`.
pub struct Joint {
    points: Vec<usize>,
}

impl Joint {
    fn mean(&self, at: impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
        let mut sum = [0.0; 3];
        for &point in &self.points {
            let p = at(point);
            for axis in 0..3 {
                sum[axis] += p[axis];
            }
        }
        sum.map(|x| x / self.points.len() as f32)
    }
}

/// How a morph target moves the joints.
pub fn joint_target(name: &str, joints: &[Joint], offsets: &Offsets) -> Target {
    let moved = joints
        .iter()
        .enumerate()
        .map(|(id, joint)| {
            let offset = joint.mean(|point| offsets.get(&point).copied().unwrap_or_default());
            (id as u16, offset)
        })
        .collect();
    pack(name, moved)
}

/// Bones with their weights, in no particular order.
pub type Influences = Vec<(u16, f32)>;

/// Skeleton without morph targets yet, plus the joints needed to compute them
/// and the influences on all positions in `base.obj`.
pub fn parse(
    rig: &str,
    weights: &str,
    obj: &Obj,
) -> Result<(Skeleton, Vec<Joint>, Vec<Influences>), String> {
    let rig: Value = serde_json::from_str(rig).map_err(|e| format!("skeleton: {e}"))?;
    let weights: Value = serde_json::from_str(weights).map_err(|e| format!("weights: {e}"))?;
    let object = |value: &Value, name: &str| -> Result<Map<String, Value>, String> {
        let found = value[name].as_object().cloned();
        found.ok_or_else(|| format!("section {name} is missing"))
    };

    // Sorted so that the result is always the same.
    let sources: BTreeMap<String, Value> = object(&rig, "joints")?.into_iter().collect();
    let mut joints = Vec::new();
    let mut joint_ids = HashMap::new();
    for (name, points) in &sources {
        let points = points
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| p.as_u64().map(|p| p as usize))
            .collect::<Option<Vec<_>>>()
            .filter(|p| !p.is_empty() && p.iter().all(|&p| p < obj.points.len()))
            .ok_or_else(|| format!("joint {name} is invalid"))?;
        joint_ids.insert(name.as_str(), joints.len() as u16);
        joints.push(Joint { points });
    }
    let joint = |value: &Value| -> Result<u16, String> {
        value
            .as_str()
            .and_then(|name| joint_ids.get(name).copied())
            .ok_or_else(|| format!("joint {value} is missing"))
    };

    let planes = object(&rig, "planes")?;
    let mut waiting: BTreeMap<String, Value> = object(&rig, "bones")?.into_iter().collect();
    let mut bones: Vec<Bone> = Vec::new();
    let mut bone_ids: HashMap<String, u16> = HashMap::new();
    // List parents before children.
    while !waiting.is_empty() {
        let ready: Vec<String> = waiting
            .iter()
            .filter(|(_, bone)| {
                bone["parent"]
                    .as_str()
                    .is_none_or(|parent| bone_ids.contains_key(parent))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if ready.is_empty() {
            return Err("the skeleton has bones without a valid parent".into());
        }
        for name in ready {
            let source = waiting.remove(&name).expect("just found");
            let plane = source["rotation_plane"]
                .as_str()
                .and_then(|plane| planes.get(plane))
                .ok_or_else(|| format!("bend plane of {name} is missing"))?;
            bone_ids.insert(name.clone(), bones.len() as u16);
            bones.push(Bone {
                parent: source["parent"].as_str().map(|parent| bone_ids[parent]),
                head: joint(&source["head"])?,
                tail: joint(&source["tail"])?,
                plane: [joint(&plane[0])?, joint(&plane[1])?, joint(&plane[2])?],
                name,
            });
        }
    }

    let mut influences: Vec<Influences> = vec![Vec::new(); obj.points.len()];
    for (name, list) in object(&weights, "weights")? {
        let bone = *bone_ids
            .get(&name)
            .ok_or_else(|| format!("weights for unknown bone {name}"))?;
        for entry in list.as_array().into_iter().flatten() {
            let (Some(point), Some(weight)) = (entry[0].as_u64(), entry[1].as_f64()) else {
                return Err(format!("weights of {name} are invalid"));
            };
            if let Some(list) = influences.get_mut(point as usize) {
                list.push((bone, weight as f32));
            }
        }
    }
    let mut weights = vec![Weights::default(); obj.mesh.positions.len()];
    for (&point, &id) in &obj.ids {
        weights[id as usize] =
            strongest(influences[point].clone()).ok_or("a position has no weights")?;
    }

    Ok((
        Skeleton {
            bones,
            joints: joints.iter().map(|j| j.mean(|p| obj.points[p])).collect(),
            weights,
            targets: Vec::new(),
        },
        joints,
        influences,
    ))
}

/// Keeps the strongest influences and scales their sum to 1.
pub fn strongest(mut influences: Influences) -> Option<Weights> {
    influences.retain(|(_, weight)| *weight > 0.0);
    influences.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    influences.truncate(INFLUENCES);
    let sum: f32 = influences.iter().map(|(_, weight)| weight).sum();
    if influences.is_empty() {
        return None;
    }
    let mut result = Weights::default();
    for (i, (bone, weight)) in influences.into_iter().enumerate() {
        result.bones[i] = bone;
        result.weights[i] = weight / sum;
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_strongest_weights() {
        let w = strongest(vec![
            (1, 0.1),
            (2, 0.4),
            (3, 0.0),
            (4, 0.2),
            (5, 0.2),
            (6, 0.2),
        ]);
        let w = w.unwrap();
        assert_eq!(w.bones, [2, 4, 5, 6]);
        assert!((w.weights[0] - 0.4).abs() < 1e-6);
        assert!((w.weights.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!(strongest(vec![(1, 0.0)]).is_none());
    }
}
