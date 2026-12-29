//! Computed motions that adapt to every figure.
//!
//! Instead of storing rotations, each motion describes where the pelvis, feet
//! and arms are. The legs follow from that. This keeps the feet on the floor
//! for any leg length, and steps grow with the legs.
//!
//! All rotations are in figure space and relative to the rest pose.

use crate::{
    Character, Language, Param, Side,
    skeleton::{Skeleton, Weights},
};
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Idle,
    Walk,
    Run,
    Jump,
    Crouch,
    Sit,
    Wave,
}

impl Motion {
    pub const ALL: [Self; 7] = [
        Self::Idle,
        Self::Walk,
        Self::Run,
        Self::Jump,
        Self::Crouch,
        Self::Sit,
        Self::Wave,
    ];

    /// Label in the user interface.
    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::Idle => ("Stand", "Stehen"),
            Self::Walk => ("Walk", "Gehen"),
            Self::Run => ("Run", "Rennen"),
            Self::Jump => ("Jump", "Springen"),
            Self::Crouch => ("Crouch", "Hocken"),
            Self::Sit => ("Sit", "Sitzen"),
            Self::Wave => ("Wave", "Winken"),
        };
        language.pick(english, german)
    }

    /// Name in exported files.
    pub fn id(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Walk => "Walk",
            Self::Run => "Run",
            Self::Jump => "Jump",
            Self::Crouch => "Crouch",
            Self::Sit => "Sit",
            Self::Wave => "Wave",
        }
    }

    pub fn loops(self) -> bool {
        self != Self::Jump
    }
}

/// Placement of all bones at one point in time.
pub struct Pose {
    rest: Vec<Vec3>,
    origins: Vec<Vec3>,
    rotations: Vec<Quat>,
}

impl Pose {
    /// Where a point moves that is rigidly attached to the bone.
    pub fn point(&self, bone: usize, rest: Vec3) -> Vec3 {
        self.origins[bone] + self.rotations[bone] * (rest - self.rest[bone])
    }

    pub fn rotation(&self, bone: usize) -> Quat {
        self.rotations[bone]
    }

    /// Deforms the positions of a figure.
    pub fn skin(&self, weights: &[Weights], positions: &[[f32; 3]]) -> Vec<[f32; 3]> {
        positions
            .iter()
            .zip(weights)
            .map(|(&position, w)| {
                let position = Vec3::from(position);
                let parts = w.bones.iter().zip(w.weights);
                parts
                    .filter(|(_, weight)| *weight > 0.0)
                    .map(|(&bone, weight)| self.point(bone.into(), position) * weight)
                    .sum::<Vec3>()
                    .to_array()
            })
            .collect()
    }
}

struct Leg {
    /// +1 left, −1 right.
    side: f32,
    upper: usize,
    lower: usize,
    foot: usize,
    toes: Vec<usize>,
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    ball: Vec3,
}

struct Arm {
    side: f32,
    clavicle: usize,
    upper: usize,
    lower: usize,
    hand: usize,
    /// Finger segments with the axis they curl around.
    fingers: Vec<(usize, Vec3)>,
    shoulder: Vec3,
    elbow: Vec3,
    wrist: Vec3,
}

/// Skeleton of one particular figure, ready to be animated.
pub struct Animator {
    parents: Vec<Option<usize>>,
    rest: Vec<Vec3>,
    root: usize,
    spine: [usize; 3],
    neck: usize,
    head: usize,
    legs: [Leg; 2],
    arms: [Arm; 2],
    leg_length: f32,
    style: Style,
}

/// Settings from the figure's sliders, each from −1 to 1.
struct Style {
    pace: f32,
    step: f32,
    arm_swing: f32,
    arm_spread: f32,
    posture: f32,
    bounce: f32,
    hip_sway: f32,
}

impl Style {
    fn new(character: &Character) -> Self {
        let get = |param| character.get(param, Side::Left);
        Self {
            pace: 1.6f32.powf(get(Param::MotionPace)),
            step: 1.0 + 0.4 * get(Param::StepLength),
            arm_swing: 1.0 + get(Param::ArmSwing),
            arm_spread: 0.2 * get(Param::ArmSpread),
            posture: get(Param::Posture),
            bounce: 1.0 + get(Param::Bounce),
            hip_sway: 1.0 + get(Param::HipSway),
        }
    }
}

