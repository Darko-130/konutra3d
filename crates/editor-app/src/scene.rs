//! Figure and floor.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{
        CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
        ImageSamplerDescriptor, ImageType,
    },
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use character_core::{
    BaseMesh, Character, Garment, Look, Morpher, Param, Side, Slot, look,
    mesh::bounds,
    wardrobe::{HAIR_CUTOFF, TINTED, UNTINTED},
    zones::ZoneMap,
};
use std::{collections::HashMap, sync::Arc};

/// Matte, neutral tone.
const CLAY: Color = Color::srgb(0.55, 0.55, 0.55);

/// Of 255. Enough shine to give dark skin its shape.
const SKIN_ROUGHNESS: u8 = 158;

/// Factor on the material colour, warm instead of grey.
const HIGHLIGHT_TINT: [f32; 4] = [1.5, 1.05, 0.6, 1.0];

/// The figure being edited. Changes to it reshape the mesh.
#[derive(Resource, Default)]
pub struct Figure(pub Character);

/// What of the figure is visible. The body is easier to shape without the rest.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Visible {
    pub clothes: bool,
    /// Otherwise it looks like grey clay, without eyebrows and eyelashes.
    pub colors: bool,
}

/// Measured body height of the current figure in metres, without shoes.
#[derive(Resource, Default)]
pub struct FigureHeight(pub f32);

/// Whether both sides of the body are shaped together, and if not, which one.
#[derive(Resource)]
pub struct Editing {
    pub symmetric: bool,
    pub side: Side,
}

impl Editing {
    pub fn set(&self, character: &mut Character, param: Param, side: Side, value: f32) {
        if self.symmetric {
            character.set(param, value);
        } else {
            character.set_side(param, side, value);
        }
    }
}

#[derive(Resource)]
pub struct Shaper(pub Arc<Morpher>);

/// Current positions of the figure as shown.
#[derive(Resource)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub joints: Vec<[f32; 3]>,
    /// Index of the lowest position, on which the figure stands.
    pub ground: usize,
}

impl Shape {
    fn new(figure: character_core::Figure) -> Self {
        let character_core::Figure {
            positions, joints, ..
        } = figure;
        let ground = (0..positions.len())
            .min_by(|&a, &b| positions[a][1].total_cmp(&positions[b][1]))
            .unwrap_or(0);
        Self {
            positions,
            joints,
            ground,
        }
    }
}

#[derive(Resource)]
pub struct Zones(pub ZoneMap);

/// Zone to highlight, and only its side when shaping one side.
#[derive(Resource, Default, PartialEq)]
pub struct Highlight(pub Option<(usize, Option<Side>)>);

#[derive(Component)]
pub struct FigureMesh;

/// A garment that the figure shows.
#[derive(Component)]
pub struct Worn {
    pub garment: Garment,
    /// Fitted to the figure in its rest pose.
    pub positions: Vec<[f32; 3]>,
}

/// After this, `Shape` and mesh match the figure.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShapeSet;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        let morpher = Morpher::embedded().expect("the embedded data is covered by tests");
        // Compute it now: the mouse pointer may be on the figure in the first
        // frame.
        app.insert_resource(Shape::new(morpher.figure(&Character::default())))
            .insert_resource(Zones(ZoneMap::new(&morpher)))
            .insert_resource(Shaper(Arc::new(morpher)))
            .insert_resource(Editing {
                symmetric: true,
                side: Side::Left,
            })
            .insert_resource(Visible {
                clothes: true,
                colors: true,
            })
            .init_resource::<Highlight>()
            .init_resource::<Figure>()
            .init_resource::<FigureHeight>()
            .insert_resource(ClearColor(Color::srgb(0.20, 0.21, 0.22)))
            .add_systems(Startup, (spawn_character, spawn_floor))
            .add_systems(
                Update,
                (
                    allow_asymmetry.run_if(resource_changed::<Figure>),
                    (color, dress, shape_figure)
                        .chain()
                        .run_if(resource_changed::<Figure>.or_else(resource_changed::<Visible>))
                        .in_set(ShapeSet),
                    paint
                        .run_if(resource_changed::<Highlight>.or_else(resource_changed::<Shape>))
                        .after(ShapeSet),
                ),
            );
    }
}

fn spawn_character(
    mut commands: Commands,
    shaper: Res<Shaper>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // `shape_figure` sets shape and normals before the first frame.
    commands.spawn((
        FigureMesh,
        NoFrustumCulling,
        Mesh3d(meshes.add(to_bevy_mesh(shaper.0.base()))),
        MeshMaterial3d(materials.add(clay_material())),
    ));
}

