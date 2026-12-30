//! Morph targets and how the sliders control them.

use crate::{
    asset::AssetError,
    character::{Character, Param, Region, Side},
    expression::MOVEMENTS,
    mesh::BaseMesh,
    outfit::Slot,
    skeleton::Skeleton,
    wardrobe::{Dome, Wardrobe},
};

/// Offsets of individual positions, stored as 16-bit numbers. Offset in metres
/// = `offset * scale`.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub name: String,
    pub scale: f32,
    pub deltas: Vec<Delta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delta {
    pub position: u16,
    pub offset: [i16; 3],
}

impl Target {
    fn apply(&self, weight: f32, points: &mut [[f32; 3]]) {
        let factor = weight * self.scale;
        if factor == 0.0 {
            return;
        }
        for delta in &self.deltas {
            let point = &mut points[usize::from(delta.position)];
            for (x, offset) in point.iter_mut().zip(delta.offset) {
                *x += f32::from(offset) * factor;
            }
        }
    }

    /// Stored offset of a position; `deltas` is sorted by position.
    fn offset(&self, position: usize) -> [f32; 3] {
        self.deltas
            .binary_search_by_key(&position, |d| usize::from(d.position))
            .map_or([0.0; 3], |i| self.deltas[i].offset.map(f32::from))
    }
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

/// How a slider determines the weight of a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// 1 at −1, falls to 0 at the centre.
    Low,
    /// 1 at the centre, 0 at both ends.
    Middle,
    /// 1 at +1, falls to 0 at the centre.
    High,
    /// Linear from 1 (at −1) to 0 (at +1).
    Start,
    /// Linear from 0 (at −1) to 1 (at +1).
    End,
}

impl Level {
    fn weight(self, value: f32) -> f32 {
        match self {
            Self::Low => (-value).max(0.0),
            Self::Middle => 1.0 - value.abs(),
            Self::High => value.max(0.0),
            Self::Start => (1.0 - value) / 2.0,
            Self::End => (1.0 + value) / 2.0,
        }
    }
}

/// Weight of a target: `strength` times the product of all factors.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// Path below `makehuman/data/targets`, without extension.
    pub target: String,
    pub strength: f32,
    pub factors: Vec<(Param, Level)>,
    /// Side whose slider value counts.
    pub side: Side,
}

impl Binding {
    fn is_expression(&self) -> bool {
        let mut params = self.factors.iter().map(|(param, _)| param.region());
        params.any(|region| Region::EXPRESSION.contains(&region))
    }

    fn weight(&self, character: &Character) -> f32 {
        self.factors
            .iter()
            .fold(self.strength, |weight, &(param, level)| {
                weight * level.weight(character.get(param, self.side))
            })
    }
}

const GENDERS: [(&str, Level); 2] = [("female", Level::Start), ("male", Level::End)];
const AGES: [(&str, Level); 2] = [("young", Level::Start), ("old", Level::End)];
const LEVELS: [(&str, Level); 3] = [
    ("min", Level::Low),
    ("average", Level::Middle),
    ("max", Level::High),
];
/// MakeHuman's full range goes below and above the height of adults.
const SHORT_STRENGTH: f32 = 0.5;
const TALL_STRENGTH: f32 = 0.6;

const DECR_INCR: [&str; 2] = ["decr", "incr"];
const DOWN_UP: [&str; 2] = ["down", "up"];
const BACK_FORWARD: [&str; 2] = ["backward", "forward"];

