//! Colours of skin, lips and eyes, and the texture made from them.
//!
//! One texture holds everything in the layout of the base mesh. It is put
//! together from a grey map of the skin, masks and a picture of the eye, so that
//! any colours are possible.

use crate::{Detail, Details, Language, skin};
use image::{ExtendedColorType, ImageEncoder, ImageFormat, codecs::jpeg::JpegEncoder};
use std::sync::OnceLock;

/// Side of the texture in pixels.
pub const SIZE: usize = 2048;

/// Where the eye is on the texture: left, top and side as shares of the whole.
/// Both eyes use the same picture.
pub const EYE_AREA: [f32; 3] = [
    EYE_LEFT as f32 / SIZE as f32,
    EYE_TOP as f32 / SIZE as f32,
    EYE_SIZE as f32 / SIZE as f32,
];
const EYE_LEFT: usize = 1640;
const EYE_TOP: usize = 8;
const EYE_SIZE: usize = 344;

/// The texture is put together in so many pieces at once.
pub(crate) const PIECES: usize = 8;

/// Value in the map of the skin that leaves the colour as it is.
pub(crate) const MIDDLE: f32 = 200.0;

/// No skin reflects more light than this value stands for.
const BRIGHTEST: f32 = 246.0;

/// Edge of the iris as a share of the eye's radius on the picture.
const IRIS_RADIUS: f32 = 0.355;

/// Groups in the list of eyes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EyeKind {
    Natural,
    Animal,
    Fantasy,
    Drawn,
}

impl EyeKind {
    pub const ALL: [Self; 4] = [Self::Natural, Self::Animal, Self::Fantasy, Self::Drawn];

    pub fn label(self, language: Language) -> &'static str {
        let (english, german) = match self {
            Self::Natural => ("Natural", "Natürlich"),
            Self::Animal => ("Animals", "Tiere"),
            Self::Fantasy => ("Fantasy", "Fantasie"),
            Self::Drawn => ("Anime and toon", "Anime und Comic"),
        };
        language.pick(english, german)
    }
}

macro_rules! eyes {
    ($(
        $name:ident, $picture:literal, $kind:ident, $english:literal, $german:literal, $credit:expr;
    )*) => {
        /// Look of the eyes. All but the first have colours of their own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Eyes { $($name),* }

        impl Eyes {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            pub fn label(self, language: Language) -> &'static str {
                match self { $(Self::$name => language.pick($english, $german)),* }
            }

            pub fn kind(self) -> EyeKind {
                match self { $(Self::$name => EyeKind::$kind),* }
            }

            /// Author and page number at the MakeHuman community, if the licence
            /// asks for them (CC BY). All others are CC0.
            fn author(self) -> Option<(&'static str, &'static str)> {
                match self { $(Self::$name => $credit),* }
            }

            /// Name in files.
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),* }
            }

            fn picture(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!(
                        "../../../assets/look/", $picture, ".png"
                    ))),*
                }
            }
        }
    };
}

