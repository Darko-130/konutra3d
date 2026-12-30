//! Base mesh with fixed topology.
//!
//! Positions (`positions`) and render vertices (`vertices`) are separate: along
//! UV seams several vertices share one position. Normals are computed per
//! position so that no edges show along the seams.

/// A render vertex: reference to a position plus texture coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderVertex {
    pub position: u32,
    /// Origin at the top left, as in glTF.
    pub uv: [f32; 2],
}

/// Named, contiguous range of the triangle list (such as body or eye).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub first_triangle: u32,
    pub triangle_count: u32,
}

/// Dimensions in metres, Y points up, the figure faces +Z.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseMesh {
    pub positions: Vec<[f32; 3]>,
    pub vertices: Vec<RenderVertex>,
    /// Indices into `vertices`, counter-clockwise.
    pub triangles: Vec<[u32; 3]>,
    pub parts: Vec<Part>,
}

impl BaseMesh {
    /// Whether all indices are in range, for a mesh with this many positions.
    pub(crate) fn is_valid(&self, positions: usize) -> bool {
        let ends = self
            .parts
            .iter()
            .map(|p| u64::from(p.first_triangle) + u64::from(p.triangle_count));
        self.vertices
            .iter()
            .all(|v| (v.position as usize) < positions)
            && self
                .triangles
                .iter()
                .flatten()
                .all(|&vertex| (vertex as usize) < self.vertices.len())
            && ends.max().unwrap_or(0) <= self.triangles.len() as u64
    }

    /// Leaves out triangles whose three positions are all hidden. Positions and
    /// vertices stay.
    pub fn without(&self, hidden: &[bool]) -> Self {
        self.without_any(&[hidden])
    }

    /// The same for several covers. A triangle between two of them stays, because
    /// neither lies in front of it.
    pub fn without_any(&self, covers: &[impl AsRef<[bool]>]) -> Self {
        let mut triangles = Vec::with_capacity(self.triangles.len());
        let parts = self.parts.iter().map(|part| {
            let first = part.first_triangle as usize;
            let start = triangles.len();
            triangles.extend(
                self.triangles[first..first + part.triangle_count as usize]
                    .iter()
                    .filter(|t| {
                        let ids = t.map(|v| self.vertices[v as usize].position as usize);
                        !covers
                            .iter()
                            .any(|hidden| ids.iter().all(|&id| hidden.as_ref()[id]))
                    }),
            );
            Part {
                name: part.name.clone(),
                first_triangle: start as u32,
                triangle_count: (triangles.len() - start) as u32,
            }
        });
        Self {
            parts: parts.collect(),
            positions: self.positions.clone(),
            vertices: self.vertices.clone(),
            triangles,
        }
    }

    /// Smooth, area-weighted normals, one per position.
    ///
    /// `positions` are the positions of a figure with this mesh's topology.
    pub fn normals(&self, positions: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let mut normals = vec![[0.0f32; 3]; positions.len()];
        for triangle in &self.triangles {
            let ids = triangle.map(|v| self.vertices[v as usize].position as usize);
            let [a, b, c] = ids.map(|i| positions[i]);
            let n = cross(sub(b, a), sub(c, a));
            for i in ids {
                for axis in 0..3 {
                    normals[i][axis] += n[axis];
                }
            }
        }
        for n in &mut normals {
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            *n = if length > 0.0 {
                n.map(|x| x / length)
            } else {
                [0.0, 1.0, 0.0]
            };
        }
        normals
    }
}

/// Smallest and largest corner of the bounding box.
pub fn bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    (min, max)
}

pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles in the XY plane with a UV seam along the diagonal.
    fn quad_with_seam() -> BaseMesh {
        let v = |position, u, v| RenderVertex {
            position,
            uv: [u, v],
        };
        BaseMesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 2.0, 0.0],
                [0.0, 2.0, 0.0],
            ],
            vertices: vec![
                v(0, 0.0, 1.0),
                v(1, 0.5, 1.0),
                v(2, 0.5, 0.0),
                v(0, 0.6, 1.0),
                v(2, 1.0, 0.0),
                v(3, 0.6, 0.0),
            ],
            triangles: vec![[0, 1, 2], [3, 4, 5]],
            parts: vec![],
        }
    }

    #[test]
    fn normals_are_shared_across_uv_seams() {
        let mesh = quad_with_seam();
        assert_eq!(mesh.normals(&mesh.positions), vec![[0.0, 0.0, 1.0]; 4]);
    }

    #[test]
    fn bounds_enclose_all_positions() {
        assert_eq!(
            bounds(&quad_with_seam().positions),
            ([0.0, 0.0, 0.0], [1.0, 2.0, 0.0])
        );
    }

    #[test]
    fn only_a_single_cover_hides_a_triangle() {
        let mut mesh = quad_with_seam();
        mesh.parts = vec![Part {
            name: "body".into(),
            first_triangle: 0,
            triangle_count: 2,
        }];
        let left = |covers: &[Vec<bool>]| mesh.without_any(covers).triangles.len();
        assert_eq!(left(&[vec![true, true, true, false]]), 1);
        // Between two garments.
        let halves = [
            vec![true, true, false, false],
            vec![false, false, true, true],
        ];
        assert_eq!(left(&halves), 2);
    }
}
