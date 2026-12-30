//! Sliders and their values.
//!
//! Every value lies between −1 and 1. For sliders with a neutral centre, 0
//! means unchanged; gender and age blend between two ends.
//!
//! Paired body parts (arms, legs, eyes, cheeks, ears) have a value per side.
//! For all other sliders both values are always equal.

use crate::{Garment, Language, Look, Outfit};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    General,
    Shoulders,
    Chest,
    Waist,
    Hips,
    Arms,
    Legs,
    Head,
    Forehead,
    Eyes,
    Nose,
    Cheeks,
    Mouth,
    Chin,
    Ears,
    Neck,
    /// Expressions of the upper and the lower half of the face.
    Gaze,
    Lips,
    Motion,
}

impl Region {
    pub const BODY: &'static [Self] = &[
        Self::General,
        Self::Shoulders,
        Self::Chest,
        Self::Waist,
        Self::Hips,
        Self::Arms,
        Self::Legs,
    ];
    pub const FACE: &'static [Self] = &[
        Self::Head,
        Self::Forehead,
        Self::Eyes,
        Self::Nose,
        Self::Cheeks,
        Self::Mouth,
        Self::Chin,
        Self::Ears,
        Self::Neck,
    ];
    pub const EXPRESSION: &'static [Self] = &[Self::Gaze, Self::Lips];
    pub const MOTION: &'static [Self] = &[Self::Motion];

    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::General => ("General", "Grundform"),
            Self::Shoulders => ("Shoulders", "Schultern"),
            Self::Chest => ("Chest", "Brust"),
            Self::Waist => ("Waist", "Taille"),
            Self::Hips => ("Hips", "Hüfte"),
            Self::Arms => ("Arms", "Arme"),
            Self::Legs => ("Legs", "Beine"),
            Self::Head => ("Head", "Kopf"),
            Self::Forehead => ("Forehead and brows", "Stirn und Brauen"),
            Self::Eyes => ("Eyes", "Augen"),
            Self::Nose => ("Nose", "Nase"),
            Self::Cheeks => ("Cheeks", "Wangen"),
            Self::Mouth => ("Mouth", "Mund"),
            Self::Chin => ("Chin and jaw", "Kinn und Kiefer"),
            Self::Ears => ("Ears", "Ohren"),
            Self::Neck => ("Neck", "Hals"),
            Self::Gaze => ("Eyes and brows", "Augen und Brauen"),
            Self::Lips => ("Mouth and nose", "Mund und Nase"),
            Self::Motion => ("Style", "Stil"),
        };
        language.pick(english, german)
    }
}

/// Side from the figure's point of view; left is at +X.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];
}

macro_rules! params {
    ($($param:ident, $region:ident, $english:literal, $german:literal, $default:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Param { $($param),* }

        impl Param {
            pub const ALL: &'static [Self] = &[$(Self::$param),*];

            pub fn region(self) -> Region {
                match self { $(Self::$param => Region::$region),* }
            }

            /// Name in saved files. Renaming one changes the file format and
            /// needs a new version in `file`.
            pub fn id(self) -> &'static str {
                match self { $(Self::$param => stringify!($param)),* }
            }

            /// Label in the user interface.
            pub fn label(self, language: Language) -> &'static str {
                match self { $(Self::$param => language.pick($english, $german)),* }
            }

            pub fn default_value(self) -> f32 {
                match self { $(Self::$param => $default),* }
            }
        }
    };
}

