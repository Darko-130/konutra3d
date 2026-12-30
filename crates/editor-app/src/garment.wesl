// Clothes and hair. The standard material cuts hair off sharply; here the tips of
// the strands become thinner, with the samples that smooth edges anyway.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_bindings,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    @if(ALPHA_TO_COVERAGE) {
        let strands = textureSample(
            pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, in.uv).a;
        pbr.material.base_color.a = smoothstep(0.05, 0.75, strands);
    }
    pbr.material.base_color =
        alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
