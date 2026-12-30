//! Facial expressions: single movements of the face and ready-made mixtures.

use crate::{
    Character, Language, Param, Region, Side,
    character::Side::{Left, Right},
};
use Param::*;

/// A single movement of the face: one end of a slider.
#[derive(Debug)]
pub struct Movement {
    pub param: Param,
    /// Value of the slider at which the movement is complete, −1 or 1.
    pub end: f32,
    /// Morph target of MakeHuman. `*` stands for both sides.
    pub(crate) target: &'static str,
    /// Name in exports; paired ones also get their side.
    name: &'static str,
}

const fn movement(param: Param, end: f32, target: &'static str, name: &'static str) -> Movement {
    Movement {
        param,
        end,
        target,
        name,
    }
}

pub const MOVEMENTS: &[Movement] = &[
    movement(Eyelids, -1.0, "eye-*-closure", "EyeClosed"),
    movement(Eyelids, 1.0, "eye-*-opened-up", "EyeWide"),
    movement(Squint, 1.0, "eye-*-slit", "EyeSquint"),
    movement(BrowsRaise, -1.0, "eyebrows-*-down", "BrowDown"),
    movement(BrowsRaise, 1.0, "eyebrows-*-up", "BrowUp"),
    movement(BrowsInner, 1.0, "eyebrows-*-inner-up", "BrowInnerUp"),
    movement(BrowsOuter, 1.0, "eyebrows-*-extern-up", "BrowOuterUp"),
    movement(MouthOpen, 1.0, "mouth-open", "MouthOpen"),
    movement(Smile, -1.0, "mouth-depression", "MouthSad"),
    movement(Smile, 1.0, "mouth-corner-puller", "MouthSmile"),
    movement(MouthStretch, -1.0, "mouth-pursing", "MouthPursed"),
    movement(MouthStretch, 1.0, "mouth-retraction", "MouthWide"),
    movement(LipsPart, -1.0, "mouth-compression", "MouthPressed"),
    movement(LipsPart, 1.0, "mouth-parling", "MouthParted"),
    movement(MouthRound, 1.0, "mouth-protusion", "MouthRound"),
    movement(
        UpperLipRaise,
        1.0,
        "mouth-upward-retraction",
        "MouthUpperTeeth",
    ),
    movement(
        LowerLipDrop,
        1.0,
        "mouth-depression-retraction",
        "MouthLowerTeeth",
    ),
    movement(Pout, 1.0, "mouth-eversion", "MouthPout"),
    movement(LipsRaise, 1.0, "mouth-elevation", "MouthWhine"),
    movement(NoseWrinkle, 1.0, "nose-*-elevation", "NoseWrinkle"),
    movement(NeckTension, 1.0, "neck-platysma", "NeckTense"),
];

impl Movement {
    pub fn is_paired(&self) -> bool {
        self.target.contains('*')
    }

    /// Name for one side; movements without sides ignore it.
    pub fn name(&self, side: Side) -> String {
        match (self.is_paired(), side) {
            (false, _) => self.name.into(),
            (true, Left) => format!("{}Left", self.name),
            (true, Right) => format!("{}Right", self.name),
        }
    }
}

/// A ready-made mixture.
#[derive(Debug, PartialEq)]
pub struct Expression {
    /// Name in exports and for agents.
    pub id: &'static str,
    german: &'static str,
    values: &'static [(Param, f32)],
    /// Differences on the left side.
    left: &'static [(Param, f32)],
}

const fn both(
    id: &'static str,
    german: &'static str,
    values: &'static [(Param, f32)],
) -> Expression {
    Expression {
        id,
        german,
        values,
        left: &[],
    }
}