/// Simple sliders: target name and the suffixes for −1 and +1. `*` stands for
/// both sides of the body.
const PAIRS: &[(Param, &str, [&str; 2])] = &[
    (
        Param::ShoulderWidth,
        "measure/measure-shoulder-dist",
        DECR_INCR,
    ),
    (
        Param::ShoulderMuscle,
        "armslegs/*-upperarm-shoulder-muscle",
        DECR_INCR,
    ),
    (Param::ChestWidth, "torso/torso-scale-horiz", DECR_INCR),
    (Param::ChestDepth, "torso/torso-scale-depth", DECR_INCR),
    (Param::ChestMuscle, "torso/torso-muscle-pectoral", DECR_INCR),
    (Param::VShape, "torso/torso-vshape", DECR_INCR),
    (Param::WaistSize, "measure/measure-waist-circ", DECR_INCR),
    (Param::BellyTone, "stomach/stomach-tone", DECR_INCR),
    (Param::HipWidth, "hip/hip-scale-horiz", DECR_INCR),
    (Param::HipDepth, "hip/hip-scale-depth", DECR_INCR),
    (Param::Buttocks, "buttocks/buttocks-volume", DECR_INCR),
    (
        Param::ArmLength,
        "measure/measure-upperarm-length",
        DECR_INCR,
    ),
    (
        Param::ArmLength,
        "measure/measure-lowerarm-length",
        DECR_INCR,
    ),
    (Param::ArmFat, "armslegs/*-upperarm-fat", DECR_INCR),
    (Param::ArmFat, "armslegs/*-lowerarm-fat", DECR_INCR),
    (Param::ArmMuscle, "armslegs/*-upperarm-muscle", DECR_INCR),
    (Param::ArmMuscle, "armslegs/*-lowerarm-muscle", DECR_INCR),
    (Param::HandSize, "armslegs/*-hand-scale", DECR_INCR),
    (Param::LegLength, "armslegs/upperlegs-height", DECR_INCR),
    (Param::LegLength, "armslegs/lowerlegs-height", DECR_INCR),
    (Param::ThighFat, "armslegs/*-upperleg-fat", DECR_INCR),
    (Param::CalfFat, "armslegs/*-lowerleg-fat", DECR_INCR),
    (Param::LegMuscle, "armslegs/*-upperleg-muscle", DECR_INCR),
    (Param::LegMuscle, "armslegs/*-lowerleg-muscle", DECR_INCR),
    (Param::FootSize, "armslegs/*-foot-scale", DECR_INCR),
    (Param::WaistHeight, "hip/hip-waist", DOWN_UP),
    (Param::HeadWidth, "head/head-scale-horiz", DECR_INCR),
    (Param::HeadHeight, "head/head-scale-vert", DECR_INCR),
    (Param::HeadDepth, "head/head-scale-depth", DECR_INCR),
    (Param::FaceFat, "head/head-fat", DECR_INCR),
    (Param::FaceSquare, "head/head", ["round", "square"]),
    (
        Param::FaceTaper,
        "head/head",
        ["triangular", "invertedtriangular"],
    ),
    (
        Param::ForeheadHeight,
        "forehead/forehead-scale-vert",
        DECR_INCR,
    ),
    (
        Param::ForeheadSlope,
        "forehead/forehead-trans",
        BACK_FORWARD,
    ),
    (Param::Temples, "forehead/forehead-temple", DECR_INCR),
    (Param::BrowHeight, "eyebrows/eyebrows-trans", DOWN_UP),
    (Param::BrowDepth, "eyebrows/eyebrows-trans", BACK_FORWARD),
    (Param::BrowAngle, "eyebrows/eyebrows-angle", DOWN_UP),
    (Param::EyeSize, "eyes/*-eye-scale", DECR_INCR),
    (Param::EyeSpacing, "eyes/*-eye-trans", ["in", "out"]),
    (Param::EyeHeight, "eyes/*-eye-trans", DOWN_UP),
    (Param::EyeOpening, "eyes/*-eye-height1", DECR_INCR),
    (Param::EyeOpening, "eyes/*-eye-height2", DECR_INCR),
    (Param::EyeOpening, "eyes/*-eye-height3", DECR_INCR),
    (Param::EyeOuterCorner, "eyes/*-eye-corner1", DOWN_UP),
    (Param::EyeInnerCorner, "eyes/*-eye-corner2", DOWN_UP),
    (Param::EyeFold, "eyes/*-eye-eyefold", DOWN_UP),
    (Param::EyeEpicanthus, "eyes/*-eye-epicanthus", ["out", "in"]),
    (Param::EyeBags, "eyes/*-eye-bag", DECR_INCR),
    (Param::NoseWidth, "nose/nose-scale-horiz", DECR_INCR),
    (Param::NoseLength, "nose/nose-scale-vert", DECR_INCR),
    (Param::NoseDepth, "nose/nose-scale-depth", DECR_INCR),
    (Param::NoseHeight, "nose/nose-trans", DOWN_UP),
    (Param::NoseBridge, "nose/nose-width1", DECR_INCR),
    (Param::NoseBridge, "nose/nose-width2", DECR_INCR),
    (Param::NoseHump, "nose/nose-hump", DECR_INCR),
    (Param::NoseCurve, "nose/nose-curve", ["concave", "convex"]),
    (Param::NoseTipHeight, "nose/nose-point", DOWN_UP),
    (Param::NoseTipWidth, "nose/nose-point-width", DECR_INCR),
    (Param::Nostrils, "nose/nose-flaring", DECR_INCR),
    (Param::Nostrils, "nose/nose-nostrils-width", DECR_INCR),
    (Param::CheekBones, "cheek/*-cheek-bones", DECR_INCR),
    (Param::CheekHeight, "cheek/*-cheek-trans", DOWN_UP),
    (Param::CheekVolume, "cheek/*-cheek-volume", DECR_INCR),
    (Param::CheekInner, "cheek/*-cheek-inner", DECR_INCR),
    (Param::MouthWidth, "mouth/mouth-scale-horiz", DECR_INCR),
    (Param::MouthHeight, "mouth/mouth-trans", DOWN_UP),
    (Param::MouthDepth, "mouth/mouth-trans", BACK_FORWARD),
    (Param::MouthCorners, "mouth/mouth-angles", DOWN_UP),
    (Param::UpperLip, "mouth/mouth-upperlip-volume", DECR_INCR),
    (Param::UpperLip, "mouth/mouth-upperlip-height", DECR_INCR),
    (Param::LowerLip, "mouth/mouth-lowerlip-volume", DECR_INCR),
    (Param::LowerLip, "mouth/mouth-lowerlip-height", DECR_INCR),
    (Param::CupidsBow, "mouth/mouth-cupidsbow", DECR_INCR),
    (Param::ChinWidth, "chin/chin-width", DECR_INCR),
    (Param::ChinHeight, "chin/chin-height", DECR_INCR),
    (Param::ChinProminence, "chin/chin-prominent", DECR_INCR),
    (Param::ChinCleft, "chin/chin-cleft", DECR_INCR),
    (Param::JawPosition, "chin/chin-prognathism", DECR_INCR),
    (Param::JawAngle, "chin/chin-bones", DECR_INCR),
    (Param::EarSize, "ears/*-ear-scale", DECR_INCR),
    (Param::EarHeight, "ears/*-ear-trans", DOWN_UP),
    (Param::EarWing, "ears/*-ear-wing", DECR_INCR),
    (Param::EarRotation, "ears/*-ear-rot", BACK_FORWARD),
    (Param::EarLobes, "ears/*-ear-lobe", DECR_INCR),
    (Param::EarPointed, "ears/*-ear-shape", ["round", "pointed"]),
    (Param::NeckLength, "measure/measure-neck-height", DECR_INCR),
    (Param::NeckSize, "measure/measure-neck-circ", DECR_INCR),
    (Param::DoubleChin, "neck/neck-double", DECR_INCR),
];

