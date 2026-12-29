//! Ready-made figures as a starting point.

use crate::{Character, Language, Param};
use Param::*;

pub struct Preset {
    english: &'static str,
    german: &'static str,
    /// Differences from the neutral figure.
    values: &'static [(Param, f32)],
}

impl Preset {
    pub fn name(&self, language: Language) -> &'static str {
        language.pick(self.english, self.german)
    }

    pub fn character(&self) -> Character {
        let mut character = Character::default();
        for &(param, value) in self.values {
            character.set(param, value);
        }
        character
    }
}

pub const PRESETS: &[Preset] = &[
    Preset {
        english: "Woman",
        german: "Frau",
        values: &[(Gender, -1.0), (Age, -0.85)],
    },
    Preset {
        english: "Man",
        german: "Mann",
        values: &[(Gender, 1.0), (Age, -0.85)],
    },
    Preset {
        english: "Athletic woman",
        german: "Sportlerin",
        values: &[
            (Gender, -0.9),
            (Age, -0.9),
            (Height, 0.15),
            (Weight, -0.2),
            (Muscle, 0.6),
            (Proportions, 0.4),
            (BreastSize, -0.3),
            (BellyTone, 0.6),
            (LegMuscle, 0.3),
            (ShoulderMuscle, 0.3),
            (FaceFat, -0.3),
        ],
    },
    Preset {
        english: "Bodybuilder",
        german: "Kraftsportler",
        values: &[
            (Gender, 1.0),
            (Age, -0.7),
            (Height, 0.1),
            (Weight, 0.35),
            (Muscle, 1.0),
            (Proportions, 0.4),
            (VShape, 0.5),
            (ShoulderMuscle, 0.6),
            (ArmMuscle, 0.5),
            (ChestMuscle, 0.4),
            (NeckSize, 0.5),
            (JawAngle, 0.4),
            (ChinWidth, 0.4),
        ],
    },
    Preset {
        english: "Slim and tall",
        german: "Schlank und groß",
        values: &[
            (Gender, 0.3),
            (Age, -0.9),
            (Height, 0.4),
            (Weight, -0.7),
            (Muscle, -0.2),
            (LegLength, 0.3),
            (NeckLength, 0.3),
            (FaceFat, -0.4),
            (CheekBones, 0.4),
        ],
    },
    Preset {
        english: "Short and stocky",
        german: "Klein und kräftig",
        values: &[
            (Gender, 0.7),
            (Age, -0.4),
            (Height, -0.5),
            (Weight, 0.7),
            (Muscle, 0.3),
            (LegLength, -0.2),
            (NeckLength, -0.3),
            (HeadWidth, 0.3),
            (NoseWidth, 0.4),
            (DoubleChin, 0.3),
        ],
    },
    Preset {
        english: "Plump",
        german: "Mollig",
        values: &[
            (Gender, -1.0),
            (Age, -0.6),
            (Weight, 0.9),
            (Muscle, -0.3),
            (WaistSize, 0.3),
            (HipWidth, 0.3),
            (ThighFat, 0.3),
            (FaceFat, 0.5),
            (CheekVolume, 0.3),
        ],
    },
    Preset {
        english: "Elderly woman",
        german: "Seniorin",
        values: &[
            (Gender, -1.0),
            (Age, 0.6),
            (Height, -0.25),
            (Weight, 0.15),
            (Muscle, -0.4),
            (EyeBags, 0.3),
            (EarLobes, 0.3),
        ],
    },
    Preset {
        english: "Elderly man",
        german: "Senior",
        values: &[
            (Gender, 1.0),
            (Age, 0.7),
            (Height, -0.1),
            (Weight, 0.1),
            (Muscle, -0.4),
            (EyeBags, 0.4),
            (NoseLength, 0.3),
            (EarSize, 0.3),
            (EarLobes, 0.4),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_distinct_and_symmetric() {
        for (i, preset) in PRESETS.iter().enumerate() {
            let character = preset.character();
            assert!(character.is_symmetric());
            for other in &PRESETS[i + 1..] {
                for language in Language::ALL {
                    assert_ne!(preset.name(language), other.name(language));
                }
                assert_ne!(character, other.character());
            }
        }
    }
}
