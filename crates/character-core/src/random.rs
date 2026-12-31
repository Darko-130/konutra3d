//! Random but believable figures.

use crate::{
    Character, Detail, Eyes, Garment, Look, Param, Region, Side, Slot, Style,
    expression::EXPRESSIONS,
    look::{EyeKind, SKIN_TONES},
};

impl Character {
    /// Rerolls all sliders of the regions, the same for both sides of the body.
    /// The same `seed` always gives the same values.
    pub fn randomize(&mut self, regions: &[Region], seed: u64) {
        let mut random = Random(seed);
        for &param in Param::ALL {
            // Always draw, so that a seed is independent of the selection.
            let value = value(param, &mut random);
            if regions.contains(&param.region()) {
                self.set(param, value);
            }
        }
    }

    /// Rerolls the colours of skin, lips and eyes and the eyebrows, which match the
    /// hair.
    pub fn randomize_look(&mut self, seed: u64) {
        const IRIS: &[[u8; 3]] = &[
            [84, 54, 34],
            [112, 74, 44],
            [140, 104, 52],
            [88, 116, 74],
            [84, 124, 160],
            [120, 134, 142],
        ];
        let mut random = Random(seed);
        // Any shade between two neighbouring tones.
        let tone = random.unit() * (SKIN_TONES.len() - 1) as f32;
        let [lighter, darker] = [0, 1].map(|next| SKIN_TONES[tone as usize + next]);
        let skin = std::array::from_fn(|i| {
            let (from, to) = (f32::from(lighter[i]), f32::from(darker[i]));
            (from + (to - from) * tone.fract()) as u8
        });
        let natural = Eyes::ALL.iter().copied();
        let natural: Vec<_> = natural.filter(|e| e.kind() == EyeKind::Natural).collect();
        self.look = Look {
            eyes: *random.choose(&natural),
            iris: *random.choose(IRIS),
            ..Look::with_skin(skin)
        };
        self.randomize_details(&mut random);
        for slot in Slot::FACE {
            let fitting: Vec<_> = Garment::of(slot).collect();
            self.outfit.wear(*random.choose(&fitting));
        }
        let hair = self.outfit.color(Slot::Hair);
        let brows = hair.map(|x| (f32::from(x) * 0.75) as u8);
        self.outfit.set_color(Slot::Brows, brows);
    }
}

impl Character {
    /// Wrinkles that suit the age.
    pub fn age_skin(&mut self) {
        // From 47 years on.
        let age = self.get(Param::Age, Side::Left);
        let wrinkles = ((age + 0.32) / 1.32).max(0.0) * 80.0;
        self.look.details.get_mut(Detail::Wrinkles).strength = wrinkles as u8;
    }

    /// Few details are common, most are the exception.
    fn randomize_details(&mut self, random: &mut Random) {
        const SHADOWS: &[[u8; 3]] = &[[104, 74, 98], [96, 70, 56], [70, 88, 120], [60, 96, 84]];
        const REDS: &[[u8; 3]] = &[[176, 30, 48], [150, 44, 62], [196, 84, 88], [112, 24, 44]];
        self.age_skin();
        let gender = self.get(Param::Gender, Side::Left);
        let made_up = gender < 0.0 && random.unit() < 0.45;
        let shadow = *random.choose(SHADOWS);
        let red = *random.choose(REDS);
        for &detail in Detail::ALL {
            let (chance, most) = match detail {
                Detail::Wrinkles => continue,
                Detail::Freckles => (0.25, 80.0),
                Detail::Moles => (0.5, 80.0),
                Detail::Redness => (0.35, 45.0),
                Detail::DarkCircles => (0.3, 50.0),
                Detail::Stubble => (if gender > 0.3 { 0.4 } else { 0.0 }, 70.0),
                Detail::NailPolish => (if made_up { 0.6 } else { 0.0 }, 100.0),
                _ => (if made_up { 0.8 } else { 0.0 }, 70.0),
            };
            // Always the same number of steps, so that details do not depend on
            // each other.
            let [happens, strength] = [random.unit(), random.unit()];
            let amount = self.look.details.get_mut(detail);
            if happens < chance {
                amount.strength = (most * (0.3 + 0.7 * strength)) as u8;
            }
            match detail {
                Detail::Eyeshadow => amount.color = shadow,
                Detail::Lipstick | Detail::NailPolish => amount.color = red,
                _ => {}
            }
        }
    }

    /// A random expression, from slight to strong.
    pub fn randomize_expression(&mut self, seed: u64) {
        let mut random = Random(seed);
        let expression = random.choose(EXPRESSIONS);
        self.express(expression, 0.5 + 0.5 * random.unit());
    }