/// Adjusts MakeHuman's ranges so that a slider at its limit looks pronounced
/// but still human.
fn strength(param: Param) -> f32 {
    match param {
        // Three targets add up; more would detach the lid from the eyeball.
        Param::EyeOpening => 0.4,
        Param::BrowDepth => 0.45,
        Param::Nostrils => 0.55,
        Param::LowerLip => 0.5,
        Param::HeadWidth
        | Param::HeadHeight
        | Param::ForeheadHeight
        | Param::FaceSquare
        | Param::NoseTipHeight
        | Param::MouthDepth
        | Param::UpperLip
        | Param::ChinWidth
        | Param::ChinHeight => 0.7,
        Param::EyeOuterCorner | Param::EyeInnerCorner => 1.5,
        _ => 1.0,
    }
}

impl Param {
    /// Whether the left and right side of the body can be set separately.
    pub fn has_sides(self) -> bool {
        PAIRS
            .iter()
            .any(|(param, name, _)| *param == self && name.contains('*'))
            || MOVEMENTS.iter().any(|m| m.param == self && m.is_paired())
    }

    /// Lowest value. Some expressions go in one direction only.
    pub fn lowest(self) -> f32 {
        let mut ends = MOVEMENTS.iter().filter(|m| m.param == self).peekable();
        if ends.peek().is_some() && ends.all(|m| m.end > 0.0) {
            0.0
        } else {
            -1.0
        }
    }
}

