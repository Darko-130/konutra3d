//! Takes pictures of figures for the library, out of sight and one after the other.

use crate::{
    camera::{ViewPreset, perspective},
    folders,
    library::Library,
    lighting::StudioLight,
    scene::{Model, Shaper, garment_material},
    skin::{GarmentMaterial, SkinMaps, SkinMaterial},
};
use bevy::{
    camera::{
        RenderTarget, Viewport,
        visibility::{NoFrustumCulling, RenderLayers},
    },
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use bevy_egui::{EguiContexts, egui};
use character_core::Character;
use image::codecs::jpeg::JpegEncoder;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

/// Only the cameras of the studio see this layer.
pub const LAYER: usize = 1;
/// Away from the edited figure, whose shadow would fall on this one.
const PLACE: Vec3 = Vec3::new(100.0, 0.0, 0.0);
/// Size of one of the two views, which lie side by side in a picture.
pub const SIZE: UVec2 = UVec2::new(256, 384);
pub const VIEWS: [ViewPreset; 2] = [ViewPreset::Body, ViewPreset::Face];
/// Counts up when light or skin changes, so that all pictures are taken again.
const LIGHTING: u32 = 5;
/// Until everything has certainly reached the graphics card.
const FRAMES_TO_DRAW: u8 = 3;
/// Decoding many at once would make the window stutter.
const LOADED_PER_FRAME: usize = 3;

#[derive(Resource, Default)]
pub struct Pictures {
    /// `None` if it could not be taken.
    ready: HashMap<u64, Option<egui::TextureHandle>>,
    wanted: Vec<(u64, Character)>,
    job: Option<Job>,
}

struct Job {
    id: u64,
    step: Step,
}

enum Step {
    Shape(Task<Model>),
    Draw {
        set: Vec<Entity>,
        picture: Handle<Image>,
        frames: u8,
    },
    Develop,
}

impl Pictures {
    /// Orders the picture if it is missing.
    pub fn get(&mut self, id: u64, character: &Character) -> Option<&egui::TextureHandle> {
        if !self.ready.contains_key(&id) && self.wanted.len() < LOADED_PER_FRAME {
            self.wanted.push((id, character.clone()));
        }
        self.ready.get(&id)?.as_ref()
    }
}

pub struct StudioPlugin;

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pictures>()
            .add_systems(Update, (work, tidy));
    }
}

fn file_of(id: u64) -> Option<PathBuf> {
    Some(folder()?.join(format!("{id:016x}-{LIGHTING}.jpg")))
}

fn folder() -> Option<PathBuf> {
    Some(folders::cache()?.join("pictures"))
}

#[expect(clippy::too_many_arguments, reason = "inputs of a Bevy system")]
fn work(
    mut commands: Commands,
    mut contexts: EguiContexts,
    shaper: Res<Shaper>,
    light: Res<StudioLight>,
    mut pictures: ResMut<Pictures>,
    mut meshes: ResMut<Assets<Mesh>>,
    maps: Res<SkinMaps>,
    mut skins: ResMut<Assets<SkinMaterial>>,
    mut materials: ResMut<Assets<GarmentMaterial>>,
    mut images: ResMut<Assets<Image>>,
) -> Result {
    let pictures = pictures.bypass_change_detection();
    for (id, character) in std::mem::take(&mut pictures.wanted) {
        let known = file_of(id).and_then(|path| image::open(path).ok());
        if let Some(picture) = known {
            let texture = texture(contexts.ctx_mut()?, id, &picture.to_rgb8());
            pictures.ready.insert(id, Some(texture));
        } else if pictures.job.is_none() && maps.ready() {
            let morpher = shaper.0.clone();
            let model = async move { Model::new(&morpher, &character) };
            let step = Step::Shape(AsyncComputeTaskPool::get().spawn(model));
            pictures.job = Some(Job { id, step });
        }
    }
    let Some(job) = &mut pictures.job else {
        return Ok(());
    };
    match &mut job.step {
        Step::Shape(task) => {
            if let Some(model) = check_ready(task) {
                let size = SIZE * UVec2::new(VIEWS.len() as u32, 1);
                let format = TextureFormat::Rgba8UnormSrgb;
                let picture = images.add(Image::new_target_texture(size.x, size.y, format, None));
                let mut set = cameras(&mut commands, &light, &picture, model.height);
                set.extend(pose(
                    &mut commands,
                    model,
                    &maps,
                    &mut meshes,
                    &mut skins,
                    &mut materials,
                    &mut images,
                ));
                job.step = Step::Draw {
                    set,
                    picture,
                    frames: FRAMES_TO_DRAW,
                };
            }
        }
        Step::Draw { frames, .. } if *frames > 0 => *frames -= 1,
        Step::Draw { set, picture, .. } => {
            let set = std::mem::take(set);
            commands
                .spawn(Screenshot::image(picture.clone()))
                .observe(develop(job.id, set));
            job.step = Step::Develop;
        }
        Step::Develop => {}
    }
    Ok(())
}

