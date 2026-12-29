//! Zones for direct shaping: which sliders a drag on the body moves.
//!
//! Each position belongs to at most one zone. For each spatial axis the zone
//! names a slider and the drag direction in which its value rises.

use crate::{character::Param, morph::Morpher};

/// Slider of a spatial axis; `sign` is +1 if the value rises when dragging
/// outwards (X), up (Y) or forwards (Z), otherwise −1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handle {
    pub param: Param,
    pub sign: f32,
}

#[derive(Debug)]
pub struct Zone {
    /// Sliders whose area of effect defines the zone, with priority.
    area: &'static [(Param, f32)],
    /// Sliders for X (width), Y (height) and Z (depth).
    pub handles: [Handle; 3],
}

const fn plus(param: Param) -> Handle {
    Handle { param, sign: 1.0 }
}

const fn minus(param: Param) -> Handle {
    Handle { param, sign: -1.0 }
}

use Param::*;

pub const ZONES: &[Zone] = &[
    // Head in general: applies only where no more specific zone does.
    Zone {
        area: &[(HeadHeight, 0.15)],
        handles: [plus(HeadWidth), plus(HeadHeight), plus(HeadDepth)],
    },
    Zone {
        area: &[(ForeheadSlope, 1.3)],
        handles: [plus(Temples), plus(ForeheadHeight), plus(ForeheadSlope)],
    },
    Zone {
        area: &[(BrowHeight, 0.7)],
        handles: [minus(BrowAngle), plus(BrowHeight), plus(BrowDepth)],
    },
    Zone {
        area: &[(EyeOpening, 1.0), (EyeSpacing, 0.9)],
        handles: [plus(EyeSpacing), plus(EyeHeight), plus(EyeSize)],
    },
    Zone {
        area: &[(NoseHump, 1.2), (NoseBridge, 1.2)],
        handles: [plus(NoseBridge), minus(NoseLength), plus(NoseHump)],
    },
    Zone {
        area: &[(NoseTipHeight, 1.8), (NoseTipWidth, 1.5), (NoseDepth, 1.1)],
        handles: [plus(NoseTipWidth), plus(NoseTipHeight), plus(NoseDepth)],
    },
    Zone {
        area: &[(Nostrils, 1.4)],
        handles: [plus(Nostrils), plus(NoseHeight), plus(NoseDepth)],
    },
    Zone {
        area: &[(CheekBones, 1.0), (CheekHeight, 0.7)],
        handles: [plus(CheekBones), plus(CheekHeight), plus(CheekInner)],
    },
    Zone {
        area: &[(CheekVolume, 0.9)],
        handles: [plus(CheekVolume), plus(CheekHeight), plus(CheekInner)],
    },
    Zone {
        area: &[(UpperLip, 1.3)],
        handles: [plus(MouthWidth), plus(UpperLip), plus(MouthDepth)],
    },
    Zone {
        area: &[(LowerLip, 1.3)],
        handles: [plus(MouthWidth), minus(LowerLip), plus(MouthDepth)],
    },
    Zone {
        area: &[(MouthCorners, 1.0)],
        handles: [plus(MouthWidth), plus(MouthCorners), plus(MouthDepth)],
    },
    Zone {
        area: &[(ChinProminence, 1.2), (ChinWidth, 0.9)],
        handles: [plus(ChinWidth), minus(ChinHeight), plus(ChinProminence)],
    },
    Zone {
        area: &[(JawAngle, 0.9)],
        handles: [minus(FaceTaper), minus(JawAngle), plus(JawPosition)],
    },
    Zone {
        area: &[(EarSize, 2.0), (EarWing, 1.5)],
        handles: [plus(EarWing), plus(EarHeight), plus(EarRotation)],
    },
    Zone {
        area: &[(DoubleChin, 0.9)],
        handles: [plus(NeckSize), minus(DoubleChin), plus(DoubleChin)],
    },
    Zone {
        area: &[(NeckSize, 1.0)],
        handles: [plus(NeckSize), plus(NeckLength), plus(NeckSize)],
    },
    Zone {
        area: &[(ShoulderMuscle, 1.0), (ShoulderWidth, 0.3)],
        handles: [
            plus(ShoulderWidth),
            plus(ShoulderMuscle),
            plus(ShoulderMuscle),
        ],
    },
    Zone {
        area: &[(BreastSize, 1.0), (ChestMuscle, 0.9)],
        handles: [plus(ChestWidth), minus(BreastSize), plus(ChestDepth)],
    },
    // Sides of the torso and back.
    Zone {
        area: &[(ChestDepth, 0.35), (VShape, 0.35)],
        handles: [plus(VShape), plus(WaistHeight), minus(ChestDepth)],
    },
    Zone {
        area: &[(WaistSize, 0.9), (BellyTone, 0.7)],
        handles: [plus(WaistSize), plus(WaistHeight), plus(WaistSize)],
    },
    Zone {
        area: &[(HipWidth, 0.6)],
        handles: [plus(HipWidth), plus(LegLength), plus(HipDepth)],
    },
    Zone {
        area: &[(Buttocks, 1.0)],
        handles: [plus(HipWidth), plus(Buttocks), minus(Buttocks)],
    },
    // In the rest pose the arms point sideways.
    Zone {
        area: &[(ArmFat, 1.0), (ArmMuscle, 0.8)],
        handles: [plus(ArmLength), plus(ArmFat), plus(ArmMuscle)],
    },
    Zone {
        area: &[(HandSize, 1.0)],
        handles: [plus(HandSize), minus(HandSize), plus(HandSize)],
    },
    Zone {
        area: &[(ThighFat, 0.8), (LegMuscle, 0.3)],
        handles: [plus(ThighFat), plus(LegLength), plus(LegMuscle)],
    },
    Zone {
        area: &[(CalfFat, 1.0)],
        handles: [plus(CalfFat), plus(LegLength), plus(LegMuscle)],
    },
    Zone {
        area: &[(FootSize, 1.0)],
        handles: [plus(FootSize), plus(FootSize), plus(FootSize)],
    },
];