/// All targets in use. `asset-baker` takes exactly these files.
pub fn bindings() -> Vec<Binding> {
    let mut all = Vec::new();
    for (gender, by_gender) in GENDERS {
        for (age, by_age) in AGES {
            let person = [(Param::Gender, by_gender), (Param::Age, by_age)];
            // Neutral mix of MakeHuman's three head and body shapes.
            for origin in ["african", "asian", "caucasian"] {
                all.push(Binding {
                    target: format!("macrodetails/{origin}-{gender}-{age}"),
                    strength: 1.0 / 3.0,
                    factors: person.to_vec(),
                    side: Side::Left,
                });
            }
            for (muscle, by_muscle) in LEVELS {
                for (weight, by_weight) in LEVELS {
                    let build = format!("{gender}-{age}-{muscle}muscle-{weight}weight");
                    let mut add = |target: String, strength, extra: Option<(Param, Level)>| {
                        let mut factors = person.to_vec();
                        factors.push((Param::Muscle, by_muscle));
                        factors.push((Param::Weight, by_weight));
                        factors.extend(extra);
                        all.push(Binding {
                            target,
                            strength,
                            factors,
                            side: Side::Left,
                        });
                    };
                    add(format!("macrodetails/universal-{build}"), 1.0, None);
                    for (name, strength, level) in [
                        ("min", SHORT_STRENGTH, Level::Low),
                        ("max", TALL_STRENGTH, Level::High),
                    ] {
                        add(
                            format!("macrodetails/height/{build}-{name}height"),
                            strength,
                            Some((Param::Height, level)),
                        );
                    }
                    for (name, level) in [("uncommon", Level::Low), ("ideal", Level::High)] {
                        add(
                            format!("macrodetails/proportions/{build}-{name}proportions"),
                            1.0,
                            Some((Param::Proportions, level)),
                        );
                    }
                    if gender == "female" {
                        for (name, level) in [("min", Level::Low), ("max", Level::High)] {
                            add(
                                format!("breast/{build}-{name}cup-averagefirmness"),
                                1.0,
                                Some((Param::BreastSize, level)),
                            );
                        }
                    }
                }
            }
        }
    }
    for &(param, name, [low, high]) in PAIRS {
        let sides: &[(&str, Side)] = if param.has_sides() {
            &[("l", Side::Left), ("r", Side::Right)]
        } else {
            &[("", Side::Left)]
        };
        for &(prefix, side) in sides {
            for (ending, level) in [(low, Level::Low), (high, Level::High)] {
                all.push(Binding {
                    target: format!("{}-{ending}", name.replace('*', prefix)),
                    strength: strength(param),
                    factors: vec![(param, level)],
                    side,
                });
            }
        }
    }
    for movement in MOVEMENTS {
        let sides: &[(&str, Side)] = if movement.is_paired() {
            &[("left", Side::Left), ("right", Side::Right)]
        } else {
            &[("", Side::Left)]
        };
        for &(name, side) in sides {
            let target = movement.target.replace('*', name);
            let level = if movement.end > 0.0 {
                Level::High
            } else {
                Level::Low
            };
            all.push(Binding {
                target: format!("expression/units/caucasian/{target}"),
                strength: 1.0,
                factors: vec![(movement.param, level)],
                side,
            });
        }
    }
    all
}

