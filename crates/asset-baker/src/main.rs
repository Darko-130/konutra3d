//! Converts MakeHuman data (CC0) into the editor's binary formats.
//!
//! Usage: `cargo run -p asset-baker -- <MakeHuman folder> <target folder>`

mod obj;
mod rig;
mod target;

use character_core::{asset, morph};
use std::{path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, target] = args.as_slice() else {
        eprintln!("Usage: asset-baker <MakeHuman folder> <target folder>");
        return ExitCode::FAILURE;
    };
    match bake(Path::new(source), Path::new(target)) {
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

fn bake(source: &Path, output: &Path) -> Result<String, String> {
    let data = source.join("makehuman/data");
    let obj = obj::parse(&read(&data.join("3dobjs/base.obj"))?)?;
    let (mut skeleton, joints) = rig::parse(
        &read(&data.join("rigs/default.mhskel"))?,
        &read(&data.join("rigs/default_weights.mhw"))?,
        &obj,
    )?;
    let mut targets = Vec::new();
    for binding in morph::bindings() {
        let name = &binding.target;
        let path = data.join("targets").join(format!("{name}.target"));
        let offsets = target::parse(name, &read(&path)?)?;
        targets.push(target::for_mesh(name, &offsets, &obj.ids)?);
        skeleton
            .targets
            .push(rig::joint_target(name, &joints, &offsets));
    }

    let mesh = &obj.mesh;
    let mesh_bytes = asset::encode(mesh);
    let target_bytes = asset::encode_targets(&targets);
    let skeleton_bytes = asset::encode_skeleton(&skeleton);
    write(&output.join("base_mesh.bin"), &mesh_bytes)?;
    write(&output.join("targets.bin"), &target_bytes)?;
    write(&output.join("skeleton.bin"), &skeleton_bytes)?;
    Ok(format!(
        "Mesh: {} positions, {} triangles, {} bytes\nTargets: {}, {} bytes\nSkeleton: {} bones, {} bytes",
        mesh.positions.len(),
        mesh.triangles.len(),
        mesh_bytes.len(),
        targets.len(),
        target_bytes.len(),
        skeleton.bones.len(),
        skeleton_bytes.len()
    ))
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