/// Where a foot is, as an offset from the spot below the hip.
#[derive(Clone, Copy, Default)]
struct Foot {
    /// Distance from the body's centre as a multiple of the hip distance.
    width: f32,
    forward: f32,
    lift: f32,
    /// Positive: heel up, negative: toes up.
    pitch: f32,
    /// How much the toes stay flat on the floor meanwhile.
    toes_flat: f32,
}

#[derive(Clone, Copy, Default)]
struct ArmPose {
    forward: f32,
    outward: f32,
    elbow: f32,
    /// Forearm turned inwards.
    inward: f32,
    fist: f32,
    clavicle: f32,
    /// For a raised arm: rotation that brings the forearm up.
    raise: Option<f32>,
}

#[derive(Clone, Copy, Default)]
struct Trunk {
    /// Pelvis offset in metres.
    shift: Vec3,
    /// Forward lean, turn and sideways tilt of the pelvis.
    pelvis: Vec3,
    /// The same for the upper body, added on top.
    chest: Vec3,
    /// How far the head compensates for lean and turn.
    head_level: f32,
}

struct Stance {
    trunk: Trunk,
    feet: [Foot; 2],
    arms: [ArmPose; 2],
}

struct Gait {
    /// Fraction of the gait cycle in which a foot is on the floor.
    duty: f32,
    /// Distance the foot travels on the floor, in metres.
    travel: f32,
    period: f32,
    lift: f32,
    strike: f32,
    push_off: f32,
}

impl Animator {
    /// `joints` are the joints of the shaped figure, see `Morpher::figure`.
    pub fn new(skeleton: &Skeleton, joints: &[[f32; 3]], character: &Character) -> Self {
        let id = |name: &str| {
            let found = skeleton.bones.iter().position(|bone| bone.name == name);
            found.expect("covered by tests: the skeleton is built in")
        };
        let head = |bone: usize| Vec3::from(joints[usize::from(skeleton.bones[bone].head)]);
        let tail = |bone: usize| Vec3::from(joints[usize::from(skeleton.bones[bone].tail)]);
        let leg = |s: &str, side: f32| {
            let bone = |name: &str| id(&format!("{name}.{s}"));
            let (upper, lower, foot) = (bone("upperleg01"), bone("lowerleg01"), bone("foot"));
            Leg {
                side,
                upper,
                lower,
                foot,
                toes: (1..=5).map(|toe| bone(&format!("toe{toe}-1"))).collect(),
                hip: head(upper),
                knee: head(lower),
                ankle: head(foot),
                ball: head(bone("toe3-1")),
            }
        };
        let arm = |s: &str, side: f32| {
            let bone = |name: &str| id(&format!("{name}.{s}"));
            let (upper, lower, hand) = (bone("upperarm01"), bone("lowerarm01"), bone("wrist"));
            let mut fingers = Vec::new();
            for finger in 2..=5 {
                let parts = [1, 2, 3].map(|part| bone(&format!("finger{finger}-{part}")));
                let [a, b] = [parts[0], parts[1]].map(|part| tail(part) - head(part));
                let axis = a.cross(b).normalize_or(Vec3::NEG_X);
                fingers.extend(parts.map(|part| (part, axis)));
            }
            Arm {
                side,
                clavicle: bone("clavicle"),
                upper,
                lower,
                hand,
                fingers,
                shoulder: head(upper),
                elbow: head(lower),
                wrist: head(hand),
            }
        };
        let legs = [leg("L", 1.0), leg("R", -1.0)];
        let leg_length = legs
            .iter()
            .map(|l| l.hip.distance(l.knee) + l.knee.distance(l.ankle))
            .sum::<f32>()
            / 2.0;
        Self {
            parents: skeleton
                .bones
                .iter()
                .map(|bone| bone.parent.map(usize::from))
                .collect(),
            rest: (0..skeleton.bones.len()).map(head).collect(),
            root: id("root"),
            // Only bones that also exist in the exported humanoid skeleton.
            spine: ["spine04", "spine02", "spine01"].map(id),
            neck: id("neck01"),
            head: id("head"),
            legs,
            arms: [arm("L", 1.0), arm("R", -1.0)],
            leg_length,
            style: Style::new(character),
        }
    }

