//! Reads the garments that `garments.py` has prepared.

use crate::{
    obj::Obj,
    rig::{Influences, strongest},
    target::{Offsets, pack},
};
use character_core::{
    BaseMesh, Garment, Part, RenderVertex, Slot,
    morph::Target,
    skeleton::Skeleton,
    wardrobe::{Fit, GarmentMesh, Wardrobe},
};
use serde_json::Value;
use std::collections::HashMap;

/// Distance of plain socks to the skin.
const SNUG: f32 = 0.004;
/// How far the influences on a skirt are averaged, in metres.
const SOFTENING: f32 = 0.12;
/// Dresses are softened from here down, relative to the height of the figure.
const HIPS: f32 = 0.68;
const BELOW_HIPS: f32 = 0.58;
/// Of the figure in `base.obj`, in metres.
const HEIGHT: f32 = 1.6;

/// Long gowns are shortened by this much below this height.
const HEM: f32 = 0.09;
const HEM_FROM: f32 = 0.5;
/// Where glasses begin to bend inwards.
const BEHIND_EARS: f32 = 0.045;

const LOWER_TEETH: f32 = 0.007;

/// Positions in `base.obj` that garments hang on but the figure does not show.
pub struct Helpers(Vec<usize>);

impl Helpers {
    /// How a morph target moves the helpers.
    pub fn target(&self, name: &str, offsets: &Offsets) -> Target {
        let moved = self.0.iter().enumerate();
        let moved = moved.filter_map(|(id, point)| Some((id as u16, *offsets.get(point)?)));
        pack(name, moved.collect())
    }
}

