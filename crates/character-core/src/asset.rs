//! Compact binary formats for base mesh, morph targets and skeleton (little
//! endian).
//!
//! Written by `asset-baker`, read by the editor. All indices are checked while
//! reading so that the rest of the code can rely on them.

use crate::{
    mesh::{BaseMesh, Part, RenderVertex},
    morph::{Delta, Target},
    skeleton::{Bone, Skeleton, Weights},
    wardrobe::{Fit, GarmentMesh, Wardrobe},
};
use std::fmt;

const MAGIC: [u8; 4] = *b"CHBM";
const TARGETS_MAGIC: [u8; 4] = *b"CHMT";
const SKELETON_MAGIC: [u8; 4] = *b"CHSK";
const WARDROBE_MAGIC: [u8; 4] = *b"CHWD";
const VERSION: u32 = 1;

/// Marks the root bone.
const NO_PARENT: u16 = u16::MAX;

/// The bundled mesh, embedded in the program.
pub const EMBEDDED_BASE_MESH: &[u8] = include_bytes!("../../../assets/base_mesh.bin");

pub const EMBEDDED_TARGETS: &[u8] = include_bytes!("../../../assets/targets.bin");

pub const EMBEDDED_SKELETON: &[u8] = include_bytes!("../../../assets/skeleton.bin");

pub const EMBEDDED_WARDROBE: &[u8] = include_bytes!("../../../assets/wardrobe.bin");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetError {
    WrongFormat,
    UnsupportedVersion(u32),
    Truncated,
    TrailingData,
    InvalidData(&'static str),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongFormat => write!(f, "the file has an unknown format"),
            Self::UnsupportedVersion(v) => {
                write!(f, "file version {v} is not supported")
            }
            Self::Truncated => write!(f, "the file is incomplete"),
            Self::TrailingData => write!(f, "the file contains surplus data"),
            Self::InvalidData(what) => write!(f, "the file is damaged: {what}"),
        }
    }
}

impl std::error::Error for AssetError {}

pub fn encode(mesh: &BaseMesh) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(MAGIC);
    out.extend(VERSION.to_le_bytes());
    for count in [
        mesh.positions.len(),
        mesh.vertices.len(),
        mesh.triangles.len(),
        mesh.parts.len(),
    ] {
        out.extend(to_u32(count).to_le_bytes());
    }
    for x in mesh.positions.iter().flatten() {
        out.extend(x.to_le_bytes());
    }
    for v in &mesh.vertices {
        out.extend(v.position.to_le_bytes());
        out.extend(v.uv[0].to_le_bytes());
        out.extend(v.uv[1].to_le_bytes());
    }
    for i in mesh.triangles.iter().flatten() {
        out.extend(i.to_le_bytes());
    }
    for part in &mesh.parts {
        write_string(&mut out, &part.name);
        out.extend(part.first_triangle.to_le_bytes());
        out.extend(part.triangle_count.to_le_bytes());
    }
    out
}

pub fn decode(bytes: &[u8]) -> Result<BaseMesh, AssetError> {
    let mut r = Reader::open(bytes, MAGIC)?;
    let [positions, vertices, triangles, parts] = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];

    let positions = (0..positions)
        .map(|_| Ok([r.f32()?, r.f32()?, r.f32()?]))
        .collect::<Result<Vec<_>, AssetError>>()?;
    let vertices = (0..vertices)
        .map(|_| {
            Ok(RenderVertex {
                position: r.u32()?,
                uv: [r.f32()?, r.f32()?],
            })
        })
        .collect::<Result<Vec<_>, AssetError>>()?;
    let triangles = (0..triangles)
        .map(|_| Ok([r.u32()?, r.u32()?, r.u32()?]))
        .collect::<Result<Vec<_>, AssetError>>()?;
    let parts = (0..parts)
        .map(|_| {
            let name = r.string()?;
            Ok(Part {
                name,
                first_triangle: r.u32()?,
                triangle_count: r.u32()?,
            })
        })
        .collect::<Result<Vec<_>, AssetError>>()?;

    if !r.0.is_empty() {
        return Err(AssetError::TrailingData);
    }
    if vertices
        .iter()
        .any(|v| v.position as usize >= positions.len())
    {
        return Err(AssetError::InvalidData("position index"));
    }
    if triangles
        .iter()
        .flatten()
        .any(|&i| i as usize >= vertices.len())
    {
        return Err(AssetError::InvalidData("triangle index"));
    }
    if parts
        .iter()
        .any(|p| u64::from(p.first_triangle) + u64::from(p.triangle_count) > triangles.len() as u64)
    {
        return Err(AssetError::InvalidData("part range"));
    }
    Ok(BaseMesh {
        positions,
        vertices,
        triangles,
        parts,
    })
}

