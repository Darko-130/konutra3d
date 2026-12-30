//! Checks the export in a real program: Blender without its interface.

use character_core::{
    Character, Garment, Morpher, Param, animation::Motion, character::Side,
    expression::EXPRESSIONS, mesh::bounds,
};
use serde_json::Value;
use std::process::Command;

fn import(morpher: &Morpher, character: &Character, name: &str) -> Value {
    let path = std::env::temp_dir().join(format!("{name}-{}.glb", std::process::id()));
    std::fs::write(&path, glb_export::to_glb(morpher, character, name)).unwrap();
    let output = Command::new("blender")
        .args([
            "--background",
            "--factory-startup",
            "--python-exit-code",
            "1",
        ])
        .arg("--python")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/blender.py"))
        .arg("--")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let report = text.lines().find_map(|line| line.strip_prefix("RESULT "));
    let report = report.unwrap_or_else(|| {
        panic!("{text}\n{}", String::from_utf8_lossy(&output.stderr));
    });
    serde_json::from_str(report).unwrap()
}

fn vector(value: &Value) -> Vec<f32> {
    serde_json::from_value(value.clone()).unwrap()
}

fn assert_close(actual: &Value, expected: &[f32], what: &str) {
    for (a, e) in vector(actual).iter().zip(expected) {
        assert!(
            (a - e).abs() < 1e-3,
            "{what}: {actual} instead of {expected:?}"
        );
    }
}

fn check(character: &Character, name: &str) {
    let morpher = Morpher::embedded().unwrap();
    let report = import(&morpher, character, name);
    let figure = morpher.figure(character);
    let base = &morpher
        .wardrobe()
        .dress(morpher.base(), &character.outfit)
        .body;
    let parts = base.parts.iter().filter(|p| p.triangle_count > 0).count();

    let (low, high) = bounds(&figure.positions);
    assert_close(&report["low"], &low, "lower corner");
    assert_close(&report["high"], &high, "upper corner");
    assert!(report["rest_error"].as_f64().unwrap() < 1e-4);
    assert_eq!(report["triangles"], base.triangles.len());
    assert_eq!(report["materials"].as_array().unwrap().len(), parts);
    // All parts of the body share the colours; only skin has pores.
    let textures = report["textures"].as_array().unwrap();
    assert_eq!(textures.len(), parts);
    for (images, part) in textures.iter().zip(report["materials"].as_array().unwrap()) {
        let mut expected = serde_json::json!({ "body": [2048, 2048] });
        if part == "body" {
            expected["skin_normal"] = serde_json::json!([4096, 4096]);
            expected["skin_roughness"] = serde_json::json!([1024, 1024]);
        }
        assert_eq!(*images, expected, "{part}");
    }
    let connected = serde_json::json!({ "Normal": "NORMAL_MAP", "Roughness": "SEPARATE_COLOR" });
    assert_eq!(report["skin"], connected);
    for scale in report["scales"].as_array().unwrap() {
        assert_close(scale, &[1.0; 3], "scale");
    }
    assert!(report["outward_normals"].as_f64().unwrap() > 0.99);

    // Blender counts V from the bottom.
    let uvs = || base.vertices.iter().map(|v| v.uv);
    let range = |axis: usize| {
        uvs()
            .map(|uv| uv[axis])
            .fold((1.0f32, 0.0f32), |(low, high), x| (low.min(x), high.max(x)))
    };
    let ((u_low, u_high), (v_low, v_high)) = (range(0), range(1));
    assert_close(&report["uv_low"], &[u_low, 1.0 - v_high], "UV");
    assert_close(&report["uv_high"], &[u_high, 1.0 - v_low], "UV");

    let animations: Vec<String> = serde_json::from_value(report["animations"].clone()).unwrap();
    for motion in Motion::ALL {
        let found = animations.iter().any(|name| name.starts_with(motion.id()));
        assert!(found, "{motion:?}: {animations:?}");
    }

    let bones = &morpher.skeleton().bones;
    assert_eq!(report["bones"].as_object().unwrap().len(), bones.len());
    for bone in bones {
        let head = figure.joints[usize::from(bone.head)];
        assert_close(&report["bones"][&bone.name], &head, &bone.name);
        let parent = bone.parent.map(|p| bones[usize::from(p)].name.as_str());
        assert_eq!(report["parents"][&bone.name].as_str(), parent);
    }

    // The bent left knee moves only the left lower leg, and moves it backwards.
    assert!(report["moved_count"].as_u64().unwrap() > 200);
    assert!(report["moved_right"].as_f64().unwrap() > 0.0);
    let knee = report["knee"][1].as_f64().unwrap();
    assert!(report["moved_high"].as_f64().unwrap() < knee + 0.12);
    assert!(report["foot_back"].as_f64().unwrap() < -0.1);
}

