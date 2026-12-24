// Rain: short lines that fall in a box around the eye; the graphics card moves them. After vibe.js of the browser game.
import bevy_pbr::render::mesh_view_bindings::view;

struct Rain { at: vec4<f32>, speed: vec4<f32>, colour: vec4<f32> }; // at.w: time, speed.w: how much rain; colour.w: how clearly
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rain: Rain;

struct Point { @location(0) place: vec3<f32>, @location(2) uv: vec2<f32> }; // uv.x: 1 at the lower end, uv.y: which side
struct Out { @builtin(position) position: vec4<f32>, @location(0) a: f32 };

@vertex
fn vertex(p: Point) -> Out {
    let box_ = vec3(26.0, 15.0, 26.0); let fall = vec3(-1.4, -13.5 - p.place.x * 3.0, 0.8);
    let q = p.place * box_ + fall * rain.at.w - rain.at.xyz;
    var w = q - box_ * floor(q / box_) - box_ * 0.5 + rain.at.xyz;
    let way = (fall - rain.speed.xyz) * 0.024;
    w += way * p.uv.x;
    let d = distance(w, view.world_position);
    let side = normalize(cross(way, w - view.world_position));
    w += side * p.uv.y * max(0.0035, d * 0.0006);
    var o: Out;
    o.position = view.clip_from_world * vec4(w, 1.0);
    o.a = (1.0 - p.uv.x * 0.8) * smoothstep(13.0, 5.0, d) * smoothstep(0.4, 1.6, d) * step(p.place.z, rain.speed.w) * step(0.05, w.y);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> { return vec4(rain.colour.rgb, in.a * rain.colour.w); }
