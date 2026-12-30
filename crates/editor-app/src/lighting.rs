//! Light of a photo studio: three lamps, and a surrounding room with glowing
//! panels that is computed instead of loaded from a picture.
//!
//! The room becomes an environment map in two forms, as the renderer expects
//! them: blurred over half of all directions for matt surfaces, and blurred more
//! in each smaller version for more and more rough reflections.

use crate::studio;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    prelude::*,
    render::{
        render_resource::{
            Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
        },
        view::{ColorGrading, ColorGradingGlobal},
    },
};
use half::f16;
use std::f32::consts::PI;

/// Pixels along the edge of the sharpest reflection.
const SHARPEST: usize = 64;
/// Versions with 64, 32, 16, 8, 4 and 2 pixels.
const LEVELS: usize = 6;
/// The same for matt surfaces, and for the room from which the light is gathered.
const MATT: usize = 8;
const GATHERED: usize = 32;
/// Brightness of the room in cd/m² where it is 1.
const ROOM: f32 = 600.0;

/// Where the key light stands, which casts the main shadow.
pub const KEY_LIGHT: Vec3 = Vec3::new(-2.0, 3.0, 3.0);

/// Lamps: where they stand, colour, illuminance in lux, and whether they cast
/// shadows. Without them the rim light would shine through the head into mouth
/// and ears.
const LAMPS: [(Vec3, Color, f32, bool); 3] = [
    // Key, warm.
    (KEY_LIGHT, Color::srgb(1.0, 0.90, 0.78), 4400.0, true),
    // Fill, cool.
    (
        Vec3::new(3.0, 1.2, 2.2),
        Color::srgb(0.84, 0.92, 1.0),
        1900.0,
        false,
    ),
    // Rim, from behind.
    (
        Vec3::new(1.4, 2.4, -3.0),
        Color::srgb(0.90, 0.95, 1.0),
        6500.0,
        true,
    ),
];

/// A glowing rectangle that faces the figure in the middle of the room.
struct Panel {
    centre: Vec3,
    /// Half of its width and height in metres.
    half: Vec2,
    light: Vec3,
}

const PANELS: [Panel; 5] = [
    // Large softbox next to the key light.
    Panel {
        centre: Vec3::new(-2.4, 2.0, 2.6),
        half: Vec2::new(1.2, 1.4),
        light: Vec3::new(6.4, 5.2, 4.0),
    },
    // Wide and dim on the side of the fill light.
    Panel {
        centre: Vec3::new(3.4, 0.6, 1.6),
        half: Vec2::new(1.4, 1.8),
        light: Vec3::new(1.9, 2.1, 2.4),
    },
    // Two strips behind the figure for bright edges.
    Panel {
        centre: Vec3::new(-2.4, 0.8, -2.6),
        half: Vec2::new(0.45, 1.8),
        light: Vec3::new(5.0, 5.3, 5.8),
    },
    Panel {
        centre: Vec3::new(2.4, 0.8, -2.6),
        half: Vec2::new(0.45, 1.8),
        light: Vec3::new(5.6, 6.0, 6.5),
    },
    // Ceiling.
    Panel {
        centre: Vec3::new(0.0, 3.4, 0.2),
        half: Vec2::new(1.5, 1.5),
        light: Vec3::new(2.4, 2.4, 2.4),
    },
];
/// Light that comes back from the floor, the walls and the ceiling.
const FLOOR: Vec3 = Vec3::new(0.34, 0.30, 0.27);
const WALLS: Vec3 = Vec3::new(0.36, 0.37, 0.39);
const CEILING: Vec3 = Vec3::new(0.50, 0.50, 0.52);

pub struct LightingPlugin;

impl Plugin for LightingPlugin {
    fn build(&self, app: &mut App) {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let studio = StudioLight(EnvironmentMapLight {
            diffuse_map: images.add(matt()),
            specular_map: images.add(shiny()),
            intensity: ROOM,
            ..default()
        });
        app.insert_resource(studio)
            // Coarse on purpose: that makes the edges of shadows soft, and is quick.
            .insert_resource(DirectionalLightShadowMap { size: 1024 })
            // The room replaces light without a direction.
            .insert_resource(GlobalAmbientLight::NONE)
            .add_systems(Startup, spawn_lamps);
    }
}