    /// Puts on hair, clothes and shoes in colours that suit them, and sometimes a
    /// beard, a hat or glasses. Eyebrows and eyelashes stay.
    pub fn randomize_outfit(&mut self, seed: u64) {
        const HAIR: &[[u8; 3]] = &[
            [38, 30, 28],
            [92, 62, 42],
            [136, 92, 56],
            [214, 178, 120],
            [150, 66, 36],
            [168, 166, 164],
        ];
        const TOPS: &[[u8; 3]] = &[
            [232, 230, 224],
            [52, 54, 58],
            [84, 128, 172],
            [176, 62, 58],
            [92, 136, 96],
            [214, 168, 72],
            [128, 98, 150],
        ];
        const BOTTOMS: &[[u8; 3]] = &[[66, 82, 116], [48, 50, 56], [146, 128, 102], [98, 104, 84]];
        const SHOES: &[[u8; 3]] = &[[52, 48, 46], [104, 72, 50], [226, 224, 220]];

        const SOCKS: &[[u8; 3]] = &[[226, 224, 218], [54, 54, 58], [150, 62, 84]];
        const FRAMES: &[[u8; 3]] = &[[44, 40, 40], [98, 58, 40], [150, 128, 84]];

        let mut random = Random(seed);
        let gender = self.get(Param::Gender, Side::Left);
        let chance = |slot| match slot {
            Slot::Beard if gender > 0.0 => 0.4,
            Slot::Beard => 0.0,
            Slot::Dress if gender < 0.0 => 0.35,
            Slot::Dress => 0.0,
            Slot::Hat | Slot::Glasses => 0.2,
            Slot::Socks => 0.5,
            _ => 1.0,
        };
        let outfit = &mut self.outfit;
        // Top and bottom come after the dress and would replace it.
        let mut in_dress = false;
        for slot in Slot::CLOTHES {
            let colors = match slot {
                Slot::Hair => HAIR,
                Slot::Bottom => BOTTOMS,
                Slot::Shoes => SHOES,
                Slot::Socks => SOCKS,
                Slot::Glasses => FRAMES,
                _ => TOPS,
            };
            let suits = |garment: &Garment| match garment.style() {
                Style::Women => gender <= 0.0,
                Style::Men => gender >= 0.0,
                Style::Everyone => true,
            };
            let mut fitting: Vec<_> = Garment::of(slot).filter(suits).collect();
            if fitting.is_empty() {
                fitting.extend(Garment::of(slot));
            }
            // Always draw, so that a choice does not change the next ones.
            let (wanted, garment, color) = (
                random.unit() < chance(slot),
                *random.choose(&fitting),
                *random.choose(colors),
            );
            let replaced = in_dress && matches!(slot, Slot::Top | Slot::Bottom);
            if replaced || !wanted {
                outfit.take_off(slot);
                continue;
            }
            in_dress |= slot == Slot::Dress;
            outfit.wear(garment);
            if slot != Slot::Beard {
                outfit.set_color(slot, color);
            }
        }
        outfit.set_color(Slot::Beard, outfit.color(Slot::Hair));
        if outfit.get(Slot::Top) == Some(Garment::SuitJacket) {
            outfit.wear(Garment::SuitTrousers);
            outfit.set_color(Slot::Bottom, outfit.color(Slot::Top));
        }
    }
}

fn value(param: Param, random: &mut Random) -> f32 {
    let spread = match param {
        Param::Gender => return if random.unit() < 0.5 { -1.0 } else { 1.0 },
        // Younger adults more often than old ones.
        Param::Age => return -1.0 + 1.8 * random.unit() * random.unit(),
        Param::Height => 0.25,
        Param::Weight | Param::Muscle => 0.4,
        Param::LegLength | Param::NeckLength => 0.12,
        // Pointed ears and strong chin clefts stand out immediately.
        Param::EarPointed => 0.05,
        Param::ChinCleft | Param::DoubleChin | Param::EyeBags => 0.15,
        _ if Region::BODY.contains(&param.region()) => 0.2,
        _ => 0.25,
    };
    (param.default_value() + spread * random.bell()).clamp(-1.0, 1.0)
}

/// SplitMix64: more than random enough for figures, and no dependency.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next() % items.len() as u64) as usize]
    }

    /// Uniform from 0 to just below 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// Roughly normally distributed with a deviation of 1, at most ±3.
    fn bell(&mut self) -> f32 {
        let sum: f32 = (0..12).map(|_| self.unit()).sum();
        (sum - 6.0).clamp(-3.0, 3.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Morpher, Outfit, mesh::bounds};

    fn random(seed: u64) -> Character {
        let mut character = Character::default();
        character.randomize(Region::BODY, seed);
        character.randomize(Region::FACE, seed);
        character
    }

    #[test]
    fn seeds_decide_the_figure() {
        assert_eq!(random(7), random(7));
        assert_ne!(random(7), random(8));
        assert!(random(7).is_symmetric());
    }

    #[test]
    fn only_the_chosen_regions_change() {
        let mut character = Character::default();
        character.set(Param::Weight, 0.5);
        character.randomize(Region::FACE, 3);
        assert_eq!(character.get(Param::Weight, Side::Left), 0.5);
        assert!(character.is_region_default(Region::Arms));
        assert!(!character.is_region_default(Region::Nose));
    }

    #[test]
    fn figures_are_adults_of_plausible_height() {
        let morpher = Morpher::embedded().unwrap();
        let heights: Vec<f32> = (0..100)
            .map(|seed| bounds(&morpher.positions(&random(seed))).1[1])
            .collect();
        for (seed, height) in heights.iter().enumerate() {
            assert!((1.35..2.15).contains(height), "{seed}: {height}");
        }
        let mean = heights.iter().sum::<f32>() / heights.len() as f32;
        assert!((1.6..1.78).contains(&mean), "{mean}");
    }

    #[test]
    fn random_outfits_are_complete_and_varied() {
        let random = |seed| {
            let mut character = Character::default();
            character.randomize(Region::BODY, seed);
            character.randomize_outfit(seed);
            character.randomize_look(seed);
            character.outfit
        };
        let outfits: Vec<Outfit> = (0..1200).map(random).collect();
        for outfit in &outfits {
            let has = |slot| outfit.get(slot).is_some();
            assert!(has(Slot::Hair) && has(Slot::Shoes));
            assert!(has(Slot::Dress) != (has(Slot::Top) && has(Slot::Bottom)));
            assert!(!(has(Slot::Dress) && has(Slot::Beard)));
        }
        assert_eq!(outfits[7], random(7));
        for garment in Garment::ALL {
            let worn = outfits.iter().any(|o| o.worn().any(|g| g == *garment));
            assert!(worn, "{garment:?}");
        }
    }
}
