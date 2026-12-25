// Walls, ground and trees of the city, after look.js and trees.js of the browser game.
// The same file draws the depth pass (PREPASS_PIPELINE), so that leaves are cut out in the same way in both.
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::VertexOutput;
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
@if(!PREPASS_PIPELINE && DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
@if(LEAF && !PREPASS_PIPELINE)
import bevy_pbr::render::{mesh_functions::get_tag, shadows::fetch_directional_shadow, pbr_types::{PbrInput, pbr_input_new}};
@if(LEAF && !PREPASS_PIPELINE && ENVIRONMENT_MAP)
import bevy_pbr::render::mesh_view_bindings::{light_probes, environment_map_sampler};
@if(LEAF && !PREPASS_PIPELINE && ENVIRONMENT_MAP && MULTIPLE_LIGHT_PROBES_IN_ARRAY)
import bevy_pbr::render::mesh_view_bindings::diffuse_environment_maps;
@if(LEAF && !PREPASS_PIPELINE && ENVIRONMENT_MAP && !MULTIPLE_LIGHT_PROBES_IN_ARRAY)
import bevy_pbr::render::mesh_view_bindings::diffuse_environment_map;
@if(LEAF && !PREPASS_PIPELINE)
import bevy_pbr::render::mesh_view_bindings::lights;
@if(LEAF && !PREPASS_PIPELINE && SCREEN_SPACE_AMBIENT_OCCLUSION)
import bevy_pbr::render::mesh_view_bindings::screen_space_ambient_occlusion_texture as shade_t;
@if(LEAF)
import bevy_pbr::render::pbr_bindings::{material, base_color_texture as leaf_t, base_color_sampler as leaf_s};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct Look {
    mean: array<vec4<f32>, 8>, // average colour of each surface
    sun: vec4<f32>,            // colour times strength; w: night
    sun_dir: vec4<f32>,        // w: rain
    far: vec4<f32>,            // metres: relief of walls, relief of the ground, rooms behind windows
    top: vec4<f32>,            // the sky overhead and at the horizon; w: how wet the street is
    low: vec4<f32>,
};
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var surf_c: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var surf_n: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var wall_c: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var wall_n: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var noise_t: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var smooth_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var lamps_t: texture_2d<f32>;

// What a white thing gives back of the light of the street lamps, see lamps.rs
fn lamplight(w: vec3<f32>, n: vec3<f32>, dist: f32) -> vec3<f32> {
    if look.sun.w < 0.15 { return vec3(0.0); }
    let e = textureSampleLevel(lamps_t, smp, w.xz / 2048.0, 0.0).r;
    return vec3(1.0, 0.597, 0.296) * e * e * 0.95 * (0.35 + 0.65 * max(n.y, 0.0)) * (1.0 - smoothstep(700.0, 880.0, dist)) * (1.0 - smoothstep(7.0, 10.5, w.y)) * smoothstep(-2.0, -0.3, w.y);
}

fn metres(l: i32) -> f32 { var m = array<f32, 8>(5.0, 2.2, 2.4, 4.4, 3.0, 2.0, 2.0, 3.0); return m[l]; }
fn h21(q: vec2<f32>) -> f32 { var p = fract(q * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
fn noi(p: vec2<f32>, d: vec4<f32>, k: vec2<f32>) -> f32 { return textureSampleGrad(noise_t, smooth_s, p * k, d.xy * k, d.zw * k).r; }

// Colour relative to the average; a second, turned copy hides the repeats. d: how p changes from pixel to pixel
fn surf_colour(l: i32, p: vec2<f32>, d: vec4<f32>, far: f32) -> vec3<f32> {
    let m = 1.0 / metres(l);
    var c = textureSampleGrad(surf_c, smp, p * m, l, d.xy * m, d.zw * m).rgb;
    if far < 1.0 && l != 1 && l != 6 && l != 7 {
        let k = smoothstep(0.42, 0.58, noi(p, d, vec2(0.031))) * 0.8;
        let r = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * (0.43 * m);
        c = mix(c, textureSampleGrad(surf_c, smp, r * p + 0.37, l, r * d.xy, r * d.zw).rgb, k);
    }
    return c / look.mean[l].rgb;
}
fn surf_relief(l: i32, p: vec2<f32>, d: vec4<f32>) -> vec3<f32> { let m = 1.0 / metres(l); return textureSampleGrad(surf_n, smp, p * m, l, d.xy * m, d.zw * m).xyz; }

struct Skin { colour: vec3<f32>, glow: vec3<f32>, normal: vec3<f32>, rough: f32 };

// uv: bays / 4, floors / 4. lay: facade layer; 20 and more are plain surfaces (20 + surface)
@if(WALLS)
fn walls(uv: vec2<f32>, code: i32, tint: vec3<f32>, w: vec3<f32>, n: vec3<f32>, dist: f32) -> Skin {
    let ma = code / 32; let lay = code % 32; // material: 0 stained plaster, 1 marble slabs, 2 metal panels, 3 travertine slabs, 4 clean paint, 5 baked brick, 6 glazed tiles with a pattern
    let dx = dpdx(w); let dy = dpdy(w); let ux = dpdx(uv); let uy = dpdy(uv);
    let flat_ = abs(n.y) > 0.35;
    let t = normalize(vec3(n.z, 0.0, -n.x) + vec3(1e-5, 0.0, 0.0));
    var fx = vec4(1.0, 1.0, 1.0, 0.0); var fnr = vec4(0.5, 0.5, 0.88, 0.5);
    var sl = 5; var sp: vec2<f32>; var d: vec4<f32>;
    let down = normalize(n.xz + vec2(1e-4));
    if flat_ {
        sl = select(7, lay - 20, lay > 19);
        if abs(n.y) > 0.97 { sp = w.xz; d = vec4(dx.xz, dy.xz); }
        else { let a = vec2(down.y, -down.x); sp = vec2(dot(w.xz, a), dot(w.xz, down)); d = vec4(dot(dx.xz, a), dot(dx.xz, down), dot(dy.xz, a), dot(dy.xz, down)); }
    } else {
        sp = vec2(dot(w, t), -w.y); d = vec4(dot(dx, t), -dx.y, dot(dy, t), -dy.y);
        if lay > 19 { sl = lay - 20; } else {
            fx = textureSampleGrad(wall_c, smp, uv, lay, ux, uy);
            fnr = textureSampleGrad(wall_n, smp, uv, lay, ux, uy);
            if lay == 2 || lay == 5 || lay == 11 { sl = 4; }
        }
    }
    sl = clamp(sl, 0, 7);
    let glass = fx.a;
    let near = 1.0 - smoothstep(look.far.x * 0.3, look.far.x, dist);
    var o: Skin;
    let sf = surf_colour(sl, sp + floor(uv.x * 0.25) * 1.7, d, 1.0 - near);
    let mac = noi(sp, d, vec2(0.021, 0.013)); let strk = noi(sp, d, vec2(0.33, 0.021));
    var wall = tint * fx.rgb * mix(vec3(1.0), sf, select(1.0, 0.5, lay == 7 || lay == 9));
    if !flat_ && (lay == 2 || lay == 3 || lay == 9) { // flats repaired and painted by their owners
        let own = h21(floor(uv * vec2(2.0, 4.0)) + 3.7);
        if own > 0.86 { wall *= vec3(1.12, 1.1, 1.04); } else if own < 0.1 { wall *= vec3(0.9, 0.96, 1.0); } else if own > 0.72 { wall *= vec3(1.05, 0.98, 0.88); }
    }
    let clad = ma > 0 && (!flat_ || lay == 25); // a leaning sheet of the same cladding stays clean too
    if clad { // slabs with fine joints, clean
        wall = tint * fx.rgb; let gs = select(select(vec2(1.5, 0.75), vec2(2.4, 1.2), ma == 2), vec2(1.2, 0.6), ma == 1); let brick = ma == 5; let gb = select(gs, vec2(0.27, 0.085), brick); var c = sp / gb; if brick { c.x += 0.5 * (floor(c.y) - 2.0 * floor(c.y * 0.5)); } let e = (0.5 - abs(fract(c) - 0.5)) * gb; let far = select(smoothstep(25.0, 90.0, dist), smoothstep(10.0, 45.0, dist), brick); let k = h21(floor(c) + 3.1);
        var joint = select((1.0 - smoothstep(0.0, 0.012 + dist * 0.0022, min(e.x, e.y))) * (1.0 - far) * 0.42 * min(1.0, 14.0 / dist + 0.3), 0.0, ma == 4 || ma == 6);
        if brick { joint = (1.0 - smoothstep(0.003, 0.010 + dist * 0.0015, min(e.x, e.y))) * (1.0 - far) * 0.38; }
        var grain = 1.0;
        if ma == 1 { grain = 1.0 - 0.10 * smoothstep(0.5, 0.72, noi(sp + k * 17.0, d, vec2(0.31, 0.23))); } else if ma == 3 { grain = 0.88 + 0.24 * noi(sp + k * 9.0, d, vec2(0.09, 1.3)); } else if ma == 4 { grain = 0.98 + 0.04 * strk; }
        wall *= grain * (1.0 - joint) * (1.0 + (k - 0.5) * select(select(select(0.06, 0.12, ma == 3), 0.0, ma == 4 || ma == 6), 0.34 * (1.0 - far), brick)) * (0.95 + mac * 0.1) * mix(0.9, 1.0, smoothstep(0.0, 0.8, w.y));
        if brick { wall *= 1.0 + mac * 0.24; } // old brick is never of one colour
        if ma == 6 { let g = sp * 1.15; let q = min(min(abs(fract(g.x) - 0.5), abs(fract(g.x * 0.5 + g.y * 0.866) - 0.5)), abs(fract(g.x * 0.5 - g.y * 0.866) - 0.5)); let l = 0.05 + dist * 0.0011; wall = mix(wall, vec3(0.78, 0.74, 0.62), (1.0 - smoothstep(l * 0.5, l, q)) * 0.6 * (1.0 - smoothstep(40.0, 130.0, dist))); wall *= 0.92 + 0.16 * h21(floor(sp * 4.0)) * (1.0 - smoothstep(15.0, 50.0, dist)); }
    } else if !flat_ {
        wall *= (0.80 + mac * 0.4) * mix(1.0, 0.82 + strk * 0.36, 0.7);
        wall = mix(wall, wall * vec3(0.62, 0.55, 0.46), smoothstep(1.3 + strk * 1.4, 0.0, w.y) * 0.75);
    } else { wall *= 0.72 + mac * 0.56; }
    o.colour = mix(wall, vec3(0.018, 0.022, 0.026), glass);
    let night = smoothstep(0.2, 0.8, look.sun.w);
    if glass > 0.3 && night > 0.0 && dist >= look.far.z * 0.8 { // lit windows further away
        let r1 = h21(floor(uv * 4.0) + f32(lay) * 7.0);
        let on = step(select(select(0.6, 0.35, lay == 8), 0.84, lay == 4), fract(r1 * 13.7));
        o.glow = mix(vec3(1.0, 0.66, 0.34), vec3(0.85, 0.92, 1.0), step(0.75, fract(r1 * 31.0))) * on * (0.22 + 0.3 * fract(r1 * 57.3)) * night * glass * smoothstep(look.far.z * 0.8, max(look.far.z, 1.0), dist);
    }
    if glass > 0.3 && dist < look.far.z { // rooms behind the glass
        let cell = uv * 4.0; let id = floor(cell); let f = fract(cell);
        let rd = normalize(w - view.world_position); let r = vec3(dot(rd, t), rd.y, max(0.05, -dot(rd, n)));
        let rr = h21(id + f32(lay) * 7.0); let r2 = fract(rr * 57.3);
        let inv = select(vec3(-1.0), vec3(1.0), r >= vec3(0.0)) / max(abs(r), vec3(1e-4));
        let tx = (select(0.0, 1.0, r.x > 0.0) - f.x) * 3.2 * inv.x; let ty = (select(0.0, 1.0, r.y > 0.0) - f.y) * 3.1 * inv.y; let tz = 3.6 * inv.z;
        let tt = min(min(tx, ty), tz); let hit = vec3(f * vec2(3.2, 3.1), 0.0) + r * tt;
        var room = mix(vec3(0.55, 0.5, 0.42), vec3(0.42, 0.5, 0.5), r2) * select(1.0, 0.8, tt == tz);
        if tt == ty { room = select(vec3(0.3, 0.22, 0.15), vec3(0.62), r.y > 0.0); }
        room *= exp(-hit.z * 0.55) * 0.55 + 0.06;
        if h21(floor(hit.xy * 1.6) + id) > 0.55 && hit.y < 1.3 && hit.z > 1.6 { room = mix(room, vec3(0.05), 0.8); }
        if lay != 4 && lay != 8 && rr > 0.42 && abs(f.x - 0.5) * (1.0 + r2) > mix(0.12, 0.5, r2) {
            room = select(vec3(0.72, 0.69, 0.62), vec3(0.55, 0.42, 0.34), r2 > 0.8) * (0.75 + 0.25 * sin(f.x * 90.0)) * 0.5;
        }
        let on = step(select(select(0.6, 0.35, lay == 8), 0.84, lay == 4), fract(rr * 13.7));
        let bulb = mix(vec3(1.0, 0.66, 0.34), vec3(0.85, 0.92, 1.0), step(0.75, fract(rr * 31.0)));
        o.glow += (room * 0.075 * look.sun.rgb * (1.0 - look.sun.w) + room * bulb * on * night * 1.7 * (1.0 - smoothstep(look.far.z * 0.8, look.far.z, dist))) * glass;
    }
    if glass > 0.01 { // the open sky in the panes, brighter at a slant
        let rv = normalize(w - view.world_position); let fr = pow(1.0 - abs(dot(rv, n)), 3.0);
        o.glow = o.glow * (1.0 - fr * 0.6) + glass * mix(look.low.rgb, look.top.rgb, clamp(rv.y * 1.6, 0.0, 1.0)) * smoothstep(-0.12, 0.1, rv.y) * select(0.13, 0.34, lay == 4) * (1.0 + fr * 1.6) * (1.0 - look.sun.w * 0.8);
    }
    var wn = n; var rough = 0.88;
    if near > 0.0 {
        let s = surf_relief(sl, sp, d); rough = mix(rough, s.z, near);
        let b = (s.xy * 2.0 - 1.0) * near * (1.0 - glass);
        if flat_ {
            let q = select(down, vec2(0.0, 1.0), abs(n.y) > 0.97);
            wn = normalize(n + vec3(q.y, 0.0, -q.x) * b.x - vec3(q.x, 0.0, q.y) * b.y);
        } else {
            var a = (fnr.xy * 2.0 - 1.0) * near * (1.0 - glass * 0.6);
            if glass > 0.5 { let pane = floor(uv * vec2(8.0, 4.0)); a += (vec2(h21(pane), h21(pane + 9.0)) - 0.5) * 0.035; }
            wn = normalize(n + t * (a.x + b.x * 0.6 * select(1.0, 0.15, clad)) + vec3(0.0, a.y + b.y * 0.6 * select(1.0, 0.15, clad), 0.0));
        }
    }
    if clad { rough = select(select(0.78, 0.3, ma == 2 || ma == 6), 0.42, ma == 1); if ma == 2 { let rv = reflect(normalize(w - view.world_position), n); o.glow += tint * mix(look.low.rgb, look.top.rgb, clamp(rv.y * 1.4 + 0.1, 0.0, 1.0)) * 0.22 * (1.0 - glass); } }
    o.normal = wn; o.rough = mix(rough, 0.06, glass);
    return o;
}

// uv: place across the road 0..1, number of lanes * 8192 + metres along it. l: surface
@if(GROUND || BARE)
fn ground(uv: vec2<f32>, layer: i32, tint: vec3<f32>, w: vec3<f32>, n: vec3<f32>, dist: f32, bare: bool) -> Skin {
    let dx = dpdx(w); let dy = dpdy(w); var l = clamp(layer, 0, 7);
    var p = w.xz; var d = vec4(dx.xz, dy.xz);
    if abs(n.y) < 0.5 { p = vec2(w.x + w.z, w.y); d = vec4(dx.x + dx.z, dx.y, dy.x + dy.z, dy.y); }
    let far = smoothstep(150.0, 500.0, dist);
    var o: Skin; o.colour = tint;
    if layer == 3 && tint.g > tint.r * 1.4 { // sand is never green: this is a pond or a canal
        let t = globals.time; let lod = clamp(log2(dist * 0.05), 0.0, 7.0);
        let a = p * 0.11 + t * vec2(0.02, 0.013); let b = p * 0.047 - t * vec2(0.011, 0.017); let e = 0.02;
        let h = textureSampleLevel(noise_t, smooth_s, a, lod).r + textureSampleLevel(noise_t, smooth_s, b, lod).r;
        let hx = textureSampleLevel(noise_t, smooth_s, a + vec2(e, 0.0), lod).r + textureSampleLevel(noise_t, smooth_s, b + vec2(e, 0.0), lod).r - h;
        let hz = textureSampleLevel(noise_t, smooth_s, a + vec2(0.0, e), lod).r + textureSampleLevel(noise_t, smooth_s, b + vec2(0.0, e), lod).r - h;
        o.normal = normalize(vec3(-hx * 0.4, 1.0, -hz * 0.4) + vec3(0.0, look.sun_dir.w * 0.3, 0.0));
        // seen from above the green depth, at a slant the sky and what stands on the shore
        o.colour = tint * (0.55 + 0.5 * textureSampleLevel(noise_t, smooth_s, p * 0.006, 0.0).r); o.rough = 0.07 + 0.1 * far;
        let rv = reflect(normalize(w - view.world_position), o.normal); let fr = 0.03 + 0.97 * pow(1.0 - clamp(-dot(normalize(w - view.world_position), o.normal), 0.0, 1.0), 5.0);
        o.glow = mix(look.low.rgb, look.top.rgb, clamp(rv.y * 1.6, 0.0, 1.0)) * fr * 0.35 * (1.0 - look.sun.w * 0.8);
        return o;
    }
    var c = surf_colour(l, p, d, far);
    let n1 = noi(p, d, vec2(0.037)); let n2 = noi(p, d, vec2(0.0061));
    if bare { // open ground between the drawn areas: soil with grass in patches
        let gm = smoothstep(0.38, 0.52, noi(p, d, vec2(0.021)) * 0.7 + noi(p, d, vec2(0.11)) * 0.3);
        if gm > 0.01 { c = mix(c, surf_colour(2, p, d, far), gm); o.colour = mix(o.colour, vec3(0.105, 0.135, 0.05), gm * 0.9); if gm > 0.5 { l = 2; } }
    }
    c = mix(c, vec3(1.0), far * 0.7);
    o.colour *= c * (0.62 + n1 * 0.38 + n2 * 0.38);
    if l == 1 { o.colour *= 0.74; } // paving is dusty: in full sun it stays below white
    o.rough = 0.92;
    if l == 0 && uv.y > 4096.0 { // wheel tracks, oil between them, dust at the edges
        let lanes = floor(uv.y / 8192.0); let al = uv.y - lanes * 8192.0;
        let x = fract(uv.x * lanes); let tr = exp(-pow((abs(x - 0.5) - 0.26) * 11.0, 2.0));
        let oil = exp(-pow((x - 0.5) * 9.0, 2.0)) * smoothstep(0.45, 0.7, noi(p, d, vec2(0.09)));
        let ed = min(uv.x, 1.0 - uv.x) * lanes;
        o.colour *= 1.0 - tr * 0.13 - oil * 0.28;
        o.colour = mix(o.colour, vec3(0.24, 0.2, 0.15), smoothstep(0.22, 0.0, ed) * 0.7 * n1);
        o.rough -= tr * 0.12 + oil * 0.2;
        if al > 0.01 && dist < 130.0 { // repairs, cracks and tar: a cell is one lane wide and 9 m long
            let ln = floor(uv.x * lanes); let px = 0.004 + dist * dist * 0.0004; let fdc = 1.0 - smoothstep(50.0, 130.0, dist);
            let id = h21(vec2(ln + floor(p.x * 0.002) * 3.0, floor(al / 9.0))); let q = vec2(x * 3.4, al - floor(al / 9.0) * 9.0);
            if id > 0.7 {
                let a = vec2(0.25 + fract(id * 17.0) * 1.1, 0.6 + fract(id * 31.0) * 4.0); let b = a + vec2(1.0 + fract(id * 47.0) * 0.9, 0.9 + fract(id * 71.0) * 2.8);
                let e = min(q - a, b - q); let m = min(e.x, e.y) + (n1 - 0.5) * 0.06;
                o.colour *= mix(1.0, select(1.16, 0.74, fract(id * 91.0) > 0.35), smoothstep(-px, px, m) * fdc);
                o.colour *= 1.0 - 0.35 * smoothstep(0.035 + px, 0.0, abs(m)) * fdc;
            }
            let wig = textureSampleLevel(noise_t, smooth_s, p * 0.13, clamp(log2(dist * 0.1), 0.0, 6.0)).r - 0.5;
            let c1 = abs(q.y - 4.5 - wig * 2.4 - (x - 0.5) * (id - 0.5) * 3.0); let c2 = abs((x - 0.5) * 3.4 + (id - 0.5) * 1.4 + wig * 1.3); // across the lane, and along it
            let cr = max(select(0.0, smoothstep(0.022 + px, 0.0, c1), id < 0.4), select(0.0, smoothstep(0.018 + px * 0.6, 0.0, c2), id > 0.3 && id < 0.62));
            o.colour *= 1.0 - 0.5 * cr * fdc * smoothstep(0.3, 0.5, n1);
        }
    }
    if l == 2 {
        o.colour = mix(o.colour, o.colour * vec3(1.3, 1.1, 0.85), smoothstep(0.5, 0.72, noi(p, d, vec2(0.017))) * 0.4);
        let trod = smoothstep(0.56, 0.68, textureSampleLevel(noise_t, smooth_s, p * 0.067 + 0.31, clamp(log2(dist * 0.05), 0.0, 7.0)).r + (n1 - 0.5) * 0.3); // trodden earth between the grass
        o.colour = mix(o.colour, vec3(0.21, 0.165, 0.11) * (0.6 + dot(c, vec3(0.3))), trod * 0.55 * (1.0 - far));
    }
    if l >= 1 && l <= 3 && dist < 40.0 { // fallen leaves
        let g = p * 3.1; let hh = h21(floor(g)); let sc = 1.0 - smoothstep(15.0, 40.0, dist);
        if hh > 0.955 {
            var v = fract(g) - 0.3 - 0.4 * vec2(fract(hh * 113.0), fract(hh * 271.0)); let ca = cos(hh * 900.0); let sa = sin(hh * 900.0);
            v = vec2(ca * v.x + sa * v.y, (ca * v.y - sa * v.x) * 1.9);
            o.colour = mix(o.colour, mix(vec3(0.3, 0.19, 0.05), vec3(0.2, 0.09, 0.035), fract(hh * 57.0)), smoothstep(0.16, 0.12, length(v)) * sc);
        }
    }
    o.normal = n;
    let near = 1.0 - smoothstep(look.far.y * 0.3, look.far.y, dist);
    if near > 0.0 {
        let s = surf_relief(l, p, d); let b = (s.xy * 2.0 - 1.0) * near;
        if n.y > 0.5 { o.normal = normalize(n + vec3(b.x, 0.0, -b.y)); }
        o.rough = mix(o.rough, o.rough * s.z / 0.88, 0.8 * near);
    }
    let wet = look.top.w;
    if wet > 0.01 && n.y > 0.5 { // rain: dark stone, puddles in the hollows, a film of water on the road
        let hard = select(select(0.12, 0.8, l == 1 || l == 4), 1.0, l == 0);
        let pud = smoothstep(0.42, 0.74, textureSampleLevel(noise_t, smp, p * 0.043, clamp(log2(dist * 0.03), 0.0, 6.0)).r * 0.75 + n1 * 0.25) * hard;
        // earth drinks the rain and turns dark, most of all where nothing grows; by night it must not shine beside the road
        o.colour *= 1.0 - wet * select(select(0.3 + 0.25 * hard, 0.5, l == 2), 0.66, l == 3);
        o.rough = mix(o.rough, mix(0.5, 0.08, pud), wet * max(hard, 0.25));
        o.normal = normalize(mix(o.normal, n, wet * (0.35 * hard + 0.6 * pud)));
        if look.sun_dir.w > 0.05 && pud > 0.2 && dist < 26.0 { // rings where drops fall
            let g = p * 2.3; let id = floor(g); let r0 = h21(id); let t = fract(globals.time * 1.3 + r0 * 7.0); let f = fract(g) - 0.5 + (vec2(r0, fract(r0 * 37.0)) - 0.5) * 0.4;
            let d2 = length(f); let ring = smoothstep(0.05, 0.0, abs(d2 - t * 0.42)) * (1.0 - t) * step(r0, look.sun_dir.w);
            o.normal = normalize(o.normal + vec3(f.x, 0.0, f.y) / max(d2, 0.01) * ring * 0.35 * smoothstep(26.0, 12.0, dist));
        }
    }
    return o;
}

// How much of a leaf is there. Small pictures of leaves lose their edges: the further away, the more of them counts
@if(LEAF)
fn leaf(uv: vec2<f32>, w: vec3<f32>) -> vec4<f32> {
    var c = textureSampleBias(leaf_t, leaf_s, uv, view.mip_bias) * material.base_color;
    let tx = uv * look.far.w; let dx = dpdx(tx); let dy = dpdy(tx); let side = cross(dpdx(w), dpdy(w));
    let lod = 0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-8));
    c.a *= 1.0 + max(0.0, lod) * 0.2;
    if look.far.w > 1000.0 && (uv.x < 0.5 || uv.y < 0.5) && view.clip_from_view[3].w == 0.0 { // a card seen from its edge fades out instead of showing a stripe, but it still throws its shadow
        let turn = abs(dot(normalize(side), normalize(view.world_position - w)));
        let soft = textureSampleLevel(leaf_t, leaf_s, uv, 1.0).g;
        c.a *= smoothstep(0.06, 0.2, turn) * mix(min(1.0, soft * 5.0), 1.0, smoothstep(0.15, 0.7, turn));
    }
    return c;
}

@if(PREPASS_PIPELINE)
fn cut(in: VertexOutput) {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
@if(LEAF)
    if leaf(in.uv, in.world_position.xyz).a < material.alpha_cutoff { discard; }
}
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) { cut(in); }
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    cut(in);
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS) {
    let n = normalize(in.world_normal);
    out.normal = vec4(select(n, -n, dot(n, view.world_position - in.world_position.xyz) < 0.0) * 0.5 + 0.5, 1.0);
}
    return out;
}

