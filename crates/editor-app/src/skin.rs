//! Material of the skin: pores, uneven shine and a soft, reddish edge of shadows.
//!
//! Pores and shine are the same for all figures. They are computed once, while the
//! figure can already be seen.

use crate::lighting::KEY_LIGHT;
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat, WgpuFeatures,
        },
        renderer::RenderDevice,
    },
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use character_core::skin::{self, GLOSS_SIZE, RELIEF_SIZE};
use std::borrow::Cow;

pub type SkinMaterial = ExtendedMaterial<StandardMaterial, Skin>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Skin {
    #[uniform(100)]
    settings: Settings,
    #[texture(101)]
    #[sampler(102)]
    relief: Handle<Image>,
    #[texture(103)]
    gloss: Handle<Image>,
}

/// Clothes and hair with soft tips.
pub type GarmentMaterial = ExtendedMaterial<StandardMaterial, Strands>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct Strands {}

impl MaterialExtension for Strands {
    fn fragment_shader() -> ShaderRef {
        "embedded://konutra3d/garment.wesl".into()
    }
}

#[derive(ShaderType, Debug, Clone, Copy)]
struct Settings {
    scatter: f32,
    surface: f32,
    key_light: Vec3,
}

impl MaterialExtension for Skin {
    fn fragment_shader() -> ShaderRef {
        "embedded://konutra3d/skin.wesl".into()
    }
}

/// The textures that all figures share.
#[derive(Resource)]
pub struct SkinMaps {
    relief: Handle<Image>,
    gloss: Handle<Image>,
    /// Until the plain textures from the start are replaced.
    job: Option<Task<[Image; 2]>>,
}

impl SkinMaps {
    pub fn ready(&self) -> bool {
        self.job.is_none()
    }

    /// Skin in the given colour with the colours of the texture.
    pub fn material(&self, skin: [u8; 3], colors: Handle<Image>) -> SkinMaterial {
        SkinMaterial {
            base: StandardMaterial {
                base_color_texture: Some(colors),
                reflectance: 0.5,
                ..default()
            },
            extension: self.extension(Settings {
                // Blood hardly shows through dark skin.
                scatter: 0.4 + 0.6 * skin::lightness(skin),
                surface: 1.0,
                key_light: KEY_LIGHT.normalize(),
            }),
        }
    }

    /// The same shape without any skin.
    pub fn plain(&self, base: StandardMaterial) -> SkinMaterial {
        SkinMaterial {
            base,
            extension: self.extension(Settings {
                scatter: 0.0,
                surface: 0.0,
                key_light: KEY_LIGHT.normalize(),
            }),
        }
    }

    fn extension(&self, settings: Settings) -> Skin {
        Skin {
            settings,
            relief: self.relief.clone(),
            gloss: self.gloss.clone(),
        }
    }
}

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "skin.wesl");
        embedded_asset!(app, "garment.wesl");
        app.add_plugins(MaterialPlugin::<SkinMaterial>::default())
            .add_plugins(MaterialPlugin::<GarmentMaterial>::default())
            .add_systems(PreStartup, start)
            .add_systems(Update, finish);
    }
}

fn start(mut commands: Commands, mut images: ResMut<Assets<Image>>, device: Res<RenderDevice>) {
    let compress = device
        .features()
        .contains(WgpuFeatures::TEXTURE_COMPRESSION_BC);
    let work = async move {
        let relief = skin::relief();
        let gloss = skin::gloss().into_iter();
        let gloss: Vec<_> = gloss.map(|g| [g.scatter, g.roughness]).collect();
        let textures = [
            image(RELIEF_SIZE, &relief, compress),
            image(GLOSS_SIZE, &gloss, false),
        ];
        let export = async move { skin::prepare_export(&relief) };
        AsyncComputeTaskPool::get().spawn(export).detach();
        textures
    };
    commands.insert_resource(SkinMaps {
        relief: images.add(image(1, &[[128; 2]], false)),
        gloss: images.add(image(1, &[[255, 158]], false)),
        job: Some(AsyncComputeTaskPool::get().spawn(work)),
    });
}

fn finish(
    mut maps: ResMut<SkinMaps>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SkinMaterial>>,
) -> Result {
    let Some([relief, gloss]) = maps.job.as_mut().and_then(check_ready) else {
        return Ok(());
    };
    images.insert(&maps.relief, relief)?;
    images.insert(&maps.gloss, gloss)?;
    maps.job = None;
    // Materials only take notice of a new texture when they change themselves.
    for _ in materials.iter_mut() {}
    Ok(())
}