/// Wardrobe without morph targets yet, plus the helpers needed to compute them.
pub fn parse(
    source: &str,
    obj: &Obj,
    influences: &[Influences],
    skeleton: &Skeleton,
) -> Result<(Wardrobe, Helpers), String> {
    let list: Vec<Value> = serde_json::from_str(source).map_err(|e| format!("garments: {e}"))?;
    let mut helpers = Vec::new();
    let mut ids: HashMap<usize, u16> = HashMap::new();
    let mut anchor = |point: usize| -> Result<u16, String> {
        if point >= obj.points.len() {
            return Err(format!("position {point} is missing"));
        }
        if let Some(&id) = obj.ids.get(&point) {
            return u16::try_from(id).map_err(|_| "too many positions".into());
        }
        let next = obj.mesh.positions.len() + helpers.len();
        if let Some(&id) = ids.get(&point) {
            return Ok(id);
        }
        let id = u16::try_from(next).map_err(|_| "too many anchors")?;
        helpers.push(point);
        ids.insert(point, id);
        Ok(id)
    };

    let bone = |name: &str| {
        let found = skeleton.bones.iter().position(|bone| bone.name == name);
        found
            .map(|id| id as u16)
            .ok_or(format!("bone {name} is missing"))
    };
    let normals = obj.mesh.normals(&obj.mesh.positions);
    let mut garments = Vec::new();
    for item in &list {
        let name = item["name"].as_str().ok_or("garment without a name")?;
        let error = |what: &str| format!("{name}: {what}");

        let mut spans = [[0; 2]; 3];
        let mut factors = [0.0; 3];
        let mut lengths = [0.0; 3];
        for axis in 0..3 {
            let [a, b, size] = floats(&item["spans"][axis]).ok_or_else(|| error("spans"))?;
            spans[axis] = [anchor(a as usize)?, anchor(b as usize)?];
            lengths[axis] = (obj.points[a as usize][axis] - obj.points[b as usize][axis]).abs();
            // The spans are measured on the figure, so no unit remains.
            factors[axis] = 1.0 / size;
        }

        let mut fits = Vec::new();
        let mut influences_here = Vec::new();
        let mut positions: Vec<[f32; 3]> = Vec::new();
        for entry in item["fits"].as_array().into_iter().flatten() {
            let points: [f32; 3] = floats(&entry[0]).ok_or_else(|| error("anchors"))?;
            let points = points.map(|p| p as usize);
            let shares: [f32; 3] = floats(&entry[1]).ok_or_else(|| error("weights"))?;
            let offset: [f32; 3] = floats(&entry[2]).ok_or_else(|| error("offset"))?;
            fits.push(Fit {
                anchors: [anchor(points[0])?, anchor(points[1])?, anchor(points[2])?],
                weights: shares,
                offset: std::array::from_fn(|axis| offset[axis] * factors[axis]),
            });
            positions.push(std::array::from_fn(|axis| {
                let anchors = (0..3).map(|i| obj.points[points[i]][axis] * shares[i]);
                anchors.sum::<f32>() + offset[axis] * factors[axis] * lengths[axis]
            }));
            let mut mixed = Influences::new();
            for (point, share) in points.into_iter().zip(shares) {
                for &(bone, weight) in &influences[point] {
                    let weight = weight * share.max(0.0);
                    match mixed.iter_mut().find(|(other, _)| *other == bone) {
                        Some((_, sum)) => *sum += weight,
                        None => mixed.push((bone, weight)),
                    }
                }
            }
            influences_here.push(mixed);
        }
        let mesh = mesh(&item["parts"]).ok_or_else(|| error("faces"))?;
        let garment = Garment::ALL.iter().find(|g| g.id() == name);
        let garment = garment.ok_or_else(|| error("unknown"))?;
        if matches!(garment.slot(), Slot::Hat | Slot::Glasses) {
            // They do not bend.
            influences_here.fill(vec![(bone("head")?, 1.0)]);
        }
        if garment.is_skirt() {
            // A train would fly up with the toes.
            for (id, _) in influences_here.iter_mut().flatten() {
                for side in ["L", "R"] {
                    let name = &skeleton.bones[usize::from(*id)].name;
                    if name.ends_with(side) && (name.starts_with("foot") || name.starts_with("toe"))
                    {
                        *id = bone(&format!("lowerleg02.{side}"))?;
                    }
                }
            }
            // Otherwise it would split between the legs like trousers.
            soften(
                &mut influences_here,
                &mesh,
                &positions,
                garment.slot() == Slot::Dress,
            );
        }
        let weights = influences_here
            .into_iter()
            .map(strongest)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| error("a position has no weights"))?;

        let skin = |key: &str| {
            let points = item[key].as_array().into_iter().flatten();
            let ids = points.map(|p| obj.ids.get(&(p.as_u64()? as usize)).map(|&id| id as u16));
            ids.collect::<Option<Vec<_>>>().ok_or_else(|| error(key))
        };
        let hides = skin("hides")?;
        let skin = skin("skin")?;
        if matches!(garment, Garment::AnkleSocks | Garment::KneeSocks) {
            // They are made much too wide.
            for ((fit, p), &skin) in fits.iter_mut().zip(&positions).zip(&skin) {
                let (from, normal) = (obj.mesh.positions[skin as usize], normals[skin as usize]);
                let height: f32 = (0..3).map(|i| (p[i] - from[i]) * normal[i]).sum();
                for axis in 0..3 {
                    fit.offset[axis] -= (height - SNUG).max(0.0) * normal[axis] / lengths[axis];
                }
            }
        }
        for (fit, p) in fits.iter_mut().zip(&positions) {
            let [x, y] = shift(*garment, *p);
            fit.offset[0] += x / lengths[0];
            fit.offset[1] += y / lengths[1];
        }
        garments.push(GarmentMesh {
            name: name.to_owned(),
            mesh,
            fits,
            spans,
            weights,
            skin,
            hides,
            tucks: Vec::new(),
            clearance: Vec::new(),
        });
    }
    let positions = helpers.iter().map(|&point| obj.points[point]).collect();
    let wardrobe = Wardrobe {
        helpers: positions,
        targets: Vec::new(),
        garments,
    };
    Ok((wardrobe, Helpers(helpers)))
}

/// Corrects the form of some garments, sideways and upwards in metres.
fn shift(garment: Garment, [x, y, z]: [f32; 3]) -> [f32; 2] {
    let below = (1.0 - y / HEM_FROM).clamp(0.0, 1.0);
    match garment {
        // Feet need room to walk, only the train lies on the floor.
        Garment::EveningGown => [0.0, HEM * below * ((z + 0.1) / 0.12).clamp(0.0, 1.0)],
        Garment::Kimono => [0.0, HEM * below],
        // The ends of the temples stay below the hair.
        Garment::ThickRim => [-x.signum() * 0.4 * (BEHIND_EARS - z).max(0.0), 0.0],
        // A smile shows the upper teeth, not the lower ones.
        _ if garment.slot() == Slot::Teeth => [0.0, -LOWER_TEETH],
        _ => [0.0; 2],
    }
}

