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
use std::borrow::Cow;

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
/// Skin keeps this distance to the hair that a hat presses down.
const BELOW_HAIR: f32 = 0.009;
/// Hair is left out below a hat down to this far from its top.
const TOP_OF_HAIR: f32 = 0.06;
/// A tight hat presses hair at most this deep into the head.
const PRESSED: f32 = 0.006;
/// The face takes up this share of a turn to each side, and hair keeps this
/// distance to it.
const FACE: f32 = 0.17;
const BEFORE_FACE: f32 = 0.01;
/// Parts of a hat this deep inside of the forehead do not press on hair.
const IN_FOREHEAD: f32 = 0.003;
/// A ponytail begins this far from the head, and slides down by this much at
/// most to come out below a hat.
const TAIL: f32 = 0.03;
const MAX_SLIDE: f32 = 0.09;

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
        let mut positions = self.hang(&figure.anchors, &figure.relaxed);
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
    fn hang(&self, anchors: &[[f32; 3]], relaxed: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let at = |anchor: u16| anchors[usize::from(anchor)];
        let size: [f32; 3] = std::array::from_fn(|axis| {
            let [a, b] = self.spans[axis].map(|anchor| relaxed[usize::from(anchor)][axis]);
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

/// Parts of a hat that are this much farther away than its edge above them hang
/// down freely.
const HANGING: f32 = 1.25;

/// Inner side of a hat as seen from the middle of the head.
#[derive(Debug, Clone)]
pub(crate) struct Dome {
    centre: [f32; 3],
    /// How far hair may reach by direction, in rows from bottom to top.
    radii: Vec<f32>,
    /// How far the head reaches, without the ears.
    head: Vec<f32>,
    /// Whether the hat is in this direction.
    covered: Vec<bool>,
}

impl Dome {
    const COLUMNS: usize = 48;
    const ROWS: usize = 24;

    fn new(centre: [f32; 3], hat: &BaseMesh, positions: &[[f32; 3]], skin: &[[f32; 3]]) -> Self {
        let in_face = |i: usize| {
            let around = (i % Self::COLUMNS) as f32 / Self::COLUMNS as f32 - 0.5;
            around.abs() < FACE
        };
        let full = Self::head(centre, skin);
        let mut radii = vec![f32::INFINITY; Self::COLUMNS * Self::ROWS];
        sample(hat, positions, 0.01, |p| {
            let way = sub(p, centre);
            let [column, row] = Self::direction(way).map(|x| x.round() as usize);
            let index = Self::index(column, row);
            // Lining inside of the forehead is out of sight.
            if in_face(index) && length(way) < full[index] - IN_FOREHEAD {
                return;
            }
            radii[index] = radii[index].min(length(way));
        });
        // Directions lie close together at the top, so some have no point.
        for row in Self::ROWS * 3 / 4..Self::ROWS {
            let row = &mut radii[Self::index(0, row)..][..Self::COLUMNS];
            let least = row.iter().copied().fold(f32::INFINITY, f32::min);
            for radius in row.iter_mut().filter(|radius| radius.is_infinite()) {
                *radius = least;
            }
        }
        // What hangs down from the hat, like a bobble, is no wall.
        for column in 0..Self::COLUMNS {
            let mut wall = f32::INFINITY;
            let mut ended = false;
            for row in (0..Self::ROWS / 2).rev() {
                let radius = &mut radii[Self::index(column, row)];
                ended |= *radius > wall * HANGING;
                wall = *radius;
                if ended {
                    *radius = f32::INFINITY;
                }
            }
        }
        let covered: Vec<bool> = radii.iter().map(|radius| radius.is_finite()).collect();
        // The narrowest spot around counts, so that hair does not cut through edges.
        let mut exact = radii.clone();
        Self::fill(&mut exact, 1.0);
        Self::narrow(&mut radii);
        // Below the edge the limit rises, so that hair comes out smoothly.
        for rise in [1.1, 1.2, 1.3, 1.6] {
            Self::fill(&mut radii, rise);
        }
        let mut head = full.clone();
        Self::narrow(&mut head);
        for ((radius, head), exact) in radii.iter_mut().zip(&head).zip(exact) {
            // Hair stays on the head as far as the hat has room for it.
            let on_head = (head + BELOW_HAT).min(exact - 0.001);
            *radius = (*radius - BELOW_HAT).max(on_head).max(head - PRESSED);
        }
        // Bangs hang in front of the face, which does not give way.
        for (i, radius) in radii.iter_mut().enumerate().filter(|(i, _)| !covered[*i]) {
            if in_face(i) {
                *radius = radius.max(full[i] + BEFORE_FACE);
            }
        }
        Self {
            centre,
            radii,
            head,
            covered,
        }
    }

    /// How far the head reaches in each direction.
    fn head(centre: [f32; 3], skin: &[[f32; 3]]) -> Vec<f32> {
        let mut radii = vec![f32::INFINITY; Self::COLUMNS * Self::ROWS];
        for &p in skin {
            let way = sub(p, centre);
            let distance = length(way);
            if distance < HEAD {
                let [column, row] = Self::direction(way).map(|x| x.round() as usize);
                let radius = &mut radii[Self::index(column, row)];
                *radius = match radius.is_finite() {
                    true => radius.max(distance),
                    false => distance,
                };
            }
        }
        for _ in 0..3 {
            Self::fill(&mut radii, 1.0);
        }
        for radius in &mut radii {
            if radius.is_infinite() {
                *radius = 0.0;
            }
        }
        radii
    }

    /// Gives each direction the smallest value of those around it.
    fn narrow(radii: &mut [f32]) {
        let exact = radii.to_vec();
        for row in 0..Self::ROWS {
            for column in 0..Self::COLUMNS {
                let radius = &mut radii[Self::index(column, row)];
                if radius.is_infinite() {
                    continue;
                }
                for row in row.saturating_sub(1)..=(row + 1).min(Self::ROWS - 1) {
                    for column in column + Self::COLUMNS - 1..=column + Self::COLUMNS + 1 {
                        *radius = radius.min(exact[Self::index(column, row)]);
                    }
                }
            }
        }
    }

    /// Fills empty directions from those beside them.
    fn fill(radii: &mut [f32], factor: f32) {
        let before = radii.to_vec();
        for row in 0..Self::ROWS {
            for column in 0..Self::COLUMNS {
                let radius = &mut radii[Self::index(column, row)];
                if radius.is_infinite() {
                    let beside = [
                        (column + 1, row),
                        (column + Self::COLUMNS - 1, row),
                        (column, (row + 1).min(Self::ROWS - 1)),
                        (column, row.saturating_sub(1)),
                    ];
                    let beside = beside.map(|(column, row)| before[Self::index(column, row)]);
                    *radius = beside.into_iter().fold(f32::INFINITY, f32::min) * factor;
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

    /// How far hair may reach in a direction.
    fn limit(&self, way: [f32; 3]) -> f32 {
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
        limit
    }

    /// 0 for what is below the hat, and rising to 1 beside it.
    fn free(&self, p: [f32; 3]) -> f32 {
        let [column, row] = Self::direction(sub(p, self.centre));
        let [x, y] = [column, row].map(|x| x.floor() as usize);
        let above = (y + 1).min(Self::ROWS - 1);
        let open = |x, y| f32::from(u8::from(!self.covered[Self::index(x, y)]));
        let [right, up] = [column.fract(), row.fract()];
        (open(x, y) * (1.0 - right) + open(x + 1, y) * right) * (1.0 - up)
            + (open(x, above) * (1.0 - right) + open(x + 1, above) * right) * up
    }

    /// Moves a ponytail down as a whole until it comes out below the hat.
    fn slide_tail(&self, hair: &mut [[f32; 3]]) {
        let share = |way: [f32; 3]| {
            let [column, row] = Self::direction(way).map(|x| x.round() as usize);
            let beyond = length(way) - self.head[Self::index(column, row)];
            match way[2] < 0.0 {
                true => ((beyond - TAIL) / 0.03).clamp(0.0, 1.0),
                false => 0.0,
            }
        };
        let needed = hair.iter().map(|&p| {
            let way = sub(p, self.centre);
            let column = Self::direction(way)[0].round() as usize;
            let edge = (0..Self::ROWS).find(|&row| self.covered[Self::index(column, row)]);
            let Some(edge) = edge.filter(|_| share(way) == 1.0) else {
                return 0.0;
            };
            let up = (edge as f32 - 1.0) / (Self::ROWS - 1) as f32 - 0.5;
            way[1] - (up * std::f32::consts::PI).tan() * way[0].hypot(way[2])
        });
        let slide = needed.fold(0.0, f32::max).min(MAX_SLIDE);
        for p in hair {
            p[1] -= slide * share(sub(*p, self.centre));
        }
    }

    /// Moves skin below the hair that the hat presses down.
    fn below_hair(&self, p: [f32; 3]) -> [f32; 3] {
        let way = sub(p, self.centre);
        let distance = length(way);
        let limit = self.limit(way) - BELOW_HAIR;
        if distance <= limit || distance > HEAD {
            return p;
        }
        std::array::from_fn(|axis| self.centre[axis] + way[axis] * limit / distance)
    }

    /// Moves hair below the hat.
    fn keep_inside(&self, p: [f32; 3]) -> [f32; 3] {
        let way = sub(p, self.centre);
        let distance = length(way);
        let limit = self.limit(way);
        if distance <= limit {
            return p;
        }
        let [column, row] = Self::direction(way);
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

/// Visits points on all triangles that are at most `step` apart.
fn sample(mesh: &BaseMesh, positions: &[[f32; 3]], step: f32, mut visit: impl FnMut([f32; 3])) {
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|v| positions[mesh.vertices[v as usize].position as usize]);
        let edges = [sub(b, a), sub(c, a)];
        let longest = edges.map(length).into_iter().fold(0.0, f32::max);
        let steps = (longest / step).ceil().max(1.0) as usize;
        for i in 0..=steps {
            for j in 0..=steps - i {
                let [u, v] = [i, j].map(|x| x as f32 / steps as f32);
                visit(std::array::from_fn(|x| {
                    a[x] + edges[0][x] * u + edges[1][x] * v
                }));
            }
        }
    }
}

/// Front of glasses as seen from ahead: how far they reach forward.
struct Shield {
    corner: [f32; 2],
    columns: usize,
    /// Rows of cells from bottom to top; −∞ where hair is free.
    reach: Vec<f32>,
}

impl Shield {
    /// Side of a cell.
    const CELL: f32 = 0.004;
    /// Hair keeps this distance to the glasses in front of it.
    const GAP: f32 = 0.005;
    /// Hair is held off as far around the glasses, because its triangles are long,
    /// and then comes back to the face by `SLOPE`.
    const PLATEAU: f32 = 0.012;
    const SLOPE: f32 = 0.7;
    const MARGIN: f32 = 0.06;
    /// Hair farther behind the front than this lies beside or behind the head.
    const BEHIND: [f32; 2] = [0.03, 0.055];

    fn new(glasses: &BaseMesh, positions: &[[f32; 3]]) -> Self {
        let (low, high) = bounds(positions);
        let front = high[2] - 0.045;
        let corner = [low[0] - Self::MARGIN, low[1] - Self::MARGIN];
        let [columns, rows] =
            [0, 1].map(|x| ((high[x] + Self::MARGIN - corner[x]) / Self::CELL) as usize + 2);
        let mut points = vec![f32::NEG_INFINITY; columns * rows];
        sample(glasses, positions, Self::CELL, |p| {
            // Not the temples, which run back to the ears.
            if p[2] > front {
                let [x, y] = [0, 1].map(|x| ((p[x] - corner[x]) / Self::CELL) as usize);
                let point = &mut points[y * columns + x];
                *point = point.max(p[2]);
            }
        });
        let radius = (Self::MARGIN / Self::CELL) as usize;
        let mut reach = vec![f32::NEG_INFINITY; points.len()];
        for (index, &point) in points.iter().enumerate().filter(|(_, p)| p.is_finite()) {
            let [x, y] = [index % columns, index / columns];
            for row in y.saturating_sub(radius)..(y + radius + 1).min(rows) {
                for column in x.saturating_sub(radius)..(x + radius + 1).min(columns) {
                    let away = (column.abs_diff(x) as f32).hypot(row.abs_diff(y) as f32);
                    let away = (away * Self::CELL - Self::PLATEAU).max(0.0);
                    let cell = &mut reach[row * columns + column];
                    *cell = cell.max(point + Self::GAP - away * Self::SLOPE);
                }
            }
        }
        Self {
            corner,
            columns,
            reach,
        }
    }

    /// Moves hair that hangs into the glasses in front of them. `sides` names the
    /// halves of the face where it does, right one first, and `free` how much of the way it may go.
    fn keep_in_front(&self, p: &mut [f32; 3], sides: [bool; 2], free: f32) {
        /// Layers of hair stay in their order within this depth.
        const LAYERS: f32 = 0.004;
        /// A strand ends smoothly this far in the other half of the face.
        const ACROSS: f32 = 0.03;
        let across = match sides {
            [true, true] => 1.0,
            [true, false] => 1.0 - p[0] / ACROSS,
            [false, true] => 1.0 + p[0] / ACROSS,
            [false, false] => return,
        };
        let place = [0, 1].map(|x| (p[x] - self.corner[x]) / Self::CELL);
        let rows = self.reach.len() / self.columns;
        if place[0] < 0.0 || place[1] < 0.0 {
            return;
        }
        let [x, y] = place.map(|x| x as usize);
        if x + 1 >= self.columns || y + 1 >= rows {
            return;
        }
        let [right, up] = place.map(f32::fract);
        let at = |x: usize, y: usize| self.reach[y * self.columns + x];
        let reach = (at(x, y) * (1.0 - right) + at(x + 1, y) * right) * (1.0 - up)
            + (at(x, y + 1) * (1.0 - right) + at(x + 1, y + 1) * right) * up;
        if !reach.is_finite() {
            return;
        }
        let missing = reach - p[2];
        let [near, far] = Self::BEHIND;
        let share = ((far - missing) / (far - near)).clamp(0.0, 1.0);
        let moved = reach + LAYERS * (-missing / LAYERS).exp().ln_1p();
        p[2] += (moved - p[2]) * share * across.clamp(0.0, 1.0) * free;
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
        let all = [base.positions.as_slice(), &self.helpers].concat();
        let figure = Figure {
            relaxed: all.clone(),
            anchors: all,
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
            // They would lose their form.
            let stiff = matches!(id.slot(), Slot::Hat | Slot::Glasses | Slot::Teeth);
            garment.clearance = garment
                .hang(&figure.anchors, &figure.relaxed)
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
    pub(crate) fn tuck(
        &self,
        outfit: &Outfit,
        positions: &mut [[f32; 3]],
        normals: &[[f32; 3]],
        hat: Option<&Dome>,
    ) {
        let mut amounts = vec![0.0f32; positions.len()];
        // The hair decides how far this skin has to go below the hat.
        let below_hair = hat.and(outfit.get(Slot::Hair));
        let below_hair = below_hair.map_or(&[][..], |hair| &self.get(hair).hides);
        for garment in outfit.worn() {
            for &(position, amount) in &self.get(garment).tucks {
                if hat.is_some()
                    && garment.slot() == Slot::Hat
                    && below_hair.binary_search(&position).is_ok()
                {
                    continue;
                }
                let most = &mut amounts[usize::from(position)];
                *most = most.max(amount);
            }
        }
        for ((p, normal), amount) in positions.iter_mut().zip(normals).zip(amounts) {
            *p = std::array::from_fn(|axis| p[axis] - normal[axis] * amount);
        }
        if let Some(hat) = hat {
            for &position in below_hair {
                let p = &mut positions[usize::from(position)];
                *p = hat.below_hair(*p);
            }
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
        if garment.slot() == Slot::Hair {
            let dome = outfit.get(Slot::Hat).map(|hat| match &figure.hat {
                Some(dome) => Cow::Borrowed(dome),
                None => Cow::Owned(self.dome(hat, figure)),
            });
            if let Some(dome) = &dome {
                if garment == Garment::Ponytail {
                    dome.slide_tail(&mut positions);
                }
                for p in &mut positions {
                    *p = dome.keep_inside(*p);
                }
            }
            if let Some(glasses) = outfit.get(Slot::Glasses)
                && let Some(sides) = garment.covers_eyes()
            {
                let glasses = self.get(glasses);
                let mut worn = glasses.fit(figure);
                glasses.move_off_the_face(&mut worn, figure);
                let shield = Shield::new(&glasses.mesh, &worn);
                for p in &mut positions {
                    // Hair below the hat would come out through it.
                    let free = dome.as_ref().map_or(1.0, |dome| dome.free(*p));
                    shield.keep_in_front(p, sides, free);
                }
            }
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
                // Shoes push the skin inwards.
                let ground = height_above(figure.positions[skin], figure.anchors[skin], normal);
                change -= (height + change - ground - IN_SHOES).clamp(0.0, MAX_PUSH) * below;
            }
            *p = std::array::from_fn(|axis| p[axis] + normal[axis] * change);
            if garment.slot() == Slot::Dress {
                // A long gown lies on the floor instead of reaching into it.
                p[1] = p[1].max(ON_FLOOR);
            }
        }
        positions
    }

    /// The room for hair below a hat.
    pub(crate) fn dome(&self, hat: Garment, figure: &Figure) -> Dome {
        // The flat cap hides too little skin to find the middle of the head.
        let scalp = &match hat {
            Garment::FlatCap => self.get(Garment::BaseballCap),
            _ => self.get(hat),
        }
        .hides;
        let hat = self.get(hat);
        let sum = scalp
            .iter()
            .map(|&skin| figure.anchors[usize::from(skin)])
            .fold([0.0; 3], add);
        let centre = sum.map(|x| x / scalp.len().max(1) as f32);
        Dome::new(
            centre,
            &hat.mesh,
            &hat.fit(figure),
            &figure.anchors[..figure.normals.len()],
        )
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
            Slot::Socks => outfit.get(Slot::Shoes),
            // Only at the top, because bangs hang in front of covered skin.
            Slot::Hair => outfit.get(Slot::Hat),
            _ => None,
        };
        let hides = above.map_or(&[][..], |above| &self.get(above).hides);
        let from = match garment.slot() {
            Slot::Hair => bounds(&mesh.mesh.positions).1[1] - TOP_OF_HAIR,
            _ => f32::MIN,
        };
        let positions = mesh.mesh.positions.iter().zip(&mesh.skin);
        positions
            .map(|(p, skin)| p[1] > limit || p[1] > from && hides.contains(skin))
            .collect()
    }

    /// All of this happens on the base figure, so it is the same for every body
    /// shape.
    pub fn dress(&self, base: &BaseMesh, outfit: &Outfit) -> Dressed {
        // Hair has gaps, so the skin below it stays.
        let covers = outfit.worn().filter(|garment| garment.slot() != Slot::Hair);
        let covers = covers.map(|garment| {
            let mut hidden = vec![false; base.positions.len()];
            for &position in &self.get(garment).hides {
                hidden[usize::from(position)] = true;
            }
            hidden
        });
        let covers: Vec<_> = covers.collect();
        let garments = outfit.worn().map(|garment| {
            let covered = self.covered(garment, outfit);
            (garment, self.get(garment).mesh.without(&covered))
        });
        Dressed {
            garments: garments.collect(),
            body: base.without_any(&covers),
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
                    Slot::Teeth => [0.82, 0.95],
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
    fn expressions_only_move_what_is_on_the_face() {
        let morpher = Morpher::embedded().unwrap();
        let on_face = [Slot::FACE, [Slot::Beard, Slot::Glasses, Slot::Hair]].concat();
        for &garment in Garment::ALL {
            if on_face.contains(&garment.slot()) {
                continue;
            }
            let mut character = Character::default();
            character.outfit.wear(garment);
            let fit = |character: &Character| {
                let figure = morpher.figure(character);
                morpher.wardrobe().fit(garment, &character.outfit, &figure)
            };
            let before = fit(&character);
            character.set(Param::MouthOpen, 1.0);
            // Scarves and hoods may touch the chin.
            let low = |p: &[f32; 3]| p[1] < 1.35;
            for (a, b) in before.iter().zip(&fit(&character)).filter(|(a, _)| low(a)) {
                assert!(
                    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5),
                    "{garment:?} {a:?}"
                );
            }
        }
    }

    #[test]
    fn covered_layers_are_left_out() {
        let morpher = Morpher::embedded().unwrap();
        let base = morpher.base();
        let dress = |garments: &[Garment]| morpher.wardrobe().dress(base, &dressed(garments));

        let naked = dress(&[]);
        // Only the simple teeth below the detailed ones are missing.
        for (a, b) in naked.body.parts.iter().zip(&base.parts) {
            let teeth = b.name.starts_with("teeth");
            let left = if teeth { 0 } else { b.triangle_count };
            assert_eq!(a.triangle_count, left, "{}", b.name);
        }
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
        let base = &naked.body;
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
                // The train of a gown lies freely beside the feet.
                let points = points.filter(|((p, _), _)| !garment.is_skirt() || p[1] > 0.2);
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
            let teeth = garment.slot() == Slot::Teeth;
            assert_eq!(mesh.hides.is_empty(), on_face && !teeth, "{garment:?}");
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
    fn bangs_hang_in_front_of_glasses() {
        let morpher = Morpher::embedded().unwrap();
        for hair in Garment::of(Slot::Hair) {
            let Some(sides) = hair.covers_eyes() else {
                continue;
            };
            for glasses in Garment::of(Slot::Glasses) {
                for hat in [None, Some(Garment::FlatCap), Some(Garment::BaseballCap)] {
                    let mut outfit = dressed(&[hair, glasses]);
                    if let Some(hat) = hat {
                        outfit.wear(hat);
                    }
                    let mut character = PRESETS[0].character();
                    character.outfit = outfit;
                    let figure = morpher.figure(&character);
                    let wardrobe = morpher.wardrobe();
                    let lens = wardrobe.fit(glasses, &outfit, &figure);
                    let front = bounds(&lens).1;
                    // Per cell of 4 mm: how far the glasses reach forward.
                    let cell = |p: [f32; 3]| [0, 1].map(|x| (p[x] / 0.004).floor() as i32);
                    let mut reach = std::collections::HashMap::new();
                    sample(&wardrobe.get(glasses).mesh, &lens, 0.002, |p| {
                        if p[2] > front[2] - 0.03 {
                            let z = reach.entry(cell(p)).or_insert(p[2]);
                            *z = z.max(p[2]);
                        }
                    });
                    let strands = wardrobe.fit(hair, &outfit, &figure);
                    // Only the outermost layer is seen.
                    let mut outside = std::collections::HashMap::new();
                    sample(&wardrobe.get(hair).mesh, &strands, 0.002, |p| {
                        // Hair far behind belongs to the sides of the head.
                        let side = sides[usize::from(p[0] > 0.0)];
                        let inner = p[0].abs() < 0.75 * front[0] && p[2] > front[2] - 0.03;
                        if side && inner && reach.contains_key(&cell(p)) {
                            let z = outside.entry(cell(p)).or_insert(p[2]);
                            *z = z.max(p[2]);
                        }
                    });
                    let behind = outside.iter().filter(|(cell, z)| **z < reach[*cell]);
                    let [behind, all] = [behind.count(), outside.len()];
                    assert!(
                        behind * 5 <= all,
                        "{hair:?} {glasses:?} {hat:?}: {behind} of {all}"
                    );
                }
            }
        }
    }

    #[test]
    fn ears_stay_below_hair_and_hat() {
        let morpher = Morpher::embedded().unwrap();
        for hat in Garment::of(Slot::Hat) {
            let mut character = Character::default();
            character.outfit = dressed(&[Garment::LongHair, hat]);
            let figure = morpher.figure(&character);
            let dome = figure.hat.as_ref().unwrap();
            let hidden = &morpher.wardrobe().get(Garment::LongHair).hides;
            assert!(hidden.is_sorted() && hidden.len() > 500);
            for &skin in hidden {
                let way = sub(figure.positions[usize::from(skin)], dome.centre);
                assert!(length(way) < dome.limit(way), "{skin} below {hat:?}");
            }
            // The body itself keeps its skin below hair.
            let body = morpher
                .wardrobe()
                .dress(morpher.base(), &dressed(&[Garment::LongHair]));
            let bald = morpher.wardrobe().dress(morpher.base(), &dressed(&[]));
            assert_eq!(body.body, bald.body);
        }
    }

    #[test]
    fn a_ponytail_comes_out_below_the_hat() {
        let morpher = Morpher::embedded().unwrap();
        let figure = morpher.figure(&Character::default());
        let fit = |outfit: &Outfit| morpher.wardrobe().fit(Garment::Ponytail, outfit, &figure);
        let free = fit(&dressed(&[Garment::Ponytail]));
        let below = fit(&dressed(&[Garment::Ponytail, Garment::SantaHat]));
        let tips = |hair: &[[f32; 3]]| bounds(hair).0;
        // As a whole, so it is as long as before and does not come closer.
        assert!((tips(&free)[2] - tips(&below)[2]).abs() < 0.01);
        assert!((0.0..=MAX_SLIDE + 0.001).contains(&(tips(&free)[1] - tips(&below)[1])));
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
