// The sheet of the big map. Streets are lines with round ends, worked out anew for every zoom, so they are sharp at any size; grounds and buildings are plain surfaces.
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

struct Sheet {
    view: vec4<f32>,                // the middle of the picture in metres, points of the screen for a metre, points for one point of the interface
    size: vec4<f32>,                // of the screen; metres at the full range of the packed numbers; 1 for the dark edges below the streets
    paint: array<vec4<f32>, 24>,
    wide: array<vec4<f32>, 24>,     // at least so wide; width of the dark edge; length of a dash, 0 for a full line
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sheet: Sheet;

struct Out { @builtin(position) at: vec4<f32>, @location(0) colour: vec4<f32>, @location(1) p: vec2<f32>, @location(2) @interpolate(flat) line: vec4<f32> };

fn shown(c: vec4<f32>) -> vec4<f32> {
    @if(SRGB_OUTPUT)
    return vec4(linear_to_srgb(c.rgb), c.a);
    @else
    return c;
}
fn clip(p: vec2<f32>) -> vec4<f32> { return vec4(p.x / sheet.size.x * 2.0 - 1.0, 1.0 - p.y / sheet.size.y * 2.0, 0.5, 1.0); }
fn screen(w: vec2<f32>) -> vec2<f32> { return (w * sheet.size.z - sheet.view.xy) * sheet.view.z + sheet.size.xy * 0.5; }

@if(LINES) {
@vertex
fn vertex(@location(0) ends: vec4<f32>, @location(1) kind: vec4<u32>) -> Out { // kind: colour, half metres, corner
    var o: Out;
    let w = sheet.wide[kind.x]; let k = sheet.view.w; let edge = sheet.size.w;
    let a = screen(ends.xy); let b = screen(ends.zw); let d = b - a; let l = length(d);
    let half = max(f32(kind.y) * 0.5 * sheet.view.z, w.x * k) * 0.5 + edge * w.y * k;
    let along = select(vec2(1.0, 0.0), d / max(l, 1e-5), l > 1e-4); let side = vec2(-along.y, along.x);
    let e = half + 1.0;
    let q = vec2(select(-e, l + e, kind.z == 1u || kind.z == 2u), select(-e, e, kind.z > 1u));
    var c = sheet.paint[kind.x];
    if edge > 0.0 { c = vec4(sheet.paint[23].rgb, c.a); }
    o.at = clip(a + along * q.x + side * q.y);
    if c.a <= 0.003 || (edge > 0.0 && w.y == 0.0) { o.at = vec4(2.0, 2.0, 2.0, 1.0); }
    o.colour = c; o.p = q; o.line = vec4(l, half, w.z * k * (1.0 - edge), 0.0);
    return o;
}
@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let d = length(in.p - vec2(clamp(in.p.x, 0.0, in.line.x), 0.0));
    var a = clamp(in.line.y - d + 0.5, 0.0, 1.0) * min(in.line.y * 2.0, 1.0);
    if in.line.z > 0.0 { let s = fract(in.p.x / in.line.z) * in.line.z; a *= clamp(in.line.z * 0.55 - s + 0.5, 0.0, 1.0); }
    return shown(vec4(in.colour.rgb, in.colour.a * a));
}
}
@else {
@vertex
fn vertex(@location(0) at: vec2<f32>, @location(1) kind: vec4<u32>) -> Out {
    var o: Out;
    o.colour = sheet.paint[kind.x];
    o.at = clip(screen(at * select(1.0, 8.0, kind.y == 1u)));
    if o.colour.a <= 0.003 { o.at = vec4(2.0, 2.0, 2.0, 1.0); }
    o.p = vec2(0.0); o.line = vec4(0.0);
    return o;
}
@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> { return shown(in.colour); }
}
