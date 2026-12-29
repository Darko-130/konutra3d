//! Finds the position of the figure under a ray.

use crate::mesh::{BaseMesh, cross, sub};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub point: [f32; 3],
    /// The mesh position closest to the hit.
    pub position: usize,
}

/// Frontmost hit on a face that points towards the viewer.
pub fn raycast(
    mesh: &BaseMesh,
    positions: &[[f32; 3]],
    origin: [f32; 3],
    direction: [f32; 3],
) -> Option<Hit> {
    let mut nearest = f32::INFINITY;
    let mut hit = None;
    for triangle in &mesh.triangles {
        let ids = triangle.map(|v| mesh.vertices[v as usize].position as usize);
        let [a, b, c] = ids.map(|i| positions[i]);
        // Möller–Trumbore algorithm.
        let (ab, ac) = (sub(b, a), sub(c, a));
        let p = cross(direction, ac);
        let det = dot(ab, p);
        if det <= 1e-12 {
            continue;
        }
        let to_origin = sub(origin, a);
        let u = dot(to_origin, p) / det;
        let q = cross(to_origin, ab);
        let v = dot(direction, q) / det;
        let distance = dot(ac, q) / det;
        if u < 0.0 || v < 0.0 || u + v > 1.0 || distance <= 0.0 || distance >= nearest {
            continue;
        }
        nearest = distance;
        let corner = [1.0 - u - v, u, v];
        let closest = (0..3).fold(0, |best, i| if corner[i] > corner[best] { i } else { best });
        hit = Some(Hit {
            point: std::array::from_fn(|i| origin[i] + direction[i] * distance),
            position: ids[closest],
        });
    }
    hit
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, Morpher};

    #[test]
    fn hits_the_near_side_of_the_figure() {
        let m = Morpher::embedded().unwrap();
        let positions = m.positions(&Character::default());
        let ray = |origin, direction| raycast(m.base(), &positions, origin, direction);
        let front = ray([0.0, 1.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
        let back = ray([0.0, 1.0, -5.0], [0.0, 0.0, 1.0]).unwrap();
        assert!(front.point[2] > back.point[2] + 0.1);
        let near = positions[front.position];
        assert!((near[1] - 1.0).abs() < 0.05);
        assert!(ray([3.0, 1.0, 5.0], [0.0, 0.0, -1.0]).is_none());
    }
}
