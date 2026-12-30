//! Hair, clothes and shoes that a figure wears, and their colours. Eyebrows and
//! eyelashes work the same way.

use crate::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Hair,
    Top,
    Bottom,
    Shoes,
    Brows,
    Lashes,
}

impl Slot {
    pub const ALL: [Self; 6] = [
        Self::Hair,
        Self::Top,
        Self::Bottom,
        Self::Shoes,
        Self::Brows,
        Self::Lashes,
    ];
    /// What can be taken off.
    pub const CLOTHES: [Self; 4] = [Self::Hair, Self::Top, Self::Bottom, Self::Shoes];
    /// What belongs to the look of the face.
    pub const FACE: [Self; 2] = [Self::Brows, Self::Lashes];

    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::Hair => ("Hair", "Haare"),
            Self::Top => ("Top", "Oberteil"),
            Self::Bottom => ("Bottom", "Unterteil"),
            Self::Shoes => ("Shoes", "Schuhe"),
            Self::Brows => ("Eyebrows", "Augenbrauen"),
            Self::Lashes => ("Eyelashes", "Wimpern"),
        };
        language.pick(english, german)
    }

    /// Name in files.
    pub fn id(self) -> &'static str {
        match self {
            Self::Hair => "Hair",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Shoes => "Shoes",
            Self::Brows => "Brows",
            Self::Lashes => "Lashes",
        }
    }

    fn default_color(self) -> [u8; 3] {
        match self {
            Self::Hair => [92, 62, 42],
            Self::Top => [84, 128, 172],
            Self::Bottom => [66, 82, 116],
            Self::Shoes => [96, 80, 70],
            Self::Brows => [70, 48, 34],
            Self::Lashes => [28, 22, 20],
        }
    }
}

macro_rules! garments {
    ($($name:ident, $slot:ident, $english:literal, $german:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Garment { $($name),* }

        impl Garment {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            /// All that belong in a slot.
            pub fn of(slot: Slot) -> impl Iterator<Item = Self> {
                Self::ALL.iter().copied().filter(move |garment| garment.slot() == slot)
            }

            pub fn slot(self) -> Slot {
                match self { $(Self::$name => Slot::$slot),* }
            }

            pub fn label(self, language: Language) -> &'static str {
                match self { $(Self::$name => language.pick($english, $german)),* }
            }

            /// Name in files.
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),* }
            }

            /// Grey PNG that is multiplied by the chosen colour. Hair also has
            /// transparency.
            pub fn texture(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!(
                        "../../../assets/garments/", stringify!($name), ".png"
                    ))),*
                }
            }
        }
    };
}

garments! {
    ShortHair,    Hair,   "Short",          "Kurz";
    Tousled,      Hair,   "Tousled",        "Verwuschelt";
    Pixie,        Hair,   "Pixie",          "Pixie";
    SidePart,     Hair,   "Side part",      "Scheitel";
    Afro,         Hair,   "Afro",           "Afro";
    Bob,          Hair,   "Bob",            "Bob";
    LongBob,      Hair,   "Full bob",       "Voller Bob";
    Ponytail,     Hair,   "Ponytail",       "Zopf";
    Braid,        Hair,   "Braid",          "Geflochten";
    LongHair,     Hair,   "Long",           "Lang";
    TShirt,       Top,    "T-shirt",        "T-Shirt";
    FittedTShirt, Top,    "Fitted T-shirt", "Enges T-Shirt";
    CropTop,      Top,    "Crop top",       "Bauchfrei";
    LongSleeve,   Top,    "Long sleeve",    "Langarm";
    Shirt,        Top,    "Shirt",          "Hemd";
    Blouse,       Top,    "Blouse",         "Bluse";
    Jacket,       Top,    "Jacket",         "Jacke";
    SuitJacket,   Top,    "Suit jacket",    "Sakko";
    Jeans,        Bottom, "Jeans",          "Jeans";
    SkinnyJeans,  Bottom, "Skinny jeans",   "Enge Jeans";
    Leggings,     Bottom, "Leggings",       "Leggings";
    SuitTrousers, Bottom, "Suit trousers",  "Anzughose";
    Shorts,       Bottom, "Shorts",         "Shorts";
    Skirt,        Bottom, "Skirt",          "Rock";
    Sneakers,     Shoes,  "Sneakers",       "Sneaker";
    LeatherShoes, Shoes,  "Leather shoes",  "Lederschuhe";
    CasualShoes,  Shoes,  "Casual shoes",   "Freizeitschuhe";
    NaturalBrows,      Brows,  "Natural",       "Natürlich";
    StrongBrows,       Brows,  "Strong",        "Kräftig";
    AngledBrows,       Brows,  "Angled",        "Geschwungen";
    StraightBrows,     Brows,  "Straight",      "Gerade";
    FlatBrows,         Brows,  "Flat",          "Flach";
    ThinArchedBrows,   Brows,  "Thin, arched",  "Dünn, gebogen";
    ThinStraightBrows, Brows,  "Thin, straight", "Dünn, gerade";
    SoftBrows,         Brows,  "Soft",          "Weich";
    BushyBrows,        Brows,  "Bushy",         "Buschig";
    CurvedBrows,       Brows,  "Curved",        "Bogenförmig";
    LightBrows,        Brows,  "Light",         "Zart";
    ThickBrows,        Brows,  "Thick",         "Dicht";
    LightLashes,       Lashes, "Light",         "Zart";
    FullLashes,        Lashes, "Full",          "Voll";
    DramaticLashes,    Lashes, "Dramatic",      "Auffällig";
}

/// What a figure wears. Colours stay when a garment is changed or taken off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outfit {
    garments: [Option<Garment>; Slot::ALL.len()],
    /// sRGB for each slot.
    colors: [[u8; 3]; Slot::ALL.len()],
}

impl Default for Outfit {
    /// Eyebrows and eyelashes, but no clothes.
    fn default() -> Self {
        let mut outfit = Self {
            garments: [None; Slot::ALL.len()],
            colors: Slot::ALL.map(Slot::default_color),
        };
        outfit.wear(Garment::NaturalBrows);
        outfit.wear(Garment::LightLashes);
        outfit
    }
}

impl Outfit {
    pub fn get(&self, slot: Slot) -> Option<Garment> {
        self.garments[slot as usize]
    }

    pub fn wear(&mut self, garment: Garment) {
        self.garments[garment.slot() as usize] = Some(garment);
    }

    pub fn take_off(&mut self, slot: Slot) {
        self.garments[slot as usize] = None;
    }

    pub fn color(&self, slot: Slot) -> [u8; 3] {
        self.colors[slot as usize]
    }

    pub fn set_color(&mut self, slot: Slot, color: [u8; 3]) {
        self.colors[slot as usize] = color;
    }

    /// Without hair, clothes and shoes.
    pub fn undressed(mut self) -> Self {
        for slot in Slot::CLOTHES {
            self.take_off(slot);
        }
        self
    }

    /// Everything that is on.
    pub fn worn(&self) -> impl Iterator<Item = Garment> {
        self.garments.into_iter().flatten()
    }

    /// Whether there are hair, clothes or shoes.
    pub fn is_dressed(&self) -> bool {
        Slot::CLOTHES
            .into_iter()
            .any(|slot| self.get(slot).is_some())
    }
}