/// Stores the picture and clears the set.
fn develop(
    id: u64,
    set: Vec<Entity>,
) -> impl FnMut(On<ScreenshotCaptured>, Commands, EguiContexts, ResMut<Pictures>) -> Result {
    move |captured, mut commands, mut contexts, mut pictures| {
        for &entity in &set {
            commands.entity(entity).despawn();
        }
        pictures.job = None;
        let texture = match captured.image.clone().try_into_dynamic() {
            Ok(picture) => {
                let picture = picture.to_rgb8();
                // It would only be taken again next time.
                if let Err(error) = keep(id, &picture) {
                    warn!("could not store a picture: {error}");
                }
                Some(texture(contexts.ctx_mut()?, id, &picture))
            }
            Err(error) => {
                warn!("could not take a picture: {error}");
                None
            }
        };
        pictures.ready.insert(id, texture);
        Ok(())
    }
}

fn keep(id: u64, picture: &image::RgbImage) -> Result<(), Box<dyn std::error::Error>> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(picture)?;
    let path = file_of(id).ok_or("there is no cache folder")?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(crate::document::store(&path, &jpeg)?)
}

fn texture(ctx: &egui::Context, id: u64, picture: &image::RgbImage) -> egui::TextureHandle {
    let size = [picture.width(), picture.height()].map(|side| side as usize);
    let picture = egui::ColorImage::from_rgb(size, picture);
    ctx.load_texture(format!("{id:x}"), picture, egui::TextureOptions::LINEAR)
}

/// One camera for each view.
fn cameras(
    commands: &mut Commands,
    light: &StudioLight,
    picture: &Handle<Image>,
    height: f32,
) -> Vec<Entity> {
    let views = VIEWS.into_iter().enumerate();
    let cameras = views.map(|(index, view)| {
        let mut transform = view.transform(height);
        transform.translation += PLACE;
        let camera = Camera {
            order: index as isize - VIEWS.len() as isize,
            viewport: Some(Viewport {
                physical_position: UVec2::new(index as u32 * SIZE.x, 0),
                physical_size: SIZE,
                ..default()
            }),
            clear_color: match index {
                0 => ClearColorConfig::Default,
                // Would wipe the first view.
                _ => ClearColorConfig::None,
            },
            ..default()
        };
        commands
            .spawn((
                Camera3d::default(),
                light.camera(),
                camera,
                RenderTarget::Image(picture.clone().into()),
                RenderLayers::layer(LAYER),
                perspective(),
                transform,
            ))
            .id()
    });
    cameras.collect()
}

fn pose(
    commands: &mut Commands,
    model: Model,
    maps: &SkinMaps,
    meshes: &mut Assets<Mesh>,
    skins: &mut Assets<SkinMaterial>,
    materials: &mut Assets<GarmentMaterial>,
    images: &mut Assets<Image>,
) -> Vec<Entity> {
    let set = || {
        (
            NoFrustumCulling,
            RenderLayers::layer(LAYER),
            Transform::from_translation(PLACE),
        )
    };
    let (skin, colors) = model.skin;
    let skin = maps.material(skin, images.add(colors));
    let body = (
        set(),
        Mesh3d(meshes.add(model.body)),
        MeshMaterial3d(skins.add(skin)),
    );
    let mut parts = vec![commands.spawn(body).id()];
    for (garment, mesh, texture) in model.garments {
        let material = garment_material(garment, images.add(texture));
        let garment = (
            set(),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(material)),
        );
        parts.push(commands.spawn(garment).id());
    }
    parts
}

/// Frees memory when the library closes and removes pictures that no figure uses
/// any more when it opens.
fn tidy(library: Res<Library>, mut pictures: ResMut<Pictures>, mut was_open: Local<bool>) {
    if library.open == *was_open {
        return;
    }
    *was_open = library.open;
    if !library.open {
        pictures.ready.clear();
        return;
    }
    let used: HashSet<_> = library.entries.iter().map(|e| e.picture).collect();
    let used: HashSet<_> = used.into_iter().filter_map(file_of).collect();
    let files = folder().and_then(|folder| std::fs::read_dir(folder).ok());
    for file in files.into_iter().flatten().flatten() {
        let path = file.path();
        if path.extension().is_some_and(|e| e == "jpg") && !used.contains(&path) {
            // Harmless, it is only a small file too many.
            let _ = std::fs::remove_file(path);
        }
    }
}