    /// Length of one cycle in seconds.
    pub fn duration(&self, motion: Motion) -> f32 {
        match motion {
            Motion::Walk => self.walk().period,
            Motion::Run => self.run().period,
            Motion::Jump => 1.5 / self.style.pace,
            Motion::Wave => 2.4 / self.style.pace,
            Motion::Idle | Motion::Crouch | Motion::Sit => 4.0 / self.style.pace,
        }
    }

    /// How fast the figure has to move so that its feet do not slide, in metres
    /// per second.
    pub fn speed(&self, motion: Motion) -> f32 {
        let gait = match motion {
            Motion::Walk => self.walk(),
            Motion::Run => self.run(),
            _ => return 0.0,
        };
        gait.travel / (gait.duty * gait.period)
    }

    /// `phase` runs from 0 to 1 over one cycle.
    pub fn pose(&self, motion: Motion, phase: f32) -> Pose {
        let phase = if motion.loops() {
            phase.rem_euclid(1.0)
        } else {
            phase.clamp(0.0, 1.0)
        };
        let mut stance = match motion {
            Motion::Idle => self.idle(phase),
            Motion::Walk => self.walking(phase),
            Motion::Run => self.running(phase),
            Motion::Jump => self.jumping(phase),
            Motion::Crouch => self.crouching(phase),
            Motion::Sit => self.sitting(phase),
            Motion::Wave => self.waving(phase),
        };
        stance.trunk.chest.x -= 0.22 * self.style.posture;
        for arm in &mut stance.arms {
            arm.outward += self.style.arm_spread;
        }
        self.solve(&stance)
    }

    /// Longer legs swing more slowly.
    fn pendulum(&self) -> f32 {
        (self.leg_length / 0.8).sqrt()
    }

    fn walk(&self) -> Gait {
        Gait {
            duty: 0.62,
            travel: 0.8 * self.leg_length * self.style.step,
            period: 1.08 * self.pendulum() / self.style.pace,
            lift: 0.05 * self.leg_length,
            strike: 0.32,
            push_off: 0.75,
        }
    }

    fn run(&self) -> Gait {
        Gait {
            duty: 0.36,
            travel: 0.85 * self.leg_length * self.style.step,
            period: 0.7 * self.pendulum() / self.style.pace,
            lift: 0.24 * self.leg_length,
            strike: 0.08,
            push_off: 0.85,
        }
    }

    fn idle(&self, phase: f32) -> Stance {
        let breath = (TAU * phase).sin();
        let sway = (TAU * phase + 0.8).sin();
        let arm = ArmPose {
            forward: 0.02,
            outward: 0.16 + 0.008 * breath,
            elbow: 0.28,
            inward: 0.25,
            fist: 0.25,
            clavicle: 0.012 * breath,
            raise: None,
        };
        let foot = Foot {
            width: 1.05,
            ..Default::default()
        };
        Stance {
            trunk: Trunk {
                shift: Vec3::new(
                    0.008 * sway * self.style.hip_sway,
                    -0.012 * self.leg_length,
                    0.0,
                ),
                pelvis: Vec3::new(0.0, 0.0, 0.008 * sway * self.style.hip_sway),
                chest: Vec3::new(-0.018 * breath, 0.0, -0.01 * sway),
                head_level: 0.8,
            },
            feet: [foot; 2],
            arms: [arm; 2],
        }
    }

