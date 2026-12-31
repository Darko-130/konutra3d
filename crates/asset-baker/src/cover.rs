//! Finds out which skin lies below a garment, so that it cannot poke through.

use character_core::{BaseMesh, Garment, Slot, mesh::bounds, wardrobe::GarmentMesh};
use image::GrayAlphaImage;

/// How far a garment may be away from the skin that it covers, in metres.
const REACH: f32 = 0.05;
/// The same for skin that MakeHuman declares covered, for example below a wide
/// shirt.
const LOOSE_REACH: f32 = 0.3;
/// Uncovered spots with fewer positions count as covered.
const ISLAND: usize = 150;
/// Skin this close to the visible part stays, so that no gap opens at a hem.
const BORDER: f32 = 0.018;
/// A skirt can be looked into from below.
const SKIRT_BORDER: f32 = 0.03;
/// The flat cap stands off the forehead and shows its inside from the front.
const FLAT_CAP_BORDER: f32 = 0.045;
/// Gap between skin and garment where skin has to stay.
const CLEARANCE: f32 = 0.007;
/// Hair is no closed surface, so the skin stays and gives way a little more.
const HAIR_CLEARANCE: f32 = 0.006;
/// How far the skin may give way at most.
const MAX_TUCK: f32 = 0.016;
/// Skirts only hide skin between the feet and the crotch, and this far from the
/// middle.
const FEET: f32 = 0.12;
const CROTCH: f32 = 0.52;
const LEGS: f32 = 0.25;

/// Skin of the head is below hair if this much of it lies in front.
const HAIR_REACH: f32 = 0.09;
/// Uncovered spots of the head with fewer positions count as covered.
const EAR: usize = 100;
/// Skin this close to the visible part keeps its form.
const HAIRLINE: f32 = 0.006;
/// Directions from the middle of the head that point this much forward.
const FACE: f32 = 0.75;
/// The head begins here, relative to the height of the figure.
const HEAD: f32 = 0.86;

/// Sets `tucks` and replaces the preliminary `hides`. The garment has to be fitted to the base figure.
/// Skin that is `bare` never counts as covered. With a hair texture, only its opaque areas cover something. Returns the way
/// along the skin to the visible part, for every position.
pub fn cover(
    garment: &mut GarmentMesh,
    id: Garment,
    base: &BaseMesh,
    bare: &[bool],
    hair: Option<&GrayAlphaImage>,
) -> Vec<f32> {
    let normals = base.normals(&base.positions);
    let surface = Surface::new(&garment.mesh, hair);
    let mut skin = vec![false; base.positions.len()];
    for triangle in body(base) {
        for position in triangle {
            skin[position] = true;
        }
    }
    // Signed distance to the garment, positive outside of the skin.
    let mut gaps: Vec<Option<f32>> = (0..base.positions.len())
        .map(|i| {
            let (from, normal) = (base.positions[i], normals[i]);
            if !skin[i] || bare[i] {
                return None;
            }
            let outside = surface.hit(from, normal, REACH);
            let inside = || surface.hit(from, normal.map(|x| -x), 0.02).map(|gap| -gap);
            let loose = || {
                let declared = garment.hides.contains(&(i as u16));
                declared.then(|| surface.hit(from, normal, LOOSE_REACH))?
            };
            outside.or_else(inside).or_else(loose)
        })
        .collect();

    if id.is_skirt() {
        // Legs move freely below a skirt, so the inner thighs go as well, but not
        // hands beside it or feet below it.
        let (mut low, mut high) = bounds(&garment.mesh.positions);
        let height = bounds(&base.positions).1[1] - bounds(&base.positions).0[1];
        let ground = bounds(&base.positions).0[1];
        low[0] = low[0].max(-LEGS);
        low[1] = highest_hem(&garment.mesh.positions).max(ground + FEET);
        high[0] = high[0].min(LEGS);
        high[1] = high[1].min(ground + CROTCH * height);
        for ((gap, p), &skin) in gaps.iter_mut().zip(&base.positions).zip(&skin) {
            let inside = (0..3).all(|axis| (low[axis]..high[axis]).contains(&p[axis]));
            if skin && inside && gap.is_none() {
                *gap = Some(REACH);
            }
        }
    }
    // These have openings on purpose.
    let openings = matches!(id, Garment::TankTop | Garment::PartyDress);
    if hair.is_none() && !openings {
        fill_islands(base, &skin, &mut gaps, ISLAND);
    }
    let from_border = distances(base, &gaps);
    let (clearance, slope) = match hair {
        Some(_) => (HAIR_CLEARANCE, 0.4),
        None => (CLEARANCE, 0.8),
    };
    let hidden_from = match id {
        Garment::FlatCap => FLAT_CAP_BORDER,
        _ if id.is_skirt() => SKIRT_BORDER,
        _ => BORDER,
    };
    // Ears have to fit below a hat.
    let most = match id.slot() {
        Slot::Hat => 2.0 * MAX_TUCK,
        _ => MAX_TUCK,
    };
    garment.hides.clear();
    garment.tucks.clear();
    for (i, gap) in gaps.iter().enumerate() {
        let (Some(gap), border) = (gap, from_border[i]) else {
            continue;
        };
        if hair.is_none() && border > hidden_from {
            garment.hides.push(i as u16);
        }
        let amount = (clearance - gap).min(border * slope).min(most);
        if amount > 0.0005 {
            garment.tucks.push((i as u16, amount));
        }
    }
    if hair.is_some() {
        // Ears that hair has passed through count as well.
        let tucked = garment.tucks.iter().map(|&(i, _)| usize::from(i));
        garment.hides = below_hair(base, &skin, &surface, tucked);
    }
    from_border
}