// Towards the sun the air itself is bright and warm. Added before the fog so that exactly its share is left after it
@if(!PREPASS_PIPELINE)
fn warm_air(c: vec4<f32>, w: vec3<f32>) -> vec4<f32> {
@if(DISTANCE_FOG) {
    let v = w - view.world_position; let d = length(v); let x = d * fog.be.x; let m = max(dot(v, look.sun_dir.xyz) / max(d, 0.01), 0.0);
    return vec4(c.rgb + look.sun.rgb * (view.exposure * look.low.w * 0.035 * pow(m, 6.0) * (min(exp(x * x), 60.0) - 1.0)), c.a);
}
@else
    return c;
}

// Leaves are half of the picture and rough all over: sun, one look at the shadows, soft light of the sky, and the sun shining through
@if(LEAF && !PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let w = in.world_position.xyz; let c = leaf(in.uv, w);
@if(!DEPTH_PREPASS) {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    if c.a < material.alpha_cutoff { discard; }
}
    var base = c.rgb; let tag = get_tag(in.instance_index);
@if(VERTEX_COLORS)
    base *= in.color.rgb; // darker towards the middle of the crown
    if tag != 0u { base *= unpack4x8unorm(tag).rgb * 1.3; }
    let n = normalize(in.world_normal); let eye = normalize(view.world_position - w); let s = look.sun_dir.xyz;
    var light = vec3(0.0); var shade = 1.0;
    if lights.n_directional_lights > 0u {
        let z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), vec4(w, 1.0));
        if (lights.directional_lights[0].flags & 1u) != 0u { shade = fetch_directional_shadow(0u, in.world_position, n, z, in.position.xy); }
        // a crown lets light through and throws it about: its own shadow is never black, and a leaf glows when the sun is behind it
        let sun = lights.directional_lights[0].color.rgb / 3.14159; let d = dot(n, lights.directional_lights[0].direction_to_light);
        light = sun * (max(d, 0.0) * (0.22 + 0.78 * shade) + vec3(0.9, 1.0, 0.55) * (0.34 * max(-d, 0.0) + 0.05) * (0.3 + 0.7 * shade));
    }