pub fn encode_targets(targets: &[Target]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(TARGETS_MAGIC);
    out.extend(VERSION.to_le_bytes());
    write_targets(&mut out, targets);
    out
}

fn write_targets(out: &mut Vec<u8>, targets: &[Target]) {
    out.extend(to_u32(targets.len()).to_le_bytes());
    for target in targets {
        write_string(out, &target.name);
        out.extend(target.scale.to_le_bytes());
        out.extend(to_u32(target.deltas.len()).to_le_bytes());
        for delta in &target.deltas {
            out.extend(delta.position.to_le_bytes());
            for x in delta.offset {
                out.extend(x.to_le_bytes());
            }
        }
    }
}

/// `Morpher::new` checks that the position indices match the mesh.
pub fn decode_targets(bytes: &[u8]) -> Result<Vec<Target>, AssetError> {
    let mut r = Reader::open(bytes, TARGETS_MAGIC)?;
    let targets = r.targets()?;
    if !r.0.is_empty() {
        return Err(AssetError::TrailingData);
    }
    Ok(targets)
}

pub fn encode_skeleton(skeleton: &Skeleton) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(SKELETON_MAGIC);
    out.extend(VERSION.to_le_bytes());
    out.extend(to_u32(skeleton.bones.len()).to_le_bytes());
    for bone in &skeleton.bones {
        write_string(&mut out, &bone.name);
        let parent = bone.parent.unwrap_or(NO_PARENT);
        for index in [parent, bone.head, bone.tail].iter().chain(&bone.plane) {
            out.extend(index.to_le_bytes());
        }
    }
    out.extend(to_u32(skeleton.joints.len()).to_le_bytes());
    for x in skeleton.joints.iter().flatten() {
        out.extend(x.to_le_bytes());
    }
    out.extend(to_u32(skeleton.weights.len()).to_le_bytes());
    for w in &skeleton.weights {
        for bone in w.bones {
            out.extend(bone.to_le_bytes());
        }
        for weight in w.weights {
            out.extend(weight.to_le_bytes());
        }
    }
    write_targets(&mut out, &skeleton.targets);
    out
}

/// `Morpher::new` checks that the references are valid.
pub fn decode_skeleton(bytes: &[u8]) -> Result<Skeleton, AssetError> {
    let mut r = Reader::open(bytes, SKELETON_MAGIC)?;
    let bones = (0..r.u32()?)
        .map(|_| {
            Ok(Bone {
                name: r.string()?,
                parent: Some(r.u16()?).filter(|&p| p != NO_PARENT),
                head: r.u16()?,
                tail: r.u16()?,
                plane: [r.u16()?, r.u16()?, r.u16()?],
            })
        })
        .collect::<Result<Vec<_>, AssetError>>()?;
    let joints = (0..r.u32()?)
        .map(|_| Ok([r.f32()?, r.f32()?, r.f32()?]))
        .collect::<Result<Vec<_>, AssetError>>()?;
    let weights = (0..r.u32()?)
        .map(|_| {
            let mut w = Weights::default();
            for bone in &mut w.bones {
                *bone = r.u16()?;
            }
            for weight in &mut w.weights {
                *weight = r.f32()?;
            }
            Ok(w)
        })
        .collect::<Result<Vec<_>, AssetError>>()?;
    let targets = r.targets()?;
    if !r.0.is_empty() {
        return Err(AssetError::TrailingData);
    }
    Ok(Skeleton {
        bones,
        joints,
        weights,
        targets,
    })
}