/// Computes the positions of the figure from slider values.
pub struct Morpher {
    base: BaseMesh,
    targets: Vec<(Binding, Target)>,
    skeleton: Skeleton,
    wardrobe: Wardrobe,
}

/// Finished figure in metres, with its feet or shoes on the floor.
#[derive(Default)]
pub struct Figure {
    pub positions: Vec<[f32; 3]>,
    pub joints: Vec<[f32; 3]>,
    /// What garments hang on: the naked figure and invisible points around it.
    pub anchors: Vec<[f32; 3]>,
    /// Normals of the naked figure.
    pub normals: Vec<[f32; 3]>,
    /// How far the soles of the shoes raise the figure.
    pub lift: f32,
    /// The anchors with a neutral face, before the figure is put on the floor.
    /// Garments take their size from them; many use the chin, which would let
    /// them grow when the mouth opens.
    pub(crate) relaxed: Vec<[f32; 3]>,
    /// The room below the hat if there is hair.
    pub(crate) hat: Option<Dome>,
}

/// Effect of a slider on a position of the figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Influence {
    pub param: Param,
    /// Movement of the position in metres when the value rises by 1.
    pub motion: [f32; 3],
}

impl Morpher {
    pub fn new(
        base: BaseMesh,
        targets: Vec<Target>,
        skeleton: Skeleton,
        mut wardrobe: Wardrobe,
    ) -> Result<Self, AssetError> {
        check_skeleton(&skeleton, &base)?;
        wardrobe.prepare(&base, skeleton.bones.len())?;
        let mut by_name: std::collections::HashMap<_, _> =
            targets.into_iter().map(|t| (t.name.clone(), t)).collect();
        let targets = bindings()
            .into_iter()
            .map(|binding| {
                let target = by_name
                    .remove(&binding.target)
                    .ok_or(AssetError::InvalidData("morph target is missing"))?;
                if target
                    .deltas
                    .iter()
                    .any(|d| usize::from(d.position) >= base.positions.len())
                {
                    return Err(AssetError::InvalidData("position index in a morph target"));
                }
                Ok((binding, target))
            })
            .collect::<Result<Vec<(Binding, Target)>, _>>()?;
        if targets
            .iter()
            .any(|(_, t)| !t.deltas.is_sorted_by_key(|d| d.position))
        {
            return Err(AssetError::InvalidData("order in a morph target"));
        }
        if skeleton.targets.len() != targets.len()
            || skeleton
                .targets
                .iter()
                .zip(&targets)
                .any(|(joints, (binding, _))| joints.name != binding.target)
        {
            return Err(AssetError::InvalidData("morph targets of the joints"));
        }
        let names = targets.iter().map(|(binding, _)| &binding.target);
        if !wardrobe.targets.iter().map(|t| &t.name).eq(names) {
            return Err(AssetError::InvalidData("morph targets of the garments"));
        }
        Ok(Self {
            base,
            targets,
            skeleton,
            wardrobe,
        })
    }

    pub fn embedded() -> Result<Self, AssetError> {
        use crate::asset;
        Self::new(
            asset::decode(asset::EMBEDDED_BASE_MESH)?,
            asset::decode_targets(asset::EMBEDDED_TARGETS)?,
            asset::decode_skeleton(asset::EMBEDDED_SKELETON)?,
            asset::decode_wardrobe(asset::EMBEDDED_WARDROBE)?,
        )
    }

    /// Topology and UVs; they are the same for all figures.
    pub fn base(&self) -> &BaseMesh {
        &self.base
    }