@if(ENVIRONMENT_MAP) {
    var sky = vec3(0.0);
@if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    if light_probes.view_cubemap_index >= 0 { sky = textureSampleLevel(diffuse_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, vec3(n.xy, -n.z), 0.0).rgb; }
@else
    if light_probes.view_cubemap_index >= 0 { sky = textureSampleLevel(diffuse_environment_map, environment_map_sampler, vec3(n.xy, -n.z), 0.0).rgb; }
@if(SCREEN_SPACE_AMBIENT_OCCLUSION)
    sky *= textureLoad(shade_t, vec2<i32>(in.position.xy), 0).r;
    light += sky * light_probes.intensity_for_view;
}
    light += vec3(1.0, 1.05, 0.7) * look.sun.rgb * (pow(max(dot(eye, -s), 0.0), 3.0) * 0.04 + 0.014 + 0.014 * max(-n.y, 0.0) + 0.02 * max(dot(n, -s), 0.0) * (0.3 + 0.7 * shade));
    light += lamplight(w, vec3(0.0, 0.4, 0.0), distance(w, view.world_position));
    var pbr = pbr_input_new(); // only for the fog and the tone curve
    pbr.frag_coord = in.position; pbr.world_position = in.world_position; pbr.material.flags = material.flags;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, warm_air(vec4(base * light * view.exposure, 1.0), w));
    return out;
}

