//! Fits hair, clothes and shoes to a figure.
//!
//! Every position of a garment hangs on three positions of the figure or of
//! invisible helper geometry around it, which moves with the same sliders. That
//! way garments follow every body shape.

use crate::{
    asset::AssetError,
    mesh::BaseMesh,
    morph::{Figure, Target},
    outfit::{Garment, Outfit, Slot},
    skeleton::Weights,
};

/// Name of the parts that take on the chosen colour. Others, like the shirt
/// under a jacket, stay white.
pub const TINTED: &str = "main";

/// Colour of the other parts.
pub const UNTINTED: [u8; 3] = [232, 232, 228];

/// Hair is drawn where its texture is more opaque than this.
pub const HAIR_CUTOFF: f32 = 0.4;

/// How far the hem of an upper layer reaches beyond the lower one. What lies
/// deeper below it is left out, so that it cannot poke through.
const TOP_OVERLAP: f32 = 0.05;
const TROUSERS_OVERLAP: f32 = 0.03;
/// Where layers overlap, the lower one lies this close to the skin and the upper
/// one keeps at least this distance.
const LOWER_LAYER: f32 = 0.003;
const UPPER_LAYER: f32 = 0.011;

/// Where a position of a garment is, relative to three anchors. Anchors count
/// through the figure's positions first and then through its helpers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub anchors: [u16; 3],
    pub weights: [f32; 3],
    /// As a multiple of the garment's spans.
    pub offset: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct GarmentMesh {
    pub name: String,
    /// `positions` fit the unchanged base figure.
    pub mesh: BaseMesh,
    pub fits: Vec<Fit>,
    /// Two anchors per axis whose distance sets the size of the offsets.
    pub spans: [[u16; 2]; 3],
    pub weights: Vec<Weights>,
    /// The position of the body next to each position.
    pub skin: Vec<u16>,
    /// Positions of the body that are out of sight below the garment.
    pub hides: Vec<u16>,
    /// Positions of the body that give way inwards, and how far in metres.
    pub tucks: Vec<(u16, f32)>,
    /// Distance to the skin that each position keeps. `Wardrobe::prepare` sets it.
    pub clearance: Vec<f32>,
}

/// A garment is moved at most this far to keep it off the skin.
const MAX_PUSH: f32 = 0.04;
/// Clothes keep this distance to the skin, and hair if it had it before.
const MIN_CLEARANCE: f32 = 0.003;
const FULL_CLEARANCE: f32 = 0.006;

impl GarmentMesh {
    /// Positions on a shaped figure.
    pub fn fit(&self, figure: &Figure) -> Vec<[f32; 3]> {
        let mut positions = self.hang(&figure.anchors);
        // Where the body has grown more than the garment, the garment gives way.
        let points = positions.iter_mut().zip(&self.skin).zip(&self.clearance);
        for ((p, &skin), clearance) in points {
            let skin = usize::from(skin);
            let normal = figure.normals[skin];
            let push = clearance - height_above(*p, figure.anchors[skin], normal);
            if push > 0.0 {
                let push = push.min(MAX_PUSH);
                *p = std::array::from_fn(|axis| p[axis] + normal[axis] * push);
            }
        }
        positions
    }

    /// Positions that only follow the anchors.
    fn hang(&self, anchors: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let at = |anchor: u16| anchors[usize::from(anchor)];
        let size: [f32; 3] = std::array::from_fn(|axis| {
            let [a, b] = self.spans[axis].map(|anchor| at(anchor)[axis]);
            (a - b).abs()
        });
        let positions = self.fits.iter().map(|fit| {
            let anchors = fit.anchors.map(at);
            std::array::from_fn(|axis| {
                let sum: f32 = (0..3).map(|i| anchors[i][axis] * fit.weights[i]).sum();
                sum + fit.offset[axis] * size[axis]
            })
        });
        positions.collect()
    }
}

/// Height of the lower edge.
fn hem(mesh: &BaseMesh) -> f32 {
    mesh.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min)
}