/// With smaller versions of itself. In those the pores fade away, so that they do
/// not flicker from afar.
fn image(size: usize, pixels: &[[u8; 2]], compress: bool) -> Image {
    let mut data = Vec::new();
    let mut levels = 0;
    let mut level = Cow::Borrowed(pixels);
    let mut side = size;
    loop {
        if compress {
            data.extend(compressed(&level, side));
        } else {
            data.extend(level.as_flattened());
        }
        levels += 1;
        if side == 1 {
            break;
        }
        level = halved(&level, side).into();
        side /= 2;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        if compress {
            TextureFormat::Bc5RgUnorm
        } else {
            TextureFormat::Rg8Unorm
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn halved(pixels: &[[u8; 2]], side: usize) -> Vec<[u8; 2]> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half);
    for rows in pixels.chunks_exact(2 * side) {
        let (upper, lower) = rows.split_at(side);
        let pairs = upper
            .as_chunks::<2>()
            .0
            .iter()
            .zip(lower.as_chunks::<2>().0);
        out.extend(pairs.map(|([a, b], [c, d])| {
            std::array::from_fn(|i| {
                let sum: u16 = [a, b, c, d].iter().map(|p| u16::from(p[i])).sum();
                ((sum + 2) / 4) as u8
            })
        }));
    }
    out
}

/// BC5: half the memory, which makes reading faster on small graphics chips.
fn compressed(pixels: &[[u8; 2]], side: usize) -> Vec<u8> {
    let blocks = side.div_ceil(4);
    let mut out = Vec::with_capacity(blocks * blocks * 16);
    for y in 0..blocks {
        for x in 0..blocks {
            let block: [[u8; 2]; 16] = std::array::from_fn(|i| {
                let [x, y] = [x * 4 + i % 4, y * 4 + i / 4].map(|at| at.min(side - 1));
                pixels[y * side + x]
            });
            for channel in 0..2 {
                out.extend(block_of(block.map(|p| p[channel])));
            }
        }
    }
    out
}

/// Highest and lowest value, then for each pixel which of eight steps in between
/// comes closest.
fn block_of(values: [u8; 16]) -> [u8; 8] {
    let (low, high) = values
        .iter()
        .fold((255, 0), |(low, high), &x| (x.min(low), x.max(high)));
    let range = u32::from(high - low).max(1);
    let mut bits = 0_u64;
    for (index, value) in values.into_iter().enumerate() {
        let step = (u32::from(high - value) * 14 + range) / (2 * range);
        let code = match step {
            0 => 0,
            7 => 1,
            step => step + 1,
        };
        bits |= u64::from(code) << (3 * index);
    }
    let [a, b, c, d, e, f, ..] = bits.to_le_bytes();
    [high, low, a, b, c, d, e, f]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpacked(block: [u8; 8]) -> [u8; 16] {
        let [high, low, a, b, c, d, e, f] = block;
        let bits = u64::from_le_bytes([a, b, c, d, e, f, 0, 0]);
        let (high, low) = (u32::from(high), u32::from(low));
        std::array::from_fn(|index| {
            let code = (bits >> (3 * index) & 7) as u32;
            let value = match code {
                0 => high,
                1 => low,
                // As the format defines it for a first value above the second.
                code => ((8 - code) * high + (code - 1) * low + 3) / 7,
            };
            value as u8
        })
    }

    #[test]
    fn compression_keeps_the_values() {
        let values = std::array::from_fn(|i| (100 + (i * 37) % 57) as u8);
        for (value, back) in values.into_iter().zip(unpacked(block_of(values))) {
            assert!(value.abs_diff(back) <= 5, "{value} became {back}");
        }
        assert_eq!(unpacked(block_of([128; 16])), [128; 16]);
    }

    #[test]
    fn textures_hold_every_size() {
        let pixels = vec![[128, 60]; 64 * 64];
        let size = |compress| image(64, &pixels, compress).data.unwrap().len();
        // 64, 32, 16, 8, 4, 2 and 1 pixels.
        assert_eq!(size(false), 2 * (4096 + 1024 + 256 + 64 + 16 + 4 + 1));
        assert_eq!(size(true), 16 * (256 + 64 + 16 + 4 + 1 + 1 + 1));
    }

    /// From afar the skin has to be smooth.
    #[test]
    fn pores_fade_in_the_distance() {
        let mut level = skin::relief();
        let mut side = RELIEF_SIZE;
        let mut strengths = Vec::new();
        while side >= 256 {
            let sum: u64 = level.iter().map(|p| u64::from(p[0].abs_diff(128))).sum();
            strengths.push(sum as f32 / level.len() as f32);
            level = halved(&level, side);
            side /= 2;
        }
        assert!(strengths.is_sorted_by(|a, b| a > b), "{strengths:?}");
        assert!(strengths[4] < 0.25 * strengths[0], "{strengths:?}");
    }
}
