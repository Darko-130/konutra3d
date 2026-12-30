//! Wrinkles, freckles, make-up and other details that are painted on the skin.

use crate::{
    Language,
    look::{MIDDLE, SIZE, decode},
};
use std::sync::OnceLock;

/// How a detail changes the pixels below it.
enum Effect {
    /// Darker and brighter places; the middle of the mask changes nothing.
    Relief,
    /// The skin times this colour.
    Tint([f32; 3]),
    /// A colour of its own that covers this much of the skin.
    Paint { default: [u8; 3], cover: f32 },
}

macro_rules! details {
    ($($name:ident, $makeup:literal, $english:literal, $german:literal, $effect:expr;)*) => {
        /// In the order in which they are painted.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Detail { $($name),* }

        impl Detail {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            pub fn label(self, language: Language) -> &'static str {
                match self { $(Self::$name => language.pick($english, $german)),* }
            }

            /// Name in files and of the mask.
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),* }
            }

            pub fn is_makeup(self) -> bool {
                match self { $(Self::$name => $makeup),* }
            }

            fn effect(self) -> Effect {
                match self { $(Self::$name => $effect),* }
            }

            fn picture(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!(
                        "../../../assets/look/details/", stringify!($name), ".png"
                    ))),*
                }
            }
        }
    };
}

const fn paint(default: [u8; 3], cover: f32) -> Effect {
    Effect::Paint { default, cover }
}

details! {
    Wrinkles, false, "Wrinkles", "Falten", Effect::Relief;
    Redness, false, "Redness", "Rötungen", Effect::Tint([1.0, 0.66, 0.64]);
    DarkCircles, false, "Dark circles", "Augenringe", Effect::Tint([0.68, 0.58, 0.66]);
    Freckles, false, "Freckles", "Sommersprossen", Effect::Tint([0.72, 0.54, 0.42]);
    Moles, false, "Moles", "Leberflecke", Effect::Tint([0.42, 0.3, 0.27]);
    Stubble, false, "Stubble", "Bartstoppeln", paint([58, 46, 40], 0.85);
    Rouge, true, "Blusher", "Rouge", paint([200, 84, 88], 0.45);
    Lipstick, true, "Lipstick", "Lippenstift", paint([176, 30, 48], 0.92);
    Eyeshadow, true, "Eyeshadow", "Lidschatten", paint([104, 74, 98], 0.85);
    Eyeliner, true, "Eyeliner", "Lidstrich", paint([22, 18, 20], 1.0);
    NailPolish, true, "Nail polish", "Nagellack", paint([176, 30, 48], 1.0);
}

/// Value in the mask of the wrinkles that changes nothing.
const FLAT: u8 = 129;
/// How strongly wrinkles show at most, compared to the photo they come from.
const DEPTH: f32 = 1.7;

/// What a figure has of one detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amount {
    /// In percent.
    pub strength: u8,
    /// Only for details with a colour of their own.
    pub color: [u8; 3],
}

/// Amounts of all details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Details([Amount; Detail::ALL.len()]);

impl Default for Details {
    fn default() -> Self {
        Self(std::array::from_fn(|index| Amount {
            strength: 0,
            color: Detail::ALL[index].default_color().unwrap_or_default(),
        }))
    }
}

impl Details {
    pub fn get(&self, detail: Detail) -> Amount {
        self.0[detail as usize]
    }

    pub fn get_mut(&mut self, detail: Detail) -> &mut Amount {
        &mut self.0[detail as usize]
    }
}

impl Detail {
    /// `None` if the detail only changes the colour of the skin.
    pub fn default_color(self) -> Option<[u8; 3]> {
        match self.effect() {
            Effect::Paint { default, .. } => Some(default),
            _ => None,
        }
    }

