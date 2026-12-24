// Sky, sun, clouds and the Chimgan range, after look.js of the browser game.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping::tone_mapping;

// top.w: how much brighter the sky is shown
struct Sky { top: vec4<f32>, low: vec4<f32>, sun: vec4<f32>, dir: vec4<f32> }; // dir.w: how much cloud
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var smp: sampler;

fn h(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5); }
fn n1(x: f32) -> f32 { let i = floor(x); let f = fract(x); return mix(h(i), h(i + 1.0), f * f * (3.0 - 2.0 * f)); }
fn fb(q: vec2<f32>, l: f32) -> f32 {
    var p = q; var s = 0.0; var a = 0.5;
    for (var i = 0; i < 5; i++) { s += textureSampleLevel(noise_t, smp, p, max(0.0, l + f32(i) * 1.05)).r * a; p = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * p * 2.07 + 0.13; a *= 0.5; }
    return s / 0.97;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let v = normalize(in.world_position.xyz - view.world_position); let s = sky.dir.xyz; let sun = sky.sun.rgb;
    let top = sky.top.rgb; let low = sky.low.rgb; let y = max(v.y, 0.0); let m = max(dot(v, s), 0.0);
    var c = mix(low, top, 1.0 - exp(-y * 4.2)); c = mix(c, low * 1.12, exp(-y * 16.0) * 0.6);
    c += sun * (pow(m, 6.0) * 0.035 + pow(m, 60.0) * 0.09) * mix(1.0, 1.8, 1.0 - smoothstep(0.1, 0.5, s.y));
    if v.y > 0.015 {
        let p = v.xz / (v.y + 0.12) * 0.055; let lv = log2(0.028 / ((v.y + 0.12) * (v.y + 0.12))); let a = fb(p, lv);
        let k = smoothstep(1.0 - sky.dir.w, 1.18 - sky.dir.w * 0.8, a) * smoothstep(0.015, 0.16, v.y);
        if k > 0.0 {
            let lit = clamp((a - fb(p + s.xz * 0.012, lv)) * 5.0 + 0.62, 0.0, 1.0);
            c = mix(c, mix(mix(top, low, 0.55) * 0.85, sun * 0.235 + low * 0.38, lit) + sun * pow(m, 14.0) * 0.12, k * 0.82);
        }
    }
    c += sun * smoothstep(0.99955, 0.99985, m) * 9.0 / sky.top.w;
    let a = atan2(v.z, v.x); let east = smoothstep(1.5, 0.5, abs(a + 0.55)); // Chimgan range, north-east
    let r = (0.022 + 0.03 * n1(a * 7.0 + 3.0) + 0.014 * n1(a * 23.0) + 0.006 * n1(a * 71.0) + 0.003 * n1(a * 190.0)) * east;
    if v.y < r {
        let snow = smoothstep(r * 0.5, r * 0.8, v.y + 0.008 * n1(a * 90.0) + 0.004 * n1(a * 260.0));
        c = mix(low, mix(mix(low, top, 0.3) * 0.92, mix(low, sun * 0.22 + 0.1, 0.45), snow), smoothstep(0.0, 0.03, v.y) * 0.8);
    }
    c *= view.exposure * sky.top.w;
@if(TONEMAP_IN_SHADER)
    c = tone_mapping(vec4(c, 1.0), view.color_grading).rgb;
    return vec4(c, 1.0);
}
