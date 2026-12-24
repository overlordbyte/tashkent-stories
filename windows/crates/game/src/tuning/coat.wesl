// Paint that changes with the angle it is seen from: metallic paint is lighter where it faces the eye, a chameleon runs through other colours.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};

// x: how much metallic, y: how much of a chameleon
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> coat: vec4<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let slant = 1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
    var c = pbr.material.base_color.rgb;
    c *= mix(1.0, mix(1.35, 0.5, smoothstep(0.0, 0.85, slant)), coat.x);
    if coat.y > 0.0 {
        let a = slant * 3.0; let axis = vec3(0.57735); // the hue turns about the grey axis
        let turned = max(c * cos(a) + cross(axis, c) * sin(a) + axis * dot(axis, c) * (1.0 - cos(a)), vec3(0.0));
        let film = 0.5 + 0.5 * cos(6.2832 * (slant * 1.25 + vec3(0.02, 0.36, 0.7)));
        let light = dot(c, vec3(0.2126, 0.7152, 0.0722));
        c = mix(c, mix(turned, film * (light * 0.75 + 0.1), 0.5), coat.y);
    }
    pbr.material.base_color = vec4(c, pbr.material.base_color.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