/// What the room contributes to the light.
#[derive(Resource)]
pub struct StudioLight(EnvironmentMapLight);

impl StudioLight {
    /// Belongs to every camera that shows a figure.
    pub fn camera(&self) -> impl Bundle {
        (
            self.0.clone(),
            // Keeps the hue of the skin and has soft transitions to black and white.
            Tonemapping::AgX,
            // It takes away some colour.
            ColorGrading {
                global: ColorGradingGlobal {
                    exposure: -0.25,
                    post_saturation: 1.4,
                    ..default()
                },
                ..default()
            },
            // Smooth skin would show steps otherwise.
            DebandDither::Enabled,
        )
    }
}

fn spawn_lamps(mut commands: Commands) {
    for (from, color, illuminance, shadows) in LAMPS {
        commands.spawn((
            DirectionalLight {
                color,
                illuminance,
                shadow_maps_enabled: shadows,
                ..default()
            },
            CascadeShadowConfigBuilder {
                maximum_distance: 10.0,
                first_cascade_far_bound: 2.5,
                ..default()
            }
            .build(),
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
            RenderLayers::from_layers(&[0, studio::LAYER]),
        ));
    }
}

/// Light that arrives in the middle of the room from this direction.
fn room(direction: Vec3) -> Vec3 {
    let mut light = if direction.y > 0.0 {
        WALLS.lerp(CEILING, direction.y)
    } else {
        WALLS.lerp(FLOOR, -direction.y)
    };
    for panel in &PANELS {
        let distance = panel.centre.length();
        let facing = panel.centre / distance;
        let ahead = direction.dot(facing);
        if ahead <= 0.0 {
            continue;
        }
        let at = direction * (distance / ahead) - panel.centre;
        let (across, up) = axes(facing);
        // Soft edges like those of a real softbox.
        let edge = |at: f32, half: f32| 1.0 - smooth(half * 0.8, half * 1.1, at.abs());
        let share = edge(at.dot(across), panel.half.x) * edge(at.dot(up), panel.half.y);
        light = light.lerp(panel.light, share);
    }
    light
}

