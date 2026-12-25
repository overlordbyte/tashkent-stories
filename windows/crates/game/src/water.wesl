// Canals and ponds: murky green water that mirrors the sky and the street lamps, with waves, rain, and rings around whoever is in it.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct Water { sky: vec4<f32>, top: vec4<f32>, low: vec4<f32>, rings: array<vec4<f32>, 16> }; // sky.x: rain, sky.y: how far the lamps are on, sky.z: rings in use; top and low: the sky as in sky.wesl, top.w: how much brighter it is shown; a ring: x, z, age, strength
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sea: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var lamps_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var lamps_s: sampler;

fn h21(q: vec2<f32>) -> f32 { var p = fract(q * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
// How a wave of this length and way tilts the surface
fn wave(p: vec2<f32>, way: vec2<f32>, long: f32, speed: f32) -> vec2<f32> { let k = 6.2832 / long; return way * cos(dot(p, way) * k + globals.time * speed); }

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr = pbr_input_from_standard_material(in, is_front);
    let w = in.world_position.xyz; let dist = distance(w, view.world_position); let p = w.xz;
    let eye = normalize(view.world_position - w);
    // long waves bend the short ones, so that no pattern is seen
    let bend = p + vec2(sin(p.y * 0.31 + globals.time * 0.4), sin(p.x * 0.27 - globals.time * 0.33)) * 0.9;
    let near = 1.0 - smoothstep(25.0, 110.0, dist); let mid = 1.0 - smoothstep(90.0, 420.0, dist);
    var t = (wave(bend, vec2(0.8, 0.6), 3.7, 1.5) + wave(bend, vec2(-0.45, 0.893), 2.3, 1.9)) * 0.022 * mid;
    t += (wave(bend, vec2(0.96, -0.28), 1.13, 2.7) + wave(bend, vec2(0.28, 0.96), 0.71, 3.4) + wave(bend * 1.07, vec2(-0.8, -0.6), 0.47, 4.3)) * 0.02 * near;
    var foam = 0.0;
    if dist < 180.0 { for (var i = 0; i < i32(sea.sky.z); i++) {
        let r = sea.rings[i]; let d = p - r.xy; let l = length(d); let at = 0.25 + r.z * 1.25;
        if l > at + 1.0 { continue; }
        let fade = r.w * exp(-r.z * 1.1);
        let band = exp(-pow((l - at) * 3.2, 2.0));
        t += d / max(l, 0.05) * sin((l - at) * 11.0) * band * fade * 0.42;
        foam += fade * (exp(-pow((l - at * 0.7) * 2.2, 2.0)) * 0.5 + exp(-l * l * 1.5) * exp(-r.z * 1.6)) * smoothstep(0.35, 1.0, r.w);
    } }
    if sea.sky.x > 0.03 && dist < 45.0 { // drops
        for (var k = 0; k < 2; k++) {
            let g = p * (1.9 + f32(k) * 1.3) + f32(k) * 17.3; let id = floor(g); let a = h21(id);
            let u = fract(globals.time * 1.2 + a * 7.0); let f = fract(g) - 0.5 + (vec2(a, fract(a * 37.0)) - 0.5) * 0.4; let l = length(f);
            t += f / max(l, 0.02) * smoothstep(0.06, 0.0, abs(l - u * 0.42)) * (1.0 - u) * step(a, sea.sky.x) * 0.3 * smoothstep(45.0, 15.0, dist);
        }
    }
    let n = normalize(vec3(-t.x, 1.0, -t.y));
    let slow = sin(p.x * 0.071 + sin(p.y * 0.053) * 2.0) * sin(p.y * 0.083 + sin(p.x * 0.047) * 1.7);
    var c = mix(vec3(0.021, 0.041, 0.034), vec3(0.034, 0.052, 0.036), slow * 0.5 + 0.5);
    foam = clamp(foam * (0.55 + 0.9 * h21(floor(p * 23.0))), 0.0, 0.85);
    c = mix(c, vec3(0.62, 0.68, 0.66), foam);
    pbr.material.base_color = vec4(c, 1.0);
    pbr.material.perceptual_roughness = mix(0.07 + 0.2 * (1.0 - mid), 0.8, foam);
    pbr.specular_occlusion = 0.0; // the sky is mirrored here, as it is seen, with the houses and trees of the banks as a dark edge
    pbr.N = n; pbr.world_normal = vec3(0.0, 1.0, 0.0);
    let r = reflect(-eye, normalize(vec3(-t.x * 0.8, 1.0, -t.y * 0.8)));
    let up = max(r.y, 0.0);
    let fresnel = (0.02 + 0.98 * pow(1.0 - max(dot(eye, n), 0.0), 5.0)) * (1.0 - foam);
    var m = mix(sea.low.rgb, sea.top.rgb, 1.0 - exp(-up * 4.2)); m = mix(m, sea.low.rgb * 1.12, exp(-up * 16.0) * 0.6);
    m = mix(sea.low.rgb * vec3(0.3, 0.34, 0.27), m, smoothstep(0.015, 0.13, up + 0.05 * smoothstep(60.0, 500.0, dist))) * view.exposure * sea.top.w;
    m = mix(vec3(dot(m, vec3(0.2126, 0.7152, 0.0722))), m, 0.72); // murky water takes some of the blue
    var shine = m * (fresnel * 0.82 + 0.07 * sea.low.w);
    if sea.sky.y > 0.02 { // a lamp hangs 9.3 m high: where the mirrored look passes that height, its light is seen
        let far = min(9.3 / max(r.y, 0.03), 120.0);
        let e = textureSampleLevel(lamps_t, lamps_s, (p + r.xz * far) / 2048.0, 0.0).r;
        let under = textureSampleLevel(lamps_t, lamps_s, p / 2048.0, 0.0).r;
        shine += vec3(1.0, 0.597, 0.296) * (pow(e, 9.0) * fresnel * 2.6 + under * under * 0.95 * (c + 0.004)) * sea.sky.y * (1.0 - smoothstep(600.0, 860.0, dist));
    }
    pbr.material.emissive = vec4(shine, 0.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
