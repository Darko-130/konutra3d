//! Figure, floor and light.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{
        CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType,
    },
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use character_core::{
    BaseMesh, Character, Garment, Morpher, Param, Side, Slot,
    mesh::bounds,
    wardrobe::{HAIR_CUTOFF, TINTED, UNTINTED},
    zones::ZoneMap,
};
use std::collections::HashMap;

/// Factor on the material colour, warm instead of grey.
const HIGHLIGHT_TINT: [f32; 4] = [1.5, 1.05, 0.6, 1.0];

/// The figure being edited. Changes to it reshape the mesh.
#[derive(Resource, Default)]
pub struct Figure(pub Character);

/// Whether the figure shows what it wears. The body is easier to shape without.
#[derive(Resource)]
pub struct ShowOutfit(pub bool);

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
pub struct Shaper(pub Morpher);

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
            .insert_resource(Shaper(morpher))
            .insert_resource(Editing {
                symmetric: true,
                side: Side::Left,
            })
            .insert_resource(ShowOutfit(true))
            .init_resource::<Highlight>()
            .init_resource::<Figure>()
            .init_resource::<FigureHeight>()
            .insert_resource(ClearColor(Color::srgb(0.20, 0.21, 0.22)))
            .insert_resource(GlobalAmbientLight {
                brightness: 120.0,
                ..default()
            })
            .add_systems(Startup, (spawn_character, spawn_floor, spawn_lights))
            .add_systems(
                Update,
                (
                    allow_asymmetry.run_if(resource_changed::<Figure>),
                    (dress, shape_figure)
                        .chain()
                        .run_if(resource_changed::<Figure>.or_else(resource_changed::<ShowOutfit>))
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
        // Matte, neutral tone.
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.55, 0.55),
            perceptual_roughness: 0.85,
            reflectance: 0.3,
            ..default()
        })),
    ));
}

/// What is visible of the figure.
fn shown(figure: &Figure, outfit: &ShowOutfit) -> Character {
    let mut character = figure.0.clone();
    if !outfit.0 {
        character.outfit = Default::default();
    }
    character
}

/// Creates the garments anew when the figure changes its clothes.
#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn dress(
    mut commands: Commands,
    figure: Res<Figure>,
    show: Res<ShowOutfit>,
    shaper: Res<Shaper>,
    worn: Query<(Entity, &Worn)>,
    body: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut known: Local<HashMap<Garment, Handle<StandardMaterial>>>,
) {
    let outfit = shown(&figure, &show).outfit;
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
        let material = known
            .entry(garment)
            .or_insert_with(|| materials.add(garment_material(garment, &mut images)));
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

/// The colour comes from the vertices, see `paint`.
fn garment_material(garment: Garment, images: &mut Assets<Image>) -> StandardMaterial {
    let texture = Image::from_buffer(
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
    );
    StandardMaterial {
        base_color_texture: Some(images.add(texture.expect("covered by tests: valid PNG"))),
        alpha_mode: if garment.slot() == Slot::Hair {
            AlphaMode::Mask(HAIR_CUTOFF)
        } else {
            AlphaMode::Opaque
        },
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.9,
        reflectance: 0.25,
        ..default()
    }
}

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn shape_figure(
    figure: Res<Figure>,
    show: Res<ShowOutfit>,
    shaper: Res<Shaper>,
    mut worn: Query<(&mut Worn, &Mesh3d), Without<FigureMesh>>,
    mut height: ResMut<FigureHeight>,
    mut shape: ResMut<Shape>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let shaped = shaper.0.figure(&shown(&figure, &show));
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
        let linear = |[r, g, b]: [u8; 3]| Color::srgb_u8(r, g, b).to_linear().to_f32_array();
        let mut colors = vec![linear(UNTINTED); garment.mesh.vertices.len()];
        let chosen = linear(figure.0.outfit.color(worn.garment.slot()));
        for part in garment.mesh.parts.iter().filter(|p| p.name == TINTED) {
            let first = part.first_triangle as usize;
            let triangles = &garment.mesh.triangles[first..][..part.triangle_count as usize];
            for &vertex in triangles.iter().flatten() {
                colors[vertex as usize] = chosen;
            }
        }
        for (color, vertex) in colors.iter_mut().zip(&garment.mesh.vertices) {
            let tint = tint(usize::from(garment.skin[vertex.position as usize]));
            *color = std::array::from_fn(|i| color[i] * tint[i]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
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

/// Key light with shadows, weak fill light and rim light from behind.
fn spawn_lights(mut commands: Commands) {
    for (from, illuminance, shadows) in [
        (Vec3::new(-2.0, 3.0, 3.0), 5500.0, true),
        (Vec3::new(3.0, 1.5, 2.0), 1000.0, false),
        (Vec3::new(1.0, 2.5, -3.0), 4000.0, false),
    ] {
        commands.spawn((
            DirectionalLight {
                illuminance,
                shadow_maps_enabled: shadows,
                ..default()
            },
            bevy::light::CascadeShadowConfigBuilder {
                maximum_distance: 10.0,
                first_cascade_far_bound: 2.5,
                ..default()
            }
            .build(),
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_texture_loads() {
        let mut images = Assets::<Image>::default();
        for &garment in Garment::ALL {
            let material = garment_material(garment, &mut images);
            let image = images.get(&material.base_color_texture.unwrap()).unwrap();
            assert_eq!(image.size(), UVec2::splat(512), "{garment:?}");
            assert!(image.texture_descriptor.format.is_srgb(), "{garment:?}");
        }
    }
}
