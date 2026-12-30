//! Writes a figure with its skeleton as GLB (binary glTF 2.0).
//!
//! Dimensions in metres, Y points up, the figure faces +Z, as glTF specifies.
//! Topology, UVs and bones are the same for every figure that wears the same
//! garments; skin below clothes is left out.

mod animation;
mod face;
mod godot;
mod rig;

pub use godot::import_settings as godot_import_settings;

use character_core::{
    Character, Morpher, Slot,
    animation::Animator,
    mesh::{BaseMesh, Part, bounds},
    skeleton::Weights,
    skin,
    wardrobe::{HAIR_CUTOFF, TINTED, UNTINTED},
};
use face::{Change, Face};
use glam::{Mat3, Mat4, Quat, Vec3};
use rig::Rig;
use serde_json::{Value, json};
use std::collections::HashMap;

const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;
const FLOAT: u32 = 5126;

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

/// Line that users are asked to put into their credits.
const CREDIT: &str = "Character created with Konutra3D (https://github.com/Darko-130/konutra3d)";

/// All bones, including those for facial expressions and single toes.
pub fn to_glb(morpher: &Morpher, character: &Character, name: &str) -> Vec<u8> {
    let rig = Rig::full(morpher.skeleton());
    write(morpher, character, name, &rig, rig::separate, "")
}

/// Compact skeleton with the bone names of Godot's humanoid profile.
pub fn to_godot_glb(morpher: &Morpher, character: &Character, name: &str) -> Vec<u8> {
    let rig = Rig::humanoid(morpher.skeleton());
    // Godot recognises loops by this suffix and removes it on import.
    write(morpher, character, name, &rig, rig::grouped, "-loop")
}