    fn walking(&self, phase: f32) -> Stance {
        let gait = self.walk();
        let middle = gait.duty / 2.0;
        let over_left = (TAU * (phase - middle)).cos();
        let twist = (TAU * phase).cos();
        let sway = self.style.hip_sway;
        let step = self.style.step;
        // The body is highest above the straight supporting leg.
        let rise = (2.0 * TAU * (phase - middle)).cos();
        Stance {
            trunk: Trunk {
                shift: Vec3::new(
                    0.022 * over_left * sway,
                    self.leg_length * (-0.025 + 0.014 * rise * self.style.bounce),
                    0.0,
                ),
                pelvis: Vec3::new(0.03, -0.1 * twist * step, 0.045 * over_left * sway),
                chest: Vec3::new(
                    0.02,
                    (0.1 * step + 0.09 * self.style.arm_swing) * twist,
                    -0.05 * over_left * sway,
                ),
                head_level: 0.85,
            },
            feet: [0.0, 0.5].map(|offset| gait.foot(phase + offset, 0.72)),
            arms: [0.0, 0.5].map(|offset| {
                let swing = -(TAU * (phase + offset)).cos() * self.style.arm_swing;
                ArmPose {
                    forward: 0.03 + 0.38 * swing,
                    outward: 0.15,
                    elbow: 0.35 + 0.14 * swing,
                    inward: 0.3,
                    fist: 0.3,
                    clavicle: 0.0,
                    raise: None,
                }
            }),
        }
    }

    fn running(&self, phase: f32) -> Stance {
        let gait = self.run();
        let middle = gait.duty / 2.0;
        let over_left = (TAU * (phase - middle)).cos();
        let twist = (TAU * phase).cos();
        // Unlike in walking, the supporting leg gives way.
        let rise = -(2.0 * TAU * (phase - middle)).cos();
        Stance {
            trunk: Trunk {
                shift: Vec3::new(
                    0.012 * over_left * self.style.hip_sway,
                    self.leg_length * (-0.05 + 0.045 * rise * self.style.bounce),
                    0.0,
                ),
                pelvis: Vec3::new(
                    0.14,
                    -0.14 * twist * self.style.step,
                    0.04 * over_left * self.style.hip_sway,
                ),
                chest: Vec3::new(
                    0.08,
                    (0.14 * self.style.step + 0.16 * self.style.arm_swing) * twist,
                    -0.04 * over_left,
                ),
                head_level: 0.9,
            },
            feet: [0.0, 0.5].map(|offset| gait.foot(phase + offset, 0.5)),
            arms: [0.0, 0.5].map(|offset| {
                let swing = -(TAU * (phase + offset)).cos() * self.style.arm_swing;
                ArmPose {
                    forward: -0.12 + 0.72 * swing,
                    outward: 0.2,
                    elbow: 1.65 + 0.2 * swing,
                    inward: 0.4,
                    fist: 1.0,
                    clavicle: 0.02,
                    raise: None,
                }
            }),
        }
    }

    fn jumping(&self, phase: f32) -> Stance {
        // Seconds at normal pace: wind up, push off, flight, landing,
        // straightening.
        const FLIGHT: f32 = 0.5;
        const TAKE_OFF: f32 = 0.5;
        const LANDING: f32 = TAKE_OFF + FLIGHT;
        const GRAVITY: f32 = 9.81;
        let t = phase * 1.5;
        let l = self.leg_length;
        let height = GRAVITY * FLIGHT * FLIGHT / 8.0 * self.style.bounce;
        let flight = ((t - TAKE_OFF) / FLIGHT).clamp(0.0, 1.0);
        let air = 4.0 * height * flight * (1.0 - flight);

        let pelvis = keys(
            t,
            &[
                (0.0, -0.012),
                (0.34, -0.26),
                (TAKE_OFF, 0.05),
                (LANDING, -0.03),
                (1.15, -0.22),
                (1.5, -0.012),
            ],
        );
        let pitch = keys(
            t,
            &[
                (0.34, 0.0),
                (TAKE_OFF, 0.7),
                (0.75, 0.45),
                (LANDING, 0.12),
                (1.06, 0.0),
            ],
        );
        let lean = keys(
            t,
            &[
                (0.0, 0.0),
                (0.34, 0.5),
                (TAKE_OFF, 0.0),
                (LANDING, 0.12),
                (1.15, 0.4),
                (1.5, 0.0),
            ],
        );
        let swing = keys(
            t,
            &[
                (0.0, 0.02),
                (0.3, -0.75),
                (0.55, 2.3),
                (0.8, 1.7),
                (1.15, 0.3),
                (1.5, 0.02),
            ],
        );
        let elbow = keys(t, &[(0.0, 0.28), (0.3, 0.35), (0.55, 0.5), (1.5, 0.28)]);
        let tuck = 0.12 * l * (PI * flight).sin().powi(2);
        Stance {
            trunk: Trunk {
                shift: Vec3::new(0.0, l * pelvis + air, -0.16 * l * lean),
                pelvis: Vec3::new(0.6 * lean, 0.0, 0.0),
                chest: Vec3::new(0.4 * lean, 0.0, 0.0),
                head_level: 0.7,
            },
            feet: [Foot {
                width: 1.05,
                forward: 0.0,
                lift: air + tuck,
                pitch,
                toes_flat: if air > 0.0 { 0.3 } else { 1.0 },
            }; 2],
            arms: [ArmPose {
                forward: swing,
                outward: 0.18,
                elbow,
                inward: 0.2,
                fist: 0.3,
                clavicle: 0.1 * (swing / 2.3).max(0.0),
                raise: None,
            }; 2],
        }
    }