eyes! {
    Custom, "Grey", Natural, "Own colour", "Eigene Farbe", None;
    Amber, "Amber", Natural, "Amber", "Bernstein", None;
    Blue, "Blue", Natural, "Blue", "Blau", None;
    Grey, "Grey", Natural, "Grey", "Grau", None;
    Hazel, "Hazel", Natural, "Hazel", "Haselnuss", None;
    SeaBreeze, "SeaBreeze", Natural, "Sea breeze", "Meeresblau", None;
    DarkBrown, "DarkBrown", Natural, "Dark brown", "Dunkelbraun", None;
    Sapphire, "Sapphire", Natural, "Sapphire", "Saphirblau", None;
    GreyGreen, "GreyGreen", Natural, "Grey-green", "Graugrün", Some(("callharvey3d", "489"));
    GreyBlue, "GreyBlue", Natural, "Grey-blue", "Graublau", Some(("callharvey3d", "490"));
    Violet, "Violet", Natural, "Violet", "Violett", Some(("MTKnife", "243"));
    CatBlue, "CatBlue", Animal, "Cat, blue", "Katze, blau", None;
    CatBrown, "CatBrown", Animal, "Cat, brown", "Katze, braun", None;
    CatGreen, "CatGreen", Animal, "Cat, green", "Katze, grün", None;
    CatDarkBlue, "CatDarkBlue", Animal, "Cat, dark blue", "Katze, dunkelblau", None;
    CatYellow, "CatYellow", Animal, "Cat, yellow", "Katze, gelb", None;
    CatRainbow, "CatRainbow", Animal, "Cat, colourful", "Katze, bunt", Some(("Elvaerwyn", "1051"));
    Snake, "Snake", Animal, "Snake", "Schlange", Some(("culturalibre", "3021"));
    Reptile, "Reptile", Animal, "Reptile, red", "Reptil, rot", None;
    Dragon, "Dragon", Animal, "Dragon", "Drache", None;
    Blurple, "Blurple", Fantasy, "Blue-violet", "Blauviolett", Some(("Elvaerwyn", "1347"));
    SapphireRainbow, "SapphireRainbow", Fantasy, "Sapphire, sparkling", "Saphir, funkelnd", Some(("Elvaerwyn", "1344"));
    FuchsiaRainbow, "FuchsiaRainbow", Fantasy, "Fuchsia, sparkling", "Fuchsia, funkelnd", Some(("Elvaerwyn", "1342"));
    GoldRainbow, "GoldRainbow", Fantasy, "Gold, sparkling", "Gold, funkelnd", Some(("Elvaerwyn", "1345"));
    MidnightRainbow, "MidnightRainbow", Fantasy, "Midnight, sparkling", "Mitternacht, funkelnd", Some(("Elvaerwyn", "1346"));
    Fruitcake, "Fruitcake", Fantasy, "Colourful, sparkling", "Bunt, funkelnd", Some(("Elvaerwyn", "1343"));
    Rainbow, "Rainbow", Fantasy, "Rainbow", "Regenbogen", Some(("Elvaerwyn", "1086"));
    Devil, "Devil", Fantasy, "Devil", "Teufel", Some(("Elvaerwyn", "1349"));
    Glowing, "Glowing", Fantasy, "Glowing", "Glühend", Some(("Elvaerwyn", "1348"));
    Sunspot, "Sunspot", Fantasy, "Sun", "Sonne", Some(("Elvaerwyn", "1052"));
    Earth, "Earth", Fantasy, "Earth", "Erde", Some(("Elvaerwyn", "1053"));
    Snowflake, "Snowflake", Fantasy, "Snowflake", "Schneeflocke", Some(("Elvaerwyn", "1254"));
    Bionic, "Bionic", Fantasy, "Bionic", "Bionisch", Some(("Elvaerwyn", "1050"));
    Target, "Target", Fantasy, "Target", "Zielscheibe", Some(("culturalibre", "3077"));
    AlienBrown, "AlienBrown", Fantasy, "Alien, brown", "Alien, braun", None;
    AlienGreen, "AlienGreen", Fantasy, "Alien, green", "Alien, grün", None;
    Cross, "Cross", Fantasy, "Cross", "Kreuz", None;
    Orc, "Orc", Fantasy, "Orc", "Ork", None;
    Zombie, "Zombie", Fantasy, "Zombie", "Zombie", None;
    Blind, "Blind", Fantasy, "Blind", "Blind", None;
    White, "White", Fantasy, "White", "Weiß", None;
    Yellow, "Yellow", Fantasy, "Yellow", "Gelb", None;
    Triple, "Triple", Fantasy, "Three pupils", "Drei Pupillen", None;
    Pastel, "Pastel", Fantasy, "Pastel", "Pastell", None;
    AnimeViolet, "AnimeViolet", Drawn, "Anime, colourful", "Anime, bunt", Some(("Elvaerwyn", "1253"));
    AnimeNavy, "AnimeNavy", Drawn, "Anime, navy", "Anime, dunkelblau", None;
    AnimeBlue, "AnimeBlue", Drawn, "Anime, blue", "Anime, blau", None;
    AnimeRed, "AnimeRed", Drawn, "Anime, red", "Anime, rot", None;
    ToonBlue, "ToonBlue", Drawn, "Toon, blue", "Comic, blau", None;
    ToonBrown, "ToonBrown", Drawn, "Toon, brown", "Comic, braun", None;
    ToonGreen, "ToonGreen", Drawn, "Toon, green", "Comic, grün", None;
}

