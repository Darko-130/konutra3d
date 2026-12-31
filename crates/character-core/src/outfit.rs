//! Hair, clothes and shoes that a figure wears, and their colours. Eyebrows and
//! eyelashes work the same way.

use crate::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Hair,
    Beard,
    Hat,
    Glasses,
    /// Takes the place of top and bottom.
    Dress,
    Top,
    Bottom,
    Socks,
    Shoes,
    Brows,
    Lashes,
    Teeth,
}

impl Slot {
    pub const ALL: [Self; 12] = [
        Self::Hair,
        Self::Beard,
        Self::Hat,
        Self::Glasses,
        Self::Dress,
        Self::Top,
        Self::Bottom,
        Self::Socks,
        Self::Shoes,
        Self::Brows,
        Self::Lashes,
        Self::Teeth,
    ];
    /// What can be taken off.
    pub const CLOTHES: [Self; 9] = [
        Self::Hair,
        Self::Beard,
        Self::Hat,
        Self::Glasses,
        Self::Dress,
        Self::Top,
        Self::Bottom,
        Self::Socks,
        Self::Shoes,
    ];
    /// What belongs to the look of the face.
    pub const FACE: [Self; 3] = [Self::Brows, Self::Lashes, Self::Teeth];

    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::Hair => ("Hair", "Haare"),
            Self::Beard => ("Beard", "Bart"),
            Self::Hat => ("Hat", "Hut"),
            Self::Glasses => ("Glasses", "Brille"),
            Self::Dress => ("Dress", "Kleid"),
            Self::Socks => ("Socks", "Socken"),
            Self::Top => ("Top", "Oberteil"),
            Self::Bottom => ("Bottom", "Unterteil"),
            Self::Shoes => ("Shoes", "Schuhe"),
            Self::Brows => ("Eyebrows", "Augenbrauen"),
            Self::Lashes => ("Eyelashes", "Wimpern"),
            Self::Teeth => ("Teeth", "Zähne"),
        };
        language.pick(english, german)
    }

    /// Name in files.
    pub fn id(self) -> &'static str {
        match self {
            Self::Hair => "Hair",
            Self::Beard => "Beard",
            Self::Hat => "Hat",
            Self::Glasses => "Glasses",
            Self::Dress => "Dress",
            Self::Socks => "Socks",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Shoes => "Shoes",
            Self::Brows => "Brows",
            Self::Lashes => "Lashes",
            Self::Teeth => "Teeth",
        }
    }

    fn default_color(self) -> [u8; 3] {
        match self {
            Self::Hair | Self::Beard => [92, 62, 42],
            Self::Hat => [74, 72, 70],
            Self::Glasses => [44, 40, 40],
            Self::Dress => [150, 62, 84],
            Self::Socks => [226, 224, 218],
            Self::Top => [84, 128, 172],
            Self::Bottom => [66, 82, 116],
            Self::Shoes => [96, 80, 70],
            Self::Brows => [70, 48, 34],
            Self::Lashes => [28, 22, 20],
            Self::Teeth => [226, 220, 206],
        }
    }
}