fn write(
    morpher: &Morpher,
    character: &Character,
    name: &str,
    rig: &Rig,
    groups: impl Fn(&[Part]) -> Vec<(&str, Vec<&Part>)>,
    loop_suffix: &str,
) -> Vec<u8> {
    let face = Face::new(morpher, character);
    let figure = morpher.figure(character);
    let dressed = morpher.wardrobe().dress(morpher.base(), &character.outfit);
    let mut buffers = Buffers::default();
    let mut materials = Vec::new();
    // Skin, eyes and mouth share one texture for their colours.
    let mut textures = vec![json!({
        "name": "body",
        "mimeType": "image/jpeg",
        "bufferView": buffers.image(&character.look.jpeg()),
    })];
    // Pores and shine of the skin; `materials` below refers to these numbers.
    for (name, file) in [
        ("skin_normal", skin::relief_jpeg()),
        ("skin_roughness", skin::gloss_jpeg()),
    ] {
        textures.push(json!({
            "name": name,
            "mimeType": "image/jpeg",
            "bufferView": buffers.image(file),
        }));
    }

    let normals = morpher.base().normals(&figure.positions);
    let base = Surface {
        mesh: &dressed.body,
        changes: face.changes(morpher, None, &figure.positions, &normals),
        normals,
        positions: &figure.positions,
        weights: rig.weights(&morpher.skeleton().weights),
    };
    let mut primitives = Vec::new();
    for (name, parts) in groups(&dressed.body.parts) {
        // Shoes can hide a whole part, and empty ones are not allowed.
        if parts.iter().all(|part| part.triangle_count == 0) {
            continue;
        }
        primitives.push(base.primitive(&parts, materials.len(), &mut buffers));
        let mut material = json!({
            "name": name,
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 },
                "metallicFactor": 0.0,
                "roughnessFactor": if name.starts_with("eye") { 0.15 } else { 0.6 },
            },
        });
        if name == "body" {
            material["normalTexture"] = json!({ "index": 1 });
            let surface = &mut material["pbrMetallicRoughness"];
            surface["metallicRoughnessTexture"] = json!({ "index": 2 });
            surface["roughnessFactor"] = json!(1.0);
        }
        materials.push(material);
    }
    let mut meshes = vec![json!({
        "name": name,
        "primitives": primitives,
        "extras": face.names(),
    })];

    // Separate objects, so that games can swap or hide them.
    for (garment, mesh) in &dressed.garments {
        let source = morpher.wardrobe().get(*garment);
        let positions = morpher.wardrobe().fit(*garment, &character.outfit, &figure);
        let normals = source.mesh.normals(&positions);
        let surface = Surface {
            mesh,
            changes: face.changes(morpher, Some(*garment), &positions, &normals),
            normals,
            positions: &positions,
            weights: rig.weights(&source.weights),
        };
        textures.push(json!({
            "name": garment.id(),
            "mimeType": "image/png",
            "bufferView": buffers.image(garment.texture()),
        }));
        let mut primitives = Vec::new();
        for part in mesh.parts.iter().filter(|part| part.triangle_count > 0) {
            primitives.push(surface.primitive(&[part], materials.len(), &mut buffers));
            let tinted = part.name == TINTED;
            let color = if tinted {
                character.outfit.color(garment.slot())
            } else {
                UNTINTED
            };
            let [r, g, b] = color.map(linear);
            let suffix = if tinted { "" } else { ".inner" };
            let mut material = json!({
                "name": format!("{}{suffix}", garment.id()),
                "doubleSided": true,
                "pbrMetallicRoughness": {
                    "baseColorFactor": [r, g, b, 1.0],
                    "baseColorTexture": { "index": textures.len() - 1 },
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.85,
                },
            });
            match garment.slot() {
                Slot::Brows | Slot::Lashes => material["alphaMode"] = json!("BLEND"),
                _ if garment.has_transparency() => {
                    material["alphaMode"] = json!("MASK");
                    material["alphaCutoff"] = json!(HAIR_CUTOFF);
                }
                _ => {}
            }
            materials.push(material);
        }
        let mut mesh = json!({ "name": garment.id(), "primitives": primitives });
        if !surface.changes.is_empty() {
            mesh["extras"] = face.names();
        }
        meshes.push(mesh);
    }

    let frames: Vec<(Vec3, Quat)> = rig
        .bones
        .iter()
        .map(|bone| {
            let frame = bone.frame(&figure.joints);
            let axes = Mat3::from_cols_array_2d(&frame.axes);
            (Vec3::from(frame.origin), Quat::from_mat3(&axes))
        })
        .collect();
    let mut nodes: Vec<Value> = rig
        .bones
        .iter()
        .zip(&frames)
        .map(|(bone, &(origin, rotation))| {
            let parent = bone.parent.map(|parent| frames[parent]);
            let (translation, rotation) = relative((origin, rotation), parent);
            json!({
                "name": bone.name,
                "translation": translation.to_array(),
                "rotation": rotation.to_array(),
            })
        })
        .collect();
    let mut roots = Vec::new();
    for (index, bone) in rig.bones.iter().enumerate() {
        match bone.parent {
            Some(parent) => {
                let children = &mut nodes[parent]["children"];
                match children.as_array_mut() {
                    Some(children) => children.push(json!(index)),
                    None => *children = json!([index]),
                }
            }
            None => roots.push(index),
        }
    }
    let inverse_bind: Vec<[f32; 16]> = frames
        .iter()
        .map(|&(origin, rotation)| {
            // Not `Mat4::inverse`: the last row has to be exactly 0 0 0 1.
            let back = rotation.inverse();
            Mat4::from_rotation_translation(back, back * -origin).to_cols_array()
        })
        .collect();
    let inverse_bind = {
        let bytes = float_bytes(&inverse_bind);
        buffers.add("MAT4", FLOAT, None, frames.len(), &bytes)
    };

    let animator = Animator::new(morpher.skeleton(), &figure.joints, character);
    let animations = animation::all(&animator, rig, &frames, loop_suffix, &mut buffers);

    // The figure sits beside the skeleton: glTF ignores the placement of
    // skinned meshes.
    let mut scene_nodes = roots.clone();
    for (index, mesh) in meshes.iter().enumerate() {
        scene_nodes.push(nodes.len());
        nodes.push(json!({ "name": mesh["name"], "mesh": index, "skin": 0 }));
    }

    let references = (0..textures.len()).map(|i| json!({ "source": i, "sampler": 0 }));
    let mut document = json!({
        "asset": {
            "version": "2.0",
            "generator": "Konutra3D",
            "extras": { "credit": CREDIT },
        },
        "scene": 0,
        "scenes": [{ "name": name, "nodes": scene_nodes }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "skins": [{
            "name": "Skeleton",
            "joints": (0..rig.bones.len()).collect::<Vec<_>>(),
            "inverseBindMatrices": inverse_bind,
            "skeleton": roots[0],
        }],
        "animations": animations,
        "textures": references.collect::<Vec<_>>(),
        "images": textures,
        // Smooth, with mipmaps, repeating.
        "samplers": [{ "magFilter": 9729, "minFilter": 9987 }],
        "accessors": buffers.accessors,
        "bufferViews": buffers.views,
        "buffers": [{ "byteLength": buffers.bytes.len() }],
    });
    let credits = character.credits();
    if !credits.is_empty() {
        document["asset"]["copyright"] = json!(credits.join("; "));
    }
    container(document.to_string().into_bytes(), buffers.bytes)
}