pub const EXPRESSIONS: &[Expression] = &[
    both(
        "Friendly",
        "Freundlich",
        &[
            (Smile, 0.6),
            (LipsPart, -0.6),
            (Squint, 0.12),
            (BrowsRaise, 0.1),
        ],
    ),
    both(
        "Happy",
        "Fröhlich",
        &[
            (Smile, 0.75),
            (UpperLipRaise, 0.55),
            (Squint, 0.2),
            (BrowsRaise, 0.2),
        ],
    ),
    both(
        "Laughing",
        "Lachend",
        &[
            (Smile, 0.7),
            (UpperLipRaise, 0.7),
            (MouthOpen, 0.3),
            (Squint, 0.5),
            (BrowsRaise, 0.3),
        ],
    ),
    both(
        "Sad",
        "Traurig",
        &[
            (Smile, -0.7),
            (BrowsInner, 1.0),
            (BrowsRaise, -0.2),
            (Eyelids, -0.25),
            (Pout, 0.25),
            (LipsPart, -0.2),
        ],
    ),
    both(
        "Angry",
        "Wütend",
        &[
            (BrowsRaise, -1.0),
            (Squint, 0.3),
            (NoseWrinkle, 0.6),
            (LipsPart, -0.4),
            (Smile, -0.4),
            (NeckTension, 0.3),
        ],
    ),
    both(
        "Furious",
        "Rasend",
        &[
            (BrowsRaise, -1.0),
            (Eyelids, 0.4),
            (NoseWrinkle, 1.0),
            (UpperLipRaise, 0.35),
            (LowerLipDrop, 0.55),
            (MouthOpen, 0.12),
            (NeckTension, 0.7),
        ],
    ),
    both(
        "Surprised",
        "Überrascht",
        &[
            (BrowsRaise, 0.9),
            (BrowsInner, 0.6),
            (BrowsOuter, 0.5),
            (Eyelids, 1.0),
            (MouthOpen, 0.4),
        ],
    ),
    both(
        "Scared",
        "Ängstlich",
        &[
            (BrowsInner, 1.0),
            (BrowsRaise, 0.5),
            (Eyelids, 0.9),
            (MouthStretch, 0.5),
            (LowerLipDrop, 0.35),
            (NeckTension, 0.6),
            (MouthOpen, 0.1),
        ],
    ),
    both(
        "Disgusted",
        "Angeekelt",
        &[
            (NoseWrinkle, 1.0),
            (UpperLipRaise, 0.3),
            (Smile, -0.5),
            (BrowsRaise, -0.7),
            (Squint, 0.4),
            (Pout, 0.3),
        ],
    ),
    both(
        "Tired",
        "Müde",
        &[
            (Eyelids, -0.4),
            (BrowsRaise, -0.1),
            (BrowsInner, 0.3),
            (Smile, -0.25),
        ],
    ),
    both(
        "Kissing",
        "Kuss",
        &[(MouthStretch, -0.8), (Eyelids, -0.3), (BrowsRaise, 0.15)],
    ),
    Expression {
        id: "Winking",
        german: "Zwinkernd",
        values: &[(Smile, 0.6), (LipsPart, -0.4), (BrowsRaise, 0.2)],
        left: &[(Eyelids, -1.0), (Squint, 0.4), (BrowsRaise, -0.2)],
    },
    Expression {
        id: "Sceptical",
        german: "Skeptisch",
        values: &[
            (BrowsRaise, -0.5),
            (Smile, -0.25),
            (LipsPart, -0.4),
            (Squint, 0.25),
        ],
        left: &[(BrowsRaise, 0.8), (BrowsOuter, 0.6), (Squint, 0.0)],
    },
];

impl Expression {
    pub fn label(&self, language: Language) -> &'static str {
        language.pick(self.id, self.german)
    }

    /// Value of a slider in this expression.
    fn value(&self, param: Param, side: Side) -> f32 {
        let find = |values: &[(Param, f32)]| values.iter().find(|v| v.0 == param).map(|v| v.1);
        let left = if side == Left { find(self.left) } else { None };
        left.or_else(|| find(self.values)).unwrap_or(0.0)
    }
}

fn sliders() -> impl Iterator<Item = (Param, Side)> {
    let params = Param::ALL.iter();
    let params = params.filter(|p| Region::EXPRESSION.contains(&p.region()));
    params.flat_map(|&param| Side::BOTH.map(|side| (param, side)))
}

impl Character {
    /// Replaces the expression. `strength` goes from 0 to 1.
    pub fn express(&mut self, expression: &Expression, strength: f32) {
        for (param, side) in sliders() {
            self.set_side(param, side, expression.value(param, side) * strength);
        }
    }

    /// Back to a neutral face.
    pub fn relax(&mut self) {
        for region in Region::EXPRESSION {
            self.reset_region(*region);
        }
    }

    pub fn is_relaxed(&self) -> bool {
        Region::EXPRESSION
            .iter()
            .all(|r| self.is_region_default(*r))
    }

    /// The ready-made expression that the sliders show, and how strongly.
    pub fn expression(&self) -> Option<(&'static Expression, f32)> {
        EXPRESSIONS.iter().find_map(|expression| {
            let (param, most) = expression
                .values
                .iter()
                .copied()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
            let strength = self.get(param, Right) / most;
            let fits = |(param, side)| {
                (self.get(param, side) - expression.value(param, side) * strength).abs() < 1e-3
            };
            (strength > 0.0 && sliders().all(fits)).then_some((expression, strength.min(1.0)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_are_recognised_at_any_strength() {
        for expression in EXPRESSIONS {
            for strength in [0.1, 0.5, 1.0] {
                let mut character = Character::default();
                character.set(Param::NoseWidth, 0.4);
                character.express(expression, strength);
                let (found, amount) = character.expression().unwrap();
                assert_eq!(found, expression);
                assert!((amount - strength).abs() < 1e-3);
                character.set(Param::Pout, 0.9);
                assert!(character.expression().is_none() && !character.is_relaxed());
                character.relax();
                assert!(character.expression().is_none() && character.is_relaxed());
                assert_eq!(character.get(Param::NoseWidth, Left), 0.4);
            }
        }
    }

    #[test]
    fn values_stay_in_range_and_names_are_unique() {
        let mut names: Vec<String> = EXPRESSIONS.iter().map(|e| e.id.into()).collect();
        for expression in EXPRESSIONS {
            for &(param, value) in expression.values.iter().chain(expression.left) {
                assert!(Region::EXPRESSION.contains(&param.region()));
                assert!((param.lowest()..=1.0).contains(&value), "{param:?}");
            }
            for (param, _) in expression.left {
                assert!(param.has_sides(), "{param:?}");
            }
        }
        for movement in MOVEMENTS {
            let sides = if movement.is_paired() {
                &Side::BOTH[..]
            } else {
                &[Left]
            };
            names.extend(sides.iter().map(|&side| movement.name(side)));
        }
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
        // Every slider does something.
        assert!(sliders().all(|(param, _)| MOVEMENTS.iter().any(|m| m.param == param)));
    }
}
