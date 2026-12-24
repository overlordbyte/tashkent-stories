// The small map: streets, the way as a line, marks, and the player as an arrow. Marks that are too far away stay at the edge.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Numbers { view: vec4<f32>, town: vec4<f32>, me: vec4<f32>, route: array<vec4<f32>, 32>, blips: array<vec4<f32>, 16>, paint: array<vec4<f32>, 16> }
@group(1) @binding(0) var<uniform> n: Numbers;
@group(1) @binding(1) var streets: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;

const LOW: vec2<f32> = vec2(0.0, 0.3); // where the player is: below the middle, more is seen ahead

fn away(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 { let d = b - a; return distance(p, a + d * clamp(dot(p - a, d) / max(dot(d, d), 1e-4), 0.0, 1.0)); }

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv * 2.0 - 1.0; let px = 2.0 / in.size.x; let r = length(p); let scale = n.view.w;
    let ahead = vec2(sin(n.view.z), cos(n.view.z)); let right = vec2(-ahead.y, ahead.x);
    let q = p - LOW; let at = n.view.xy + (right * q.x - ahead * q.y) * scale;
    let uv = (at - n.town.xy) / n.town.zw;
    let road = textureSampleLevel(streets, smp, clamp(uv, vec2(0.0), vec2(1.0)), 0.0).r;
    let inside = step(0.0, min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y)));
    var c = mix(vec3(0.018, 0.024, 0.032), vec3(0.30, 0.33, 0.37), road * inside);
    var d = 1e6;
    for (var i = 0; i < i32(n.me.y); i++) { d = min(d, away(at, n.route[i].xy, n.route[i].zw)); }
    d = d / scale; // the same width at every size of the map
    c = mix(c, vec3(0.9), clamp((0.045 - d) / px, 0.0, 1.0)); c = mix(c, vec3(0.54, 0.03, 0.27), clamp((0.032 - d) / px, 0.0, 1.0));
    for (var i = 0; i < i32(n.me.z); i++) {
        let b = n.blips[i]; let o = b.xy - n.view.xy; var s = vec2(dot(o, right), -dot(o, ahead)) / scale + LOW;
        let l = length(s); if l > 0.9 { s *= 0.9 / l; }
        let e = distance(p, s); c = mix(c, vec3(0.01), clamp((b.z + 0.022 - e) / px, 0.0, 1.0)); c = mix(c, n.paint[i].rgb, clamp((b.z - e) / px, 0.0, 1.0));
    }
    // the player
    let turn = n.me.x - n.view.z; let k = vec2(cos(turn), sin(turn)); let w = vec2(q.x * k.x - q.y * k.y, q.x * k.y + q.y * k.x);
    let side = abs(w.x); let tip = max(dot(vec2(side, w.y + 0.085), vec2(0.931, -0.364)), dot(vec2(side, w.y - 0.03), vec2(-0.406, 0.914)));
    c = mix(c, vec3(0.01), clamp((0.022 - tip) / px, 0.0, 1.0)); c = mix(c, vec3(1.0), clamp(-tip / px, 0.0, 1.0));
    c = mix(c, vec3(0.0), clamp((r - 0.97) / px, 0.0, 1.0));
    return vec4(c, mix(0.86, 1.0, clamp(1.0 - d * 20.0, 0.0, 1.0)) * clamp((1.0 - r) / px, 0.0, 1.0));
}