params! {
    Gender,          General,   "Gender",            "Geschlecht",        0.0;
    Age,             General,   "Age",               "Alter",             -1.0;
    Height,          General,   "Height",            "Größe",             0.0;
    Weight,          General,   "Weight",            "Gewicht",           0.0;
    Muscle,          General,   "Muscles",           "Muskeln",           0.0;
    Proportions,     General,   "Proportions",       "Proportionen",      0.0;
    ShoulderWidth,   Shoulders, "Width",             "Breite",            0.0;
    ShoulderMuscle,  Shoulders, "Muscles",           "Muskeln",           0.0;
    ChestWidth,      Chest,     "Width",             "Breite",            0.0;
    ChestDepth,      Chest,     "Depth",             "Tiefe",             0.0;
    ChestMuscle,     Chest,     "Pectorals",         "Brustmuskeln",      0.0;
    BreastSize,      Chest,     "Breasts",           "Busen",             0.0;
    VShape,          Chest,     "V shape",           "V-Form",            0.0;
    WaistSize,       Waist,     "Girth",             "Umfang",            0.0;
    WaistHeight,     Waist,     "Height",            "Höhe",              0.0;
    BellyTone,       Waist,     "Abs",               "Bauchmuskeln",      0.0;
    HipWidth,        Hips,      "Width",             "Breite",            0.0;
    HipDepth,        Hips,      "Depth",             "Tiefe",             0.0;
    Buttocks,        Hips,      "Buttocks",          "Gesäß",             0.0;
    ArmLength,       Arms,      "Length",            "Länge",             0.0;
    ArmFat,          Arms,      "Girth",             "Umfang",            0.0;
    ArmMuscle,       Arms,      "Muscles",           "Muskeln",           0.0;
    HandSize,        Arms,      "Hands",             "Hände",             0.0;
    LegLength,       Legs,      "Length",            "Länge",             0.0;
    ThighFat,        Legs,      "Thighs",            "Oberschenkel",      0.0;
    CalfFat,         Legs,      "Calves",            "Waden",             0.0;
    LegMuscle,       Legs,      "Muscles",           "Muskeln",           0.0;
    FootSize,        Legs,      "Feet",              "Füße",              0.0;
    HeadWidth,       Head,      "Width",             "Breite",            0.0;
    HeadHeight,      Head,      "Height",            "Höhe",              0.0;
    HeadDepth,       Head,      "Depth",             "Tiefe",             0.0;
    FaceFat,         Head,      "Fullness",          "Fülle",             0.0;
    FaceSquare,      Head,      "Round – square",    "Rund – Eckig",      0.0;
    FaceTaper,       Head,      "Taper",             "Verjüngung",        0.0;
    ForeheadHeight,  Forehead,  "Height",            "Stirnhöhe",         0.0;
    ForeheadSlope,   Forehead,  "Bulge",             "Stirnwölbung",      0.0;
    Temples,         Forehead,  "Temples",           "Schläfen",          0.0;
    BrowHeight,      Forehead,  "Brow height",       "Brauenhöhe",        0.0;
    BrowDepth,       Forehead,  "Brow ridge",        "Brauenwulst",       0.0;
    BrowAngle,       Forehead,  "Brow angle",        "Brauenneigung",     0.0;
    EyeSize,         Eyes,      "Size",              "Größe",             0.0;
    EyeSpacing,      Eyes,      "Spacing",           "Abstand",           0.0;
    EyeHeight,       Eyes,      "Position",          "Position",          0.0;
    EyeOpening,      Eyes,      "Opening",           "Öffnung",           0.0;
    EyeOuterCorner,  Eyes,      "Outer corner",      "Außenwinkel",       0.0;
    EyeInnerCorner,  Eyes,      "Inner corner",      "Innenwinkel",       0.0;
    EyeFold,         Eyes,      "Lid crease",        "Lidfalte",          0.0;
    EyeEpicanthus,   Eyes,      "Inner fold",        "Innere Lidfalte",   0.0;
    EyeBags,         Eyes,      "Eye bags",          "Tränensäcke",       0.0;
    NoseWidth,       Nose,      "Width",             "Breite",            0.0;
    NoseLength,      Nose,      "Length",            "Länge",             0.0;
    NoseDepth,       Nose,      "Projection",        "Vorsprung",         0.0;
    NoseHeight,      Nose,      "Position",          "Position",          0.0;
    NoseBridge,      Nose,      "Bridge width",      "Rückenbreite",      0.0;
    NoseHump,        Nose,      "Hump",              "Höcker",            0.0;
    NoseCurve,       Nose,      "Curve",             "Krümmung",          0.0;
    NoseTipHeight,   Nose,      "Tip height",        "Spitze: Höhe",      0.0;
    NoseTipWidth,    Nose,      "Tip width",         "Spitze: Breite",    0.0;
    Nostrils,        Nose,      "Nostrils",          "Nasenflügel",       0.0;
    CheekBones,      Cheeks,    "Cheekbones",        "Wangenknochen",     0.0;
    CheekHeight,     Cheeks,    "Height",            "Höhe",              0.0;
    CheekVolume,     Cheeks,    "Outer fullness",    "Fülle außen",       0.0;
    CheekInner,      Cheeks,    "Inner fullness",    "Fülle innen",       0.0;
    MouthWidth,      Mouth,     "Width",             "Breite",            0.0;
    MouthHeight,     Mouth,     "Position",          "Position",          0.0;
    MouthDepth,      Mouth,     "Projection",        "Vorsprung",         0.0;
    MouthCorners,    Mouth,     "Corners",           "Mundwinkel",        0.0;
    UpperLip,        Mouth,     "Upper lip",         "Oberlippe",         0.0;
    LowerLip,        Mouth,     "Lower lip",         "Unterlippe",        0.0;
    CupidsBow,       Mouth,     "Cupid's bow",       "Amorbogen",         0.0;
    ChinWidth,       Chin,      "Chin width",        "Kinnbreite",        0.0;
    ChinHeight,      Chin,      "Chin height",       "Kinnhöhe",          0.0;
    ChinProminence,  Chin,      "Chin projection",   "Kinnvorsprung",     0.0;
    ChinCleft,       Chin,      "Chin cleft",        "Kinngrübchen",      0.0;
    JawPosition,     Chin,      "Lower jaw",         "Unterkiefer",       0.0;
    JawAngle,        Chin,      "Jaw angle",         "Kieferwinkel",      0.0;
    EarSize,         Ears,      "Size",              "Größe",             0.0;
    EarHeight,       Ears,      "Position",          "Position",          0.0;
    EarWing,         Ears,      "Protrusion",        "Abstehend",         0.0;
    EarRotation,     Ears,      "Rotation",          "Drehung",           0.0;
    EarLobes,        Ears,      "Lobes",             "Ohrläppchen",       0.0;
    EarPointed,      Ears,      "Round – pointed",   "Rund – Spitz",      0.0;
    NeckLength,      Neck,      "Length",            "Länge",             0.0;
    NeckSize,        Neck,      "Girth",             "Umfang",            0.0;
    DoubleChin,      Neck,      "Double chin",       "Doppelkinn",        0.0;
    MotionPace,      Motion,    "Pace",              "Tempo",             0.0;
    StepLength,      Motion,    "Step length",       "Schrittlänge",      0.0;
    ArmSwing,        Motion,    "Arm swing",         "Armschwung",        0.0;
    ArmSpread,       Motion,    "Arm spread",        "Armabstand",        0.0;
    Posture,         Motion,    "Posture",           "Haltung",           0.0;
    Bounce,          Motion,    "Bounce",            "Federung",          0.0;
    HipSway,         Motion,    "Hip sway",          "Hüftschwung",       0.0;
    Eyelids,         Gaze,      "Closed – wide",     "Zu – Aufgerissen",               0.0;
    Squint,          Gaze,      "Squint",            "Zukneifen",         0.0;
    BrowsRaise,      Gaze,      "Lowered – raised",  "Gesenkt – Gehoben",             0.0;
    BrowsInner,      Gaze,      "Inner brows up",    "Brauen innen hoch", 0.0;
    BrowsOuter,      Gaze,      "Outer brows up",    "Brauen außen hoch", 0.0;
    MouthOpen,       Lips,      "Open mouth",        "Mund öffnen",       0.0;
    Smile,           Lips,      "Sad – smiling",     "Traurig – Lächelnd",           0.0;
    MouthStretch,    Lips,      "Pursed – wide",     "Spitz – Breit",          0.0;
    LipsPart,        Lips,      "Pressed – parted",  "Gepresst – Offen",              0.0;
    MouthRound,     Lips,      "Round mouth",       "Runder Mund",                 0.0;
    UpperLipRaise,   Lips,      "Upper teeth",       "Obere Zähne",           0.0;
    LowerLipDrop,    Lips,      "Lower teeth",       "Untere Zähne",       0.0;
    Pout,            Lips,      "Pout",              "Schmollen",         0.0;
    LipsRaise,       Lips,      "Whine",             "Jammern",               0.0;
    NoseWrinkle,     Lips,      "Wrinkle nose",      "Nase rümpfen",      0.0;
    NeckTension,     Lips,      "Tense neck",        "Hals anspannen",    0.0;
}

