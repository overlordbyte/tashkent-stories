// Halls, tunnels and trains of the metro, after build.js and train.js of the browser game.
// The lamps of a platform repeat every 6.4 m, so a handful of them, folded along the hall, light every point of it; the entrance hall
// and the corridors have an even grid of lamps.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::pbr_bindings;

struct Lamps {
    at: array<vec4<f32>, 8>, // x, height, z, strength
    colour: vec4<f32>,       // and how many
    level: vec4<f32>,        // height of the platform, of the entrance hall; where the hall begins; relief of the picture
    post: vec4<f32>,         // columns: x, radius, z; and what this is: 0 lit by the lamps, 1 shines by itself, 2 a train outside, 3 inside
    frame: vec4<f32>,        // of the station: x, z, sine and cosine of its turn
};
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> lamps: Lamps;

// 0 on the street, 1 below: the sky gives way to the lamps
fn below() -> f32 { return smoothstep(-0.7, -4.2, view.world_position.y); }

fn gloss(n: vec3<f32>, l: vec3<f32>, v: vec3<f32>, rough: f32) -> f32 {
    let a = max(rough * rough, 0.02); let nh = max(dot(n, normalize(l + v)), 0.0); let d = nh * nh * (a * a - 1.0) + 1.0;
    return a * a / (3.14159 * d * d) * 0.25 * max(dot(n, l), 0.0);
}

// height as the picture has it, turned into a direction (Mikkelsen, as three.js does it)
fn relief(uv: vec2<f32>, w: vec3<f32>, n: vec3<f32>, much: f32) -> vec3<f32> {
    let h = textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv).r;
    let hx = textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv + dpdx(uv)).r - h;
    let hy = textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv + dpdy(uv)).r - h;
    let sx = normalize(dpdx(w)); let sy = normalize(dpdy(w)); let r1 = cross(sy, n); let r2 = cross(n, sx); let det = dot(sx, r1);
    let g = sign(det) * (hx * r1 + hy * r2) * much;
    return normalize(abs(det) * n - g);
}

@fragment
fn fragment(input: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = input;
    let kind = i32(lamps.post.w);
    let w = in.world_position.xyz;
    in.color = vec4(in.color.rgb * in.color.a * 8.0, 1.0); // kept as a share of the brightest of the three
    var mark = 0.0;
    if kind > 1 && in.uv.x > 1.5 { in.uv.x -= 2.0; mark = 1.0; }
    if kind == 3 && mark > 0.5 && distance(w, view.world_position) < 0.85 { discard; } // a rail right before the eye
    var pbr = pbr_input_from_standard_material(in, is_front);
    let k = below();
    let light = view.exposure * mix(1.0, 1.15, k);
    let base = pbr.material.base_color;
    if base.a < pbr.material.alpha_cutoff { discard; }
    var out: FragmentOutput;
    if kind == 1 {
        out.color = main_pass_post_lighting_processing(pbr, vec4(base.rgb * light, base.a));
        return out;
    }
    var n = normalize(in.world_normal);
    if dot(n, pbr.V) < 0.0 { n = -n; }
    if lamps.level.w > 0.0 { n = relief(in.uv, w, n, lamps.level.w); }
    pbr.N = n; pbr.world_normal = n;
    let metal = pbr.material.metallic;
    var rough = pbr.material.perceptual_roughness;
    if kind == 0 { rough = max(rough, 0.72 * (1.0 - k) * (1.0 - metal)); pbr.material.perceptual_roughness = rough; }
    let sky = apply_pbr_lighting(pbr).rgb;
    let colour = base.rgb * (1.0 - metal);
    if kind > 1 { // the inside of a car shines a little by itself, so that it is bright whatever stands around it
        let up = n.y * 0.5 + 0.5;
        let fill = mix(vec3(0.27, 0.22, 0.17), vec3(1.0, 0.94, 0.8), up) * k * select(0.52, 0.42, kind == 3) + select(vec3(mark * 0.44), vec3(0.46), kind == 3);
        out.color = main_pass_post_lighting_processing(pbr, vec4(sky + colour * fill * light, base.a));
        return out;
    }
    let o = w - vec3(lamps.frame.x, 0.0, lamps.frame.y);
    let s = lamps.frame.z; let c = lamps.frame.w;
    let at = vec3(o.x * c - o.z * s, o.y, o.x * s + o.z * c);
    let ln = vec3(n.x * c - n.z * s, n.y, n.x * s + n.z * c);
    let lv = vec3(pbr.V.x * c - pbr.V.z * s, pbr.V.y, pbr.V.x * s + pbr.V.z * c);
    var sum = 0.0; var shine = 0.0; var hall = 1.0;
    if at.z < 46.6 {
        for (var i = 0; i < i32(lamps.colour.w); i++) {
            let l = lamps.at[i]; let z0 = l.z + 6.4 * floor((at.z - l.z) / 6.4 + 0.5);
            for (var j = -1; j <= 1; j++) {
                let d = vec3(l.x, l.y, z0 + 6.4 * f32(j)) - at; let r2 = dot(d, d); let dir = d / sqrt(r2);
                sum += l.w * max(0.0, (dot(ln, dir) + 0.3) / 1.3) / (r2 + 2.2);
                shine += l.w * gloss(ln, dir, lv, max(rough, 0.24)) / (r2 + 2.2);
            }
        }
        let h = at.y - lamps.level.x;
        if h < -0.1 { sum *= 0.34 + 0.3 * smoothstep(-1.6, -0.1, h); }
        if abs(h) < 0.05 && ln.y > 0.5 && lamps.post.y > 0.0 {
            let a = length(vec2(abs(at.x) - lamps.post.x, at.z - lamps.post.z - 6.4 * floor((at.z - lamps.post.z) / 6.4 + 0.5)));
            sum *= 0.42 + 0.58 * smoothstep(lamps.post.y - 0.05, lamps.post.y + 0.75, a);
        }
        if h > 0.0 { sum *= 0.72 + 0.28 * smoothstep(0.0, 1.1, h + max(0.0, ln.y) * 2.0); }
    } else {
        let wide = select(4.2, 4.0, abs(at.x) > 7.1);
        var q = vec2((fract(at.x / wide + 0.5) - 0.5) * wide, fract((at.z - lamps.level.z - 1.75) / 3.5) * 3.5);
        if q.y > 1.75 { q.y -= 3.5; }
        let floor_ = mix(lamps.level.x, lamps.level.y, clamp((at.z - 46.0) / (lamps.level.z - 46.0), 0.0, 1.0));
        let d = vec3(-q.x, max(0.25, floor_ + 3.05 - at.y), -q.y); let r2 = dot(d, d); let dir = d / sqrt(r2);
        sum = 5.2 * max(0.0, (dot(ln, dir) + 0.45) / 1.45) / (r2 + 2.4) + 0.16;
        shine = 5.2 * gloss(ln, dir, lv, max(rough, 0.24)) / (r2 + 2.4);
        sum *= 0.7 + 0.3 * smoothstep(0.0, 0.9, at.y - floor_ + max(0.0, ln.y) * 2.0);
        hall = 1.0 - smoothstep(lamps.level.y + 3.1, lamps.level.y + 4.6, at.y);
    }
    let much = k * hall;
    let mirror = mix(vec3(0.045), base.rgb, metal);
    let lit = lamps.colour.rgb * (sum * base.rgb * mix(1.0, 0.45, metal) + shine * mirror * 3.1);
    out.color = main_pass_post_lighting_processing(pbr, vec4(sky * mix(1.0, 0.4, much) + lit * much * light, base.a));
    return out;
}