pub fn encode_wardrobe(wardrobe: &Wardrobe) -> Vec<u8> {
    fn count(out: &mut Vec<u8>, n: usize) {
        out.extend(to_u32(n).to_le_bytes());
    }
    let mut out = Vec::new();
    out.extend(WARDROBE_MAGIC);
    out.extend(VERSION.to_le_bytes());
    count(&mut out, wardrobe.helpers.len());
    for x in wardrobe.helpers.iter().flatten() {
        out.extend(x.to_le_bytes());
    }
    write_targets(&mut out, &wardrobe.targets);
    count(&mut out, wardrobe.garments.len());
    for garment in &wardrobe.garments {
        write_string(&mut out, &garment.name);
        for anchor in garment.spans.iter().flatten() {
            out.extend(anchor.to_le_bytes());
        }
        count(&mut out, garment.fits.len());
        let points = garment.fits.iter().zip(&garment.weights);
        for ((fit, w), skin) in points.zip(&garment.skin) {
            for index in fit.anchors.iter().chain(&w.bones).chain([skin]) {
                out.extend(index.to_le_bytes());
            }
            for x in fit.weights.iter().chain(&fit.offset).chain(&w.weights) {
                out.extend(x.to_le_bytes());
            }
        }
        count(&mut out, garment.hides.len());
        for position in &garment.hides {
            out.extend(position.to_le_bytes());
        }
        count(&mut out, garment.tucks.len());
        for (position, amount) in &garment.tucks {
            out.extend(position.to_le_bytes());
            out.extend(amount.to_le_bytes());
        }
        count(&mut out, garment.mesh.vertices.len());
        for v in &garment.mesh.vertices {
            out.extend(v.position.to_le_bytes());
            out.extend(v.uv[0].to_le_bytes());
            out.extend(v.uv[1].to_le_bytes());
        }
        count(&mut out, garment.mesh.triangles.len());
        for i in garment.mesh.triangles.iter().flatten() {
            out.extend(i.to_le_bytes());
        }
        count(&mut out, garment.mesh.parts.len());
        for part in &garment.mesh.parts {
            write_string(&mut out, &part.name);
            out.extend(part.first_triangle.to_le_bytes());
            out.extend(part.triangle_count.to_le_bytes());
        }
    }
    out
}

/// `Morpher::new` checks the references and computes the garments' positions.
pub fn decode_wardrobe(bytes: &[u8]) -> Result<Wardrobe, AssetError> {
    let mut r = Reader::open(bytes, WARDROBE_MAGIC)?;
    let helpers = r.list(|r| r.array_of(Reader::f32))?;
    let targets = r.targets()?;
    let garments = r.list(|r| {
        let name = r.string()?;
        let spans = r.array_of(|r| r.array_of(Reader::u16))?;
        let points = r.list(|r| {
            let anchors = r.array_of(Reader::u16)?;
            let bones = r.array_of(Reader::u16)?;
            let skin = r.u16()?;
            let fit = Fit {
                anchors,
                weights: r.array_of(Reader::f32)?,
                offset: r.array_of(Reader::f32)?,
            };
            let weights = r.array_of(Reader::f32)?;
            Ok(((fit, Weights { bones, weights }), skin))
        })?;
        let ((fits, weights), skin) = points.into_iter().unzip();
        Ok(GarmentMesh {
            name,
            spans,
            fits,
            weights,
            skin,
            hides: r.list(Reader::u16)?,
            tucks: r.list(|r| Ok((r.u16()?, r.f32()?)))?,
            clearance: Vec::new(),
            mesh: BaseMesh {
                positions: Vec::new(),
                vertices: r.list(|r| {
                    Ok(RenderVertex {
                        position: r.u32()?,
                        uv: r.array_of(Reader::f32)?,
                    })
                })?,
                triangles: r.list(|r| r.array_of(Reader::u32))?,
                parts: r.list(|r| {
                    Ok(Part {
                        name: r.string()?,
                        first_triangle: r.u32()?,
                        triangle_count: r.u32()?,
                    })
                })?,
            },
        })
    })?;
    if !r.0.is_empty() {
        return Err(AssetError::TrailingData);
    }
    Ok(Wardrobe {
        helpers,
        targets,
        garments,
    })
}

