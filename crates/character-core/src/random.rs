//! Random but believable figures.

use crate::{Character, Param, Region};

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
}

fn value(param: Param, random: &mut Random) -> f32 {
    let spread = match param {
        // Mostly clearly female or male, rarely in between.
        Param::Gender => {
            let side = if random.unit() < 0.5 { -1.0 } else { 1.0 };
            return side * (1.0 - 0.5 * random.unit() * random.unit());
        }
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
    use crate::{Morpher, Side, mesh::bounds};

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
}
