// Cars, people, posts and other plain things: Bevy's own material, and the light of the street lamps on it.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::mesh_view_bindings::view;

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> unused: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var lamps_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var lamps_s: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    var out: FragmentOutput;
    if (pbr.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        // see lamplight() in city.wesl
        let w = in.world_position.xyz; let e = textureSampleLevel(lamps_t, lamps_s, w.xz / 2048.0, 0.0).r;
        let near = (1.0 - smoothstep(700.0, 880.0, distance(w.xz, view.world_position.xz))) * (1.0 - smoothstep(7.0, 10.5, w.y)) * smoothstep(-2.0, -0.3, w.y);
        let lamp = vec3(1.0, 0.597, 0.296) * e * e * 0.95 * near;
        pbr.material.emissive += vec4(pbr.material.base_color.rgb * lamp * (0.35 + 0.65 * max(pbr.N.y, 0.0)), 0.0);
        out.color = apply_pbr_lighting(pbr);
    } else { out.color = pbr.material.base_color; }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
