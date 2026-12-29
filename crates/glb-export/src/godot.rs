//! Import settings that Godot expects as `.import` next to a GLB file.

use crate::rig::Rig;
use character_core::Morpher;

/// Maps the bones to Godot's humanoid profile and puts the figure into a
/// T-pose. Godot adds the remaining settings on first import.
pub fn import_settings(morpher: &Morpher) -> String {
    let rig = Rig::humanoid(morpher.skeleton());
    let bone_map: String = rig
        .bones
        .iter()
        .map(|bone| format!("\"bone_map/{0}\": &\"{0}\",\n", bone.name))
        .collect();
    // The feet stay as they are, otherwise the figure would stand on its heels.
    format!(
        r#"[remap]

importer="scene"
importer_version=1
type="PackedScene"

[params]

_subresources={{
"nodes": {{
"PATH:Skeleton3D": {{
"retarget/bone_map": Object(BoneMap,
"profile": Object(SkeletonProfileHumanoid,
"script": null
),
{bone_map}"script": null
),
"retarget/rest_fixer/fix_silhouette/enable": true,
"retarget/rest_fixer/fix_silhouette/filter": [&"LeftFoot", &"RightFoot"]
}}
}}
}}
"#
    )
}