/// Skin of the head that lies below hair as seen from outside, ears included.
fn below_hair(
    base: &BaseMesh,
    skin: &[bool],
    surface: &Surface,
    tucked: impl Iterator<Item = usize>,
) -> Vec<u16> {
    let height = bounds(&base.positions).1[1];
    let head = |i: usize| skin[i] && base.positions[i][1] > HEAD * height;
    let points: Vec<_> = (0..skin.len()).filter(|&i| head(i)).collect();
    let (low, high) = bounds(
        &points
            .iter()
            .map(|&i| base.positions[i])
            .collect::<Vec<_>>(),
    );
    let centre: [f32; 3] = std::array::from_fn(|axis| (low[axis] + high[axis]) / 2.0);
    let covered = points.into_iter().filter(|&i| {
        let way = subtract(base.positions[i], centre);
        let length = dot(way, way).sqrt();
        // Roots of hair may lie a little deeper than the skin.
        let from = std::array::from_fn(|axis| centre[axis] + way[axis] * (1.0 - 0.008 / length));
        surface
            .hit(from, way.map(|x| x / length), HAIR_REACH)
            .is_some()
    });
    let mut gaps = vec![None; skin.len()];
    for i in covered.chain(tucked.filter(|&i| head(i))) {
        gaps[i] = Some(0.0);
    }
    // Parts of an ear seen between two strands.
    fill_islands(base, skin, &mut gaps, EAR);
    let from_border = distances(base, &gaps);
    let below = (0..gaps.len()).filter(|&i| {
        // Brows would not follow the face below bangs.
        let way = subtract(base.positions[i], centre);
        let face = way[2] > FACE * dot(way, way).sqrt();
        gaps[i].is_some() && from_border[i] > HAIRLINE && !face
    });
    below.map(|i| i as u16).collect()
}

/// Where the hem of a skirt is highest, seen from all sides.
fn highest_hem(positions: &[[f32; 3]]) -> f32 {
    const SIDES: usize = 24;
    let mut hems = [f32::INFINITY; SIDES];
    for [x, y, z] in positions {
        let side = (x.atan2(*z) / std::f32::consts::TAU + 0.5) * SIDES as f32;
        let hem = &mut hems[side as usize % SIDES];
        *hem = hem.min(*y);
    }
    let hems = hems.into_iter().filter(|hem| hem.is_finite());
    hems.fold(f32::NEG_INFINITY, f32::max)
}

/// Positions of the skin's triangles.
fn body(base: &BaseMesh) -> impl Iterator<Item = [usize; 3]> {
    let part = base.parts.iter().find(|part| part.name == "body");
    let range = part.map_or(0..0, |part| {
        let first = part.first_triangle as usize;
        first..first + part.triangle_count as usize
    });
    let triangles = base.triangles[range].iter();
    triangles.map(|t| t.map(|v| base.vertices[v as usize].position as usize))
}

