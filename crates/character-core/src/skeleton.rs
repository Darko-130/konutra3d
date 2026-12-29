//! Skeleton whose joints follow the proportions of the figure.

use crate::{
    mesh::{cross, sub},
    morph::Target,
};

/// Maximum number of bones per position; many programs do not support more.
pub const INFLUENCES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bone {
    pub name: String,
    /// Always comes before its children in the list.
    pub parent: Option<u16>,
    /// Joints at the start and end.
    pub head: u16,
    pub tail: u16,
    /// Three joints of the plane in which the bone bends.
    pub plane: [u16; 3],
}

/// Bones and weights of a position; the weights add up to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weights {
    pub bones: [u16; INFLUENCES],
    pub weights: [f32; INFLUENCES],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    /// Joints of the unchanged base figure, in the same space as the base mesh.
    pub joints: Vec<[f32; 3]>,
    /// For each position of the base mesh.
    pub weights: Vec<Weights>,
    /// Movement of the joints, in the order of `morph::bindings`.
    pub targets: Vec<Target>,
}

/// Rest placement of a bone in figure space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoneFrame {
    pub origin: [f32; 3],
    /// Y points along the bone, which bends around X.
    pub axes: [[f32; 3]; 3],
}

impl Bone {
    pub fn frame(&self, joints: &[[f32; 3]]) -> BoneFrame {
        let at = |joint: u16| joints[usize::from(joint)];
        let origin = at(self.head);
        let y = normalize(sub(at(self.tail), origin)).unwrap_or([0.0, 1.0, 0.0]);
        let [a, b, c] = self.plane.map(at);
        let normal = normalize(cross(sub(b, a), sub(c, b)));
        // If the plane cannot be determined, take any axis across the bone.
        let x = normal
            .and_then(|n| normalize(reject(n, y)))
            .or_else(|| normalize(reject([1.0, 0.0, 0.0], y)))
            .or_else(|| normalize(reject([0.0, 0.0, 1.0], y)))
            .expect("one of the two axes is across the bone");
        BoneFrame {
            origin,
            axes: [x, y, cross(x, y)],
        }
    }
}

/// Part of `v` perpendicular to `axis`.
fn reject(v: [f32; 3], axis: [f32; 3]) -> [f32; 3] {
    let along = v[0] * axis[0] + v[1] * axis[1] + v[2] * axis[2];
    std::array::from_fn(|i| v[i] - axis[i] * along)
}

fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    (length > 1e-6).then(|| v.map(|x| x / length))
}

#[cfg(test)]
mod tests {
    use crate::{Character, Morpher, Param, mesh::bounds};

    fn morpher() -> Morpher {
        Morpher::embedded().unwrap()
    }

    fn joint(m: &Morpher, joints: &[[f32; 3]], bone: &str) -> [f32; 3] {
        let bone = m.skeleton().bones.iter().find(|b| b.name == bone).unwrap();
        joints[usize::from(bone.head)]
    }

    #[test]
    fn skeleton_is_complete() {
        let m = morpher();
        let s = m.skeleton();
        assert_eq!(s.bones.len(), 163);
        assert_eq!(s.bones.iter().filter(|b| b.parent.is_none()).count(), 1);
        for w in &s.weights {
            assert!((w.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            assert!(w.weights.is_sorted_by(|a, b| a >= b));
        }
    }

    #[test]
    fn frames_are_right_angled() {
        let m = morpher();
        let joints = m.figure(&Character::default()).joints;
        for bone in &m.skeleton().bones {
            let axes = bone.frame(&joints).axes;
            for i in 0..3 {
                for j in 0..3 {
                    let dot: f32 = (0..3).map(|k| axes[i][k] * axes[j][k]).sum();
                    let expected = if i == j { 1.0 } else { 0.0 };
                    assert!((dot - expected).abs() < 1e-4, "{}", bone.name);
                }
            }
        }
    }

    #[test]
    fn joints_follow_the_proportions() {
        let m = morpher();
        let height_of = |c: &Character, bone| joint(&m, &m.figure(c).joints, bone)[1];
        let neutral = Character::default();
        let mut long_legs = Character::default();
        long_legs.set(Param::LegLength, 1.0);
        assert!(height_of(&long_legs, "root") > height_of(&neutral, "root") + 0.05);

        let mut long_arms = Character::default();
        long_arms.set(Param::ArmLength, 1.0);
        let wrist = |c| joint(&m, &m.figure(c).joints, "wrist.L")[0];
        assert!(wrist(&long_arms) > wrist(&neutral) + 0.02);
    }

    /// Even for extreme figures all joints lie inside the body.
    #[test]
    fn joints_stay_inside_the_figure() {
        let m = morpher();
        for value in [-1.0, 0.0, 1.0] {
            let mut c = Character::default();
            for &param in Param::ALL {
                c.set(param, value);
            }
            let figure = m.figure(&c);
            let (min, max) = bounds(&figure.positions);
            for bone in &m.skeleton().bones {
                for joint in [bone.head, bone.tail] {
                    let p = figure.joints[usize::from(joint)];
                    for axis in 0..3 {
                        assert!(
                            p[axis] > min[axis] - 0.03 && p[axis] < max[axis] + 0.03,
                            "{} at {value}: {p:?}",
                            bone.name
                        );
                    }
                }
            }
        }
    }
}