/// Whom a garment is usually made for. Only sorts the lists; everybody can wear
/// everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Women,
    Men,
    Everyone,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Women, Self::Men, Self::Everyone];

    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::Women => ("Women", "Damen"),
            Self::Men => ("Men", "Herren"),
            Self::Everyone => ("Everyone", "Für alle"),
        };
        language.pick(english, german)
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

            /// Grey PNG that is multiplied by the chosen colour.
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
    BluntBob,     Hair,   "Blunt bob",      "Gerader Bob";
    BobWithBangs, Hair,   "Bob with bangs", "Bob mit Pony";
    InvertedBob,  Hair,   "Inverted bob",   "Schräger Bob";
    StraightBangs, Hair,  "Straight with bangs", "Glatt mit Pony";
    Wild,        Hair,   "Wild",           "Wild";
    PoloShirt,    Top,    "Polo shirt",     "Poloshirt";
    Sweater,      Top,    "Sweater",        "Pullover";
    TankTop,      Top,    "Tank top",       "Trägertop";
    HalterTop,    Top,    "Halter top",     "Neckholder-Top";
    WoolTrousers, Bottom, "Wool trousers",  "Wollhose";
    HaremTrousers, Bottom, "Harem trousers", "Haremshose";
    LongSkirt,    Bottom, "Long skirt",     "Langer Rock";
    LaceSkirt,    Bottom, "Lace skirt",     "Spitzenrock";
    AnkleBoots,   Shoes,  "Ankle boots",    "Stiefeletten";
    Boots,        Shoes,  "Boots",          "Stiefel";
    BalletFlats,  Shoes,  "Ballet flats",   "Ballerinas";
    StrapShoes,   Shoes,  "Strap shoes",    "Riemchenschuhe";
    SummerDress,  Dress,  "Summer dress",   "Sommerkleid";
    CocktailDress, Dress, "Cocktail dress", "Cocktailkleid";
    HalterDress,  Dress,  "Halter dress",   "Neckholder-Kleid";
    MidiDress,    Dress,  "Midi dress",     "Midikleid";
    EveningGown,  Dress,  "Evening gown",   "Abendkleid";
    PartyDress,   Dress,  "Party dress",    "Partykleid";
    Kimono,       Dress,  "Kimono",         "Kimono";
    VikingBeard,    Beard,  "Viking beard",   "Wikingerbart";
    FullBeard,    Beard,  "Full beard",     "Vollbart";
    ChinBeard,    Beard,  "Chin beard",     "Kinnbart";
    Moustache,    Beard,  "Moustache",      "Schnurrbart";
    CurledMoustache, Beard, "Curled moustache", "Gezwirbelter Schnurrbart";
    BaseballCap,  Hat,    "Baseball cap",   "Baseballkappe";
    FlatCap,      Hat,    "Flat cap",       "Schiebermütze";
    PatrolCap,    Hat,    "Patrol cap",     "Feldmütze";
    KnittedHat,   Hat,    "Knitted hat",    "Strickmütze";
    BrimmedHat,   Hat,    "Brimmed hat",    "Hut mit Krempe";
    BowlerHat,    Hat,    "Bowler hat",     "Melone";
    TopHat,       Hat,    "Top hat",        "Zylinder";
    Cloche,       Hat,    "Cloche",         "Glockenhut";
    SantaHat,     Hat,    "Santa hat",      "Weihnachtsmütze";
    Rectangular,  Glasses, "Rectangular",   "Rechteckig";
    Angular,      Glasses, "Angular",       "Eckig";
    ThickRim,     Glasses, "Thick rim",     "Dicker Rand";
    RoundSunglasses, Glasses, "Round sunglasses", "Runde Sonnenbrille";
    Sunglasses,   Glasses, "Sunglasses",    "Sonnenbrille";
    SportGlasses, Glasses, "Sports sunglasses", "Sportsonnenbrille";
    AnkleSocks,   Socks,  "Ankle socks",    "Kurze Socken";
    KneeSocks,    Socks,  "Knee socks",     "Kniestrümpfe";
    FrillSocks,   Socks,  "Frill socks",    "Rüschensocken";
    LegWarmers,   Socks,  "Leg warmers",    "Stulpen";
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
    NaturalTeeth,      Teeth,  "Natural",       "Natürlich";
    EvenTeeth,         Teeth,  "Even",          "Gleichmäßig";
    LargeTeeth,        Teeth,  "Large incisors", "Große Schneidezähne";
    UnevenTeeth,       Teeth,  "Uneven",        "Unregelmäßig";
}

impl Garment {
    /// Whether the texture has holes or strands.
    pub fn has_transparency(self) -> bool {
        // The colour type in the header of the PNG.
        matches!(self.texture()[25], 4 | 6)
    }

    pub fn style(self) -> Style {
        match self {
            Self::Kimono => Style::Everyone,
            _ if self.slot() == Slot::Dress => Style::Women,
            _ if self.slot() == Slot::Beard => Style::Men,
            Self::Pixie
            | Self::Bob
            | Self::LongBob
            | Self::Braid
            | Self::BluntBob
            | Self::BobWithBangs
            | Self::InvertedBob
            | Self::StraightBangs
            | Self::Cloche
            | Self::FittedTShirt
            | Self::CropTop
            | Self::Blouse
            | Self::HalterTop
            | Self::SkinnyJeans
            | Self::Leggings
            | Self::Skirt
            | Self::LongSkirt
            | Self::LaceSkirt
            | Self::AnkleBoots
            | Self::BalletFlats
            | Self::StrapShoes
            | Self::KneeSocks
            | Self::FrillSocks
            | Self::LegWarmers => Style::Women,
            Self::ShortHair
            | Self::SidePart
            | Self::FlatCap
            | Self::BowlerHat
            | Self::TopHat
            | Self::Shirt
            | Self::PoloShirt
            | Self::SuitJacket
            | Self::SuitTrousers
            | Self::LeatherShoes => Style::Men,
            _ => Style::Everyone,
        }
    }

    /// Which eyes hair hangs in front of: the right one, then the left one, both
    /// from the figure's point of view.
    pub(crate) fn covers_eyes(self) -> Option<[bool; 2]> {
        match self {
            Self::Bob | Self::LongBob | Self::Pixie | Self::Braid => Some([true, false]),
            Self::Wild => Some([false, true]),
            Self::StraightBangs => Some([true, true]),
            _ => None,
        }
    }

    /// A skirt or dress, below which the legs move freely.
    pub fn is_skirt(self) -> bool {
        self.slot() == Slot::Dress
            || matches!(self, Self::Skirt | Self::LongSkirt | Self::LaceSkirt)
    }