    fn crouching(&self, phase: f32) -> Stance {
        let breath = (TAU * phase).sin();
        let l = self.leg_length;
        let foot = |forward: f32| Foot {
            width: 1.45,
            forward: forward * l,
            ..Default::default()
        };
        Stance {
            trunk: Trunk {
                shift: Vec3::new(0.0, l * (-0.4 + 0.004 * breath), -0.14 * l),
                pelvis: Vec3::new(0.35, 0.0, 0.0),
                chest: Vec3::new(0.3 - 0.018 * breath, 0.0, 0.0),
                head_level: 0.85,
            },
            feet: [foot(0.14), foot(-0.1)],
            arms: [ArmPose {
                forward: 0.45,
                outward: 0.22,
                elbow: 1.2 + 0.02 * breath,
                inward: 0.45,
                fist: 0.5,
                clavicle: 0.012 * breath,
                raise: None,
            }; 2],
        }
    }

    fn sitting(&self, phase: f32) -> Stance {
        let breath = (TAU * phase).sin();
        let leg = &self.legs[0];
        let thigh = leg.hip.distance(leg.knee);
        // Thighs horizontal, shins vertical.
        let seat = leg.ankle.y + leg.knee.distance(leg.ankle) - leg.hip.y;
        Stance {
            trunk: Trunk {
                shift: Vec3::new(0.0, seat + 0.01, 0.0),
                pelvis: Vec3::new(-0.05, 0.0, 0.0),
                chest: Vec3::new(0.08 - 0.018 * breath, 0.0, 0.0),
                head_level: 0.8,
            },
            feet: [Foot {
                width: 1.15,
                forward: thigh * 0.98,
                ..Default::default()
            }; 2],
            arms: [ArmPose {
                forward: 0.3,
                outward: 0.16,
                elbow: 0.82,
                inward: 0.3,
                fist: 0.15,
                clavicle: 0.012 * breath,
                raise: None,
            }; 2],
        }
    }

    fn waving(&self, phase: f32) -> Stance {
        let mut stance = self.idle(phase);
        let wave = (3.0 * TAU * phase).sin() * (0.5 + 0.5 * self.style.arm_swing);
        stance.trunk.chest.z += 0.05;
        // Only the right arm waves.
        stance.arms[1] = ArmPose {
            forward: 0.35,
            outward: 1.3,
            elbow: 1.7 + 0.28 * wave,
            inward: 0.0,
            raise: Some(1.2),
            fist: 0.0,
            clavicle: 0.12,
        };
        stance
    }