fn write_string(out: &mut Vec<u8>, text: &str) {
    out.extend(to_u32(text.len()).to_le_bytes());
    out.extend(text.as_bytes());
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).expect("the file is too large for the format")
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    /// Checks identifier and version.
    fn open(bytes: &'a [u8], magic: [u8; 4]) -> Result<Self, AssetError> {
        let mut r = Self(bytes);
        if r.array()? != magic {
            return Err(AssetError::WrongFormat);
        }
        match r.u32()? {
            VERSION => Ok(r),
            other => Err(AssetError::UnsupportedVersion(other)),
        }
    }

    /// Items with their number in front.
    fn list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, AssetError>,
    ) -> Result<Vec<T>, AssetError> {
        (0..self.u32()?).map(|_| item(self)).collect()
    }

    fn array_of<T: Copy + Default, const N: usize>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, AssetError>,
    ) -> Result<[T; N], AssetError> {
        let mut items = [T::default(); N];
        for x in &mut items {
            *x = item(self)?;
        }
        Ok(items)
    }

    fn string(&mut self) -> Result<String, AssetError> {
        let length = self.u32()? as usize;
        std::str::from_utf8(self.take(length)?)
            .map(str::to_owned)
            .map_err(|_| AssetError::InvalidData("name"))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], AssetError> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(AssetError::Truncated)?;
        self.0 = tail;
        Ok(head)
    }

    fn targets(&mut self) -> Result<Vec<Target>, AssetError> {
        (0..self.u32()?)
            .map(|_| {
                Ok(Target {
                    name: self.string()?,
                    scale: self.f32()?,
                    deltas: {
                        let count = self.u32()? as usize;
                        let size = count.checked_mul(8).ok_or(AssetError::Truncated)?;
                        let (deltas, _) = self.take(size)?.as_chunks::<8>();
                        deltas
                            .iter()
                            .map(|&[p0, p1, x0, x1, y0, y1, z0, z1]| Delta {
                                position: u16::from_le_bytes([p0, p1]),
                                offset: [[x0, x1], [y0, y1], [z0, z1]].map(i16::from_le_bytes),
                            })
                            .collect()
                    },
                })
            })
            .collect()
    }

    fn u16(&mut self) -> Result<u16, AssetError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn array(&mut self) -> Result<[u8; 4], AssetError> {
        let bytes = self.take(4)?;
        Ok([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    fn u32(&mut self) -> Result<u32, AssetError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn f32(&mut self) -> Result<f32, AssetError> {
        let x = f32::from_le_bytes(self.array()?);
        if x.is_finite() {
            Ok(x)
        } else {
            Err(AssetError::InvalidData("number"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embedded() -> BaseMesh {
        decode(EMBEDDED_BASE_MESH).expect("the embedded mesh is readable")
    }

    #[test]
    fn embedded_mesh_round_trips_exactly() {
        assert_eq!(encode(&embedded()), EMBEDDED_BASE_MESH);
    }

    #[test]
    fn embedded_targets_round_trip_exactly() {
        let targets = decode_targets(EMBEDDED_TARGETS).unwrap();
        assert_eq!(encode_targets(&targets), EMBEDDED_TARGETS);
        assert_eq!(
            decode_targets(&EMBEDDED_TARGETS[..100]),
            Err(AssetError::Truncated)
        );
    }

    #[test]
    fn embedded_skeleton_round_trips_exactly() {
        let skeleton = decode_skeleton(EMBEDDED_SKELETON).unwrap();
        assert_eq!(encode_skeleton(&skeleton), EMBEDDED_SKELETON);
    }

    #[test]
    fn embedded_wardrobe_round_trips_exactly() {
        let wardrobe = decode_wardrobe(EMBEDDED_WARDROBE).unwrap();
        assert_eq!(encode_wardrobe(&wardrobe), EMBEDDED_WARDROBE);
        assert_eq!(
            decode_wardrobe(&EMBEDDED_WARDROBE[..100]),
            Err(AssetError::Truncated)
        );
    }

    #[test]
    fn embedded_mesh_is_a_standing_human_in_metres() {
        let mesh = embedded();
        let (min, max) = crate::mesh::bounds(&mesh.positions);
        assert!(min[1].abs() < 1e-4, "feet are on the floor: {}", min[1]);
        assert!((1.5..2.0).contains(&max[1]), "height: {}", max[1]);
        assert!((min[0] + max[0]).abs() < 0.01, "centred left to right");
        let body = mesh.parts.iter().find(|p| p.name == "body").unwrap();
        assert_eq!(body.triangle_count, 2 * 13_378);
    }

    /// A positive volume means that the faces point outwards.
    #[test]
    fn embedded_mesh_faces_outwards() {
        let mesh = embedded();
        let volume: f32 = mesh
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c] =
                    t.map(|v| mesh.positions[mesh.vertices[v as usize].position as usize]);
                (a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum();
        assert!((0.02..0.2).contains(&volume), "volume: {volume} m³");
    }

    #[test]
    fn damaged_files_are_rejected() {
        let good = EMBEDDED_BASE_MESH;
        assert_eq!(decode(b"nope...."), Err(AssetError::WrongFormat));
        assert_eq!(decode(&good[..good.len() - 1]), Err(AssetError::Truncated));
        assert_eq!(
            decode(&[good, &[0]].concat()),
            Err(AssetError::TrailingData)
        );
        let mut other_version = good.to_vec();
        other_version[4] = 99;
        assert_eq!(
            decode(&other_version),
            Err(AssetError::UnsupportedVersion(99))
        );
    }
}