/// All slider values of a figure, its colours and what it wears.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    /// Left and right value for each slider.
    values: [[f32; 2]; Param::ALL.len()],
    pub outfit: Outfit,
    pub look: Look,
}

impl Character {
    /// Everybody who has to be named when the figure is published (CC BY).
    pub fn credits(&self) -> Vec<String> {
        let eyes = self.look.eyes.credit();
        eyes.into_iter()
            .chain(self.outfit.worn().filter_map(Garment::credit))
            .collect()
    }
}

impl Default for Character {
    fn default() -> Self {
        let mut values = [[0.0; 2]; Param::ALL.len()];
        for &param in Param::ALL {
            values[param as usize] = [param.default_value(); 2];
        }
        Self {
            values,
            outfit: Outfit::default(),
            look: Look::default(),
        }
    }
}

impl Character {
    pub fn get(&self, param: Param, side: Side) -> f32 {
        self.values[param as usize][side as usize]
    }

    /// Sets the value for both sides.
    pub fn set(&mut self, param: Param, value: f32) {
        self.values[param as usize] = [sanitize(param, value); 2];
    }

    /// Sets one side only. Sliders without sides change as a whole.
    pub fn set_side(&mut self, param: Param, side: Side, value: f32) {
        if param.has_sides() {
            self.values[param as usize][side as usize] = sanitize(param, value);
        } else {
            self.set(param, value);
        }
    }

