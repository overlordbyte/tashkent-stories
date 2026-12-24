// Sky, sun, clouds and the Chimgan range, after look.js of the browser game.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@if(TONEMAP_IN_SHADER)
import bevy_core_pipeline::tonemapping::tone_mapping;

// top.w: how much brighter the sky is shown
struct Sky { top: vec4<f32>, low: vec4<f32>, sun: vec4<f32>, dir: vec4<f32>, more: vec4<f32> }; // dir.w: how much cloud; more: night, time, lightning, rain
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
    let top = sky.top.rgb; let low = sky.low.rgb; let night = sky.more.x; let y = max(v.y, 0.0); let m = max(dot(v, s), 0.0);
    var c = mix(low, top, 1.0 - exp(-y * 4.2)); c = mix(c, low * 1.12, exp(-y * 16.0) * 0.6);
    c += sun * (pow(m, 6.0) * 0.035 + pow(m, 60.0) * 0.09) * mix(1.0, 1.8, 1.0 - smoothstep(0.1, 0.5, s.y)) * (1.0 - night * 0.8);
    var hidden = 0.0;
    if v.y > 0.015 {
        let p = v.xz / (v.y + 0.12) * 0.055 + sky.more.y * 0.00025; let lv = log2(0.028 / ((v.y + 0.12) * (v.y + 0.12))); let a = fb(p, lv);
        let k = smoothstep(1.0 - sky.dir.w, 1.18 - sky.dir.w * 0.8, a) * smoothstep(0.015, 0.16, v.y);
        if k > 0.0 {
            let lit = clamp((a - fb(p + s.xz * 0.012, lv)) * 5.0 + 0.62, 0.0, 1.0);
            c = mix(c, mix(mix(top, low, 0.55) * 0.85, sun * 0.235 + low * 0.38, lit) * mix(1.0, 0.28, night * night) + sun * pow(m, 14.0) * 0.12 + sky.more.z * 0.5 * a, k * 0.82);
            hidden = k;
        }
    }
    hidden = max(hidden, smoothstep(0.0, 0.5, sky.more.w));
    // the sun, or a moon with its grey seas
    if night < 0.7 { c += sun * smoothstep(0.99955, 0.99985, m) * 9.0 / sky.top.w * (1.0 - hidden * 0.96); }
    else if m > 0.9998 {
        let q = (v - s * m) * 62.0; let seas = 0.72 + 0.5 * textureSampleLevel(noise_t, smp, q.xz * 0.35 + 0.2, 1.0).r;
        c = mix(c, vec3(0.62, 0.64, 0.68) * seas, smoothstep(0.99986, 0.9999, m) * (1.0 - hidden * 0.85) * smoothstep(0.7, 0.95, night));
    }
    if night > 0.6 && v.y > 0.05 { // stars, each with its own strength
        let q = v * 210.0; let id = floor(q); let st = fract(sin(dot(id, vec3(12.9, 78.2, 37.7))) * 43758.5);
        if st > 0.992 { let f = fract(q) - 0.5; c += smoothstep(0.32, 0.0, length(f)) * (st - 0.992) * 125.0 * smoothstep(0.6, 1.0, night) * smoothstep(0.05, 0.3, v.y) * (1.0 - hidden) * vec3(0.9, 0.95, 1.0) * 0.7; }
    }
    c += sky.more.z * vec3(0.35, 0.38, 0.45) * (0.4 + night * 0.6);
    let a = atan2(v.z, v.x); let east = smoothstep(1.5, 0.5, abs(a + 0.55)); // Chimgan range, north-east
    let r = (0.022 + 0.03 * n1(a * 7.0 + 3.0) + 0.014 * n1(a * 23.0) + 0.006 * n1(a * 71.0) + 0.003 * n1(a * 190.0)) * east;
    if v.y < r {
        let snow = smoothstep(r * 0.5, r * 0.8, v.y + 0.008 * n1(a * 90.0) + 0.004 * n1(a * 260.0));
        c = mix(low, mix(mix(low, top, 0.3) * 0.92, mix(low, sun * 0.22 + 0.1, 0.45 * (1.0 - night)), snow), smoothstep(0.0, 0.03, v.y) * 0.8);
    }
    c *= view.exposure * sky.top.w;
@if(TONEMAP_IN_SHADER)
    c = tone_mapping(vec4(c, 1.0), view.color_grading).rgb;
    return vec4(c, 1.0);
}
