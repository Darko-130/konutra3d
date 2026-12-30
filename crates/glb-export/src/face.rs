//! Expressions as morph targets, which Blender calls shape keys and Godot blend
//! shapes.

use crate::{Buffers, FLOAT, UNSIGNED_INT, float_bytes};
use character_core::{
    BaseMesh, Character, Figure, Garment, Morpher, Param, Side,
    expression::{EXPRESSIONS, MOVEMENTS},
    mesh::bounds,
};
use serde_json::{Value, json};

/// Smaller changes, in metres and of the normals, are left out.
const STILL: f32 = 2e-5;
const SAME_NORMAL: f32 = 3e-3;

struct Shape {
    name: String,
    figure: Figure,
    character: Character,
}

/// All expressions of a figure. At full strength each of them replaces what the
/// face shows otherwise, a single movement only its own part of it.
pub struct Face(Vec<Shape>);

impl Face {
    pub fn new(morpher: &Morpher, current: &Character) -> Self {
        let mut shapes = Vec::new();
        let mut add = |name: String, change: &dyn Fn(&mut Character)| {
            let mut character = current.clone();
            change(&mut character);
            shapes.push(Shape {
                name,
                figure: morpher.figure(&character),
                character,
            });
        };
        add("Neutral".into(), &Character::relax);
        add("Blink".into(), &|c| c.set(Param::Eyelids, -1.0));
        for expression in EXPRESSIONS {
            add(expression.id.into(), &|c| c.express(expression, 1.0));
        }
        for movement in MOVEMENTS {
            let sides = if movement.is_paired() { 2 } else { 1 };
            for side in Side::BOTH.into_iter().take(sides) {
                add(movement.name(side), &|c| {
                    c.set_side(movement.param, side, movement.end);
                });
            }
        }
        Self(shapes)
    }

    /// Changes of the body or of a garment. Empty if no expression moves it.
    pub fn changes(
        &self,
        morpher: &Morpher,
        garment: Option<Garment>,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
    ) -> Vec<Change> {
        let mesh = match garment {
            Some(garment) => &morpher.wardrobe().get(garment).mesh,
            None => morpher.base(),
        };
        let changes = self.0.iter().map(|shape| {
            let fitted = garment.map(|garment| {
                let outfit = &shape.character.outfit;
                morpher.wardrobe().fit(garment, outfit, &shape.figure)
            });
            let moved = fitted.as_ref().unwrap_or(&shape.figure.positions);
            Change::new(mesh, [positions, normals], moved)
        });
        let changes: Vec<_> = changes.collect();
        if changes.iter().all(|change| !change.touches_anything()) {
            return Vec::new();
        }
        changes
    }

    /// Names of all expressions, as Blender and Godot expect them in a mesh.
    pub fn names(&self) -> Value {
        let names: Vec<_> = self.0.iter().map(|shape| &shape.name).collect();
        json!({ "targetNames": names })
    }
}

/// How an expression changes each position of a mesh.
pub struct Change {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    moves: Vec<bool>,
}

impl Change {
    fn new(mesh: &BaseMesh, [positions, normals]: [&[[f32; 3]]; 2], moved: &[[f32; 3]]) -> Self {
        let between = |from: &[[f32; 3]], to: &[[f32; 3]]| -> Vec<[f32; 3]> {
            let pairs = from.iter().zip(to);
            pairs
                .map(|(a, b)| std::array::from_fn(|axis| b[axis] - a[axis]))
                .collect()
        };
        let positions = between(positions, moved);
        let normals = between(normals, &mesh.normals(moved));
        let far = |v: &[f32; 3], limit: f32| v.iter().any(|x| x.abs() > limit);
        let pairs = positions.iter().zip(&normals);
        let moves = pairs.map(|(p, n)| far(p, STILL) || far(n, SAME_NORMAL));
        Self {
            moves: moves.collect(),
            positions,
            normals,
        }
    }

    fn touches_anything(&self) -> bool {
        self.moves.contains(&true)
    }

    /// Morph target of a primitive whose vertices are at `points`. Only what
    /// moves is stored.
    pub fn target(&self, points: &[usize], buffers: &mut Buffers) -> Value {
        let moving: Vec<usize> = (0..points.len())
            .filter(|&vertex| self.moves[points[vertex]])
            .collect();
        let indices = (!moving.is_empty()).then(|| {
            let bytes = moving.iter().flat_map(|&v| (v as u32).to_le_bytes());
            buffers.view(&bytes.collect::<Vec<_>>(), None)
        });
        let mut add = |values: &[[f32; 3]], limits: bool| {
            let mut accessor = json!({
                "componentType": FLOAT,
                "count": points.len(),
                "type": "VEC3",
            });
            let values: Vec<_> = moving.iter().map(|&v| values[points[v]]).collect();
            if limits {
                // Everything that is left out counts as 0.
                let mut all = values.clone();
                if all.len() < points.len() {
                    all.push([0.0; 3]);
                }
                let (min, max) = bounds(&all);
                accessor["min"] = json!(min);
                accessor["max"] = json!(max);
            }
            if let Some(indices) = indices {
                accessor["sparse"] = json!({
                    "count": values.len(),
                    "indices": { "bufferView": indices, "componentType": UNSIGNED_INT },
                    "values": { "bufferView": buffers.view(&float_bytes(&values), None) },
                });
            }
            buffers.accessors.push(accessor);
            buffers.accessors.len() - 1
        };
        json!({
            "POSITION": add(&self.positions, true),
            "NORMAL": add(&self.normals, false),
        })
    }
}
