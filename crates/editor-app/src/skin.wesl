// Skin: pores and shine from textures, and light that spreads below the surface.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{lights, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::PbrInput,
    shadows::fetch_directional_shadow,
};

struct Skin {
    // How far light spreads below the surface; less on dark skin.
    scatter: f32,
    // 1 with pores and shine, 0 for the plain grey figure.
    surface: f32,
    // Direction to the lamp whose light spreads.
    key_light: vec3<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> skin: Skin;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var relief: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var smooth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var gloss: texture_2d<f32>;

// Red light travels farthest below the surface.
const REACH: vec3<f32> = vec3<f32>(0.32, 0.17, 0.12);
// In metres.
const ABOVE: f32 = 0.01;
const INVERSE_PI: f32 = 0.31830987;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let shine = textureSample(gloss, smooth_sampler, in.uv).rg;
    let slope = (textureSample(relief, smooth_sampler, in.uv).rg * 255.0 - 128.0) / 127.0;
    pbr.material.perceptual_roughness =
        mix(pbr.material.perceptual_roughness, shine.g, skin.surface);
    // Light from the side would make leather of the pores. In real skin it spreads
    // and fills them.
    let calm = mix(0.5, 1.0, smoothstep(0.0, 0.7, dot(pbr.world_normal, skin.key_light)));
    pbr.N = with_pores(pbr.N, slope * (skin.surface * calm), in);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color += vec4(spread_light(pbr, shine.r * skin.scatter), 0.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

// The directions of the texture follow from neighbouring pixels. So the mesh
// needs no tangents, which would have to change with every slider.
fn with_pores(normal: vec3<f32>, slope: vec2<f32>, in: VertexOutput) -> vec3<f32> {
    let place_x = dpdx(in.world_position.xyz);
    let place_y = dpdy(in.world_position.xyz);
    let uv_x = dpdx(in.uv);
    let uv_y = dpdy(in.uv);
    let across_x = cross(normal, place_x);
    let across_y = cross(place_y, normal);
    let turn = sign(dot(place_x, across_y));
    let right = (across_y * uv_x.x + across_x * uv_y.x) * turn;
    let up = -(across_y * uv_x.y + across_x * uv_y.y) * turn;
    let scale = inverseSqrt(max(max(dot(right, right), dot(up, up)), 1e-20));
    let rise = sqrt(max(1.0 - dot(slope, slope), 0.01));
    return normalize(normal * rise + (right * slope.x + up * slope.y) * scale);
}

// Light that enters the skin comes out again beside that place. Hence the edge of
// a shadow is soft and reddish. This is what the key light adds there.
fn spread_light(pbr: PbrInput, amount: f32) -> vec3<f32> {
    var added = vec3(0.0);
    if amount <= 0.0 {
        return added;
    }
    let reach = REACH * amount;
    let view_z = dot(vec4(
        view.view_from_world[0].z,
        view.view_from_world[1].z,
        view.view_from_world[2].z,
        view.view_from_world[3].z,
    ), pbr.world_position);
    // Just above the skin, where it does not lie in its own shadow. So only other
    // parts count: the jaw keeps the light away from the neck.
    let above = pbr.world_position + vec4(pbr.world_normal * ABOVE, 0.0);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let direction = lights.directional_lights[i].direction_to_light;
        // Only the edge of the main shadow is seen as such. The other lamps would
        // leave red patches on jaw and neck.
        if dot(direction, skin.key_light) < 0.999 {
            continue;
        }
        let facing = dot(pbr.world_normal, direction);
        let wrapped = saturate((facing + reach) / (1.0 + reach));
        let more = max(wrapped * sqrt(wrapped) - saturate(facing), vec3(0.0));
        // Most of the skin is well lit or turned away and is done here.
        if more.r <= 0.0 {
            continue;
        }
        let shadow = fetch_directional_shadow(
            i, above, pbr.world_normal, view_z, pbr.frag_coord.xy);
        added += more * shadow * lights.directional_lights[i].color.rgb;
    }
    return added * pbr.material.base_color.rgb * INVERSE_PI * view.exposure;
}