    /// Turns the description of a stance into bone rotations.
    fn solve(&self, stance: &Stance) -> Pose {
        let trunk = &stance.trunk;
        let pelvis = turn(trunk.pelvis);
        let feet: Vec<(Vec3, Quat)> = self
            .legs
            .iter()
            .zip(&stance.feet)
            .map(|(leg, foot)| leg.place(foot))
            .collect();

        // Lower the pelvis until both legs reach their feet.
        let mut shift = trunk.shift;
        let root = self.rest[self.root];
        for (leg, (ankle, _)) in self.legs.iter().zip(&feet) {
            let hip = root + shift + pelvis * (leg.hip - root);
            let reach = 0.992 * (leg.hip.distance(leg.knee) + leg.knee.distance(leg.ankle));
            let aside = (hip.x - ankle.x).hypot(hip.z - ankle.z);
            let highest = ankle.y + (reach * reach - aside * aside).max(0.0).sqrt();
            shift.y = soft_min(shift.y, shift.y + highest - hip.y, 0.012);
        }

        // Rotations relative to the parent bone; `fixed` is in figure space.
        let mut local = vec![Quat::IDENTITY; self.rest.len()];
        let mut fixed: Vec<Option<Quat>> = vec![None; self.rest.len()];
        fixed[self.root] = Some(pelvis);
        for bone in self.spine {
            local[bone] = turn(trunk.chest / 3.0);
        }
        let level = turn((trunk.pelvis + trunk.chest) * -trunk.head_level / 2.0);
        local[self.neck] = level;
        local[self.head] = level;

        for ((leg, &(ankle, foot)), place) in self.legs.iter().zip(&feet).zip(&stance.feet) {
            let hip = root + shift + pelvis * (leg.hip - root);
            let (thigh, shin) = leg.bend(hip, ankle);
            fixed[leg.upper] = Some(thigh);
            fixed[leg.lower] = Some(shin);
            fixed[leg.foot] = Some(foot);
            for &toe in &leg.toes {
                local[toe] = Quat::from_rotation_x(-place.pitch.max(0.0) * place.toes_flat);
            }
        }
        // The arms hang from the upper body and only partly turn with it.
        let chest = pelvis * turn(trunk.chest);
        let carried = Quat::IDENTITY.slerp(chest, 0.6);
        for (arm, pose) in self.arms.iter().zip(&stance.arms) {
            local[arm.clavicle] = Quat::from_rotation_z(arm.side * pose.clavicle);
            let (upper, lower) = arm.bend(pose);
            fixed[arm.upper] = Some(carried * upper);
            fixed[arm.lower] = Some(carried * lower);
            local[arm.hand] = Quat::IDENTITY;
            for &(finger, axis) in &arm.fingers {
                local[finger] = Quat::from_axis_angle(axis, pose.fist);
            }
        }

        let mut origins: Vec<Vec3> = Vec::with_capacity(self.rest.len());
        let mut rotations: Vec<Quat> = Vec::with_capacity(self.rest.len());
        for (bone, parent) in self.parents.iter().enumerate() {
            let (origin, carried) = match *parent {
                Some(parent) => (
                    origins[parent] + rotations[parent] * (self.rest[bone] - self.rest[parent]),
                    rotations[parent],
                ),
                None => (self.rest[bone] + shift, Quat::IDENTITY),
            };
            origins.push(origin);
            rotations.push(fixed[bone].unwrap_or(carried * local[bone]).normalize());
        }
        Pose {
            rest: self.rest.clone(),
            origins,
            rotations,
        }
    }
}

impl Gait {
    /// Foot placement; at phase 0 the foot touches down in front.
    fn foot(&self, phase: f32, width: f32) -> Foot {
        let phase = phase.rem_euclid(1.0);
        let half = self.travel / 2.0;
        if phase < self.duty {
            let t = phase / self.duty;
            Foot {
                width,
                // Backwards at a constant speed, so the foot does not slide on
                // the floor.
                forward: half - self.travel * t,
                lift: 0.0,
                pitch: self.push_off * smooth((t - 0.55) / 0.45)
                    - self.strike * (1.0 - smooth(t / 0.18)),
                toes_flat: 1.0,
            }
        } else {
            let t = (phase - self.duty) / (1.0 - self.duty);
            // Lift off and touch down at the speed of the floor.
            let slope = -self.travel * (1.0 - self.duty) / self.duty;
            let (t2, t3) = (t * t, t * t * t);
            let forward = half * (-2.0 * t3 + 3.0 * t2) - half * (2.0 * t3 - 3.0 * t2 + 1.0)
                + slope * (t3 - 2.0 * t2 + t + t3 - t2);
            Foot {
                width,
                forward,
                lift: self.lift * (PI * t.powf(0.8)).sin().powi(2),
                pitch: self.push_off + (-self.strike - self.push_off) * smooth(t),
                toes_flat: 1.0 - smooth(t / 0.4),
            }
        }
    }
}