/// What is visible of the figure.
pub fn shown(figure: &Figure, visible: &Visible) -> Character {
    let mut character = figure.0.clone();
    if !visible.clothes {
        character.outfit = character.outfit.undressed();
    }
    if !visible.colors {
        for slot in Slot::FACE {
            character.outfit.take_off(slot);
        }
    }
    character
}

/// Paints skin, eyes and mouth anew when their colours change.
fn color(
    figure: Res<Figure>,
    visible: Res<Visible>,
    body: Single<&MeshMaterial3d<StandardMaterial>, With<FigureMesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut painted: Local<Option<Option<Look>>>,
) {
    let look = visible.colors.then_some(figure.0.look);
    if *painted == Some(look) {
        return;
    }
    *painted = Some(look);
    let Some(mut material) = materials.get_mut(&body.0) else {
        return;
    };
    let old = [
        material.base_color_texture.take(),
        material.metallic_roughness_texture.take(),
    ];
    for texture in old.iter().flatten() {
        images.remove(texture);
    }
    *material = match look {
        Some(look) => skin_material(body_texture(&look), &mut images),
        None => clay_material(),
    };
}

fn clay_material() -> StandardMaterial {
    StandardMaterial {
        base_color: CLAY,
        perceptual_roughness: 0.85,
        reflectance: 0.3,
        ..default()
    }
}

pub fn skin_material(texture: Image, images: &mut Assets<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(images.add(texture)),
        perceptual_roughness: 1.0,
        metallic_roughness_texture: Some(images.add(body_gloss())),
        reflectance: 0.5,
        ..default()
    }
}

/// With smaller versions of itself, otherwise the pores would flicker from afar.
fn body_texture(look: &Look) -> Image {
    // Light has to be averaged, not the values of sRGB, which would get darker.
    let linear: [f32; 256] = std::array::from_fn(|value| srgb_to_linear(value as f32 / 255.0));
    let back: Vec<u8> = (0..=4096)
        .map(|value| (linear_to_srgb(value as f32 / 4096.0) * 255.0).round() as u8)
        .collect();
    let mut data = look.texture();
    let mut size = look::SIZE;
    let mut start = 0;
    let mut levels = 1;
    while size > 1 {
        let half = size / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        let level = data[start..].as_chunks::<4>().0;
        for rows in level.chunks_exact(2 * size) {
            let (upper, lower) = rows.split_at(size);
            for (a, b) in upper
                .as_chunks::<2>()
                .0
                .iter()
                .zip(lower.as_chunks::<2>().0)
            {
                next.extend(std::array::from_fn::<u8, 4, _>(|i| {
                    let light = [a[0], a[1], b[0], b[1]].map(|p| linear[usize::from(p[i])]);
                    back[(light.iter().sum::<f32>() * 1024.0).round() as usize]
                }));
            }
        }
        start = data.len();
        data.extend(next);
        size = half;
        levels += 1;
    }
    let mut image = square(look::SIZE, TextureFormat::Rgba8UnormSrgb);
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Eyes are shiny and skin is not. The green channel holds the roughness.
fn body_gloss() -> Image {
    const SIZE: usize = 128;
    let mut image = square(SIZE, TextureFormat::Rgba8Unorm);
    let [left, top, side] = look::EYE_AREA.map(|x| x * SIZE as f32);
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let [x, y] = [x, y].map(|at| at as f32 + 0.5);
            let eye = x >= left && x < left + side && y >= top && y < top + side;
            data.extend([0, if eye { 40 } else { SKIN_ROUGHNESS }, 0, 255]);
        }
    }
    image.data = Some(data);
    image
}