/// Two directions at right angles to this one, the second upwards if possible.
fn axes(direction: Vec3) -> (Vec3, Vec3) {
    let up = if direction.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let across = up.cross(direction).normalize();
    (across, direction.cross(across))
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Directions through the pixels of a cube map, and how much of the
/// surroundings each pixel takes up.
fn directions(size: usize) -> impl Iterator<Item = (Vec3, f32)> {
    let pixels = move |face| (0..size * size).map(move |i| (face, i % size, i / size));
    (0..6).flat_map(pixels).map(move |(face, x, y)| {
        let [u, v] = [x, y].map(|at| (at as f32 + 0.5) / size as f32 * 2.0 - 1.0);
        let way = match face {
            0 => Vec3::new(1.0, -v, -u),
            1 => Vec3::new(-1.0, -v, u),
            2 => Vec3::new(u, 1.0, v),
            3 => Vec3::new(u, -1.0, -v),
            4 => Vec3::new(u, -v, 1.0),
            _ => Vec3::new(-u, -v, -1.0),
        };
        let length = way.length();
        let share = 4.0 / (size * size) as f32 / length.powi(3);
        // Cube maps are left-handed.
        (way * Vec3::new(1.0, 1.0, -1.0) / length, share)
    })
}

/// Mean light from all directions, weighted by their angle to this one.
fn gather(room: &[(Vec3, Vec3, f32)], direction: Vec3, weight: impl Fn(f32) -> f32) -> Vec3 {
    let (mut sum, mut weights) = (Vec3::ZERO, 0.0);
    for &(from, light, share) in room {
        let cosine = direction.dot(from);
        if cosine > 0.0 {
            let weight = weight(cosine) * share;
            sum += light * weight;
            weights += weight;
        }
    }
    sum / weights
}

fn gathered() -> Vec<(Vec3, Vec3, f32)> {
    let all = directions(GATHERED).map(|(direction, share)| (direction, room(direction), share));
    all.collect()
}

fn matt() -> Image {
    let room = gathered();
    let pixels = directions(MATT).map(|(direction, _)| gather(&room, direction, |cosine| cosine));
    cube(MATT, 1, vec![pixels.collect()])
}

fn shiny() -> Image {
    let room_light = gathered();
    let levels = (0..LEVELS).map(|level| {
        let size = SHARPEST >> level;
        let rough = level as f32 / (LEVELS - 1) as f32;
        let blurred = directions(size).map(|(direction, _)| match level {
            0 => room(direction),
            _ => gather(&room_light, direction, |cosine| spread(rough, cosine)),
        });
        blurred.collect()
    });
    cube(SHARPEST, LEVELS, levels.collect())
}

/// GGX: how much light a surface of this roughness, seen from the front,
/// reflects from a direction with this cosine.
fn spread(rough: f32, cosine: f32) -> f32 {
    let alpha2 = rough.powi(4);
    // Square of the cosine between the surface and the half-way direction.
    let half2 = (1.0 + cosine) / 2.0;
    let below = half2 * (alpha2 - 1.0) + 1.0;
    alpha2 / (PI * below * below) * cosine
}

/// The renderer wants all sizes of the first side, then those of the second.
fn cube(size: usize, levels: usize, pixels: Vec<Vec<Vec3>>) -> Image {
    let mut data = Vec::new();
    for face in 0..6 {
        for level in &pixels {
            let side = level.len() / 6;
            for light in &level[face * side..][..side] {
                let texel = light.extend(1.0).to_array().map(f16::from_f32);
                data.extend(texel.into_iter().flat_map(f16::to_le_bytes));
            }
        }
    }
    let extent = Extent3d {
        width: size as u32,
        height: size as u32,
        depth_or_array_layers: 6,
    };
    let mut image = Image::new_uninit(
        extent,
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels as u32;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cube_covers_all_directions_once() {
        let whole: f32 = directions(GATHERED).map(|(_, share)| share).sum();
        assert!((whole - 4.0 * PI).abs() < 0.01, "{whole}");
        let sum: Vec3 = directions(GATHERED).map(|(way, share)| way * share).sum();
        assert!(sum.length() < 1e-3);
        // The middle of the fifth side, which is turned around.
        let ahead = directions(1).nth(4).unwrap().0;
        assert_eq!(ahead, Vec3::NEG_Z);
    }

    #[test]
    fn blurring_neither_adds_nor_takes_light() {
        let even: Vec<_> = directions(GATHERED)
            .map(|(way, share)| (way, Vec3::splat(0.7), share))
            .collect();
        for rough in [0.2, 0.6, 1.0] {
            let light = gather(&even, Vec3::Y, |cosine| spread(rough, cosine));
            assert!((light - Vec3::splat(0.7)).length() < 1e-3, "{light}");
        }
    }

    #[test]
    fn key_side_is_warm_and_fill_side_cool() {
        let room = gathered();
        let [key, fill] =
            [LAMPS[0], LAMPS[1]].map(|(from, ..)| gather(&room, from.normalize(), |cosine| cosine));
        assert!(key.x > key.z && fill.z > fill.x, "{key} {fill}");
        assert!(key.element_sum() > fill.element_sum());
        // Nowhere is it dark.
        for (way, _) in directions(MATT) {
            let light = gather(&room, way, |cosine| cosine);
            assert!(light.min_element() > 0.3, "{way} {light}");
        }
    }

    #[test]
    fn images_hold_all_versions() {
        let pixels: usize = (0..LEVELS)
            .map(|level| 6 * (SHARPEST >> level).pow(2))
            .sum();
        assert_eq!(shiny().data.unwrap().len(), pixels * 8);
        assert_eq!(matt().data.unwrap().len(), 6 * MATT * MATT * 8);
    }
}