impl Leg {
    /// Ankle position and foot rotation. The foot rolls over its ball or heel,
    /// which stays on the floor.
    fn place(&self, foot: &Foot) -> (Vec3, Quat) {
        let rotation = Quat::from_rotation_x(foot.pitch);
        let sole = |z: f32| Vec3::new(self.ankle.x, 0.0, z);
        let length = self.ball.z - self.ankle.z;
        let pivot = if foot.pitch > 0.0 {
            sole(self.ball.z)
        } else {
            sole(self.ankle.z - 0.4 * length)
        };
        let shift = Vec3::new(
            self.hip.x * foot.width - self.ankle.x,
            foot.lift,
            self.hip.z - self.ankle.z + foot.forward,
        );
        (pivot + shift + rotation * (self.ankle - pivot), rotation)
    }

    /// Bends the knee forwards until the ankle reaches its goal.
    fn bend(&self, hip: Vec3, ankle: Vec3) -> (Quat, Quat) {
        let thigh = self.hip.distance(self.knee);
        let shin = self.knee.distance(self.ankle);
        let way = ankle - hip;
        let direction = way.normalize_or(Vec3::NEG_Y);
        let distance = way
            .length()
            .clamp((thigh - shin).abs() + 0.01, 0.9995 * (thigh + shin));
        let forward = Vec3::new(0.12 * self.side, 0.0, 1.0)
            .reject_from_normalized(direction)
            .normalize_or(Vec3::Y);
        let along = (thigh * thigh + distance * distance - shin * shin) / (2.0 * distance);
        let out = (thigh * thigh - along * along).max(0.0).sqrt();
        let knee = hip + direction * along + forward * out;
        let foot = hip + direction * distance;
        let sideways = forward.cross(direction);
        let turn = |rest: Vec3, target: Vec3| {
            let rest_sideways = Vec3::Z.cross(rest);
            frame(target, sideways) * frame(rest, rest_sideways).inverse()
        };
        (
            turn(self.knee - self.hip, knee - hip),
            turn(self.ankle - self.knee, foot - knee),
        )
    }
}

impl Arm {
    /// Rotations of upper arm and forearm.
    fn bend(&self, pose: &ArmPose) -> (Quat, Quat) {
        let (up, out) = (pose.forward, pose.outward);
        let upper = Vec3::new(
            self.side * out.sin(),
            -up.cos() * out.cos(),
            up.sin() * out.cos(),
        );
        let rest_upper = self.elbow - self.shoulder;
        let rest_lower = self.wrist - self.elbow;
        let rest_hinge = rest_upper.cross(rest_lower);
        // Elbow axis: bending brings the forearm forwards. With the arm raised
        // sideways, “forwards” is undefined, so the rest pose is turned along
        // instead.
        let hinge = match pose.raise {
            Some(raise) => {
                let swing = Quat::from_rotation_arc(rest_upper.normalize(), upper);
                Quat::from_axis_angle(upper, -self.side * raise) * swing * rest_hinge.normalize()
            }
            None => {
                Quat::from_axis_angle(upper, self.side * pose.inward)
                    * Vec3::NEG_X.reject_from(upper).normalize_or(Vec3::NEG_Y)
            }
        };
        let lower = Quat::from_axis_angle(hinge, pose.elbow) * upper;
        (
            frame(upper, hinge) * frame(rest_upper, rest_hinge).inverse(),
            frame(lower, hinge) * frame(rest_lower, rest_hinge).inverse(),
        )
    }
}