fn square(size: usize, format: TextureFormat) -> Image {
    let size = Extent3d {
        width: size as u32,
        height: size as u32,
        depth_or_array_layers: 1,
    };
    Image::new_uninit(
        size,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Creates the garments anew when the figure changes its clothes.
#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn dress(
    mut commands: Commands,
    figure: Res<Figure>,
    visible: Res<Visible>,
    shaper: Res<Shaper>,
    worn: Query<(Entity, &Worn)>,
    body: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut known: Local<HashMap<Garment, Handle<StandardMaterial>>>,
) {
    let outfit = shown(&figure, &visible).outfit;
    if worn.iter().count() == outfit.worn().count()
        && worn
            .iter()
            .all(|(_, w)| outfit.worn().any(|g| g == w.garment))
    {
        return;
    }
    for (entity, _) in &worn {
        commands.entity(entity).despawn();
    }
    let dressed = shaper.0.wardrobe().dress(shaper.0.base(), &outfit);
    if let Some(mut mesh) = meshes.get_mut(&body.0) {
        mesh.insert_indices(indices(&dressed.body));
    }
    for (garment, mesh) in dressed.garments {
        let material = known.entry(garment).or_insert_with(|| {
            let texture = images.add(garment_texture(garment));
            materials.add(garment_material(garment, texture))
        });
        commands.spawn((
            Worn {
                garment,
                positions: Vec::new(),
            },
            NoFrustumCulling,
            Mesh3d(meshes.add(to_bevy_mesh(&mesh))),
            MeshMaterial3d(material.clone()),
        ));
    }
}

fn garment_texture(garment: Garment) -> Image {
    Image::from_buffer(
        garment.texture(),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        }),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("covered by tests: valid PNG")
}

/// The colour comes from the vertices, see `garment_colors`.
pub fn garment_material(garment: Garment, texture: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(texture),
        alpha_mode: match garment.slot() {
            Slot::Brows | Slot::Lashes => AlphaMode::Blend,
            _ if garment.has_transparency() => AlphaMode::Mask(HAIR_CUTOFF),
            _ => AlphaMode::Opaque,
        },
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: if garment.slot() == Slot::Teeth {
            0.3
        } else {
            0.9
        },
        reflectance: 0.25,
        ..default()
    }
}

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn shape_figure(
    figure: Res<Figure>,
    visible: Res<Visible>,
    shaper: Res<Shaper>,
    mut worn: Query<(&mut Worn, &Mesh3d), Without<FigureMesh>>,
    mut height: ResMut<FigureHeight>,
    mut shape: ResMut<Shape>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let shaped = shaper.0.figure(&shown(&figure, &visible));
    for (mut worn, handle) in &mut worn {
        let garment = shaper.0.wardrobe().get(worn.garment);
        worn.positions = shaper
            .0
            .wardrobe()
            .fit(worn.garment, &figure.0.outfit, &shaped);
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            set_shape(&mut mesh, &garment.mesh, &worn.positions);
        }
    }
    height.0 = bounds(&shaped.positions).1[1] - shaped.lift;
    *shape = Shape::new(shaped);
    if let Some(mut mesh) = meshes.get_mut(&handle.0) {
        set_shape(&mut mesh, shaper.0.base(), &shape.positions);
    }
}

/// Loaded or restored figures may have unequal sides. With symmetry on, the
/// next change would silently make them equal.
fn allow_asymmetry(figure: Res<Figure>, mut editing: ResMut<Editing>) {
    if editing.symmetric && !figure.0.is_symmetric() {
        editing.symmetric = false;
    }
}