/// Averages the influences of neighbouring positions several times, for a dress
/// only below the hips.
fn soften(influences: &mut [Influences], mesh: &BaseMesh, positions: &[[f32; 3]], dress: bool) {
    let mut neighbours = vec![Vec::new(); influences.len()];
    let mut lengths = 0.0;
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|v| mesh.vertices[v as usize].position as usize);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            neighbours[from].push(to);
            neighbours[to].push(from);
            let way = positions[from].iter().zip(positions[to]);
            lengths += way.map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
        }
    }
    // Each round reaches one edge further, but only with half of the weight.
    let edge = lengths / (3 * mesh.triangles.len()) as f32;
    let rounds = (SOFTENING / edge).powi(2).ceil().min(500.0) as usize;
    let original = dress.then(|| influences.to_vec());
    for _ in 0..rounds {
        let before = influences.to_vec();
        for (result, neighbours) in influences.iter_mut().zip(&neighbours) {
            let share = 0.5 / neighbours.len().max(1) as f32;
            for (_, weight) in result.iter_mut() {
                *weight *= 0.5;
            }
            for &(bone, weight) in neighbours.iter().flat_map(|&n| &before[n]) {
                match result.iter_mut().find(|(other, _)| *other == bone) {
                    Some((_, sum)) => *sum += weight * share,
                    None => result.push((bone, weight * share)),
                }
            }
        }
    }
    for (i, original) in original.into_iter().flatten().enumerate() {
        let amount = (HIPS - positions[i][1] / HEIGHT) / (HIPS - BELOW_HIPS);
        let amount = amount.clamp(0.0, 1.0);
        for (_, weight) in &mut influences[i] {
            *weight *= amount;
        }
        for (bone, weight) in original {
            let weight = weight * (1.0 - amount);
            match influences[i].iter_mut().find(|(other, _)| *other == bone) {
                Some((_, sum)) => *sum += weight,
                None => influences[i].push((bone, weight)),
            }
        }
    }
}

/// The positions follow from the fits.
fn mesh(parts: &Value) -> Option<BaseMesh> {
    let mut mesh = BaseMesh {
        positions: Vec::new(),
        vertices: Vec::new(),
        triangles: Vec::new(),
        parts: Vec::new(),
    };
    // The tinted part comes first.
    let mut parts: Vec<_> = parts.as_object()?.iter().collect();
    parts.sort_by_key(|(name, _)| *name != character_core::wardrobe::TINTED);
    for (name, faces) in parts {
        // Parts have different colours, so they share no vertices.
        let mut ids = HashMap::new();
        let first_triangle = mesh.triangles.len() as u32;
        for face in faces.as_array()? {
            let corners = face.as_array()?.iter().map(|corner| {
                let [position, u, v] = floats(corner)?;
                let id = *ids
                    .entry((position as u32, u.to_bits(), v.to_bits()))
                    .or_insert_with(|| {
                        mesh.vertices.push(RenderVertex {
                            position: position as u32,
                            uv: [u, v],
                        });
                        mesh.vertices.len() as u32 - 1
                    });
                Some(id)
            });
            let corners: Vec<u32> = corners.collect::<Option<_>>()?;
            for i in 1..corners.len() - 1 {
                mesh.triangles
                    .push([corners[0], corners[i], corners[i + 1]]);
            }
        }
        mesh.parts.push(Part {
            name: name.clone(),
            first_triangle,
            triangle_count: mesh.triangles.len() as u32 - first_triangle,
        });
    }
    Some(mesh)
}

fn floats<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let numbers = value.as_array()?.iter().map(|x| Some(x.as_f64()? as f32));
    numbers.collect::<Option<Vec<_>>>()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_are_split_and_the_tinted_part_comes_first() {
        let parts = serde_json::json!({
            "inner": [[[0, 0, 0], [1, 1, 0], [2, 1, 1]]],
            "main": [[[0, 0, 0], [1, 1, 0], [2, 1, 1], [3, 0, 1]]],
        });
        let mesh = mesh(&parts).unwrap();
        assert_eq!(mesh.vertices.len(), 7);
        assert_eq!(mesh.triangles, [[0, 1, 2], [0, 2, 3], [4, 5, 6]]);
        assert_eq!(mesh.parts[0].name, "main");
        assert_eq!(mesh.parts[1].first_triangle, 2);
        assert!(super::mesh(&serde_json::json!({ "main": [[[0, 0]]] })).is_none());
    }
}