    /// Which sliders move `position`, not counting the general ones.
    ///
    /// `ground` is the lowest position of the figure: as the figure always
    /// stands on the floor, only movement relative to it counts.
    pub fn influences(
        &self,
        character: &Character,
        position: usize,
        ground: usize,
    ) -> Vec<Influence> {
        let mut influences: Vec<Influence> = Vec::new();
        for (binding, target) in &self.targets {
            let Some(&(param, _)) = binding
                .factors
                .iter()
                .find(|(p, _)| p.region() != Region::General)
            else {
                continue;
            };
            let value = character.get(param, binding.side);
            let (low, high) = ((value - 0.25).max(-1.0), (value + 0.25).min(1.0));
            let weight_at = |x| {
                binding.factors.iter().fold(binding.strength, |w, &(p, l)| {
                    w * l.weight(if p == param {
                        x
                    } else {
                        character.get(p, binding.side)
                    })
                })
            };
            let slope = (weight_at(high) - weight_at(low)) / (high - low) * target.scale;
            if slope == 0.0 {
                continue;
            }
            let entry = match influences.iter_mut().position(|i| i.param == param) {
                Some(index) => &mut influences[index],
                None => {
                    influences.push(Influence {
                        param,
                        motion: [0.0; 3],
                    });
                    influences.last_mut().expect("just inserted")
                }
            };
            let (at, floor) = (target.offset(position), target.offset(ground));
            for axis in 0..3 {
                entry.motion[axis] += (at[axis] - floor[axis]) * slope;
            }
        }
        influences.retain(|i| i.motion.iter().any(|x| x.abs() > 1e-4));
        influences
    }

    /// How strongly a slider moves each position, from 0 to 1.
    pub fn affected(&self, param: Param) -> Vec<f32> {
        let mut amounts = vec![0.0f32; self.base.positions.len()];
        for (binding, target) in &self.targets {
            if binding.factors.iter().any(|(p, _)| *p == param) {
                for delta in &target.deltas {
                    let amount = &mut amounts[usize::from(delta.position)];
                    *amount = amount.max(length(delta.offset.map(f32::from)) * target.scale);
                }
            }
        }
        let largest = amounts.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
        for amount in &mut amounts {
            *amount /= largest;
        }
        amounts
    }

    pub fn skeleton(&self) -> &Skeleton {
        &self.skeleton
    }

    pub fn wardrobe(&self) -> &Wardrobe {
        &self.wardrobe
    }

    /// Positions of the barefoot figure in metres, with its feet on the floor.
    pub fn positions(&self, character: &Character) -> Vec<[f32; 3]> {
        let mut positions = self.base.positions.clone();
        for (binding, target) in &self.targets {
            target.apply(binding.weight(character), &mut positions);
        }
        let ground = lowest(&positions);
        lower(&mut positions, ground);
        positions
    }

    /// Positions and joints of the figure, standing in its shoes if it wears any.
    pub fn figure(&self, character: &Character) -> Figure {
        let mut positions = self.base.positions.clone();
        let mut joints = self.skeleton.joints.clone();
        let mut helpers = self.wardrobe.helpers.clone();
        let mut relaxed = None;
        let others = self.skeleton.targets.iter().zip(&self.wardrobe.targets);
        for ((binding, target), (joint_target, helper_target)) in self.targets.iter().zip(others) {
            let weight = binding.weight(character);
            // Expressions come last.
            if relaxed.is_none() && binding.is_expression() {
                relaxed = Some([positions.as_slice(), &helpers].concat());
            }
            target.apply(weight, &mut positions);
            joint_target.apply(weight, &mut joints);
            helper_target.apply(weight, &mut helpers);
        }
        let ground = lowest(&positions);
        lower(&mut positions, ground);
        lower(&mut joints, ground);
        lower(&mut helpers, ground);
        let normals = self.base.normals(&positions);
        let mut figure = Figure {
            anchors: [positions.as_slice(), &helpers].concat(),
            relaxed: relaxed.unwrap_or_default(),
            positions,
            joints,
            normals,
            lift: 0.0,
            hat: None,
        };
        let below = [Slot::Shoes, Slot::Socks].map(|slot| character.outfit.get(slot));
        if let Some(shoes) = below[0].or(below[1]) {
            let lift = -lowest(&self.wardrobe.get(shoes).fit(&figure));
            for points in [
                &mut figure.positions,
                &mut figure.joints,
                &mut figure.anchors,
            ] {
                lower(points, -lift);
            }
            figure.lift = lift;
        }
        let outfit = &character.outfit;
        if let (Some(hat), Some(_)) = (outfit.get(Slot::Hat), outfit.get(Slot::Hair)) {
            figure.hat = Some(self.wardrobe.dome(hat, &figure));
        }
        self.wardrobe.tuck(
            outfit,
            &mut figure.positions,
            &figure.normals,
            figure.hat.as_ref(),
        );
        figure
    }
}

