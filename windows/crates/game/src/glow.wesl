// The shine around street lamps and the lamps of cars: small squares that always face the eye. Far away they stay at least a pixel wide.
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_functions::{get_world_from_local, mesh_position_local_to_world};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> glow: vec4<f32>; // x: how far the lamps are on, y: how much rain is in the air

struct Point { @builtin(instance_index) instance: u32, @location(0) place: vec3<f32>, @location(2) uv: vec2<f32>, @location(5) colour: vec4<f32> }; // colour.a: metres across
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) colour: vec3<f32>, @location(2) core: f32 };

@vertex
fn vertex(p: Point) -> Out {
    let w = mesh_position_local_to_world(get_world_from_local(p.instance), vec4(p.place, 1.0)).xyz;
    let to = view.world_position - w; let d = length(to);
    let least = d * 0.0045; let size = max(p.colour.a * (1.0 + glow.y * 0.8), least);
    let right = view.world_from_view[0].xyz; let up = view.world_from_view[1].xyz;
    let at = w + to / max(d, 0.01) * min(0.5, d * 0.3) + (right * p.uv.x + up * p.uv.y) * size;
    var o: Out;
    o.position = view.clip_from_world * vec4(at, 1.0);
    o.uv = p.uv;
    o.colour = p.colour.rgb * glow.x * (1.0 - smoothstep(900.0, 2200.0, d) * 0.85) * min(1.0, p.colour.a / least * 2.2);
    o.core = clamp(least / size * 0.9, 0.22, 0.9);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let r = length(in.uv); if r > 1.0 { discard; }
    let k = 1.0 - r;
    return vec4(in.colour * (k * k * k * 0.42 + smoothstep(in.core, in.core * 0.25, r) * 1.2), 0.0);
}
