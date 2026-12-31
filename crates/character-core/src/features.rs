//! Ready-made shapes for single features of the face.
//!
//! A shape sets the sliders of its feature and leaves all others alone, so that
//! shapes can be combined and refined afterwards.

use crate::{Character, Language, Param, Region, Side};
use Param::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Face,
    Forehead,
    Nose,
    Lips,
    Chin,
    Ears,
}

impl Feature {
    pub const ALL: [Self; 6] = [
        Self::Face,
        Self::Forehead,
        Self::Nose,
        Self::Lips,
        Self::Chin,
        Self::Ears,
    ];

    /// The feature chosen in this section of the sliders.
    pub fn of(region: Region) -> Option<Self> {
        Some(match region {
            Region::Head => Self::Face,
            Region::Forehead => Self::Forehead,
            Region::Nose => Self::Nose,
            Region::Mouth => Self::Lips,
            Region::Chin => Self::Chin,
            Region::Ears => Self::Ears,
            _ => return None,
        })
    }

    /// Name for AI agents.
    pub fn id(self) -> &'static str {
        match self {
            Self::Face => "Face",
            Self::Forehead => "Forehead",
            Self::Nose => "Nose",
            Self::Lips => "Lips",
            Self::Chin => "Chin",
            Self::Ears => "Ears",
        }
    }

    /// Sliders that belong to the shape. Where a feature sits is not part of it.
    fn params(self) -> &'static [Param] {
        match self {
            Self::Face => &[
                HeadWidth,
                HeadHeight,
                FaceFat,
                FaceSquare,
                FaceTaper,
                CheekBones,
                CheekVolume,
                CheekInner,
                JawAngle,
            ],
            Self::Forehead => &[ForeheadHeight, ForeheadSlope, Temples, BrowDepth],
            Self::Nose => &[
                NoseWidth,
                NoseLength,
                NoseDepth,
                NoseBridge,
                NoseHump,
                NoseCurve,
                NoseTipHeight,
                NoseTipWidth,
                Nostrils,
            ],
            Self::Lips => &[
                MouthWidth,
                MouthDepth,
                MouthCorners,
                UpperLip,
                LowerLip,
                CupidsBow,
            ],
            Self::Chin => &[
                ChinWidth,
                ChinHeight,
                ChinProminence,
                ChinCleft,
                JawPosition,
            ],
            Self::Ears => &[EarSize, EarWing, EarRotation, EarLobes, EarPointed],
        }
    }

    pub fn shapes(self) -> impl Iterator<Item = &'static Shape> {
        SHAPES.iter().filter(move |shape| shape.feature == self)
    }
}

pub struct Shape {
    pub feature: Feature,
    /// Name for AI agents.
    pub id: &'static str,
    english: &'static str,
    german: &'static str,
    /// Sliders of the feature that are not in the middle.
    values: &'static [(Param, f32)],
    /// JPEG of the shape on a neutral grey head.
    pub picture: &'static [u8],
}

impl Shape {
    pub fn label(&self, language: Language) -> &'static str {
        language.pick(self.english, self.german)
    }

    /// Gives both sides of the face this shape.
    pub fn apply(&self, character: &mut Character) {
        for &param in self.feature.params() {
            character.set(param, self.value(param));
        }
    }

    /// Whether the figure has exactly this shape.
    pub fn is_on(&self, character: &Character) -> bool {
        self.feature.params().iter().all(|&param| {
            Side::BOTH
                .iter()
                .all(|&side| character.get(param, side) == self.value(param))
        })
    }

    fn value(&self, param: Param) -> f32 {
        let own = self.values.iter().find(|(own, _)| *own == param);
        own.map_or(0.0, |&(_, value)| value)
    }
}

macro_rules! shapes {
    ($($feature:ident $id:ident $english:literal $german:literal
        [$($param:ident $value:literal),*];)*) => {
        pub static SHAPES: &[Shape] = &[$(Shape {
            feature: Feature::$feature,
            id: stringify!($id),
            english: $english,
            german: $german,
            values: &[$((Param::$param, $value)),*],
            picture: include_bytes!(concat!(
                "../../../assets/shapes/", stringify!($feature), "-", stringify!($id), ".jpg"
            )),
        }),*];
    };
}