    /// Copies the values of one side to the other.
    pub fn mirror_from(&mut self, side: Side) {
        for values in &mut self.values {
            *values = [values[side as usize]; 2];
        }
    }

    /// Whether both sides of the figure are the same, not counting its expression.
    pub fn is_symmetric(&self) -> bool {
        let shape = |param: &&Param| !Region::EXPRESSION.contains(&param.region());
        let mut params = Param::ALL.iter().filter(shape);
        params.all(|&param| self.get(param, Side::Left) == self.get(param, Side::Right))
    }

    pub fn reset_region(&mut self, region: Region) {
        for &param in Param::ALL {
            if param.region() == region {
                self.set(param, param.default_value());
            }
        }
    }

    pub fn is_region_default(&self, region: Region) -> bool {
        Param::ALL
            .iter()
            .filter(|p| p.region() == region)
            .all(|&p| self.values[p as usize] == [p.default_value(); 2])
    }
}

/// Clamps to the range of the slider; invalid numbers become the default value.
fn sanitize(param: Param, value: f32) -> f32 {
    if value.is_nan() {
        param.default_value()
    } else {
        value.clamp(param.lowest(), 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_stay_in_range() {
        let mut c = Character::default();
        c.set(Param::Weight, 7.0);
        assert_eq!(c.get(Param::Weight, Side::Left), 1.0);
        c.set(Param::Age, f32::NAN);
        assert_eq!(c.get(Param::Age, Side::Left), -1.0);
    }

    #[test]
    fn sides_are_independent_only_where_the_body_has_pairs() {
        let mut c = Character::default();
        c.set_side(Param::EarSize, Side::Left, 0.5);
        c.set_side(Param::NoseWidth, Side::Left, 0.5);
        assert_eq!(c.get(Param::EarSize, Side::Right), 0.0);
        assert_eq!(c.get(Param::NoseWidth, Side::Right), 0.5);
        assert!(!c.is_symmetric());
        c.mirror_from(Side::Left);
        assert_eq!(c.get(Param::EarSize, Side::Right), 0.5);
        assert!(c.is_symmetric());
    }

    #[test]
    fn every_slider_is_reachable() {
        for &param in Param::ALL {
            let region = param.region();
            let places = [
                Region::BODY,
                Region::FACE,
                Region::EXPRESSION,
                Region::MOTION,
            ]
            .concat();
            assert_eq!(
                places.iter().filter(|r| **r == region).count(),
                1,
                "{param:?}"
            );
        }
    }

    #[test]
    fn reset_only_touches_its_region() {
        let mut c = Character::default();
        c.set(Param::ArmLength, 0.5);
        c.set(Param::LegLength, 0.5);
        assert!(!c.is_region_default(Region::Arms));
        c.reset_region(Region::Arms);
        assert!(c.is_region_default(Region::Arms));
        assert_eq!(c.get(Param::LegLength, Side::Left), 0.5);
    }
}