impl Eyes {
    /// What has to be mentioned wherever these eyes are used.
    pub fn credit(self) -> Option<String> {
        let (author, page) = self.author()?;
        let name = self.label(Language::English);
        Some(format!(
            "Eyes “{name}” by {author}, http://www.makehumancommunity.org/node/{page}, \
             CC BY, cropped and resized"
        ))
    }
}

/// All colours in sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub skin: [u8; 3],
    pub lips: [u8; 3],
    pub eyes: Eyes,
    /// Only for `Eyes::Custom`.
    pub iris: [u8; 3],
    pub details: Details,
}

/// Natural skin tones, from light to dark.
pub const SKIN_TONES: [[u8; 3]; 8] = [
    [244, 214, 196],
    [232, 192, 166],
    [220, 174, 142],
    [200, 150, 116],
    [172, 120, 88],
    [140, 94, 68],
    [106, 70, 52],
    [74, 49, 39],
];

impl Default for Look {
    fn default() -> Self {
        Self {
            eyes: Eyes::Custom,
            iris: [112, 74, 44],
            ..Self::with_skin(SKIN_TONES[2])
        }
    }
}

impl Look {
    /// Lips in a colour that suits the skin.
    pub fn with_skin(skin: [u8; 3]) -> Self {
        let [r, g, b] = skin.map(f32::from);
        Self {
            skin,
            lips: [r * 0.86, g * 0.64, b * 0.68].map(|x| x as u8),
            eyes: Eyes::Custom,
            iris: [112, 74, 44],
            details: Details::default(),
        }
    }

    /// RGBA, `SIZE` × `SIZE` pixels.
    pub fn texture(&self) -> Vec<u8> {
        let maps = maps();
        // The skin takes up most of the texture, hence the table.
        let shaded = |color: [u8; 3]| -> Vec<[u8; 4]> {
            let shades = (0..=255u8).map(|shade| {
                let light = color.map(|x| f32::from(x) * f32::from(shade) / MIDDLE);
                // Cutting off single channels would turn light skin white.
                let most = light.into_iter().fold(BRIGHTEST, f32::max);
                let [r, g, b] = light.map(|x| (x * BRIGHTEST / most) as u8);
                [r, g, b, 255]
            });
            shades.collect()
        };
        let skin = shaded(self.skin);
        let lips = shaded(self.lips);
        let [r, g, b] = self.skin.map(f32::from);
        let blush = shaded([r * 1.02, g * 0.72, b * 0.7].map(|x| x as u8));

        let [blood, pigment] = skin::tone_factors(self.skin);

        let details = Detail::ALL.iter().map(|&d| (d, self.details.get(d)));
        let details: Vec<_> = details
            .filter(|(_, amount)| amount.strength > 0)
            .map(|(detail, amount)| (detail, amount, detail.mask::<PIECES>()))
            .collect();

        // Split up, so that colours can be dragged smoothly.
        let mut pixels = vec![[0; 4]; SIZE * SIZE];
        let piece = pixels.len() / PIECES;
        std::thread::scope(|scope| {
            for (index, pixels) in pixels.chunks_mut(piece).enumerate() {
                let (skin, lips, blush, details) = (&skin, &lips, &blush, &details);
                scope.spawn(move || {
                    let start = index * piece;
                    let shades = &maps.shades[start..start + piece];
                    let tones = &maps.tones[start..start + piece];
                    for ((pixel, &shade), tone) in pixels.iter_mut().zip(shades).zip(tones) {
                        let [more_blood, more_pigment] = tone.map(f32::from);
                        *pixel = skin[usize::from(shade)];
                        for channel in 0..3 {
                            let change =
                                more_blood * blood[channel] + more_pigment * pigment[channel];
                            let value = f32::from(pixel[channel]) * (1.0 + change);
                            pixel[channel] = (value + 0.5) as u8;
                        }
                    }
                    for spot in &maps.spots[index] {
                        let at = spot.pixel as usize - start;
                        let shade = usize::from(shades[at]);
                        let color = mix(pixels[at], blush[shade], f32::from(spot.blush) / 255.0);
                        pixels[at] = mix(color, lips[shade], f32::from(spot.lips) / 255.0);
                    }
                    for (detail, amount, mask) in details {
                        detail.paint(*amount, &mask[index], shades, start, pixels);
                    }
                });
            }
        });
        for &(pixel, [r, g, b]) in &maps.mouth {
            pixels[pixel as usize] = [r, g, b, 255];
        }
        self.paint_eye(&mut pixels);
        pixels.into_flattened()
    }