/// A mesh with everything that is stored per position.
struct Surface<'a> {
    mesh: &'a BaseMesh,
    positions: &'a [[f32; 3]],
    normals: Vec<[f32; 3]>,
    weights: Vec<Weights>,
    changes: Vec<Change>,
}

impl Surface<'_> {
    fn primitive(&self, parts: &[&Part], material: usize, buffers: &mut Buffers) -> Value {
        let (vertices, indices) = geometry(self.mesh, parts);
        let all = &self.mesh.vertices;
        let points = || vertices.iter().map(|&v| all[v].position as usize);
        let positions: Vec<_> = points().map(|p| self.positions[p]).collect();
        let (min, max) = bounds(&positions);
        let position = buffers.floats("VEC3", ARRAY_BUFFER, &positions);
        buffers.accessors[position]["min"] = json!(min);
        buffers.accessors[position]["max"] = json!(max);
        let normals: Vec<_> = points().map(|p| self.normals[p]).collect();
        let uvs: Vec<_> = vertices.iter().map(|&v| all[v].uv).collect();
        let joints: Vec<u8> = points()
            .flat_map(|p| self.weights[p].bones)
            .flat_map(u16::to_le_bytes)
            .collect();
        let weights: Vec<_> = points().map(|p| self.weights[p].weights).collect();
        let index_bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let points: Vec<_> = points().collect();
        let targets = self.changes.iter();
        let targets: Vec<_> = targets.map(|c| c.target(&points, buffers)).collect();
        let mut primitive = json!({
            "attributes": {
                "POSITION": position,
                "NORMAL": buffers.floats("VEC3", ARRAY_BUFFER, &normals),
                "TEXCOORD_0": buffers.floats("VEC2", ARRAY_BUFFER, &uvs),
                "JOINTS_0": buffers.add(
                    "VEC4", UNSIGNED_SHORT, Some(ARRAY_BUFFER), vertices.len(), &joints,
                ),
                "WEIGHTS_0": buffers.floats("VEC4", ARRAY_BUFFER, &weights),
            },
            "indices": buffers.add(
                "SCALAR", UNSIGNED_INT, Some(ELEMENT_ARRAY_BUFFER), indices.len(), &index_bytes,
            ),
            "material": material,
        });
        if !targets.is_empty() {
            primitive["targets"] = json!(targets);
        }
        primitive
    }
}

/// glTF colour factors are linear, colour pickers use sRGB.
fn linear(value: u8) -> f32 {
    let x = f32::from(value) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Placement of a bone in the space of its parent.
fn relative((origin, rotation): (Vec3, Quat), parent: Option<(Vec3, Quat)>) -> (Vec3, Quat) {
    match parent {
        Some((parent_origin, parent_rotation)) => {
            let back = parent_rotation.inverse();
            (
                back * (origin - parent_origin),
                (back * rotation).normalize(),
            )
        }
        None => (origin, rotation),
    }
}

/// Render vertices of the parts and their triangles with indices into them.
fn geometry(base: &BaseMesh, parts: &[&Part]) -> (Vec<usize>, Vec<u32>) {
    let triangles = parts.iter().flat_map(|part| {
        let first = part.first_triangle as usize;
        &base.triangles[first..first + part.triangle_count as usize]
    });
    let mut vertices = Vec::new();
    let mut ids = HashMap::new();
    let indices = triangles
        .flatten()
        .map(|&vertex| {
            *ids.entry(vertex).or_insert_with(|| {
                vertices.push(vertex as usize);
                (vertices.len() - 1) as u32
            })
        })
        .collect();
    (vertices, indices)
}

#[derive(Default)]
struct Buffers {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffers {
    /// Appends data and returns the index of its accessor.
    fn add(
        &mut self,
        kind: &str,
        component: u32,
        target: Option<u32>,
        count: usize,
        bytes: &[u8],
    ) -> usize {
        let view = self.view(bytes, target);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": component,
            "count": count,
            "type": kind,
        }));
        self.accessors.len() - 1
    }

    /// Appends data and returns the index of its view.
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        // All elements are multiples of 4 bytes in size, so the alignment is
        // right.
        debug_assert!(self.bytes.len().is_multiple_of(4) && bytes.len().is_multiple_of(4));
        let mut view = json!({
            "buffer": 0,
            "byteOffset": self.bytes.len(),
            "byteLength": bytes.len(),
        });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.bytes.extend(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    /// Appends an image file and returns the index of its view.
    fn image(&mut self, file: &[u8]) -> usize {
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": self.bytes.len(),
            "byteLength": file.len(),
        }));
        self.bytes.extend(file);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self.views.len() - 1
    }

    fn floats<const N: usize>(&mut self, kind: &str, target: u32, items: &[[f32; N]]) -> usize {
        self.add(kind, FLOAT, Some(target), items.len(), &float_bytes(items))
    }
}

