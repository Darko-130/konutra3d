//! Fits hair, clothes and shoes to a figure.
//!
//! Every position of a garment hangs on three positions of the figure or of
//! invisible helper geometry around it, which moves with the same sliders. That
//! way garments follow every body shape.

use crate::{
    asset::AssetError,
    mesh::{BaseMesh, bounds},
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
/// Socks lie even closer to the skin inside of shoes.
const IN_SHOES: f32 = 0.0015;
/// Hair keeps this distance to the hat above it.
const BELOW_HAT: f32 = 0.004;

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
const MAX_PUSH: f32 = 0.06;
/// Clothes keep this distance to the skin, and hair if it had it before.
const MIN_CLEARANCE: f32 = 0.003;
const FULL_CLEARANCE: f32 = 0.006;
/// Distance of glasses to the brows.
const OFF_THE_FACE: f32 = 0.001;
/// Lowest a dress can be.
const ON_FLOOR: f32 = 0.002;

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

    /// Glasses move forward as a whole until brows and cheeks do not reach through.
    fn move_off_the_face(&self, positions: &mut [[f32; 3]], figure: &Figure) {
        let points = positions.iter().zip(&self.skin);
        let needed = points.filter_map(|(p, &skin)| {
            let skin = usize::from(skin);
            let normal = figure.normals[skin];
            let missing = OFF_THE_FACE - height_above(*p, figure.anchors[skin], normal);
            // The temples stay beside the head.
            (normal[2] > 0.6).then_some(missing / normal[2])
        });
        let forward = needed.fold(0.0, f32::max).min(MAX_PUSH);
        for p in positions {
            p[2] += forward;
        }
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

/// Skin this close to the middle of the head belongs to it.
const HEAD: f32 = 0.2;

/// Inner side of a hat as seen from the middle of the head.
struct Dome {
    centre: [f32; 3],
    /// How far hair may reach by direction, in rows from bottom to top.
    radii: Vec<f32>,
    /// Whether the hat is in this direction.
    covered: Vec<bool>,
}

impl Dome {
    const COLUMNS: usize = 48;
    const ROWS: usize = 24;

    fn new(centre: [f32; 3], hat: &BaseMesh, positions: &[[f32; 3]], skin: &[[f32; 3]]) -> Self {
        let mut radii = vec![f32::INFINITY; Self::COLUMNS * Self::ROWS];
        for triangle in &hat.triangles {
            let [a, b, c] = triangle.map(|v| positions[hat.vertices[v as usize].position as usize]);
            let edges = [sub(b, a), sub(c, a)];
            // Points on the triangle, at most a centimetre apart.
            let longest = edges.map(length).into_iter().fold(0.0, f32::max);
            let steps = (longest / 0.01).ceil().max(1.0) as usize;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let [u, v] = [i, j].map(|x| x as f32 / steps as f32);
                    let p = std::array::from_fn(|x| a[x] + edges[0][x] * u + edges[1][x] * v);
                    let way = sub(p, centre);
                    let [column, row] = Self::direction(way).map(|x| x.round() as usize);
                    let radius = &mut radii[Self::index(column, row)];
                    *radius = radius.min(length(way));
                }
            }
        }
        // Directions lie close together at the top, so some have no point.
        for row in Self::ROWS * 3 / 4..Self::ROWS {
            let row = &mut radii[Self::index(0, row)..][..Self::COLUMNS];
            let least = row.iter().copied().fold(f32::INFINITY, f32::min);
            for radius in row.iter_mut().filter(|radius| radius.is_infinite()) {
                *radius = least;
            }
        }
        let covered = radii.iter().map(|radius| radius.is_finite()).collect();
        // Around the edge the limit rises, so that hair comes out smoothly.
        for rise in [1.2, 1.5, 2.0] {
            Self::fill(&mut radii, rise, f32::INFINITY, f32::min);
        }
        // Hair may touch the hat rather than disappear in the head.
        let mut head = vec![0.0f32; radii.len()];
        for &p in skin {
            let way = sub(p, centre);
            if length(way) < HEAD {
                let [column, row] = Self::direction(way).map(|x| x.round() as usize);
                let radius = &mut head[Self::index(column, row)];
                *radius = radius.max(length(way));
            }
        }
        for _ in 0..3 {
            Self::fill(&mut head, 1.0, 0.0, f32::max);
        }
        for (radius, head) in radii.iter_mut().zip(head) {
            *radius = (*radius - BELOW_HAT).max((head + BELOW_HAT).min(*radius));
        }
        Self {
            centre,
            radii,
            covered,
        }
    }

    /// Fills empty directions from those beside them.
    fn fill(radii: &mut [f32], factor: f32, empty: f32, choose: fn(f32, f32) -> f32) {
        let before = radii.to_vec();
        for row in 0..Self::ROWS {
            for column in 0..Self::COLUMNS {
                let radius = &mut radii[Self::index(column, row)];
                if *radius == empty {
                    let beside = [
                        (column + 1, row),
                        (column + Self::COLUMNS - 1, row),
                        (column, (row + 1).min(Self::ROWS - 1)),
                        (column, row.saturating_sub(1)),
                    ];
                    let beside = beside.map(|(column, row)| before[Self::index(column, row)]);
                    *radius = beside.into_iter().fold(empty, choose) * factor;
                }
            }
        }
    }

    /// Column and row of a direction, with fractions.
    fn direction(way: [f32; 3]) -> [f32; 2] {
        use std::f32::consts::{PI, TAU};
        let around = way[0].atan2(way[2]) / TAU + 0.5;
        let up = way[1].atan2(way[0].hypot(way[2])) / PI + 0.5;
        [around * Self::COLUMNS as f32, up * (Self::ROWS - 1) as f32]
    }

    fn index(column: usize, row: usize) -> usize {
        row * Self::COLUMNS + column % Self::COLUMNS
    }

    fn keep_inside(&self, p: [f32; 3]) -> [f32; 3] {
        let way = sub(p, self.centre);
        let distance = length(way);
        let [column, row] = Self::direction(way);
        let [x, y] = [column, row].map(|x| x.floor() as usize);
        let above = (y + 1).min(Self::ROWS - 1);
        let [right, up] = [column.fract(), row.fract()];
        let mut limit = 0.0;
        for (column, row, share) in [
            (x, y, (1.0 - right) * (1.0 - up)),
            (x + 1, y, right * (1.0 - up)),
            (x, above, (1.0 - right) * up),
            (x + 1, above, right * up),
        ] {
            if share > 0.0 {
                limit += self.radii[Self::index(column, row)] * share;
            }
        }
        if distance <= limit {
            return p;
        }
        let nearest = Self::index(column.round() as usize, row.round() as usize);
        // Long hair that hangs down far from the head stays as it is.
        let free = match self.covered[nearest] {
            true => 0.0,
            false => ((distance - HEAD) / 0.08 + 1.0).clamp(0.0, 1.0),
        };
        let limit = limit.min(distance) * (1.0 - free) + distance * free;
        std::array::from_fn(|axis| self.centre[axis] + way[axis] * limit / distance)
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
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
            let clothes = [
                Slot::Dress,
                Slot::Top,
                Slot::Bottom,
                Slot::Socks,
                Slot::Shoes,
            ]
            .contains(&id.slot());
            // Hats and glasses would lose their form.
            let stiff = matches!(id.slot(), Slot::Hat | Slot::Glasses);
            garment.clearance = garment
                .hang(&figure.anchors)
                .iter()
                .zip(&garment.skin)
                .map(|(&p, &skin)| {
                    let skin = usize::from(skin);
                    let gap = height_above(p, figure.anchors[skin], figure.normals[skin]);
                    // Roots of hair may stay in the skin.
                    let least = if clothes { MIN_CLEARANCE } else { gap };
                    if stiff {
                        return f32::MIN;
                    }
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
            Slot::Shoes | Slot::Socks => Slot::Bottom,
            _ => return None,
        };
        // Below a skirt everything moves freely.
        let above = outfit.get(above).filter(|garment| !garment.is_skirt())?;
        Some(hem(&self.get(above).mesh))
    }

    /// Positions of a garment as part of an outfit.
    pub fn fit(&self, garment: Garment, outfit: &Outfit, figure: &Figure) -> Vec<[f32; 3]> {
        let mesh = self.get(garment);
        let mut positions = mesh.fit(figure);
        let covered_from = self.hem_above(garment.slot(), outfit);
        // The upper layer gives way where there is something below it.
        let covers_up_to = match garment.slot() {
            Slot::Top => outfit.get(Slot::Bottom).map(|_| TOP_OVERLAP),
            Slot::Bottom if !garment.is_skirt() => outfit
                .get(Slot::Shoes)
                .or(outfit.get(Slot::Socks))
                .map(|_| TROUSERS_OVERLAP),
            _ => None,
        };
        if garment.slot() == Slot::Hair
            && let Some(hat) = outfit.get(Slot::Hat)
        {
            self.press_below(hat, &mut positions, figure);
        }
        if garment.slot() == Slot::Glasses {
            mesh.move_off_the_face(&mut positions, figure);
        }
        let shoes = outfit.get(Slot::Shoes);
        let shoes = shoes.filter(|_| garment.slot() == Slot::Socks);
        let shoes_up_to = shoes.map(|shoes| bounds(&self.get(shoes).mesh.positions).1[1]);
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
            if let Some(top) = shoes_up_to {
                let below = ((top - base[1]) / 0.015 + 0.5).clamp(0.0, 1.0);
                change -= (height + change - IN_SHOES).clamp(0.0, MAX_PUSH) * below;
            }
            *p = std::array::from_fn(|axis| p[axis] + normal[axis] * change);
            if garment.slot() == Slot::Dress {
                // A long gown lies on the floor instead of reaching into it.
                p[1] = p[1].max(ON_FLOOR);
            }
        }
        positions
    }

    /// Flattens hair where a hat needs the room.
    fn press_below(&self, hat: Garment, positions: &mut [[f32; 3]], figure: &Figure) {
        let hat = self.get(hat);
        let scalp = hat
            .hides
            .iter()
            .map(|&skin| figure.anchors[usize::from(skin)]);
        let sum = scalp.fold([0.0; 3], add);
        let centre = sum.map(|x| x / hat.hides.len().max(1) as f32);
        let dome = Dome::new(
            centre,
            &hat.mesh,
            &hat.fit(figure),
            &figure.anchors[..figure.normals.len()],
        );
        for p in positions {
            *p = dome.keep_inside(*p);
        }
    }

    /// Positions of a garment that another one hides completely.
    fn covered(&self, garment: Garment, outfit: &Outfit) -> Vec<bool> {
        let mesh = self.get(garment);
        let overlap = match garment.slot() {
            Slot::Shoes | Slot::Socks => TROUSERS_OVERLAP,
            _ => TOP_OVERLAP,
        };
        let limit = self.hem_above(garment.slot(), outfit);
        let limit = limit.map_or(f32::MAX, |hem| hem + overlap);
        let above = match garment.slot() {
            Slot::Hair => outfit.get(Slot::Hat),
            Slot::Socks => outfit.get(Slot::Shoes),
            _ => None,
        };
        let hides = above.map_or(&[][..], |above| &self.get(above).hides);
        let positions = mesh.mesh.positions.iter().zip(&mesh.skin);
        positions
            .map(|(p, skin)| p[1] > limit || hides.contains(skin))
            .collect()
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
            let covered = self.covered(garment, outfit);
            (garment, self.get(garment).mesh.without(&covered))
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
    use crate::{Character, Morpher, Param, presets::PRESETS};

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
                let outfit = Outfit::default();
                let positions = morpher.wardrobe().fit(garment, &outfit, &figure);
                let (low, high) = bounds(&positions);
                let [from, to] = match garment.slot() {
                    Slot::Hair => [0.45, 1.08],
                    Slot::Beard => [0.7, 0.95],
                    Slot::Hat => [0.8, 1.25],
                    Slot::Glasses => [0.86, 0.98],
                    Slot::Dress => [-0.02, 0.92],
                    Slot::Socks => [-0.02, 0.45],
                    Slot::Top => [0.4, 0.92],
                    Slot::Bottom => [0.02, 0.7],
                    Slot::Shoes => [-0.04, 0.3],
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
        for shoes in Garment::of(Slot::Shoes) {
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
                let positions = mesh.fit(&figure);
                let points = positions.iter().zip(&mesh.skin).zip(&mesh.clearance);
                let missing = points.map(|((p, &skin), clearance)| {
                    let skin = usize::from(skin);
                    clearance - height_above(*p, figure.anchors[skin], figure.normals[skin])
                });
                let missing: Vec<f32> = missing.filter(|&missing| missing > 0.001).collect();
                // Wide sleeves may need more than the greatest push.
                assert!(
                    missing.len() * 100 <= positions.len() && missing.iter().all(|&x| x < 0.04),
                    "{garment:?}: {missing:?}"
                );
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
            let on_face = Slot::FACE.contains(&garment.slot())
                || matches!(garment.slot(), Slot::Beard | Slot::Glasses);
            let open = on_face || garment.slot() == Slot::Hair;
            assert_eq!(mesh.hides.is_empty(), open, "{garment:?}");
            assert_eq!(mesh.tucks.is_empty(), on_face, "{garment:?}");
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
    fn hair_stays_below_hats() {
        let morpher = Morpher::embedded().unwrap();
        let wardrobe = morpher.wardrobe();
        let figure = morpher.figure(&Character::default());
        for hat in Garment::of(Slot::Hat) {
            let above = |hair: &[[f32; 3]]| {
                let top = bounds(&wardrobe.get(hat).fit(&figure)).1[1];
                (bounds(hair).1[1] - top).max(0.0)
            };
            for hair in Garment::of(Slot::Hair) {
                let outfit = dressed(&[hair, hat]);
                let pressed = wardrobe.fit(hair, &outfit, &figure);
                assert!(above(&pressed) < 0.005, "{hair:?} below {hat:?}");
                let free = wardrobe.fit(hair, &dressed(&[hair]), &figure);
                // Tips that hang below the hat stay where they are.
                let [low, before] = [&pressed, &free].map(|p| bounds(p).0[1]);
                assert!(
                    low < before + 0.08,
                    "{hair:?} below {hat:?}: {low} {before}"
                );
            }
        }
    }

    #[test]
    fn garments_face_outwards() {
        let morpher = Morpher::embedded().unwrap();
        for &garment in Garment::ALL {
            let garment_mesh = morpher.wardrobe().get(garment);
            let mesh = &garment_mesh.mesh;
            assert!(mesh.parts[0].name == TINTED && mesh.parts[0].triangle_count > 0);
            if garment.has_transparency() || garment.slot() == Slot::Glasses {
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
            // Hats, boots and wide sleeves also have an inner side.
            assert!(outward * 10 > mesh.positions.len() * 4, "{garment:?}");
        }
    }

    fn nearest(points: &[[f32; 3]], to: [f32; 3]) -> usize {
        let distance = |p: &[f32; 3]| (0..3).map(|i| (p[i] - to[i]).powi(2)).sum::<f32>();
        (0..points.len())
            .min_by(|&a, &b| distance(&points[a]).total_cmp(&distance(&points[b])))
            .unwrap()
    }
}