fn lowest(points: &[[f32; 3]]) -> f32 {
    points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min)
}

fn lower(points: &mut [[f32; 3]], by: f32) {
    for p in points {
        p[1] -= by;
    }
}

fn check_skeleton(skeleton: &Skeleton, base: &BaseMesh) -> Result<(), AssetError> {
    let joints = skeleton.joints.len();
    let bones_valid = skeleton.bones.iter().enumerate().all(|(index, bone)| {
        bone.parent.is_none_or(|parent| usize::from(parent) < index)
            && [bone.head, bone.tail]
                .iter()
                .chain(&bone.plane)
                .all(|&joint| usize::from(joint) < joints)
    });
    let weights_valid = skeleton.weights.len() == base.positions.len()
        && skeleton
            .weights
            .iter()
            .flat_map(|w| w.bones)
            .all(|bone| usize::from(bone) < skeleton.bones.len());
    let targets_valid = skeleton
        .targets
        .iter()
        .flat_map(|t| &t.deltas)
        .all(|d| usize::from(d.position) < joints);
    if bones_valid && weights_valid && targets_valid {
        Ok(())
    } else {
        Err(AssetError::InvalidData("skeleton"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::bounds;

    fn morpher() -> Morpher {
        Morpher::embedded().expect("the embedded data is complete")
    }

    fn with(values: &[(Param, f32)]) -> Character {
        let mut c = Character::default();
        for &(param, value) in values {
            c.set(param, value);
        }
        c
    }

    fn height(m: &Morpher, values: &[(Param, f32)]) -> f32 {
        bounds(&m.positions(&with(values))).1[1]
    }

    #[test]
    fn blended_builds_always_sum_to_one_body() {
        let c = with(&[
            (Param::Gender, 0.3),
            (Param::Age, -0.2),
            (Param::Muscle, 0.7),
            (Param::Weight, -0.4),
        ]);
        let sum = |part: &str| -> f32 {
            bindings()
                .iter()
                .filter(|b| b.target.contains(part))
                .map(|b| b.weight(&c))
                .sum()
        };
        assert!((sum("universal-") - 1.0).abs() < 1e-5);
        assert!((sum("/african-") + sum("/asian-") + sum("/caucasian-") - 1.0).abs() < 1e-5);
    }

    #[test]
    fn adult_heights_are_plausible() {
        let m = morpher();
        for gender in [-1.0, 0.0, 1.0] {
            for age in [-1.0, 1.0] {
                let at = |h| {
                    height(
                        &m,
                        &[
                            (Param::Gender, gender),
                            (Param::Age, age),
                            (Param::Height, h),
                        ],
                    )
                };
                let (short, normal, tall) = (at(-1.0), at(0.0), at(1.0));
                assert!((1.38..1.56).contains(&short), "{short}");
                assert!((1.55..1.75).contains(&normal), "{normal}");
                assert!((2.0..2.2).contains(&tall), "{tall}");
            }
        }
    }

    /// Every slider changes the figure visibly in both directions, steadily and
    /// without outliers.
    #[test]
    fn every_slider_moves_the_figure() {
        let m = morpher();
        // The breast target only applies to female parts; the middle is enough.
        let neutral = m.positions(&with(&[(Param::Age, 0.0)]));
        let shaping = |p: &&Param| p.region() != crate::Region::Motion;
        for &param in Param::ALL.iter().filter(shaping) {
            for value in [param.lowest(), 1.0] {
                if value == 0.0 {
                    continue;
                }
                let moved = m.positions(&with(&[(Param::Age, 0.0), (param, value)]));
                let largest = neutral
                    .iter()
                    .zip(&moved)
                    .flat_map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()))
                    .fold(0.0, f32::max);
                assert!(
                    (0.001..0.6).contains(&largest),
                    "{param:?} = {value}: {largest} m"
                );
            }
        }
    }

    /// Left and right half stay mirror images for every slider.
    #[test]
    fn every_slider_is_mirrored() {
        let m = morpher();
        let key = |[x, y, z]: [f32; 3]| [x, y, z].map(|c| (c * 1e4).round() as i32);
        // Body only; some positions of eyes and teeth have no exact partner.
        let base = &m.base.positions[..13_380];
        let ids: std::collections::HashMap<_, _> =
            base.iter().enumerate().map(|(i, &p)| (key(p), i)).collect();
        let partner: Vec<usize> = base
            .iter()
            .map(|&[x, y, z]| ids[&key([-x, y, z])])
            .collect();
        for &param in Param::ALL {
            for value in [-1.0, 1.0] {
                let shape = m.positions(&with(&[(param, value)]));
                for (i, &j) in partner.iter().enumerate() {
                    let ([ax, ay, az], [bx, by, bz]) = (shape[i], shape[j]);
                    let error = (ax + bx).abs().max((ay - by).abs()).max((az - bz).abs());
                    assert!(
                        error < 0.001,
                        "{param:?} = {value}, position {i}: {error} m"
                    );
                }
            }
        }
    }

    #[test]
    fn figure_stays_symmetric_and_grounded() {
        let m = morpher();
        for value in [-1.0, 1.0] {
            let mut c = Character::default();
            for &param in Param::ALL {
                c.set(param, value);
            }
            let (min, max) = bounds(&m.positions(&c));
            assert_eq!(min[1], 0.0);
            assert!((min[0] + max[0]).abs() < 0.01, "{} {}", min[0], max[0]);
        }
    }

    /// The predicted movement matches the actual one.
    #[test]
    fn influences_predict_the_real_motion() {
        let m = morpher();
        let c = with(&[(Param::Gender, -0.5), (Param::NoseWidth, 0.3)]);
        let before = m.positions(&c);
        let lowest = |p: &[[f32; 3]]| {
            (0..p.len())
                .min_by(|&a, &b| p[a][1].total_cmp(&p[b][1]))
                .unwrap()
        };
        let ground = lowest(&before);
        for position in [0, 500, 3000, 9000, 13_000] {
            for influence in m.influences(&c, position, ground) {
                let mut changed = c.clone();
                let start = c.get(influence.param, Side::Left);
                changed.set(influence.param, start + 0.01);
                let after = m.positions(&changed);
                if lowest(&after) != ground || start == 0.0 {
                    continue; // At the kink at 0 only the mean applies.
                }
                for axis in 0..3 {
                    let real = (after[position][axis] - before[position][axis]) / 0.01;
                    assert!((real - influence.motion[axis]).abs() < 1e-3);
                }
            }
        }
        assert!(
            m.influences(&c, 0, ground)
                .iter()
                .any(|i| i.param.region() == Region::Eyes)
        );
    }

    #[test]
    fn one_side_leaves_the_other_untouched() {
        let m = morpher();
        let neutral = m.positions(&Character::default());
        let mut c = Character::default();
        c.set_side(Param::EarSize, Side::Left, 1.0);
        c.set_side(Param::ThighFat, Side::Left, 1.0);
        for (a, b) in neutral.iter().zip(m.positions(&c)) {
            assert!(a[0] > -0.02 || *a == b);
        }
    }

    #[test]
    fn same_values_give_identical_points() {
        let m = morpher();
        let c = with(&[(Param::Gender, 0.37), (Param::Weight, 0.61)]);
        assert_eq!(m.positions(&c), m.positions(&c));
    }

    #[test]
    fn figure_and_positions_agree() {
        let m = morpher();
        let c = with(&[(Param::Weight, 0.61), (Param::LegLength, -0.4)]);
        assert_eq!(m.figure(&c).positions, m.positions(&c));
    }

    #[test]
    fn missing_targets_are_reported() {
        let m = morpher();
        assert!(Morpher::new(m.base, vec![], m.skeleton, m.wardrobe).is_err());
    }
}
