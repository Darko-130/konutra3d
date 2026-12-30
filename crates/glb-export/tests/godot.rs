//! Checks the export for Godot in Godot itself, without a window.

use character_core::{
    Character, Garment, Morpher, Param, Slot,
    animation::{Animator, Motion},
    mesh::bounds,
};
use serde_json::Value;
use std::{path::Path, process::Command};

fn godot(project: &Path, args: &[&str]) -> String {
    let output = Command::new("godot")
        .arg("--headless")
        .arg("--path")
        .arg(project)
        .args(args)
        .output()
        .unwrap();
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn check(character: &Character, name: &str) {
    let morpher = Morpher::embedded().unwrap();
    let project = std::env::temp_dir().join(format!("godot-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&project).unwrap();
    let write = |file: &str, content: &[u8]| std::fs::write(project.join(file), content).unwrap();
    write("project.godot", b"config_version=5\n");
    write("check.gd", include_bytes!("godot.gd"));
    let settings = glb_export::godot_import_settings(&morpher);
    write("figure.glb.import", settings.as_bytes());
    write(
        "figure.glb",
        &glb_export::to_godot_glb(&morpher, character, name),
    );
    let import = godot(&project, &["--import"]);
    let text = godot(&project, &["--script", "res://check.gd"]);
    std::fs::remove_dir_all(&project).unwrap();

    let report = text.lines().find_map(|line| line.strip_prefix("RESULT "));
    let report = report.unwrap_or_else(|| panic!("{import}\n{text}"));
    let report: Value = serde_json::from_str(report).unwrap();
    let number = |key: &str| report[key].as_f64().unwrap() as f32;
    assert_eq!(report["skeleton"], "GeneralSkeleton");
    assert_eq!(report["unique"], true);
    assert_eq!(number("bones"), 56.0);
    assert_eq!(report["unknown"], serde_json::json!([]));
    assert_eq!(number("surfaces"), 3.0);
    assert_eq!(
        report["body_textures"],
        serde_json::json!([2048, 2048, 2048])
    );
    // Pores need tangents, which Godot computes itself. Channel 1 is green.
    assert_eq!(
        report["skin"],
        serde_json::json!({ "body": {
            "normal": 4096,
            "roughness": 1024,
            "channel": 1,
            "factor": 1.0,
            "tangents": true,
        } })
    );
    assert!(number("deviation") < 0.5, "{report}");

    // Straightened legs make the T-pose slightly taller than the rest pose.
    let figure = morpher.figure(character);
    let mut points = figure.positions.clone();
    for slot in [Slot::Hat, Slot::Socks, Slot::Shoes] {
        if let Some(garment) = character.outfit.get(slot) {
            let wardrobe = morpher.wardrobe();
            points.extend(wardrobe.fit(garment, &character.outfit, &figure));
        }
    }
    let (low, high) = bounds(&points);
    let growth = number("height") - (high[1] - low[1]);
    assert!((-0.01..0.05).contains(&growth), "{report}");
    assert!(number("width") > high[0] - low[0], "{report}");
    let animations = report["animations"].as_object().unwrap();
    assert_eq!(animations.len(), Motion::ALL.len());
    let animator = Animator::new(
        morpher.skeleton(),
        &morpher.figure(character).joints,
        character,
    );
    for motion in Motion::ALL {
        let animation = &animations[motion.id()];
        let number = |key: &str| animation[key].as_f64().unwrap() as f32;
        assert_eq!(animation["loops"], motion.loops(), "{motion:?}");
        assert!((number("length") - animator.duration(motion)).abs() < 0.01);
        assert!(number("lowest").abs() < 0.03, "{motion:?}: {animation}");
        if motion == Motion::Jump {
            assert!(number("highest") > 0.2, "{animation}");
        }
    }
    let garments = report["garments"].as_object().unwrap();
    assert_eq!(garments.len(), character.outfit.worn().count());
    for garment in character.outfit.worn() {
        let found = &garments[garment.id()];
        assert_eq!(found["skeleton"], true, "{found}");
        assert_eq!(found["texture"].as_f64(), Some(512.0), "{found}");
        // Values of Godot's `BaseMaterial3D.Transparency`.
        let transparency = match garment.slot() {
            // Soft edges, but with depth.
            Slot::Brows | Slot::Lashes => 4.0,
            _ if garment.has_transparency() => 2.0,
            _ => 0.0,
        };
        assert_eq!(found["transparency"], transparency, "{found}");
        assert!(found["skin"].as_f64().unwrap() > 50.0, "{found}");
        let [r, g, b] = character.outfit.color(garment.slot());
        assert_eq!(found["color"], format!("{r:02x}{g:02x}{b:02x}"));
    }
    let face = report["face"].as_object().unwrap();
    assert_eq!(face.len(), 44, "{:?}", face.keys());
    for (name, shape) in face {
        let motion = shape["motion"].as_f64().unwrap();
        let least = if name == "Neutral" { 0.0 } else { 0.0005 };
        assert!((least..0.08).contains(&motion), "{name}: {shape}");
        assert_eq!(shape["strength"], 0.0);
    }
    let neutral = face["Neutral"]["motion"].as_f64().unwrap();
    assert_eq!(neutral > 0.001, !character.is_relaxed());
    let moving: Vec<&str> = serde_json::from_value::<Vec<String>>(report["moving"].clone())
        .unwrap()
        .iter()
        .map(|name| {
            Garment::ALL
                .iter()
                .find(|g| g.id() == name)
                .map_or("body", |g| g.id())
        })
        .collect();
    let expected = |name: &str| moving.contains(&name);
    assert!(expected("body") && expected("LightLashes") && expected("NaturalTeeth"));
    assert!(!expected("Boots") && !expected("Sneakers"), "{moving:?}");
    // The figure stands flat on the floor.
    assert!(number("heel").abs() < 0.02, "{report}");
    assert!(number("toes").abs() < 0.02, "{report}");
}

#[test]
fn godot_imports_the_export() {
    if Command::new("godot").arg("--version").output().is_err() {
        eprintln!("SKIPPED: Godot is not installed");
        return;
    }
    let mut extreme = Character::default();
    for (param, value) in [
        (Param::Height, 1.0),
        (Param::Weight, 0.8),
        (Param::LegLength, 1.0),
        (Param::ArmLength, -1.0),
    ] {
        extreme.set(param, value);
    }
    let mut dressed = Character::default();
    dressed.outfit.wear(Garment::Braid);
    dressed.outfit.wear(Garment::Shirt);
    dressed.outfit.wear(Garment::Skirt);
    for accessory in [
        Garment::TopHat,
        Garment::Sunglasses,
        Garment::FullBeard,
        Garment::KneeSocks,
    ] {
        dressed.outfit.wear(accessory);
    }
    let mut in_dress = Character::default();
    in_dress.set(Param::Smile, 0.6);
    in_dress.outfit.wear(Garment::CocktailDress);
    in_dress.outfit.wear(Garment::Boots);
    let mut in_shoes = extreme.clone();
    in_shoes.outfit.wear(Garment::Jeans);
    in_shoes.outfit.wear(Garment::Sneakers);
    std::thread::scope(|scope| {
        scope.spawn(|| check(&dressed, "dressed"));
        scope.spawn(|| check(&in_dress, "dress"));
        scope.spawn(|| check(&in_shoes, "shoes"));
        scope.spawn(|| check(&Character::default(), "neutral"));
        scope.spawn(|| check(&extreme, "extreme"));
    });
}
