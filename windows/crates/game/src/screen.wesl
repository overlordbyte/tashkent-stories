// Shows the picture of the city on the whole window. When it was drawn smaller than the window it is enlarged with a sharp
// filter (Catmull-Rom, nine samples) and its edges are brought back, without rings around them. All of it works on square
// roots of the light, close to how the eye sees: otherwise bright edges grow thicker than dark ones.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var<uniform> sharp: vec4<f32>; // x: how much sharpening
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;

fn at(p: vec2<f32>) -> vec3<f32> { return sqrt(textureSampleLevel(picture, smp, p, 0.0).rgb); }
fn dot_at(p: vec2<i32>, last: vec2<i32>) -> vec3<f32> { return sqrt(textureLoad(picture, clamp(p, vec2(0), last), 0).rgb); }

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture)); let px = 1.0 / size;
    let s = in.uv * size; let c = floor(s - 0.5) + 0.5; let f = s - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f)); let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f)); let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2; let p0 = (c - 1.0) * px; let p3 = (c + 2.0) * px; let p12 = (c + w2 / w12) * px;
    let n = at(vec2(p12.x, p0.y)); let l = at(vec2(p0.x, p12.y)); let m = at(p12); let r = at(vec2(p3.x, p12.y)); let b = at(vec2(p12.x, p3.y));
    let weights = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    var o = (n * w12.x * w0.y + l * w0.x * w12.y + m * w12.x * w12.y + r * w3.x * w12.y + b * w12.x * w3.y) / weights;
    // never brighter or darker than the drawn points around it
    let i = vec2<i32>(c - 0.5); let last = vec2<i32>(size) - 1;
    let q0 = dot_at(i, last); let q1 = dot_at(i + vec2(1, 0), last); let q2 = dot_at(i + vec2(0, 1), last); let q3 = dot_at(i + vec2(1, 1), last);
    let low = min(min(m, min(min(n, b), min(l, r))), min(min(q0, q1), min(q2, q3))); let high = max(max(m, max(max(n, b), max(l, r))), max(max(q0, q1), max(q2, q3)));
    o += (o - (n + l + r + b) * 0.25) * sharp.x;
    o = clamp(o, low, high);
    // the last touch: a little more colour and contrast, nearly neutral, like a camera in daylight; the shade stays open
    o = pow(max(o * o, vec3(0.0)), vec3(1.0 / 2.2)); let light = dot(o, vec3(0.299, 0.587, 0.114));
    o = clamp(mix(vec3(light), o, 1.12), vec3(0.0), vec3(1.0)); o = mix(o, o * o * (3.0 - 2.0 * o), 0.32); o = o * 0.994 + 0.006 * (1.0 - o);
    o *= mix(vec3(0.985, 1.0, 1.015), vec3(1.012, 1.0, 0.985), smoothstep(0.1, 0.7, light));
    o += (fract(52.9829189 * fract(dot(floor(in.position.xy), vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; // no steps in the sky
    return vec4(pow(clamp(o, vec3(0.0), vec3(1.0)), vec3(2.2)), 1.0);
}