    fn paint_eye(&self, pixels: &mut [[u8; 4]]) {
        let picture = decode(self.eyes.picture()).into_rgb8();
        let middle = (EYE_SIZE as f32 - 1.0) / 2.0;
        for (x, y, &image::Rgb([r, g, b])) in picture.enumerate_pixels() {
            let mut color = [r, g, b, 255];
            if self.eyes == Eyes::Custom {
                let radius = (x as f32 - middle).hypot(y as f32 - middle) / middle;
                let share = ((IRIS_RADIUS - radius) / 0.03 + 0.5).clamp(0.0, 1.0);
                // The iris of the picture is rather dark.
                let light = f32::from(g) / 110.0;
                let [r, g, b] = self.iris.map(|x| (f32::from(x) * light).min(255.0) as u8);
                color = mix(color, [r, g, b, 255], share);
            }
            pixels[(EYE_TOP + y as usize) * SIZE + EYE_LEFT + x as usize] = color;
        }
    }

    /// The texture as a JPEG file, which is far smaller than a PNG file.
    pub fn jpeg(&self) -> Vec<u8> {
        let mut rgb = Vec::with_capacity(SIZE * SIZE * 3);
        for pixel in self.texture().as_chunks::<4>().0 {
            rgb.extend(&pixel[..3]);
        }
        let mut file = Vec::new();
        JpegEncoder::new_with_quality(&mut file, 92)
            .write_image(&rgb, SIZE as u32, SIZE as u32, ExtendedColorType::Rgb8)
            .expect("the size matches and memory cannot fail");
        file
    }
}

fn mix(from: [u8; 4], to: [u8; 4], share: f32) -> [u8; 4] {
    std::array::from_fn(|i| {
        let (from, to) = (f32::from(from[i]), f32::from(to[i]));
        (from + (to - from) * share + 0.5) as u8
    })
}

/// The embedded pictures, ready to be put together.
struct Maps {
    shades: Vec<u8>,
    /// Small differences in the colour of the skin.
    tones: Vec<[i8; 2]>,
    /// Pixels that are not just skin, for each piece of the texture.
    spots: Vec<Vec<Spot>>,
    /// Inside of the mouth, teeth and tongue.
    mouth: Vec<(u32, [u8; 3])>,
}

struct Spot {
    pixel: u32,
    lips: u8,
    blush: u8,
}

fn maps() -> &'static Maps {
    static MAPS: OnceLock<Maps> = OnceLock::new();
    MAPS.get_or_init(|| {
        let skin = decode(include_bytes!("../../../assets/look/skin.png")).into_rgb8();
        let mouth = decode(include_bytes!("../../../assets/look/mouth.png")).into_rgba8();
        let mut spots: Vec<_> = (0..PIECES).map(|_| Vec::new()).collect();
        for (pixel, &image::Rgb([_, lips, blush])) in skin.pixels().enumerate() {
            // Less would not be visible.
            if lips > 3 || blush > 3 {
                spots[pixel * PIECES / (SIZE * SIZE)].push(Spot {
                    pixel: pixel as u32,
                    lips,
                    blush,
                });
            }
        }
        Maps {
            shades: skin.pixels().map(|p| p.0[0]).collect(),
            tones: skin::tones(),
            spots,
            mouth: mouth
                .pixels()
                .zip(0..)
                .filter(|(p, _)| p.0[3] > 0)
                .map(|(p, pixel)| (pixel, [p.0[0], p.0[1], p.0[2]]))
                .collect(),
        }
    })
}

/// How much of each pixel belongs to the lips.
pub(crate) fn lips() -> Vec<u8> {
    let mut lips = vec![0; SIZE * SIZE];
    for spot in maps().spots.iter().flatten() {
        lips[spot.pixel as usize] = spot.lips;
    }
    lips
}