/// Smaller movements (metres per slider unit) are too weak to derive a drag
/// direction from.
const CLEAR_MOTION: f32 = 0.002;

impl Zone {
    /// Movement along `axis` that raises the slider's value: +1 or −1.
    ///
    /// If the slider clearly moves the position, the position follows the
    /// mouse. This matters for girths, where inner and outer side move apart.
    /// Otherwise the predefined direction applies.
    pub fn direction(&self, axis: usize, motion: [f32; 3], position: [f32; 3]) -> f32 {
        if motion[axis].abs() > CLEAR_MOTION {
            motion[axis].signum()
        } else if axis == 0 && position[0] < -0.005 {
            -self.handles[axis].sign
        } else {
            self.handles[axis].sign
        }
    }
}

/// From this effect on (0 to 1, including priority) a position counts as part
/// of the zone.
const THRESHOLD: f32 = 0.02;

/// Assignment of all mesh positions to the zones.
pub struct ZoneMap {
    /// Zone of each position and how clearly it belongs to it.
    points: Vec<(f32, Option<usize>)>,
}

impl ZoneMap {
    pub fn new(morpher: &Morpher) -> Self {
        let count = morpher.base().positions.len();
        let mut best = vec![(THRESHOLD, None); count];
        for (index, zone) in ZONES.iter().enumerate() {
            for &(param, priority) in zone.area {
                for (best, amount) in best.iter_mut().zip(morpher.affected(param)) {
                    if amount * priority > best.0 {
                        *best = (amount * priority, Some(index));
                    }
                }
            }
        }
        Self { points: best }
    }

    /// Index into `ZONES`.
    pub fn at(&self, position: usize) -> Option<usize> {
        self.points[position].1
    }