fn height_above(point: [f32; 3], skin: [f32; 3], normal: [f32; 3]) -> f32 {
    (0..3).map(|i| (point[i] - skin[i]) * normal[i]).sum()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wardrobe {
    /// Helper geometry of the unchanged base figure.
    pub helpers: Vec<[f32; 3]>,
    /// Movement of the helpers, in the order of `morph::bindings`.
    pub targets: Vec<Target>,
    /// In the order of `Garment::ALL`.
    pub garments: Vec<GarmentMesh>,
}

/// Meshes of a dressed figure without the triangles that are out of sight.
pub struct Dressed {
    pub body: BaseMesh,
    pub garments: Vec<(Garment, BaseMesh)>,
}

impl Wardrobe {
    pub fn get(&self, garment: Garment) -> &GarmentMesh {
        &self.garments[garment as usize]
    }

    /// Checks all references and fits the garments to the base figure.
    pub fn prepare(&mut self, base: &BaseMesh, bones: usize) -> Result<(), AssetError> {
        let anchors = base.positions.len() + self.helpers.len();
        let names = self.garments.iter().map(|g| g.name.as_str());
        if !names.eq(Garment::ALL.iter().map(|g| g.id())) {
            return Err(AssetError::InvalidData("list of garments"));
        }
        let helper = |d: &crate::morph::Delta| usize::from(d.position) < self.helpers.len();
        if !self.targets.iter().flat_map(|t| &t.deltas).all(helper) {
            return Err(AssetError::InvalidData("morph targets of the garments"));
        }
        let figure = Figure {
            anchors: [base.positions.as_slice(), &self.helpers].concat(),
            normals: base.normals(&base.positions),
            ..Default::default()
        };
        for (garment, &id) in self.garments.iter_mut().zip(Garment::ALL) {
            let count = garment.fits.len();
            let used = garment.fits.iter().flat_map(|fit| &fit.anchors);
            let valid = used
                .chain(garment.spans.iter().flatten())
                .all(|&anchor| usize::from(anchor) < anchors)
                && garment.weights.len() == count
                && garment.skin.len() == count
                && garment
                    .weights
                    .iter()
                    .flat_map(|w| w.bones)
                    .all(|bone| usize::from(bone) < bones)
                && garment
                    .hides
                    .iter()
                    .chain(&garment.skin)
                    .chain(garment.tucks.iter().map(|(position, _)| position))
                    .all(|&position| usize::from(position) < base.positions.len())
                && garment.mesh.is_valid(count);
            if !valid {
                return Err(AssetError::InvalidData("references of a garment"));
            }
            let hair = !matches!(id.slot(), Slot::Top | Slot::Bottom | Slot::Shoes);
            garment.clearance = garment
                .hang(&figure.anchors)
                .iter()
                .zip(&garment.skin)
                .map(|(&p, &skin)| {
                    let skin = usize::from(skin);
                    let gap = height_above(p, figure.anchors[skin], figure.normals[skin]);
                    // Roots of hair may stay in the skin.
                    let least = if hair { gap } else { MIN_CLEARANCE };
                    gap.min(FULL_CLEARANCE).max(least.min(FULL_CLEARANCE))
                })
                .collect();
            garment.mesh.positions = garment.fit(&figure);
        }
        Ok(())
    }

    /// Moves skin out of the way of the garments. Positions and normals are those
    /// of the naked figure.
    pub(crate) fn tuck(&self, outfit: &Outfit, positions: &mut [[f32; 3]], normals: &[[f32; 3]]) {
        let mut amounts = vec![0.0f32; positions.len()];
        for garment in outfit.worn() {
            for &(position, amount) in &self.get(garment).tucks {
                let most = &mut amounts[usize::from(position)];
                *most = most.max(amount);
            }
        }
        for ((p, normal), amount) in positions.iter_mut().zip(normals).zip(amounts) {
            *p = std::array::from_fn(|axis| p[axis] - normal[axis] * amount);
        }
    }

    /// Lower edge of what covers a garment, on the base figure.
    fn hem_above(&self, slot: Slot, outfit: &Outfit) -> Option<f32> {
        let above = match slot {
            Slot::Bottom => Slot::Top,
            Slot::Shoes => Slot::Bottom,
            Slot::Hair | Slot::Top | Slot::Brows | Slot::Lashes => return None,
        };
        Some(hem(&self.get(outfit.get(above)?).mesh))
    }

    /// Positions of a garment as part of an outfit.
    pub fn fit(&self, garment: Garment, outfit: &Outfit, figure: &Figure) -> Vec<[f32; 3]> {
        let mesh = self.get(garment);
        let mut positions = mesh.fit(figure);
        let covered_from = self.hem_above(garment.slot(), outfit);
        // The upper layer gives way where there is something below it.
        let covers_up_to = match garment.slot() {
            Slot::Top => outfit.get(Slot::Bottom).map(|_| TOP_OVERLAP),
            Slot::Bottom => outfit.get(Slot::Shoes).map(|_| TROUSERS_OVERLAP),
            Slot::Hair | Slot::Shoes | Slot::Brows | Slot::Lashes => None,
        };
        let covers_up_to = covers_up_to.map(|overlap| hem(&mesh.mesh) + overlap);
        let points = positions.iter_mut().zip(&mesh.mesh.positions);
        for ((p, base), &skin) in points.zip(&mesh.skin) {
            let skin = usize::from(skin);
            let normal = figure.normals[skin];
            let height = height_above(*p, figure.anchors[skin], normal);
            let mut change = 0.0;
            if let Some(limit) = covers_up_to {
                // Fades out, otherwise there would be an edge.
                let near = ((limit - base[1]) / 0.03 + 1.0).clamp(0.0, 1.0);
                change = (UPPER_LAYER - height).clamp(0.0, MAX_PUSH) * near;
            }
            if let Some(hem) = covered_from {
                let below = ((base[1] - hem) / 0.015 + 0.5).clamp(0.0, 1.0);
                change -= (height + change - LOWER_LAYER).clamp(0.0, MAX_PUSH) * below;
            }
            *p = std::array::from_fn(|axis| p[axis] + normal[axis] * change);
        }
        positions
    }

    /// All of this happens on the base figure, so it is the same for every body
    /// shape.
    pub fn dress(&self, base: &BaseMesh, outfit: &Outfit) -> Dressed {
        let mut hidden = vec![false; base.positions.len()];
        for garment in outfit.worn() {
            for &position in &self.get(garment).hides {
                hidden[usize::from(position)] = true;
            }
        }
        let garments = outfit.worn().map(|garment| {
            let mesh = &self.get(garment).mesh;
            let overlap = match garment.slot() {
                Slot::Shoes => TROUSERS_OVERLAP,
                _ => TOP_OVERLAP,
            };
            let hem = self.hem_above(garment.slot(), outfit);
            let limit = hem.map(|hem| hem + overlap);
            let mesh = match limit {
                Some(limit) => {
                    let covered: Vec<bool> = mesh.positions.iter().map(|p| p[1] > limit).collect();
                    mesh.without(&covered)
                }
                None => mesh.clone(),
            };
            (garment, mesh)
        });
        Dressed {
            garments: garments.collect(),
            body: base.without(&hidden),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, Morpher, Param, mesh::bounds, presets::PRESETS};

    fn dressed(garments: &[Garment]) -> Outfit {
        let mut outfit = Outfit::default();
        for &garment in garments {
            outfit.wear(garment);
        }
        outfit
    }

    #[test]
    fn garments_sit_where_they_belong() {
        let morpher = Morpher::embedded().unwrap();
        for preset in PRESETS {
            let figure = morpher.figure(&preset.character());
            let height = bounds(&figure.positions).1[1];
            for &garment in Garment::ALL {
                let positions = morpher.wardrobe().get(garment).fit(&figure);
                let (low, high) = bounds(&positions);
                let [from, to] = match garment.slot() {
                    Slot::Hair => [0.45, 1.08],
                    Slot::Top => [0.4, 0.92],
                    Slot::Bottom => [0.02, 0.7],
                    Slot::Shoes => [-0.04, 0.2],
                    Slot::Brows | Slot::Lashes => [0.86, 0.98],
                };
                assert!(
                    low[1] >= from * height && high[1] <= to * height,
                    "{garment:?}: {} to {} of {height}",
                    low[1],
                    high[1]
                );
                assert!((low[0] + high[0]).abs() < 0.1, "{garment:?} is off-centre");
            }
        }
    }

    #[test]
    fn shoes_stand_on_the_floor() {
        let morpher = Morpher::embedded().unwrap();
        for shoes in [
            Garment::Sneakers,
            Garment::LeatherShoes,
            Garment::CasualShoes,
        ] {
            let mut character = Character::default();
            character.set(Param::Height, 0.7);
            let barefoot = morpher.figure(&character);
            character.outfit.wear(shoes);
            let figure = morpher.figure(&character);
            let positions = morpher.wardrobe().get(shoes).fit(&figure);
            assert!(bounds(&positions).0[1].abs() < 1e-5);
            assert!((0.0..0.06).contains(&figure.lift), "{}", figure.lift);
            let raised = figure.joints[0][1] - barefoot.joints[0][1];
            assert!((raised - figure.lift).abs() < 1e-5);
        }
    }

    #[test]
    fn covered_layers_are_left_out() {
        let morpher = Morpher::embedded().unwrap();
        let base = morpher.base();
        let dress = |garments: &[Garment]| morpher.wardrobe().dress(base, &dressed(garments));

        let naked = dress(&[]);
        assert_eq!(naked.body, *base);
        assert_eq!(naked.garments.len(), Slot::FACE.len());

        let alone = dress(&[Garment::Jeans]);
        let below = dress(&[Garment::Jeans, Garment::TShirt]);
        let cropped = dress(&[Garment::Jeans, Garment::CropTop]);
        let triangles = |dressed: &Dressed| {
            let jeans = dressed.garments.iter().find(|(g, _)| *g == Garment::Jeans);
            jeans.unwrap().1.triangles.len()
        };
        assert!(triangles(&below) < triangles(&alone));
        assert_eq!(triangles(&cropped), triangles(&alone));
        assert!(below.body.triangles.len() < alone.body.triangles.len());
        assert!(alone.body.triangles.len() < base.triangles.len());
        // Eyes and mouth are never covered.
        assert_eq!(below.body.parts[1..].len(), base.parts[1..].len());
        for (a, b) in below.body.parts[1..].iter().zip(&base.parts[1..]) {
            assert_eq!(a.triangle_count, b.triangle_count);
        }
    }

    #[test]
    fn garments_stay_outside_of_the_skin() {
        let morpher = Morpher::embedded().unwrap();
        for seed in 0..8 {
            let mut character = Character::default();
            character.randomize(crate::Region::BODY, seed);
            let figure = morpher.figure(&character);
            for &garment in Garment::ALL {
                let mesh = morpher.wardrobe().get(garment);
                for ((p, &skin), clearance) in mesh
                    .fit(&figure)
                    .iter()
                    .zip(&mesh.skin)
                    .zip(&mesh.clearance)
                {
                    let skin = usize::from(skin);
                    let height = height_above(*p, figure.anchors[skin], figure.normals[skin]);
                    assert!(height > clearance - 0.001, "{garment:?}: {height}");
                }
            }
        }
    }

    #[test]
    fn skin_near_garments_is_hidden_or_gives_way() {
        let morpher = Morpher::embedded().unwrap();
        let mut character = Character::default();
        let naked = morpher.figure(&character);
        assert_eq!(naked.positions[..], naked.anchors[..naked.positions.len()]);
        for &garment in Garment::ALL {
            let mesh = morpher.wardrobe().get(garment);
            let clothes = matches!(garment.slot(), Slot::Top | Slot::Bottom | Slot::Shoes);
            assert_eq!(mesh.hides.is_empty(), !clothes);
            let face = Slot::FACE.contains(&garment.slot());
            assert_eq!(mesh.tucks.is_empty(), face, "{garment:?}");
        }
        character.outfit.wear(Garment::LongHair);
        let figure = morpher.figure(&character);
        for &(position, amount) in &morpher.wardrobe().get(Garment::LongHair).tucks {
            let position = usize::from(position);
            let (moved, normal) = (figure.positions[position], figure.normals[position]);
            let height = height_above(moved, naked.positions[position], normal);
            assert!((height + amount).abs() < 1e-5);
        }
    }

    #[test]
    fn garments_face_outwards() {
        let morpher = Morpher::embedded().unwrap();
        for &garment in Garment::ALL {
            let garment_mesh = morpher.wardrobe().get(garment);
            let mesh = &garment_mesh.mesh;
            assert!(mesh.parts[0].name == TINTED && mesh.parts[0].triangle_count > 0);
            if matches!(garment.slot(), Slot::Hair | Slot::Brows | Slot::Lashes) {
                // Strands may face any way.
                continue;
            }
            let normals = mesh.normals(&mesh.positions);
            let body = morpher.base().normals(&morpher.base().positions);
            // Compare with the skin right below.
            let outward = mesh
                .positions
                .iter()
                .zip(&normals)
                .filter(|(p, n)| {
                    let skin = nearest(&morpher.base().positions, **p);
                    (0..3).map(|i| n[i] * body[skin][i]).sum::<f32>() > 0.0
                })
                .count();
            assert!(outward * 10 > mesh.positions.len() * 7, "{garment:?}");
        }
    }

    fn nearest(points: &[[f32; 3]], to: [f32; 3]) -> usize {
        let distance = |p: &[f32; 3]| (0..3).map(|i| (p[i] - to[i]).powi(2)).sum::<f32>();
        (0..points.len())
            .min_by(|&a, &b| distance(&points[a]).total_cmp(&distance(&points[b])))
            .unwrap()
    }
}