/// The figure shows its expression, and shape keys lead to all others.
fn check_expression() {
    let morpher = Morpher::embedded().unwrap();
    let mut character = Character::default();
    let happy = EXPRESSIONS.iter().find(|e| e.id == "Happy").unwrap();
    character.express(happy, 0.8);
    let report = import(&morpher, &character, "expression");
    character.relax();
    let expected = morpher.figure(&character).positions;
    let arrived: Vec<[f32; 3]> = serde_json::from_value(report["neutral"].clone()).unwrap();
    for point in &arrived {
        let same = |p: &[f32; 3]| (0..3).all(|i| (p[i] - point[i]).abs() < 2e-4);
        assert!(expected.iter().any(same), "{point:?}");
    }
    let number = |name: &str, key: &str| report["faces"][name][key].as_f64().unwrap();
    // Eyelids move by about their opening, and only on the chosen side.
    assert!((0.004..0.03).contains(&number("Blink", "most")));
    assert!((0.01..0.08).contains(&number("Surprised", "most")));
    assert!(number("Blink", "right") < -0.02 && number("EyeClosedLeft", "right") > 0.0);
    let head = 0.8 * morpher.figure(&Character::default()).positions[0][1];
    assert!(number("Surprised", "low") > f64::from(head));
    let keys = report["shape_keys"].as_object().unwrap();
    assert!(keys.values().all(|n| *n == 44), "{keys:?}");
}

fn check_dressed() {
    let morpher = Morpher::embedded().unwrap();
    let mut character = Character::default();
    let worn = [
        Garment::Ponytail,
        Garment::SuitJacket,
        Garment::Jeans,
        Garment::CasualShoes,
    ];
    for garment in worn {
        character.outfit.wear(garment);
    }
    let report = import(&morpher, &character, "dressed");
    let garments = report["garments"].as_object().unwrap();
    assert_eq!(garments.len(), worn.len() + 3, "{garments:?}");
    let number = |name: &str, key: &str| garments[name][key].as_f64().unwrap();
    for garment in worn {
        let size = serde_json::json!([[512, 512]]);
        assert_eq!(garments[garment.id()]["images"], size);
    }
    // The figure stands on the soles of its shoes.
    assert!(number("CasualShoes", "low").abs() < 1e-3);
    assert!(number("Ponytail", "high") > number("SuitJacket", "high"));
    // The bent knee takes trousers and shoe along, but nothing above.
    assert!(number("Jeans", "moved") > 50.0);
    assert!(number("CasualShoes", "moved") > 50.0);
    assert_eq!(number("Ponytail", "moved"), 0.0);
    assert_eq!(number("SuitJacket", "moved"), 0.0);
    let triangles = report["triangles"].as_u64().unwrap() as usize;
    assert!(triangles < morpher.base().triangles.len());
}

#[test]
fn blender_reads_the_export() {
    if Command::new("blender").arg("--version").output().is_err() {
        eprintln!("SKIPPED: Blender is not installed");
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
    extreme.set_side(Param::ThighFat, Side::Left, 1.0);
    std::thread::scope(|scope| {
        scope.spawn(check_dressed);
        scope.spawn(check_expression);
        scope.spawn(|| check(&Character::default(), "neutral"));
        scope.spawn(|| check(&extreme, "extreme"));
    });
}