    /// Author and page number at the MakeHuman community, if the licence asks for
    /// them (CC BY). All others are CC0.
    fn author(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::FullBeard => ("Elvaerwyn", "2611"),
            Self::CurledMoustache => ("culturalibre", "2872"),
            Self::FlatCap => ("Elvaerwyn", "1814"),
            Self::PatrolCap => ("Mindfront", "841"),
            Self::KnittedHat => ("Mindfront", "745"),
            Self::BrimmedHat => ("Mindfront", "337"),
            Self::BowlerHat => ("culturalibre", "3089"),
            Self::TopHat => ("Elvaerwyn", "1360"),
            Self::Sunglasses => ("punkduck", "427"),
            Self::SportGlasses => ("punkduck", "695"),
            _ => return None,
        })
    }

    /// What has to be mentioned wherever this garment is used.
    pub fn credit(self) -> Option<String> {
        let (author, page) = self.author()?;
        let (slot, name) = (self.slot(), self.label(Language::English));
        Some(format!(
            "{} “{name}” by {author}, http://www.makehumancommunity.org/node/{page}, \
             CC BY, adapted",
            slot.label(Language::English)
        ))
    }
}

/// What a figure wears. Colours stay when a garment is changed or taken off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outfit {
    garments: [Option<Garment>; Slot::ALL.len()],
    /// sRGB for each slot.
    colors: [[u8; 3]; Slot::ALL.len()],
}

impl Default for Outfit {
    /// Eyebrows, eyelashes and teeth, but no clothes.
    fn default() -> Self {
        let mut outfit = Self {
            garments: [None; Slot::ALL.len()],
            colors: Slot::ALL.map(Slot::default_color),
        };
        outfit.wear(Garment::NaturalBrows);
        outfit.wear(Garment::LightLashes);
        outfit.wear(Garment::NaturalTeeth);
        outfit
    }
}

impl Outfit {
    pub fn get(&self, slot: Slot) -> Option<Garment> {
        self.garments[slot as usize]
    }

    /// A dress takes off top and bottom, and the other way round.
    pub fn wear(&mut self, garment: Garment) {
        match garment.slot() {
            Slot::Dress => {
                self.take_off(Slot::Top);
                self.take_off(Slot::Bottom);
            }
            Slot::Top | Slot::Bottom => self.take_off(Slot::Dress),
            _ => {}
        }
        self.garments[garment.slot() as usize] = Some(garment);
    }

    pub fn take_off(&mut self, slot: Slot) {
        self.garments[slot as usize] = None;
    }

    pub fn color(&self, slot: Slot) -> [u8; 3] {
        self.colors[slot as usize]
    }

    /// A beard keeps the colour of the hair until it gets one of its own.
    pub fn set_color(&mut self, slot: Slot, color: [u8; 3]) {
        if slot == Slot::Hair && self.color(Slot::Beard) == self.color(Slot::Hair) {
            self.colors[Slot::Beard as usize] = color;
        }
        self.colors[slot as usize] = color;
    }

    /// Without everything that can be taken off.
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

    /// Whether there is something to take off.
    pub fn is_dressed(&self) -> bool {
        Slot::CLOTHES
            .into_iter()
            .any(|slot| self.get(slot).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dress_replaces_top_and_bottom() {
        let mut outfit = Outfit::default();
        outfit.wear(Garment::Shirt);
        outfit.wear(Garment::Jeans);
        outfit.wear(Garment::SummerDress);
        assert_eq!([Slot::Top, Slot::Bottom].map(|s| outfit.get(s)), [None; 2]);
        outfit.wear(Garment::Jeans);
        assert_eq!(outfit.get(Slot::Dress), None);
    }

    #[test]
    fn a_beard_follows_the_hair_until_it_has_its_own_colour() {
        let mut outfit = Outfit::default();
        outfit.set_color(Slot::Hair, [1, 2, 3]);
        assert_eq!(outfit.color(Slot::Beard), [1, 2, 3]);
        outfit.set_color(Slot::Beard, [9, 9, 9]);
        outfit.set_color(Slot::Hair, [4, 5, 6]);
        assert_eq!(outfit.color(Slot::Beard), [9, 9, 9]);
    }

    #[test]
    fn authors_are_named_where_the_licence_asks_for_it() {
        let table = include_str!("../../../assets/licenses/MakeHuman-clothes.md");
        for garment in Garment::ALL {
            let start = format!("| `{}` |", garment.id());
            let row = table.lines().find(|line| line.starts_with(&start));
            let asked = row.is_some_and(|row| row.contains("| CC BY |"));
            assert_eq!(garment.credit().is_some(), asked, "{garment:?}");
            if let Some((author, page)) = garment.author() {
                let row = row.unwrap();
                assert!(row.contains(author) && row.contains(&format!("node/{page}>")));
            }
        }
    }
}
