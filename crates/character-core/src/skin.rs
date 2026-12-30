//! Surface of the skin: pores, shine and small differences in colour.
//!
//! Everything is computed from places on the body at rest and stored in the
//! layout of the body texture. Therefore no seams of that layout show, and
//! nothing swims when the figure moves or changes its shape.

use crate::{
    Detail,
    asset::{self, EMBEDDED_BASE_MESH},
    look::{self, EYE_AREA},
    mesh::BaseMesh,
};
use glam::{IVec3, Vec2, Vec3};
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use std::sync::OnceLock;

/// Side of the map of the pores. A pixel is a quarter of a millimetre wide on the
/// face and half a millimetre on the legs; half the size would swallow pores.
pub const RELIEF_SIZE: usize = 4096;
/// Side of the map of the shine, which has no small shapes.
pub const GLOSS_SIZE: usize = 1024;

/// Computed in so many stripes at once.
const STRIPES: usize = 8;
/// So many pixels around the skin are filled as well, for soft reading.
const MARGIN: f32 = 2.5;

/// Roughness of 255. The eyes shine, plain skin does so only a little.
const EYE_ROUGHNESS: u8 = 40;
const INNER_ROUGHNESS: u8 = 158;
const ROUGHNESS: f32 = 0.67;

/// Areas of the texture with the insides of mouth and eyes: left, top, right,
/// bottom.
const INSIDE: [[f32; 4]; 2] = [[0.0, 0.3638, 0.1553, 0.459], [0.7471, 0.8545, 1.0, 1.0]];

/// Shine of the skin in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gloss {
    /// How much light spreads below the surface; 0 for eyes and teeth.
    pub scatter: u8,
    pub roughness: u8,
}

/// Slope of the skin as the first two channels of a normal map, with Y up.
/// Takes about a second.
pub fn relief() -> Vec<[u8; 2]> {
    let lips = look::lips();
    let nails = nails();
    spread(RELIEF_SIZE, [128; 2], |place| {
        let slope = slope(place, share(&lips, place), share(&nails, place));
        // At right angles to the surface that rises along the slope.
        let normal = Vec3::new(-slope.x, -slope.y, 1.0).normalize();
        [normal.x, normal.y].map(|x| (128.0 + x * 127.0).round() as u8)
    })
}

pub fn gloss() -> Vec<Gloss> {
    let lips = look::lips();
    let nails = nails();
    let inner = Gloss {
        scatter: 0,
        roughness: INNER_ROUGHNESS,
    };
    let mut pixels = spread(GLOSS_SIZE, inner, |place| {
        if place.is_inside() {
            return inner;
        }
        let (lips, nails) = (share(&lips, place), share(&nails, place));
        let roughness = roughness(place.at, lips, nails);
        Gloss {
            scatter: ((1.0 - 0.7 * nails) * 255.0) as u8,
            roughness: (roughness * 255.0).round() as u8,
        }
    });
    let [left, top, side] = EYE_AREA;
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let uv = centre(index % GLOSS_SIZE, index / GLOSS_SIZE, GLOSS_SIZE);
        if inside([left, top, left + side, top + side], uv) {
            *pixel = Gloss {
                scatter: 0,
                roughness: EYE_ROUGHNESS,
            };
        }
    }
    pixels
}

static RELIEF_FILE: OnceLock<Vec<u8>> = OnceLock::new();

/// Normal map for other programs, as glTF expects it.
pub fn relief_jpeg() -> &'static [u8] {
    RELIEF_FILE.get_or_init(|| relief_file(&relief()))
}

/// Makes the first export fast. Expects the result of `relief`.
pub fn prepare_export(relief: &[[u8; 2]]) {
    RELIEF_FILE.get_or_init(|| relief_file(relief));
}

fn relief_file(relief: &[[u8; 2]]) -> Vec<u8> {
    let pixels = relief.iter().flat_map(|&[x, y]| {
        let [a, b] = [x, y].map(|x| (f32::from(x) - 128.0) / 127.0);
        let z = (1.0 - a * a - b * b).max(0.0).sqrt();
        [x, y, (128.0 + z * 127.0) as u8]
    });
    jpeg(&pixels.collect::<Vec<_>>(), RELIEF_SIZE, 85)
}

