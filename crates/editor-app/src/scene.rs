//! Figure, floor and light.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use character_core::{BaseMesh, Character, Morpher, Param, Side, mesh::bounds, zones::ZoneMap};

/// Factor on the material colour, warm instead of grey.
const HIGHLIGHT_TINT: [f32; 4] = [1.5, 1.05, 0.6, 1.0];

/// The figure being edited. Changes to it reshape the mesh.
#[derive(Resource, Default)]
pub struct Figure(pub Character);

/// Measured body height of the current figure in metres.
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

/// Current positions of the figure.
#[derive(Resource)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub joints: Vec<[f32; 3]>,
    /// Index of the lowest position, on which the figure stands.
    pub ground: usize,
}

impl Shape {
    fn new(morpher: &Morpher, character: &Character) -> Self {
        let character_core::Figure { positions, joints } = morpher.figure(character);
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

/// After this, `Shape` and mesh match the figure.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShapeSet;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        let morpher = Morpher::embedded().expect("the embedded data is covered by tests");
        // Compute it now: the mouse pointer may be on the figure in the first
        // frame.
        app.insert_resource(Shape::new(&morpher, &Character::default()))
            .insert_resource(Zones(ZoneMap::new(&morpher)))
            .insert_resource(Shaper(morpher))
            .insert_resource(Editing {
                symmetric: true,
                side: Side::Left,
            })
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
                    shape_figure
                        .run_if(resource_changed::<Figure>)
                        .in_set(ShapeSet),
                    paint_highlight.run_if(resource_changed::<Highlight>),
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

fn shape_figure(
    figure: Res<Figure>,
    shaper: Res<Shaper>,
    mut height: ResMut<FigureHeight>,
    mut shape: ResMut<Shape>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    *shape = Shape::new(&shaper.0, &figure.0);
    height.0 = bounds(&shape.positions).1[1];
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

fn paint_highlight(
    highlight: Res<Highlight>,
    shaper: Res<Shaper>,
    zones: Res<Zones>,
    handle: Single<&Mesh3d, With<FigureMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut mesh) = meshes.get_mut(&handle.0) else {
        return;
    };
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
    let colors: Vec<[f32; 4]> = base
        .vertices
        .iter()
        .map(|v| {
            let amount = amounts.as_ref().map_or(0.0, |a| a[v.position as usize]);
            std::array::from_fn(|i| 1.0 + amount * (HIGHLIGHT_TINT[i] - 1.0))
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

/// Half of the body a position is on, from the figure's point of view.
pub fn side_of(position: [f32; 3]) -> Side {
    if position[0] >= 0.0 {
        Side::Left
    } else {
        Side::Right
    }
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
    .with_inserted_indices(Indices::U32(
        base.triangles.iter().flatten().copied().collect(),
    ));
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