shapes! {
    Face Neutral "Neutral" "Neutral" [];
    Face Oval "Oval" "Oval" [HeadHeight 0.3, FaceSquare -0.3, FaceTaper 0.3, JawAngle -0.4];
    Face Round "Round" "Rund"
        [HeadWidth 0.35, HeadHeight -0.4, FaceFat 0.4, FaceSquare -0.9, CheekVolume 0.4, JawAngle -0.4];
    Face Square "Square" "Eckig" [FaceSquare 0.6, JawAngle 0.8];
    Face Long "Long" "Länglich" [HeadWidth -0.4, HeadHeight 0.6, CheekVolume -0.2];
    Face Heart "Heart" "Herz" [FaceTaper 0.9, CheekBones 0.4, JawAngle -0.5];
    Face Diamond "Diamond" "Raute"
        [FaceFat -0.4, FaceTaper 0.3, CheekBones 1.0, CheekVolume -0.3, CheekInner -0.4, JawAngle -0.6];
    Face Pear "Pear" "Birne" [FaceFat 0.4, FaceTaper -0.5, CheekVolume 0.3, JawAngle 0.3];

    Forehead Neutral "Neutral" "Neutral" [];
    Forehead High "High" "Hoch" [ForeheadHeight 0.55];
    Forehead Low "Low" "Niedrig" [ForeheadHeight -0.9];
    Forehead Domed "Domed" "Gewölbt" [ForeheadHeight 0.1, ForeheadSlope 0.6, BrowDepth -0.1];
    Forehead Sloping "Sloping" "Fliehend" [ForeheadSlope -0.9, BrowDepth 0.3];
    Forehead Broad "Broad" "Breit" [ForeheadHeight 0.25, ForeheadSlope 0.25, Temples 1.0];
    Forehead Narrow "Narrow" "Schmal" [ForeheadHeight -0.2, Temples -0.8];
    Forehead StrongBrow "Strong brow" "Brauenwulst" [ForeheadSlope -0.3, BrowDepth 1.0];

    Nose Neutral "Neutral" "Neutral" [];
    Nose Straight "Straight" "Gerade"
        [NoseWidth -0.2, NoseDepth 0.2, NoseBridge -0.2, NoseHump 0.3, NoseTipWidth -0.3];
    Nose Snub "Snub" "Stupsnase"
        [NoseLength -0.4, NoseHump -0.4, NoseCurve -0.7, NoseTipHeight 0.8, NoseTipWidth -0.1];
    Nose Button "Button" "Knopfnase"
        [NoseLength -0.6, NoseDepth -0.3, NoseHump -0.4, NoseTipHeight 0.4, NoseTipWidth 0.8];
    Nose Roman "Roman" "Höcker" [NoseDepth 0.3, NoseHump 0.9, NoseCurve 0.4];
    Nose Hooked "Hooked" "Adlernase"
        [NoseLength 0.2, NoseDepth 0.3, NoseHump 0.6, NoseCurve 0.7, NoseTipHeight -0.4];
    Nose Broad "Broad" "Breit"
        [NoseWidth 0.6, NoseDepth -0.2, NoseBridge 0.5, NoseTipWidth 0.6, Nostrils 0.7];
    Nose Narrow "Narrow" "Schmal"
        [NoseWidth -0.7, NoseLength 0.2, NoseBridge -0.6, NoseTipWidth -0.6, Nostrils -0.6];

    Lips Neutral "Neutral" "Neutral" [];
    Lips Full "Full" "Voll" [MouthDepth 0.2, UpperLip 0.9, LowerLip 0.9];
    Lips Thin "Thin" "Schmal" [UpperLip -1.0, LowerLip -1.0];
    Lips Heart "Heart" "Herz" [MouthWidth -0.4, UpperLip 0.5, LowerLip 0.4, CupidsBow 1.0];
    Lips Wide "Wide" "Breit" [MouthWidth 0.8, MouthCorners 0.2];
    Lips Small "Small" "Klein" [MouthWidth -0.9, UpperLip 0.2, LowerLip 0.2];
    Lips FullUpper "Full upper" "Oberlippe" [UpperLip 1.0, LowerLip -0.4, CupidsBow -0.3];
    Lips FullLower "Full lower" "Unterlippe" [UpperLip -0.5, LowerLip 1.0];

    Chin Neutral "Neutral" "Neutral" [];
    Chin Pointed "Pointed" "Spitz" [ChinWidth -1.0, ChinHeight 0.2, ChinProminence 0.2];
    Chin Broad "Broad" "Breit" [ChinWidth 1.0];
    Chin Long "Long" "Lang" [ChinHeight 1.0];
    Chin Short "Short" "Kurz" [ChinHeight -1.0];
    Chin Strong "Strong" "Markant" [ChinWidth 0.4, ChinHeight 0.2, ChinProminence 0.6, JawPosition 0.3];
    Chin Receding "Receding" "Fliehend" [ChinWidth -0.2, ChinProminence -0.9, JawPosition -0.5];
    Chin Cleft "Cleft" "Grübchen" [ChinWidth 0.3, ChinProminence 0.2, ChinCleft 1.0];

    Ears Neutral "Neutral" "Neutral" [];
    Ears Small "Small" "Klein" [EarSize -0.8];
    Ears Large "Large" "Groß" [EarSize 0.8];
    Ears Protruding "Protruding" "Abstehend" [EarSize 0.1, EarWing 1.0];
    Ears Flat "Close-set" "Anliegend" [EarWing -1.0];
    Ears Round "Round" "Rund" [EarSize -0.1, EarLobes -0.2, EarPointed -0.8];
    Ears LongLobes "Long lobes" "Ohrläppchen" [EarSize 0.1, EarLobes 0.6];
    Ears Pointed "Pointed" "Spitz" [EarSize 0.2, EarRotation 0.3, EarLobes -0.3, EarPointed 1.0];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_change_only_their_feature_and_are_recognised() {
        let mut before = Character::default();
        for &param in Param::ALL {
            before.set(param, 0.37);
        }
        for shape in SHAPES {
            let mut after = before.clone();
            shape.apply(&mut after);
            for &param in Param::ALL {
                if !shape.feature.params().contains(&param) {
                    assert_eq!(after.get(param, Side::Left), before.get(param, Side::Left));
                }
            }
            let on: Vec<_> = shape
                .feature
                .shapes()
                .filter(|other| other.is_on(&after))
                .map(|other| other.id)
                .collect();
            assert_eq!(on, [shape.id]);
            after.set_side(EarWing, Side::Left, 0.11);
            assert_eq!(shape.is_on(&after), shape.feature != Feature::Ears);
        }
    }

    #[test]
    fn shapes_use_sliders_of_their_feature_within_range() {
        for shape in SHAPES {
            for (param, value) in shape.values {
                assert!(shape.feature.params().contains(param), "{}", shape.id);
                assert!((-1.0..=1.0).contains(value) && *value != 0.0);
            }
        }
    }

    #[test]
    fn features_do_not_share_sliders() {
        for (i, feature) in Feature::ALL.iter().enumerate() {
            for other in &Feature::ALL[i + 1..] {
                for param in feature.params() {
                    assert!(!other.params().contains(param), "{param:?}");
                }
            }
        }
    }

    #[test]
    fn names_are_unique_and_pictures_readable() {
        for feature in Feature::ALL {
            let shapes: Vec<_> = feature.shapes().collect();
            assert_eq!(shapes.len(), 8);
            for (i, shape) in shapes.iter().enumerate() {
                let picture = image::load_from_memory(shape.picture).unwrap();
                assert_eq!((picture.width(), picture.height()), (144, 144));
                for other in &shapes[i + 1..] {
                    assert_ne!(shape.id, other.id);
                    assert_ne!(shape.picture, other.picture);
                    for language in Language::ALL {
                        assert_ne!(shape.label(language), other.label(language));
                    }
                }
            }
        }
    }
}