@if(!LEAF && !PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr = pbr_input_from_standard_material(in, is_front);
    let w = in.world_position.xyz; let dist = distance(w, view.world_position);
    var n = normalize(in.world_normal);
    if !is_front { n = -n; }
    var o: Skin;
@if(WALLS)
    o = walls(in.uv, i32(in.color.a * 255.0 + 0.5), in.color.rgb, w, n, dist);
@if(GROUND)
    o = ground(in.uv, i32(in.color.a * 255.0 + 0.5), in.color.rgb, w, n, dist, false);
@if(BARE)
    o = ground(vec2(0.0), 3, pbr.material.base_color.rgb, w, n, dist, true);
    pbr.material.base_color = vec4(o.colour, 1.0);
    pbr.material.perceptual_roughness = clamp(o.rough, 0.05, 1.0);
    // the light of the sky is stronger than the sky that is seen, by night most of all: a mirror must not be brighter than what it shows
    pbr.material.reflectance *= (1.0 - 0.5 * look.sun.w) * (1.0 - 0.3 * look.top.w);
    pbr.material.emissive = vec4(o.glow + o.colour * lamplight(w, o.normal, dist), 1.0);
    pbr.N = o.normal; pbr.world_normal = n;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, warm_air(apply_pbr_lighting(pbr), w));
    return out;
}
