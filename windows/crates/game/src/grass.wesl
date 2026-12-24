// Tufts of grass around the player, after detail.js of the browser game: they sway, and grow out of the ground at the edge.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> far: vec4<f32>;

@fragment
fn fragment(input: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = input;
    let w = in.world_position.xyz;
    let grown = smoothstep(far.x, far.x * 0.6, distance(w.xz, view.world_position.xz));
    let up = 1.0 - in.uv.y;
    in.uv = vec2(clamp(in.uv.x + up * 0.06 * sin(globals.time * 2.1 + floor(w.x) + floor(w.z) * 0.7), 0.0, 1.0), 1.0 - min(up / max(grown, 0.01), 1.0));
    var pbr = pbr_input_from_standard_material(in, is_front);
    if pbr.material.base_color.a < 0.4 { discard; }
    pbr.material.base_color.a = 1.0;
    pbr.N = vec3(0.0, 1.0, 0.0); pbr.world_normal = pbr.N;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