    /// How much each position belongs to a zone, from 0 to 1.
    pub fn amounts(&self, zone: usize) -> Vec<f32> {
        self.points
            .iter()
            .map(|&(amount, own)| {
                if own == Some(zone) {
                    // Weakly associated positions should be visible too.
                    (0.4 + amount).min(1.0)
                } else {
                    0.0
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, mesh::bounds, pick::raycast};

    struct Setup {
        morpher: Morpher,
        map: ZoneMap,
        positions: Vec<[f32; 3]>,
    }

    fn setup() -> Setup {
        let morpher = Morpher::embedded().unwrap();
        Setup {
            map: ZoneMap::new(&morpher),
            positions: morpher.positions(&Character::default()),
            morpher,
        }
    }

    /// Grabs a spot from the front; `y` is a fraction of the body height.
    fn front(s: &Setup, x: f32, y: f32) -> &'static Zone {
        let height = bounds(&s.positions).1[1];
        let hit = raycast(
            s.morpher.base(),
            &s.positions,
            [x, y * height, 5.0],
            [0.0, 0.0, -1.0],
        )
        .expect("hit");
        &ZONES[s.map.at(hit.position).expect("zone")]
    }

    #[test]
    fn landmarks_belong_to_the_expected_zones() {
        let s = setup();
        for (name, x, y, param) in [
            ("nose", 0.0, 0.913, NoseTipHeight),
            ("eye", 0.032, 0.932, EyeSpacing),
            ("forehead", 0.0, 0.97, ForeheadHeight),
            ("chin", 0.0, 0.87, ChinHeight),
            ("neck", 0.0, 0.83, NeckLength),
            ("chest", 0.08, 0.735, ChestWidth),
            ("belly", 0.04, 0.63, WaistSize),
            ("hip", 0.14, 0.52, HipWidth),
            ("thigh", 0.1, 0.4, ThighFat),
            ("calf", 0.13, 0.18, CalfFat),
        ] {
            for x in [x, -x] {
                let zone = front(&s, x, y);
                assert!(
                    zone.handles.iter().any(|h| h.param == param),
                    "{name}: {:?}",
                    zone.handles
                );
            }
        }
    }

    #[test]
    fn nearly_the_whole_body_can_be_grabbed() {
        let s = setup();
        let covered = (0..13_380).filter(|&i| s.map.at(i).is_some()).count();
        assert!(covered > 13_380 * 97 / 100, "{covered}");
    }

    /// The predefined directions never contradict the predominant actual
    /// movement.
    #[test]
    fn default_directions_agree_with_the_geometry() {
        let s = setup();
        let character = Character::default();
        let ground = (0..s.positions.len())
            .min_by(|&a, &b| s.positions[a][1].total_cmp(&s.positions[b][1]))
            .unwrap();
        for (index, zone) in ZONES.iter().enumerate() {
            let mut tally = [(0, 0); 3];
            for i in (0..13_380).filter(|&i| s.map.at(i) == Some(index)) {
                for influence in s.morpher.influences(&character, i, ground) {
                    for (axis, handle) in zone.handles.iter().enumerate() {
                        let outward = if axis == 0 {
                            s.positions[i][0].signum()
                        } else {
                            1.0
                        };
                        let motion = influence.motion[axis] * handle.sign * outward;
                        if handle.param == influence.param && motion.abs() > CLEAR_MOTION {
                            let (with, against) = &mut tally[axis];
                            *(if motion > 0.0 { with } else { against }) += 1;
                        }
                    }
                }
            }
            // These sliders stretch the head from its centre in both
            // directions.
            if zone.handles[1].param == HeadHeight {
                continue;
            }
            for (axis, (with, against)) in tally.into_iter().enumerate() {
                assert!(
                    against <= 2 * with,
                    "{:?}: {with} with, {against} against",
                    zone.handles[axis]
                );
            }
        }
    }
}