/// Rotation from the direction of a bone and the axis of its joint.
fn frame(direction: Vec3, hinge: Vec3) -> Quat {
    let y = direction.normalize();
    let x = hinge.reject_from_normalized(y).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// x: lean forwards, y: turn left, z: raise the left side.
fn turn(angles: Vec3) -> Quat {
    Quat::from_rotation_y(angles.y)
        * Quat::from_rotation_x(angles.x)
        * Quat::from_rotation_z(angles.z)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth curve through key points of time and value.
fn keys(t: f32, keys: &[(f32, f32)]) -> f32 {
    let next = keys.partition_point(|(time, _)| *time <= t);
    match (next.checked_sub(1).map(|i| keys[i]), keys.get(next)) {
        (Some((t0, a)), Some(&(t1, b))) => a + (b - a) * smooth((t - t0) / (t1 - t0)),
        (Some((_, value)), None) | (None, Some(&(_, value))) => value,
        (None, None) => 0.0,
    }
}

/// Minimum without a kink; never larger than either value.
fn soft_min(a: f32, b: f32, width: f32) -> f32 {
    let h = (width - (a - b).abs()).max(0.0) / width;
    a.min(b) - h * h * width / 4.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Figure, Morpher, presets::PRESETS};

    fn each_figure(check: impl Fn(&str, &Morpher, &Figure, &Animator)) {
        let morpher = Morpher::embedded().unwrap();
        for preset in PRESETS {
            let character = preset.character();
            let figure = morpher.figure(&character);
            let animator = Animator::new(morpher.skeleton(), &figure.joints, &character);
            check(preset.name(Language::English), &morpher, &figure, &animator);
        }
    }

    #[test]
    fn loops_close_and_stay_smooth() {
        each_figure(|name, _, _, animator| {
            for motion in Motion::ALL.into_iter().filter(|m| m.loops()) {
                let steps = 60;
                for i in 0..=steps {
                    let at = |i: i32| animator.pose(motion, i as f32 / steps as f32);
                    let (a, b) = (at(i), at(i + 1));
                    for bone in 0..a.origins.len() {
                        let jump = a.origins[bone].distance(b.origins[bone]);
                        assert!(jump < 0.12, "{name} {motion:?} {i}/{steps}: {jump}");
                    }
                }
            }
        });
    }

    #[test]
    fn nobody_sinks_into_the_floor() {
        each_figure(|name, morpher, figure, animator| {
            for motion in Motion::ALL {
                for i in 0..16 {
                    let pose = animator.pose(motion, i as f32 / 16.0);
                    let points = pose.skin(&morpher.skeleton().weights, &figure.positions);
                    let lowest = points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
                    assert!(lowest > -0.03, "{name} {motion:?} {i}: {lowest}");
                    let airborne = matches!(motion, Motion::Jump | Motion::Run);
                    assert!(airborne || lowest < 0.03, "{name} {motion:?} {i}: {lowest}");
                }
            }
        });
    }

    /// The loaded foot moves backwards exactly as fast as `speed` says.
    #[test]
    fn planted_feet_do_not_slide() {
        each_figure(|name, _, _, animator| {
            for (motion, start, end) in [(Motion::Walk, 0.13, 0.33), (Motion::Run, 0.08, 0.18)] {
                let leg = &animator.legs[0];
                let ankle = |phase| animator.pose(motion, phase).point(leg.foot, leg.ankle);
                let (a, b) = (ankle(start), ankle(end));
                let speed = (a.z - b.z) / ((end - start) * animator.duration(motion));
                let expected = animator.speed(motion);
                assert!(
                    (speed - expected).abs() < 0.05 * expected,
                    "{name} {motion:?}: {speed} instead of {expected}"
                );
                assert!((a.y - b.y).abs() < 0.01, "{name} {motion:?}");
            }
        });
    }

    #[test]
    fn sliders_change_the_motion() {
        let morpher = Morpher::embedded().unwrap();
        let mut character = Character::default();
        let joints = morpher.figure(&character).joints;
        let walk = |character: &Character| {
            let animator = Animator::new(morpher.skeleton(), &joints, character);
            (
                animator.duration(Motion::Walk),
                animator.pose(Motion::Walk, 0.1).origins,
            )
        };
        let normal = walk(&character);
        for &param in Param::ALL
            .iter()
            .filter(|p| p.region() == crate::Region::Motion)
        {
            character.set(param, 0.8);
            assert_ne!(walk(&character), normal, "{param:?}");
            character.set(param, 0.0);
        }
    }

    #[test]
    fn speeds_are_human() {
        each_figure(|name, _, _, animator| {
            let (walk, run) = (animator.speed(Motion::Walk), animator.speed(Motion::Run));
            assert!((0.8..1.6).contains(&walk), "{name}: {walk}");
            assert!((2.0..4.0).contains(&run), "{name}: {run}");
        });
    }
}