/// Small spots without a garment in front, such as an armpit, are covered too.
fn fill_islands(base: &BaseMesh, skin: &[bool], gaps: &mut [Option<f32>], size: usize) {
    // Each uncovered position gets the smallest number of its island.
    let mut island: Vec<usize> = (0..gaps.len()).collect();
    loop {
        let mut changed = false;
        for triangle in body(base) {
            let open = triangle.iter().filter(|&&p| gaps[p].is_none());
            let Some(first) = open.clone().map(|&p| island[p]).min() else {
                continue;
            };
            for &p in open {
                changed |= island[p] != first;
                island[p] = first;
            }
        }
        if !changed {
            break;
        }
    }
    let mut sizes = vec![0; gaps.len()];
    for &number in &island {
        sizes[number] += 1;
    }
    for ((gap, &number), &skin) in gaps.iter_mut().zip(&island).zip(skin) {
        // Eyes and mouth are not skin.
        if skin && gap.is_none() && sizes[number] < size {
            *gap = Some(REACH);
        }
    }
}

/// Way along the skin from each covered position to the closest uncovered one.
fn distances(base: &BaseMesh, gaps: &[Option<f32>]) -> Vec<f32> {
    let mut result: Vec<f32> = gaps
        .iter()
        .map(|gap| if gap.is_some() { f32::INFINITY } else { 0.0 })
        .collect();
    let edges: Vec<(usize, usize, f32)> = body(base)
        .flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)])
        .map(|(a, b)| {
            let d = subtract(base.positions[a], base.positions[b]);
            (a, b, dot(d, d).sqrt())
        })
        .collect();
    loop {
        let mut changed = false;
        for &(a, b, length) in &edges {
            for (a, b) in [(a, b), (b, a)] {
                if result[a] + length < result[b] {
                    result[b] = result[a] + length;
                    changed = true;
                }
            }
        }
        if !changed {
            return result;
        }
    }
}

struct Surface<'a> {
    triangles: Vec<Triangle>,
    hair: Option<&'a GrayAlphaImage>,
}

struct Triangle {
    corner: [f32; 3],
    edges: [[f32; 3]; 2],
    uvs: [[f32; 2]; 3],
    /// Sphere around the triangle.
    centre: [f32; 3],
    radius: f32,
}

impl<'a> Surface<'a> {
    fn new(mesh: &BaseMesh, hair: Option<&'a GrayAlphaImage>) -> Self {
        let triangles = mesh.triangles.iter().map(|t| {
            let corners = t.map(|v| mesh.vertices[v as usize]);
            let [a, b, c] = corners.map(|v| mesh.positions[v.position as usize]);
            let centre = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.0);
            let radius = [a, b, c].map(|p| {
                let d = subtract(p, centre);
                dot(d, d).sqrt()
            });
            Triangle {
                corner: a,
                edges: [subtract(b, a), subtract(c, a)],
                uvs: corners.map(|v| v.uv),
                centre,
                radius: radius.into_iter().fold(0.0, f32::max),
            }
        });
        Self {
            triangles: triangles.collect(),
            hair,
        }
    }

    /// Distance to the first opaque spot along a ray.
    fn hit(&self, from: [f32; 3], direction: [f32; 3], reach: f32) -> Option<f32> {
        let hits = self.triangles.iter().filter_map(|t| {
            let way = subtract(t.centre, from);
            if dot(way, way) > (reach + t.radius).powi(2) {
                return None;
            }
            let [e1, e2] = t.edges;
            let h = cross(direction, e2);
            let determinant = dot(e1, h);
            if determinant.abs() < 1e-12 {
                return None;
            }
            let s = subtract(from, t.corner);
            let u = dot(s, h) / determinant;
            let q = cross(s, e1);
            let v = dot(direction, q) / determinant;
            let distance = dot(e2, q) / determinant;
            let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0;
            (inside && (0.0..=reach).contains(&distance) && self.opaque(t, u, v))
                .then_some(distance)
        });
        hits.min_by(f32::total_cmp)
    }

    fn opaque(&self, triangle: &Triangle, u: f32, v: f32) -> bool {
        let Some(image) = self.hair else { return true };
        let [a, b, c] = triangle.uvs;
        let [x, y] = [0, 1].map(|i| {
            let at = a[i] * (1.0 - u - v) + b[i] * u + c[i] * v;
            let size = [image.width(), image.height()][i];
            ((at.rem_euclid(1.0) * size as f32) as u32).min(size - 1)
        });
        image.get_pixel(x, y).0[1] > 128
    }
}

fn subtract(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}