/// Roughness in the green channel, as glTF expects it. Nothing is metallic.
pub fn gloss_jpeg() -> &'static [u8] {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    FILE.get_or_init(|| {
        let pixels = gloss().into_iter().flat_map(|g| [255, g.roughness, 0]);
        jpeg(&pixels.collect::<Vec<_>>(), GLOSS_SIZE, 92)
    })
}

fn jpeg(rgb: &[u8], size: usize, quality: u8) -> Vec<u8> {
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, quality)
        .write_image(rgb, size as u32, size as u32, ExtendedColorType::Rgb8)
        .expect("the size matches and memory cannot fail");
    file
}

/// How much blood and how much pigment there is, between -127 and 127, for each
/// pixel of the body texture.
pub(crate) fn tones() -> Vec<[i8; 2]> {
    spread(look::SIZE, [0; 2], |place| {
        if place.is_inside() {
            return [0; 2];
        }
        let layers = |seed, sizes: [f32; 3]| {
            let [large, middle, small] = sizes.map(|size| wave(place.at / size, seed).0);
            (large * 0.55 + middle * 0.45 + small * 0.35).clamp(-1.0, 1.0)
        };
        let blood = layers(11, [0.021, 0.0075, 0.0026]);
        let pigment = layers(12, [0.034, 0.0095, 0.003]);
        [blood, pigment].map(|x| (x * 127.0) as i8)
    })
}

/// How much the colour changes with one step of `tones`. Blood shows through
/// light skin; on dark skin pigment makes the difference.
pub(crate) fn tone_factors(skin: [u8; 3]) -> [[f32; 3]; 2] {
    let light = lightness(skin);
    let between = |dark: [f32; 3], bright: [f32; 3]| {
        std::array::from_fn(|i| (dark[i] + (bright[i] - dark[i]) * light) / 127.0)
    };
    [
        between([0.02, -0.012, -0.012], [0.012, -0.045, -0.038]),
        between([-0.13, -0.14, -0.13], [-0.03, -0.045, -0.06]),
    ]
}

/// 0 for the darkest and 1 for light skin.
pub fn lightness(skin: [u8; 3]) -> f32 {
    let [r, g, b] = skin.map(|x| (f32::from(x) / 255.0).powf(2.2));
    smooth(0.02, 0.45, 0.2126 * r + 0.7152 * g + 0.0722 * b)
}

/// Face from its middle to its edge.
fn face(at: Vec3) -> f32 {
    blob(at, [0.0, 1.527, 0.12], [0.105, 0.15, 0.1], 0.6)
}

/// How steeply the skin rises to the right and up on the texture.
fn slope(place: &Place, lips: f32, nails: f32) -> Vec2 {
    let at = place.at;
    let face = face(at);
    let nose = blob(at, [0.0, 1.512, 0.16], [0.026, 0.03, 0.03], 0.3);
    let cheeks = blob(at, [0.042, 1.505, 0.13], [0.036, 0.036, 0.04], 0.2);
    let forehead = blob(at, [0.0, 1.592, 0.14], [0.07, 0.036, 0.05], 0.3);
    let lids = blob(at, [0.034, 1.55, 0.139], [0.026, 0.017, 0.03], 0.4);
    let plain = (1.0 - 0.85 * lips) * (1.0 - nails);

    // Uneven, otherwise pores would look like a pattern.
    let patches = 0.8 + 0.4 * wave(at / 0.009, 1).0;
    let fine = face * (0.23 + 0.24 * nose + 0.2 * cheeks + 0.08 * forehead) * (1.0 - 0.7 * lids);
    let coarse = 0.12 * (1.0 - face) + 0.1 * nose + 0.08 * cheeks;
    let mut gradient = pits(at, 0.00115, 2) * (fine * patches * plain);
    if coarse > 0.0 {
        gradient += pits(at, 0.0023, 3) * (coarse * patches * plain);
    }
    // Between the pores the skin is not flat either.
    gradient += wave(at / 0.0014, 4).1 * (0.022 * (1.0 - nails));
    gradient += wave(at / 0.0042, 5).1 * (0.006 * (1.0 - nails));
    // Lips have folds from top to bottom.
    if lips > 0.0 {
        let folds = Vec3::new(at.x / 0.0014, at.y / 0.008, at.z / 0.008);
        let rise = wave(folds, 6).1 * Vec3::new(1.0, 0.175, 0.175);
        gradient += rise * (0.1 * lips);
    }
    Vec2::new(gradient.dot(place.right), gradient.dot(place.up))
}