fn float_bytes<const N: usize>(items: &[[f32; N]]) -> Vec<u8> {
    items
        .iter()
        .flatten()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}

fn container(mut json: Vec<u8>, binary: Vec<u8>) -> Vec<u8> {
    json.resize(json.len().next_multiple_of(4), b' ');
    let length = 12 + 8 + json.len() + 8 + binary.len();
    let mut out = Vec::with_capacity(length);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((length as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", json), (b"BIN\0", binary)] {
        out.extend((chunk.len() as u32).to_le_bytes());
        out.extend(kind);
        out.extend(chunk);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use character_core::Param;

    fn parse(glb: &[u8]) -> (Value, &[u8]) {
        let word = |at: usize| u32::from_le_bytes(glb[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(&glb[..4], b"glTF");
        assert_eq!(word(8), glb.len());
        let end = 20 + word(12);
        assert_eq!(end + 8 + word(end), glb.len());
        (
            serde_json::from_slice(&glb[20..end]).unwrap(),
            &glb[end + 8..],
        )
    }

    fn global(nodes: &Value, morpher: &Morpher, bone: usize) -> Mat4 {
        let read = |value: &Value| -> Vec<f32> { serde_json::from_value(value.clone()).unwrap() };
        let node = &nodes[bone];
        let local = Mat4::from_rotation_translation(
            Quat::from_slice(&read(&node["rotation"])),
            Vec3::from_slice(&read(&node["translation"])),
        );
        match morpher.skeleton().bones[bone].parent {
            Some(parent) => global(nodes, morpher, parent.into()) * local,
            None => local,
        }
    }

    /// In the rest pose the skeleton must not deform the figure.
    #[test]
    fn rest_pose_leaves_the_figure_unchanged() {
        let morpher = Morpher::embedded().unwrap();
        let mut character = Character::default();
        character.set(Param::LegLength, 1.0);
        character.set(Param::Weight, 1.0);
        let glb = to_glb(&morpher, &character, "Test");
        let (document, binary) = parse(&glb);
        let accessor = &document["skins"][0]["inverseBindMatrices"];
        let view = &document["accessors"][accessor.as_u64().unwrap() as usize]["bufferView"];
        let view = &document["bufferViews"][view.as_u64().unwrap() as usize];
        let start = view["byteOffset"].as_u64().unwrap() as usize;
        let floats: Vec<f32> = binary[start..]
            .as_chunks::<4>()
            .0
            .iter()
            .take(163 * 16)
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        for (bone, inverse) in floats.as_chunks::<16>().0.iter().enumerate() {
            assert_eq!([3, 7, 11, 15].map(|i| inverse[i]), [0.0, 0.0, 0.0, 1.0]);
            let product =
                global(&document["nodes"], &morpher, bone) * Mat4::from_cols_slice(inverse);
            assert!(product.abs_diff_eq(Mat4::IDENTITY, 1e-4), "bone {bone}");
        }
    }

    #[test]
    fn borrowed_eyes_name_their_author() {
        let morpher = Morpher::embedded().unwrap();
        let mut character = Character::default();
        let copyright = |character: &Character| {
            let glb = to_glb(&morpher, character, "Test");
            parse(&glb).0["asset"]["copyright"].clone()
        };
        assert_eq!(copyright(&character), Value::Null);
        character.look.eyes = character_core::Eyes::Violet;
        assert!(copyright(&character).as_str().unwrap().contains("MTKnife"));
    }

    #[test]
    fn every_figure_shares_topology_and_uvs() {
        let morpher = Morpher::embedded().unwrap();
        let mut other = Character::default();
        for &param in Param::ALL {
            other.set(param, 0.8);
        }
        let read = |character: &Character| {
            let glb = to_glb(&morpher, character, "Test");
            let (document, binary) = parse(&glb);
            let mut constant = Vec::new();
            for primitive in document["meshes"][0]["primitives"].as_array().unwrap() {
                for id in [
                    &primitive["indices"],
                    &primitive["attributes"]["TEXCOORD_0"],
                ] {
                    let accessor = &document["accessors"][id.as_u64().unwrap() as usize];
                    let view = accessor["bufferView"].as_u64().unwrap() as usize;
                    let view = &document["bufferViews"][view];
                    let start = view["byteOffset"].as_u64().unwrap() as usize;
                    let length = view["byteLength"].as_u64().unwrap() as usize;
                    constant.push(binary[start..start + length].to_vec());
                }
            }
            constant
        };
        assert_eq!(read(&Character::default()), read(&other));
    }
}