    /// Pixels and shares, separately for each piece of the texture.
    pub(crate) fn mask<const PIECES: usize>(self) -> &'static Mask {
        static MASKS: [OnceLock<Mask>; Detail::ALL.len()] =
            [const { OnceLock::new() }; Detail::ALL.len()];
        MASKS[self as usize].get_or_init(|| {
            let plain = if self == Self::Wrinkles { FLAT } else { 0 };
            let picture = decode(self.picture()).into_luma8();
            let mut pieces: Mask = (0..PIECES).map(|_| Vec::new()).collect();
            for (pixel, &share) in picture.as_raw().iter().enumerate() {
                if share.abs_diff(plain) > 2 {
                    pieces[pixel * PIECES / (SIZE * SIZE)].push((pixel as u32, share));
                }
            }
            pieces
        })
    }

    /// Paints one piece of the texture, which begins at the pixel `start`.
    pub(crate) fn paint(
        self,
        amount: Amount,
        mask: &[(u32, u8)],
        shades: &[u8],
        start: usize,
        pixels: &mut [[u8; 4]],
    ) {
        let strength = f32::from(amount.strength.min(100)) / 100.0;
        let effect = self.effect();
        let factors: [f32; 256] = std::array::from_fn(|share| match effect {
            Effect::Relief => {
                let depth = (share as f32 - f32::from(FLAT)) / 255.0;
                (depth * DEPTH * strength).exp()
            }
            Effect::Tint(_) => share as f32 / 255.0 * strength,
            Effect::Paint { cover, .. } => share as f32 / 255.0 * strength * cover,
        });
        for &(pixel, share) in mask {
            let at = pixel as usize - start;
            let factor = factors[usize::from(share)];
            let light = f32::from(shades[at]) / MIDDLE;
            let [r, g, b, _] = pixels[at].map(f32::from);
            let skin = (0.3 * r + 0.59 * g + 0.11 * b) / 255.0;
            for (channel, value) in pixels[at][..3].iter_mut().enumerate() {
                let below = f32::from(*value);
                let above = match effect {
                    Effect::Relief => below * factor,
                    Effect::Tint(tint) => below * (1.0 + (tint[channel] - 1.0) * factor),
                    Effect::Paint { .. } => {
                        let color = f32::from(amount.color[channel]) * light;
                        let color = match self {
                            // Hair is always darker than the skin.
                            Self::Stubble => color.min(below * 0.4),
                            // A thin layer that would glow on dark skin.
                            Self::Rouge => color * (0.3 + skin).min(1.0),
                            _ => color,
                        };
                        below + (color - below) * factor
                    }
                };
                *value = (above + 0.5) as u8;
            }
        }
    }
}

/// Pixels and their shares for each piece of the texture.
pub(crate) type Mask = Vec<Vec<(u32, u8)>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Look;

    fn changed(detail: Detail, strength: u8, color: [u8; 3]) -> (usize, i64) {
        let plain = Look::default();
        let mut look = plain;
        *look.details.get_mut(detail) = Amount { strength, color };
        let [before, after] = [plain, look].map(|look| look.texture());
        let pairs = before.iter().zip(&after).filter(|(a, b)| a != b);
        let sum = pairs.clone().map(|(a, b)| i64::from(*b) - i64::from(*a));
        (pairs.count(), sum.sum())
    }

    #[test]
    fn every_detail_shows_and_grows() {
        for &detail in Detail::ALL {
            let color = [20, 60, 90];
            assert_eq!(changed(detail, 0, color).0, 0, "{detail:?}");
            let [weak, strong] = [30, 100].map(|strength| changed(detail, strength, color));
            assert!(weak.0 > 300 && strong.0 >= weak.0, "{detail:?}");
            // All of them darken the light default skin.
            assert!(
                strong.1 < weak.1 && weak.1 < 0,
                "{detail:?} {weak:?} {strong:?}"
            );
        }
    }

    #[test]
    fn only_paint_has_a_colour() {
        for &detail in Detail::ALL {
            let same = changed(detail, 80, [0; 3]) == changed(detail, 80, [250; 3]);
            assert_eq!(same, detail.default_color().is_none(), "{detail:?}");
        }
    }

    #[test]
    fn dark_skin_gets_dark_stubble_and_no_glowing_blusher() {
        let brightest = |detail: Detail| {
            let plain = Look {
                skin: [0x4a, 0x2c, 0x1e],
                ..Default::default()
            };
            let mut look = plain;
            look.details.get_mut(detail).strength = 100;
            let [before, after] = [plain, look].map(|look| look.texture());
            let pairs = before.chunks(4).zip(after.chunks(4));
            let changed = pairs.filter(|(a, b)| a != b);
            let change = changed.map(|(a, b)| i32::from(b[0]) - i32::from(a[0]));
            change.max().unwrap()
        };
        assert!(brightest(Detail::Stubble) <= 0);
        assert!((1..30).contains(&brightest(Detail::Rouge)));
    }
}