fn roughness(at: Vec3, lips: f32, nails: f32) -> f32 {
    let forehead = blob(at, [0.0, 1.592, 0.14], [0.065, 0.034, 0.05], 0.1);
    let nose = blob(at, [0.0, 1.522, 0.16], [0.02, 0.05, 0.035], 0.2);
    let chin = blob(at, [0.0, 1.445, 0.15], [0.025, 0.02, 0.03], 0.0);
    let skin = ROUGHNESS - (0.13 * forehead).max(0.17 * nose).max(0.07 * chin);
    let uneven = 0.045 * wave(at / 0.012, 7).0 + 0.045 * wave(at / 0.0065, 8).0;
    let skin = skin + (0.43 - skin) * lips;
    skin + (0.35 - skin) * nails + uneven * (1.0 - nails)
}

/// 1 in the middle, 0 from the radii on; the same on both sides of the body.
fn blob(at: Vec3, centre: [f32; 3], radii: [f32; 3], soft: f32) -> f32 {
    let at = Vec3::new(at.x.abs(), at.y, at.z);
    let distance = ((at - Vec3::from(centre)) / Vec3::from(radii)).length();
    1.0 - smooth(soft, 1.0, distance)
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Slope of small round pits, one in each cell of a grid. At most about 1.
fn pits(at: Vec3, cell: f32, seed: u32) -> Vec3 {
    let at = at / cell;
    let first = (at - 0.5).floor();
    let mut slope = Vec3::ZERO;
    for corner in 0..8 {
        let step = Vec3::new(
            (corner & 1) as f32,
            (corner >> 1 & 1) as f32,
            (corner >> 2) as f32,
        );
        let base = first + step;
        let random = hash(base.as_ivec3(), seed);
        let part = |shift: u32| (random >> shift & 0xff) as f32 / 255.0;
        // No pit reaches beyond half a cell, so that eight cells are enough.
        let radius = 0.32 + 0.18 * part(24);
        let away = at - base - Vec3::new(part(0), part(8), part(16));
        let distance = away.length_squared() / (radius * radius);
        if distance < 1.0 {
            slope += away * (2.6 * (1.0 - distance) / radius);
        }
    }
    slope
}

/// Smooth noise between -1 and 1, and how it rises.
fn wave(at: Vec3, seed: u32) -> (f32, Vec3) {
    let first = at.floor();
    let t = at - first;
    let share = t * t * (Vec3::splat(3.0) - 2.0 * t);
    let rise = 6.0 * t * (Vec3::ONE - t);
    let cell = first.as_ivec3();
    let mut value = 0.0;
    let mut slope = Vec3::ZERO;
    for corner in 0..8 {
        let step = IVec3::new(corner & 1, corner >> 1 & 1, corner >> 2);
        let height = (hash(cell + step, seed) & 0xffff) as f32 / 32767.5 - 1.0;
        let pick = |on: i32, share: f32| if on == 1 { share } else { 1.0 - share };
        let part = Vec3::new(
            pick(step.x, share.x),
            pick(step.y, share.y),
            pick(step.z, share.z),
        );
        let sign = (step * 2 - 1).as_vec3();
        value += height * part.x * part.y * part.z;
        let others = Vec3::new(part.y * part.z, part.x * part.z, part.x * part.y);
        slope += height * sign * rise * others;
    }
    (value, slope)
}

fn hash(cell: IVec3, seed: u32) -> u32 {
    let mut x = (cell.x as u32).wrapping_mul(0x8da6_b343)
        ^ (cell.y as u32).wrapping_mul(0xd816_3841)
        ^ (cell.z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    x = (x ^ x >> 16).wrapping_mul(0x7feb_352d);
    x = (x ^ x >> 15).wrapping_mul(0x846c_a68b);
    x ^ x >> 16
}

/// A pixel of a texture and the skin that it shows.
struct Place {
    uv: Vec2,
    /// On the body at rest, in metres.
    at: Vec3,
    /// Directions on the body that lead to the right and up on the texture.
    right: Vec3,
    up: Vec3,
}

impl Place {
    /// Whether it belongs to the inside of mouth or eyes. The hands come close to
    /// it on the texture, but not on the body.
    fn is_inside(&self) -> bool {
        self.at.x.abs() < 0.1 && INSIDE.iter().any(|&area| inside(area, self.uv))
    }
}

/// Computes a texture of the skin. Pixels without skin get the value `empty`.
fn spread<T: Copy + Send + Sync>(
    size: usize,
    empty: T,
    paint: impl Fn(&Place) -> T + Sync,
) -> Vec<T> {
    let base = asset::decode(EMBEDDED_BASE_MESH).expect("covered by tests: valid mesh");
    let triangles = triangles(&base, size as f32);
    let mut pixels = vec![empty; size * size];
    let rows = size / STRIPES;
    std::thread::scope(|scope| {
        for (index, stripe) in pixels.chunks_mut(rows * size).enumerate() {
            let (triangles, paint) = (&triangles, &paint);
            scope.spawn(move || {
                let top = index * rows;
                let mut done = vec![false; stripe.len()];
                // The margin comes last, so that the right triangle wins.
                for margin in [0.01, MARGIN] {
                    for triangle in triangles {
                        triangle.pixels(size, top..top + rows, margin, |x, y, at| {
                            let pixel = (y - top) * size + x;
                            if !std::mem::replace(&mut done[pixel], true) {
                                stripe[pixel] = paint(&Place {
                                    uv: centre(x, y, size),
                                    at,
                                    right: triangle.right,
                                    up: triangle.up,
                                });
                            }
                        });
                    }
                }
            });
        }
    });
    pixels
}

struct Triangle {
    /// Corners in pixels, and on the body.
    corners: [Vec2; 3],
    points: [Vec3; 3],
    right: Vec3,
    up: Vec3,
    /// Share of the second and third corner per pixel to the right and down.
    shares: [Vec2; 2],
}

fn triangles(base: &BaseMesh, size: f32) -> Vec<Triangle> {
    let body = base.parts.iter().filter(|part| part.name == "body");
    let triangles = body.flat_map(|part| {
        let first = part.first_triangle as usize;
        &base.triangles[first..first + part.triangle_count as usize]
    });
    let triangles = triangles.filter_map(|ids| {
        let vertices = ids.map(|id| base.vertices[id as usize]);
        let corners = vertices.map(|v| Vec2::from(v.uv) * size);
        let points = vertices.map(|v| Vec3::from(base.positions[v.position as usize]));
        let [b, c] = [corners[1] - corners[0], corners[2] - corners[0]];
        let area = b.perp_dot(c);
        if area.abs() < 1e-6 {
            return None;
        }
        let shares = [Vec2::new(c.y, -c.x) / area, Vec2::new(-b.y, b.x) / area];
        let [b, c] = [points[1] - points[0], points[2] - points[0]];
        let right = (b * shares[0].x + c * shares[1].x).normalize_or_zero();
        let down = b * shares[0].y + c * shares[1].y;
        let up = -(down - right * down.dot(right)).normalize_or_zero();
        Some(Triangle {
            corners,
            points,
            right,
            up,
            shares,
        })
    });
    triangles.collect()
}

impl Triangle {
    /// Calls `found` for all pixels up to `margin` pixels outside.
    fn pixels(
        &self,
        size: usize,
        rows: std::ops::Range<usize>,
        margin: f32,
        mut found: impl FnMut(usize, usize, Vec3),
    ) {
        let [a, b, c] = self.corners;
        let low = (a.min(b).min(c) - margin).max(Vec2::ZERO);
        let high = a.max(b).max(c) + margin;
        let end = |x: f32, most: usize| (x.ceil().max(0.0) as usize).min(most);
        let [second, third] = self.shares;
        let first = -second - third;
        // The shares change by their length per pixel towards the edge.
        let limits = [first, second, third].map(|share| -margin * share.length());
        for y in (low.y as usize).max(rows.start)..end(high.y, rows.end) {
            for x in low.x as usize..end(high.x, size) {
                let away = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a;
                let (v, w) = (away.dot(second), away.dot(third));
                let u = 1.0 - v - w;
                if u >= limits[0] && v >= limits[1] && w >= limits[2] {
                    let [a, b, c] = self.points;
                    found(x, y, a * u + b * v + c * w);
                }
            }
        }
    }
}

fn centre(x: usize, y: usize, size: usize) -> Vec2 {
    (Vec2::new(x as f32, y as f32) + 0.5) / size as f32
}

fn inside([left, top, right, bottom]: [f32; 4], uv: Vec2) -> bool {
    (left..right).contains(&uv.x) && (top..bottom).contains(&uv.y)
}

fn nails() -> Vec<u8> {
    let mut mask = vec![0; look::SIZE * look::SIZE];
    for &(pixel, share) in Detail::NailPolish
        .mask::<{ look::PIECES }>()
        .iter()
        .flatten()
    {
        mask[pixel as usize] = share;
    }
    mask
}

/// Reads a mask in the size of the body texture.
fn share(mask: &[u8], place: &Place) -> f32 {
    let [x, y] = place.uv.to_array();
    let at = |x: f32| ((x * look::SIZE as f32) as usize).min(look::SIZE - 1);
    f32::from(mask[at(y) * look::SIZE + at(x)]) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn base() -> BaseMesh {
        asset::decode(EMBEDDED_BASE_MESH).unwrap()
    }

    fn pixel([u, v]: [f32; 2], size: usize) -> usize {
        let at = |x: f32| ((x * size as f32) as usize).min(size - 1);
        at(v) * size + at(u)
    }

    /// Places on the texture of those points of the skin that match.
    fn places(base: &BaseMesh, matches: impl Fn([f32; 3]) -> bool) -> Vec<[f32; 2]> {
        let part = &base.parts[0];
        assert_eq!((part.name.as_str(), part.first_triangle), ("body", 0));
        let vertices = base.triangles[..part.triangle_count as usize].as_flattened();
        let vertices = vertices.iter().map(|&v| base.vertices[v as usize]);
        let outside = |uv| !INSIDE.iter().any(|&area| inside(area, Vec2::from(uv)));
        let found = vertices.filter(|v| matches(base.positions[v.position as usize]));
        found.map(|v| v.uv).filter(|&uv| outside(uv)).collect()
    }

    fn forehead([x, y, z]: [f32; 3]) -> bool {
        x.abs() < 0.03 && (1.575..1.605).contains(&y) && z > 0.13
    }

    fn nose([x, y, z]: [f32; 3]) -> bool {
        x.abs() < 0.008 && (1.5..1.52).contains(&y) && z > 0.155
    }

    fn cheek([x, y, z]: [f32; 3]) -> bool {
        (0.05..0.07).contains(&x.abs()) && (1.47..1.5).contains(&y) && z > 0.08
    }

    fn thigh([_, y, _]: [f32; 3]) -> bool {
        (0.6..0.75).contains(&y)
    }

    #[test]
    fn noise_rises_as_it_says() {
        let at = Vec3::new(3.3, -1.7, 8.45);
        let (_, slope) = wave(at, 1);
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let step = axis * 0.01;
            let measured = (wave(at + step, 1).0 - wave(at - step, 1).0) / 0.02;
            assert!((slope.dot(axis) - measured).abs() < 1e-2);
        }
    }

    /// Both sides of a seam show the same point of the body.
    #[test]
    fn no_seams_show() {
        let base = base();
        let mut sides: HashMap<u32, Vec<[f32; 2]>> = HashMap::new();
        for triangle in &base.triangles[..base.parts[0].triangle_count as usize] {
            for vertex in triangle.map(|v| base.vertices[v as usize]) {
                let uvs = sides.entry(vertex.position).or_default();
                if !uvs.contains(&vertex.uv) {
                    uvs.push(vertex.uv);
                }
            }
        }
        // The lips meet the inside of the mouth, which looks different.
        let mouth = |uv: &[f32; 2]| uv[0] > 0.7576 && inside(INSIDE[1], Vec2::from(*uv));
        let seams = sides.into_values().filter(|uvs| uvs.len() > 1);
        let seams: Vec<_> = seams.filter(|uvs| !uvs.iter().any(mouth)).collect();
        assert!(seams.len() > 300);
        let (tones, gloss) = (tones(), gloss());
        let differences = |value: &dyn Fn([f32; 2]) -> f32| {
            let all = seams
                .iter()
                .map(|uvs| (value(uvs[0]) - value(uvs[1])).abs());
            all.sum::<f32>() / seams.len() as f32
        };
        let tone = differences(&|uv| f32::from(tones[pixel(uv, look::SIZE)][0]));
        assert!(tone < 13.0, "{tone} of 127");
        let shine = differences(&|uv| f32::from(gloss[pixel(uv, GLOSS_SIZE)].roughness));
        assert!(shine < 4.0, "{shine} of 255");
    }

    #[test]
    fn forehead_nose_and_lips_shine_more() {
        let (base, gloss) = (base(), gloss());
        let mean = |uvs: Vec<[f32; 2]>| {
            assert!(uvs.len() > 5);
            let all = uvs
                .iter()
                .map(|&uv| f32::from(gloss[pixel(uv, GLOSS_SIZE)].roughness));
            all.sum::<f32>() / uvs.len() as f32
        };
        let cheek = mean(places(&base, cheek));
        assert!(mean(places(&base, forehead)) < cheek - 15.0);
        assert!(mean(places(&base, nose)) < cheek - 20.0);
        let lip = gloss[pixel([0.9195, 0.5165], GLOSS_SIZE)];
        assert!(f32::from(lip.roughness) < cheek - 30.0, "{lip:?}");
        let [left, top, side] = EYE_AREA;
        let eye = gloss[pixel([left + side / 2.0, top + side / 2.0], GLOSS_SIZE)];
        assert_eq!((eye.roughness, eye.scatter), (EYE_ROUGHNESS, 0));
    }

    #[test]
    fn pores_are_strongest_on_the_nose() {
        let (base, relief) = (base(), &relief());
        assert_eq!(relief.len(), RELIEF_SIZE * RELIEF_SIZE);
        let strength = |place: fn([f32; 3]) -> bool| {
            let uvs = places(&base, place);
            let near = uvs.iter().flat_map(|&uv| {
                let start = pixel(uv, RELIEF_SIZE);
                (0..12).map(move |step| relief[start + step])
            });
            let slopes = near.map(|[x, y]| f32::from(x.abs_diff(128)) + f32::from(y.abs_diff(128)));
            slopes.sum::<f32>() / (uvs.len() * 12) as f32
        };
        let [nose, forehead, thigh] = [nose, forehead, thigh].map(strength);
        assert!(
            nose > forehead && forehead > thigh,
            "{nose} {forehead} {thigh}"
        );
        assert!(thigh > 1.0);
        // The eye is smooth.
        let [left, top, side] = EYE_AREA;
        assert_eq!(
            relief[pixel([left + side / 2.0, top + side / 2.0], RELIEF_SIZE)],
            [128; 2]
        );
    }

    #[test]
    fn dark_skin_varies_less_in_red() {
        let [light, dark] = [[251, 230, 218], [74, 49, 39]].map(tone_factors);
        let reddening = |factors: [[f32; 3]; 2]| factors[0][0] - factors[0][1];
        assert!(reddening(light) > 1.4 * reddening(dark));
    }
}