pub(crate) fn decode(file: &[u8]) -> image::DynamicImage {
    image::load_from_memory_with_format(file, ImageFormat::Png)
        .expect("covered by tests: valid PNG")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Morpher;

    fn pixel(texture: &[u8], [u, v]: [f32; 2]) -> [u8; 3] {
        let at = |x: f32| (x * SIZE as f32) as usize;
        let start = (at(v) * SIZE + at(u)) * 4;
        texture[start..start + 3].try_into().unwrap()
    }

    #[test]
    fn light_skin_keeps_its_hue() {
        let look = Look {
            skin: [251, 230, 218],
            ..Default::default()
        };
        let texture = look.texture();
        let skin = texture.as_chunks::<4>().0.iter();
        // Neither white nor cut off.
        let bright = skin.filter(|p| p[0] >= 240);
        let (all, pale) = bright.fold((0, 0), |(all, pale), p| {
            (all + 1, pale + usize::from(p[0] < p[2].saturating_add(20)))
        });
        assert!(all > 100_000 && pale * 50 < all, "{pale} of {all}");
    }

    #[test]
    fn colours_end_up_in_their_places() {
        let look = Look {
            skin: [40, 200, 40],
            lips: [200, 40, 40],
            eyes: Eyes::Custom,
            iris: [40, 40, 200],
            details: Details::default(),
        };
        let texture = look.texture();
        assert_eq!(texture.len(), SIZE * SIZE * 4);
        let belly = pixel(&texture, [0.38, 0.35]);
        assert!(belly[1] > 150 && belly[0] < 60, "{belly:?}");
        let lower_lip = pixel(&texture, [0.9195, 0.5165]);
        assert!(lower_lip[0] > 120 && lower_lip[1] < 80, "{lower_lip:?}");
        let [left, top, side] = EYE_AREA;
        let iris = pixel(&texture, [left + side * 0.5, top + side * 0.62]);
        assert!(iris[2] > 2 * iris[1], "{iris:?}");
        let white = pixel(&texture, [left + side * 0.5, top + side * 0.8]);
        assert!(white.iter().all(|&x| x > 170), "{white:?}");
    }

    #[test]
    fn every_picture_of_an_eye_fits() {
        for eyes in Eyes::ALL {
            let picture = decode(eyes.picture());
            assert_eq!(
                [picture.width(), picture.height()],
                [EYE_SIZE as u32; 2],
                "{eyes:?}"
            );
        }
    }

    /// Otherwise skin would show an eye or the other way round.
    #[test]
    fn only_eyes_use_the_area_of_the_eye() {
        let morpher = Morpher::embedded().unwrap();
        let base = morpher.base();
        let [left, top, side] = EYE_AREA;
        for part in &base.parts {
            let first = part.first_triangle as usize;
            let triangles = &base.triangles[first..][..part.triangle_count as usize];
            let eye = part.name.starts_with("eye");
            for &vertex in triangles.as_flattened() {
                let [u, v] = base.vertices[vertex as usize].uv;
                let inside = (left..=left + side).contains(&u) && (top..=top + side).contains(&v);
                assert_eq!(inside, eye, "{}: {u} {v}", part.name);
            }
        }
    }

    #[test]
    fn jpeg_holds_the_texture() {
        let look = Look::default();
        let file = image::load_from_memory_with_format(&look.jpeg(), ImageFormat::Jpeg);
        let read = file.unwrap().into_rgba8().into_raw();
        let texture = look.texture();
        assert_eq!(read.len(), texture.len());
        let error = read.iter().zip(&texture);
        let error: u64 = error.map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        assert!(error < 2 * texture.len() as u64);
    }

    #[test]
    fn authors_are_named_where_the_licence_asks_for_it() {
        let named = Eyes::ALL.iter().filter(|eyes| eyes.credit().is_some());
        assert_eq!(named.count(), 20);
        let credit = Eyes::Earth.credit().unwrap();
        assert!(
            credit.contains("Elvaerwyn") && credit.contains("CC BY"),
            "{credit}"
        );
    }
}
