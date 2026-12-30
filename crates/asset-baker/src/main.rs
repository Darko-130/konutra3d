//! Converts MakeHuman data (CC0) into the editor's binary formats.
//!
//! Usage: `cargo run -p asset-baker -- <MakeHuman folder> <garments.json> <target
//! folder>`. `garments.py` creates `garments.json`.

mod cover;
mod garment;
mod obj;
mod rig;
mod swing;
mod target;

use character_core::{
    Character, Garment, Language, Morpher, Slot,
    animation::Motion,
    asset, morph,
    presets::PRESETS,
    skeleton::{Skeleton, Weights},
};
use std::{path::Path, process::ExitCode};

/// Skirts are tried on by these presets, everything else by all.
const MOVERS: [&str; 3] = ["Woman", "Athletic woman", "Plump"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, garments, target] = args.as_slice() else {
        eprintln!("Usage: asset-baker <MakeHuman folder> <garments.json> <target folder>");
        return ExitCode::FAILURE;
    };
    match bake(Path::new(source), Path::new(garments), Path::new(target)) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn bake(source: &Path, garments: &Path, output: &Path) -> Result<String, String> {
    let data = source.join("makehuman/data");
    let obj = obj::parse(&read(&data.join("3dobjs/base.obj"))?)?;
    let (mut skeleton, joints, influences) = rig::parse(
        &read(&data.join("rigs/default.mhskel"))?,
        &read(&data.join("rigs/default_weights.mhw"))?,
        &obj,
    )?;
    let (mut wardrobe, helpers) = garment::parse(&read(garments)?, &obj, &influences, &skeleton)?;
    let mut targets = Vec::new();
    for binding in morph::bindings() {
        let name = &binding.target;
        let path = data.join("targets").join(format!("{name}.target"));
        let offsets = target::parse(name, &read(&path)?)?;
        targets.push(target::for_mesh(name, &offsets, &obj.ids)?);
        wardrobe.targets.push(helpers.target(name, &offsets));
        skeleton
            .targets
            .push(rig::joint_target(name, &joints, &offsets));
    }

    let mesh = &obj.mesh;
    wardrobe
        .prepare(mesh, skeleton.bones.len())
        .map_err(|e| e.to_string())?;
    let morpher = Morpher::new(
        mesh.clone(),
        targets.clone(),
        skeleton.clone(),
        wardrobe.clone(),
    )
    .map_err(|e| e.to_string())?;
    let figures = PRESETS
        .iter()
        .filter(|preset| MOVERS.contains(&preset.name(Language::English)));
    let movers: Vec<_> = figures
        .map(|preset| {
            swing::Mover::new(&morpher, &preset.character(), &[Motion::Walk, Motion::Run])
        })
        .collect();
    let motions = [Motion::Idle, Motion::Walk, Motion::Run, Motion::Wave];
    let all: Vec<_> = PRESETS
        .iter()
        .map(|preset| preset.character())
        .chain([Character::default()])
        .map(|character| swing::Mover::new(&morpher, &character, &motions))
        .collect();
    for (garment, id) in wardrobe.garments.iter_mut().zip(Garment::ALL) {
        if Slot::FACE.contains(&id.slot()) || matches!(id.slot(), Slot::Beard | Slot::Glasses) {
            continue;
        }
        let path = output.join("garments").join(format!("{}.png", id.id()));
        let hair = (id.slot() == Slot::Hair)
            .then(|| image::open(&path).map(|image| image.to_luma_alpha8()))
            .transpose()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let declared = garment.hides.clone();
        // Arms leave the armholes of a garment without sleeves when they are raised.
        let sleeves = arms(&garment.weights, &skeleton);
        let sleeves = sleeves.iter().filter(|&&arm| arm).count();
        let bare = match id.slot() {
            Slot::Top | Slot::Dress if 10 * sleeves < garment.weights.len() => {
                arms(&skeleton.weights, &skeleton)
            }
            _ => vec![false; mesh.positions.len()],
        };
        let mut border = cover::cover(garment, *id, mesh, &bare, hair.as_ref());
        if id.is_skirt() {
            let [before, after] =
                swing::settle(garment, &movers, mesh, &wardrobe.helpers, &skeleton);
            println!("{}: {before} spots poke through, now {after}", garment.name);
            garment.hides = declared;
            border = cover::cover(garment, *id, mesh, &bare, None);
        }
        if matches!(id.slot(), Slot::Top | Slot::Bottom | Slot::Dress) {
            let [before, after] = swing::hide(garment, &all, mesh, &skeleton, &border);
            println!(
                "{}: {sleeves} of {} positions on the arms, {before} spots pass in motion, now {after}",
                garment.name,
                garment.weights.len()
            );
        }
    }
    let mesh_bytes = asset::encode(mesh);
    let target_bytes = asset::encode_targets(&targets);
    let skeleton_bytes = asset::encode_skeleton(&skeleton);
    write(&output.join("base_mesh.bin"), &mesh_bytes)?;
    write(&output.join("targets.bin"), &target_bytes)?;
    write(&output.join("skeleton.bin"), &skeleton_bytes)?;
    let wardrobe_bytes = asset::encode_wardrobe(&wardrobe);
    write(&output.join("wardrobe.bin"), &wardrobe_bytes)?;
    Ok(format!(
        "Mesh: {} positions, {} triangles, {} bytes\nTargets: {}, {} bytes\nSkeleton: {} bones, {} bytes\nGarments: {}, {} helpers, {} bytes",
        mesh.positions.len(),
        mesh.triangles.len(),
        mesh_bytes.len(),
        targets.len(),
        target_bytes.len(),
        skeleton.bones.len(),
        skeleton_bytes.len(),
        wardrobe.garments.len(),
        wardrobe.helpers.len(),
        wardrobe_bytes.len()
    ))
}

/// Which positions mostly follow the bones of the arms, without the shoulders.
fn arms(weights: &[Weights], skeleton: &Skeleton) -> Vec<bool> {
    let arm = |bone: u16| {
        let name = &skeleton.bones[usize::from(bone)].name;
        name.starts_with("upperarm") || name.starts_with("lowerarm")
    };
    let share = |w: &Weights| -> f32 {
        let pairs = w.bones.iter().zip(w.weights);
        pairs.filter(|(bone, _)| arm(**bone)).map(|(_, w)| w).sum()
    };
    weights.iter().map(|w| share(w) > 0.5).collect()
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
