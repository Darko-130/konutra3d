//! Reads the groups we need from MakeHuman's `base.obj`.

use character_core::{BaseMesh, Part, RenderVertex};
use std::collections::HashMap;

/// Groups to keep. Helper geometry for clothes and hair and the joint cubes are
/// left out.
const PARTS: [(&str, &str); 6] = [
    ("body", "body"),
    ("helper-l-eye", "eye.L"),
    ("helper-r-eye", "eye.R"),
    ("helper-upper-teeth", "teeth.upper"),
    ("helper-lower-teeth", "teeth.lower"),
    ("helper-tongue", "tongue"),
];

/// MakeHuman works in decimetres.
pub const METRES_PER_UNIT: f32 = 0.1;

/// OBJ corner: position index and UV index, both starting at 0.
type Corner = (usize, usize);

/// Position index in `base.obj` (from 0) → index in `BaseMesh`.
pub type PositionIds = HashMap<usize, u32>;

pub struct Obj {
    pub mesh: BaseMesh,
    pub ids: PositionIds,
    /// All positions in the file, including helper geometry, in mesh space.
    pub points: Vec<[f32; 3]>,
}

pub fn parse(source: &str) -> Result<Obj, String> {
    let mut points: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut faces: HashMap<&str, Vec<Vec<Corner>>> = HashMap::new();
    let mut group = "";

    for (index, line) in source.lines().enumerate() {
        let error = |what: &str| format!("line {}: {what}", index + 1);
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => points.push(numbers(words).ok_or_else(|| error("invalid position"))?),
            Some("vt") => uvs.push(numbers(words).ok_or_else(|| error("invalid UV"))?),
            Some("g") => group = words.next().ok_or_else(|| error("group without a name"))?,
            Some("f") => {
                let face = words
                    .map(corner)
                    .collect::<Option<Vec<_>>>()
                    .filter(|f| f.len() >= 3)
                    .ok_or_else(|| error("invalid face"))?;
                faces.entry(group).or_default().push(face);
            }
            _ => {}
        }
    }

    let mut mesh = BaseMesh {
        positions: Vec::new(),
        vertices: Vec::new(),
        triangles: Vec::new(),
        parts: Vec::new(),
    };
    let mut position_ids = PositionIds::new();
    let mut vertex_ids: HashMap<Corner, u32> = HashMap::new();

    for (group, name) in PARTS {
        let faces = faces
            .get(group)
            .ok_or_else(|| format!("group {group} is missing"))?;
        let first_triangle = mesh.triangles.len() as u32;
        for face in faces {
            let mut ids = Vec::with_capacity(face.len());
            for &(point, uv) in face {
                let position = *points.get(point).ok_or("position index out of range")?;
                let [u, v] = *uvs.get(uv).ok_or("UV index out of range")?;
                let position_id = *position_ids.entry(point).or_insert_with(|| {
                    mesh.positions.push(position.map(|x| x * METRES_PER_UNIT));
                    mesh.positions.len() as u32 - 1
                });
                ids.push(*vertex_ids.entry((point, uv)).or_insert_with(|| {
                    mesh.vertices.push(RenderVertex {
                        position: position_id,
                        // OBJ counts V from the bottom, glTF from the top.
                        uv: [u, 1.0 - v],
                    });
                    mesh.vertices.len() as u32 - 1
                }));
            }
            for i in 1..ids.len() - 1 {
                mesh.triangles.push([ids[0], ids[i], ids[i + 1]]);
            }
        }
        mesh.parts.push(Part {
            name: name.to_owned(),
            first_triangle,
            triangle_count: mesh.triangles.len() as u32 - first_triangle,
        });
    }

    // Put the feet on the floor.
    let ground = character_core::mesh::bounds(&mesh.positions).0[1];
    for p in &mut mesh.positions {
        p[1] -= ground;
    }
    for p in &mut points {
        *p = p.map(|x| x * METRES_PER_UNIT);
        p[1] -= ground;
    }
    Ok(Obj {
        mesh,
        ids: position_ids,
        points,
    })
}

pub fn numbers<'a, const N: usize>(words: impl Iterator<Item = &'a str>) -> Option<[f32; N]> {
    let values: Vec<f32> = words
        .take(N)
        .map(|w| w.parse().ok())
        .collect::<Option<_>>()?;
    values.try_into().ok()
}

fn corner(word: &str) -> Option<Corner> {
    let mut parts = word.split('/');
    let mut next = || parts.next()?.parse::<usize>().ok()?.checked_sub(1);
    Some((next()?, next()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_wanted_groups_and_converts_units() {
        let mut source = String::from(
            "v 0 5 0\nv 10 5 0\nv 10 15 0\nv 0 15 0\nv 99 -99 0\n\
             vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
             g helper-skirt\nf 5/1 1/2 2/3\n",
        );
        for (group, _) in PARTS {
            source += &format!("g {group}\nf 1/1 2/2 3/3 4/4\n");
        }
        let Obj { mesh, ids, .. } = parse(&source).unwrap();
        assert_eq!(ids.len(), 4);
        assert_eq!(mesh.positions.len(), 4);
        assert_eq!(mesh.positions[0], [0.0, 0.0, 0.0]);
        assert_eq!(mesh.positions[2], [1.0, 1.0, 0.0]);
        assert_eq!(mesh.vertices[0].uv, [0.0, 1.0]);
        assert_eq!(mesh.triangles[..2], [[0, 1, 2], [0, 2, 3]]);
        assert_eq!(mesh.parts.len(), PARTS.len());
    }

    #[test]
    fn reports_bad_input() {
        assert!(parse("v 1 2\n").err().unwrap().contains("line 1"));
        assert!(parse("f 0/1 1/1 1/1\n").is_err());
        assert!(parse("").err().unwrap().contains("body"));
    }
}