/// Vertex colours: highlighted zones and the colours of the garments.
fn paint(
    highlight: Res<Highlight>,
    figure: Res<Figure>,
    shaper: Res<Shaper>,
    zones: Res<Zones>,
    worn: Query<(&Worn, &Mesh3d), Without<FigureMesh>>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let base = shaper.0.base();
    let amounts = highlight.0.map(|(zone, side)| {
        let mut amounts = zones.0.amounts(zone);
        if let Some(side) = side {
            for (amount, position) in amounts.iter_mut().zip(&base.positions) {
                if side_of(*position) != side {
                    *amount = 0.0;
                }
            }
        }
        amounts
    });
    let tint = |position: usize| -> [f32; 4] {
        let amount = amounts.as_ref().map_or(0.0, |a| a[position]);
        std::array::from_fn(|i| 1.0 + amount * (HIGHLIGHT_TINT[i] - 1.0))
    };
    if highlight.is_changed()
        && let Some(mut mesh) = meshes.get_mut(&handle.0)
    {
        let vertices = base.vertices.iter();
        let colors: Vec<_> = vertices.map(|v| tint(v.position as usize)).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    for (worn, handle) in &worn {
        let Some(mut mesh) = meshes.get_mut(&handle.0) else {
            continue;
        };
        let garment = shaper.0.wardrobe().get(worn.garment);
        let chosen = figure.0.outfit.color(worn.garment.slot());
        let mut colors = garment_colors(&garment.mesh, chosen);
        for (color, vertex) in colors.iter_mut().zip(&garment.mesh.vertices) {
            let tint = tint(usize::from(garment.skin[vertex.position as usize]));
            *color = std::array::from_fn(|i| color[i] * tint[i]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
}

fn garment_colors(mesh: &BaseMesh, chosen: [u8; 3]) -> Vec<[f32; 4]> {
    let linear = |[r, g, b]: [u8; 3]| Color::srgb_u8(r, g, b).to_linear().to_f32_array();
    let mut colors = vec![linear(UNTINTED); mesh.vertices.len()];
    let chosen = linear(chosen);
    for part in mesh.parts.iter().filter(|p| p.name == TINTED) {
        let first = part.first_triangle as usize;
        let triangles = &mesh.triangles[first..][..part.triangle_count as usize];
        for &vertex in triangles.iter().flatten() {
            colors[vertex as usize] = chosen;
        }
    }
    colors
}

/// Everything to show a figure besides the edited one.
pub struct Model {
    pub body: Mesh,
    pub skin: Image,
    pub garments: Vec<(Garment, Mesh, Image)>,
    /// Without shoes.
    pub height: f32,
}

impl Model {
    pub fn new(morpher: &Morpher, character: &Character) -> Self {
        let (base, wardrobe) = (morpher.base(), morpher.wardrobe());
        let shaped = morpher.figure(character);
        let dressed = wardrobe.dress(base, &character.outfit);
        let mut body = to_bevy_mesh(base);
        body.insert_indices(indices(&dressed.body));
        set_shape(&mut body, base, &shaped.positions);
        body.insert_attribute(
            Mesh::ATTRIBUTE_COLOR,
            vec![[1.0_f32; 4]; base.vertices.len()],
        );
        let garments = dressed.garments.into_iter().map(|(garment, shown)| {
            let whole = &wardrobe.get(garment).mesh;
            let mut mesh = to_bevy_mesh(&shown);
            let fitted = wardrobe.fit(garment, &character.outfit, &shaped);
            set_shape(&mut mesh, whole, &fitted);
            let colors = garment_colors(whole, character.outfit.color(garment.slot()));
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            (garment, mesh, garment_texture(garment))
        });
        Self {
            garments: garments.collect(),
            body,
            skin: body_texture(&character.look),
            height: bounds(&shaped.positions).1[1] - shaped.lift,
        }
    }
}

/// Half of the body a position is on, from the figure's point of view.
pub fn side_of(position: [f32; 3]) -> Side {
    if position[0] >= 0.0 {
        Side::Left
    } else {
        Side::Right
    }
}

fn indices(mesh: &BaseMesh) -> Indices {
    Indices::U32(mesh.triangles.iter().flatten().copied().collect())
}

/// Topology and UVs, which stay the same for all figures.
fn to_bevy_mesh(base: &BaseMesh) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        base.vertices.iter().map(|v| v.uv).collect::<Vec<_>>(),
    )
    .with_inserted_indices(indices(base));
    set_shape(&mut mesh, base, &base.positions);
    mesh
}

pub fn set_shape(mesh: &mut Mesh, base: &BaseMesh, positions: &[[f32; 3]]) {
    let per_vertex = |values: &[[f32; 3]]| -> Vec<[f32; 3]> {
        base.vertices
            .iter()
            .map(|v| values[v.position as usize])
            .collect()
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, per_vertex(positions));
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, per_vertex(&base.normals(positions)));
}

fn spawn_floor(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.7, 0.02).mesh().resolution(96))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.33, 0.34),
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.0105, 0.0),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_texture_has_all_smaller_versions() {
        let image = body_texture(&Look::default());
        assert_eq!(image.texture_descriptor.mip_level_count, 12);
        let pixels: usize = (0..12).map(|level| (look::SIZE >> level).pow(2)).sum();
        assert_eq!(image.data.unwrap().len(), pixels * 4);
    }

    #[test]
    fn colours_survive_the_way_to_light_and_back() {
        for value in 0..=255u8 {
            let light = srgb_to_linear(f32::from(value) / 255.0);
            assert_eq!((linear_to_srgb(light) * 255.0).round() as u8, value);
        }
        // Black and white side by side reflect half of the light: not 128.
        assert_eq!((linear_to_srgb(0.5) * 255.0).round() as u8, 188);
    }

    #[test]
    fn every_texture_loads() {
        for &garment in Garment::ALL {
            let image = garment_texture(garment);
            assert_eq!(image.size(), UVec2::splat(512), "{garment:?}");
            assert!(image.texture_descriptor.format.is_srgb(), "{garment:?}");
        }
    }
}
