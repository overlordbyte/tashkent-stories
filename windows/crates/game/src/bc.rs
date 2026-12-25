//! Presses pictures to a quarter of their memory in a form that the graphics card reads as it is (BC7, BC5), right after they have been read.
//! A card that cannot do that gets them as they are. Smooth walls and see-through edges keep their look: BC7 has 16 steps between two colours in every 4 x 4 points.

use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, WgpuFeatures};
use bevy::render::renderer::RenderDevice;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static CAN: AtomicBool = AtomicBool::new(false);
/// Bytes of all pictures pressed so far, before and after
static SAVED: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

/// Asked once, before the first picture is read
pub fn ask(device: Option<&RenderDevice>, card: Option<&bevy::render::renderer::RenderAdapterInfo>) {
    let can = device.is_some_and(|d| d.features().contains(WgpuFeatures::TEXTURE_COMPRESSION_BC)) && std::env::var_os("NO_BC").is_none()
        && card.is_none_or(|c| format!("{:?}", c.device_type) != "Cpu"); // a processor that draws unpacks them at every look, which takes several times as long
    CAN.store(can, Ordering::Relaxed);
    info!("pictures are pressed: {can}");
}
/// The game goes on: from now on nobody takes all of the processor
pub fn calm() { CALM.store(true, Ordering::Relaxed); }
static CALM: AtomicBool = AtomicBool::new(false);
pub fn threads() -> usize { if CALM.load(Ordering::Relaxed) { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()) } }
pub fn saved() -> [usize; 2] { [0, 1].map(|i| SAVED[i].load(Ordering::Relaxed)) }

type Block = [[f32; 4]; 16];

/// `threads`: many behind the loading screen, one while the game goes on. `two`: only red and green are read, so they are kept more exactly
pub fn press(im: &mut Image, threads: usize, two: bool) {
    let d = &im.texture_descriptor;
    let (w, h, layers, mips) = (d.size.width as usize, d.size.height as usize, d.size.depth_or_array_layers, d.mip_level_count);
    let format = match d.format { TextureFormat::Rgba8UnormSrgb => TextureFormat::Bc7RgbaUnormSrgb, TextureFormat::Rgba8Unorm if two => TextureFormat::Bc5RgUnorm, TextureFormat::Rgba8Unorm => TextureFormat::Bc7RgbaUnorm, _ => return };
    let Some(data) = im.data.as_ref() else { return };
    if w % 4 != 0 || h % 4 != 0 { return; }
    let was = data.len();
    if CAN.load(Ordering::Relaxed) {
        let out = squeeze(data, w, h, layers, mips, threads, two);
        (im.data, im.texture_descriptor.format) = (Some(out), format);
    }
    SAVED[0].fetch_add(was, Ordering::Relaxed);
    SAVED[1].fetch_add(im.data.as_ref().map_or(0, Vec::len), Ordering::Relaxed);
}

fn squeeze(data: &[u8], w: usize, h: usize, layers: u32, mips: u32, threads: usize, two: bool) -> Vec<u8> {
    let sizes: Vec<_> = (0..layers).flat_map(|_| (0..mips).map(|m| ((w >> m).max(1), (h >> m).max(1)))).collect();
    let mut out = vec![0u8; sizes.iter().map(|(w, h)| w.div_ceil(4) * h.div_ceil(4) * 16).sum()];
    let (mut rest, mut at, mut rows) = (&mut out[..], 0, Vec::new());
    for (w, h) in sizes {
        for y in 0..h.div_ceil(4) { let (row, more) = rest.split_at_mut(w.div_ceil(4) * 16); rest = more; rows.push((&data[at..at + w * h * 4], w, h, y, row)); }
        at += w * h * 4;
    }
    let rows = Mutex::new(rows.into_iter());
    let work = || loop {
        let Some((from, w, h, by, row)) = rows.lock().unwrap().next() else { break };
        for (bx, to) in row.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            let b: Block = std::array::from_fn(|i| { let at = ((by * 4 + i / 4).min(h - 1) * w + (bx * 4 + i % 4).min(w - 1)) * 4; [0, 1, 2, 3].map(|c| from[at + c] as f32) });
            *to = if two { let mut o = [0; 16]; o[..8].copy_from_slice(&one(&b, 0)); o[8..].copy_from_slice(&one(&b, 1)); o } else { full(&b) };
        }
    };
    if threads < 2 { work(); } else { std::thread::scope(|s| { for _ in 0..threads { s.spawn(work); } }); }
    out
}

/// BC4: one channel, eight steps
fn one(b: &Block, c: usize) -> [u8; 8] {
    let (mut low, mut high) = (255f32, 0f32);
    for p in b { (low, high) = (low.min(p[c]), high.max(p[c])); }
    let mut out = 0u64;
    if high > low {
        for (i, p) in b.iter().enumerate() {
            let k = ((high - p[c]) / (high - low) * 7.0 + 0.5) as u64; // 0: high, 7: low
            out |= (match k { 0 => 0, 7 => 1, k => k + 1 }) << (16 + i * 3);
        }
    }
    (out | high as u64 | (low as u64) << 8).to_le_bytes()
}

const FINE: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
const COARSE: [u32; 4] = [0, 21, 43, 64];
fn mix(a: u32, b: u32, w: u32) -> u32 { (a * (64 - w) + b * w + 32) >> 6 }

/// The ends of the line through the first `N` channels that lies closest to all points
fn ends<const N: usize>(b: &Block) -> [[f32; N]; 2] {
    let mut mid = [0f32; N];
    for p in b { for c in 0..N { mid[c] += p[c] / 16.0; } }
    let mut spread = [[0f32; N]; N];
    for p in b { for i in 0..N { let d = p[i] - mid[i]; for j in 0..N { spread[i][j] += d * (p[j] - mid[j]); } } }
    let most = (0..N).max_by(|a, b| spread[*a][*a].total_cmp(&spread[*b][*b])).unwrap_or(0);
    let mut way = spread[most];
    for _ in 0..4 {
        let next: [f32; N] = std::array::from_fn(|i| (0..N).map(|j| spread[i][j] * way[j]).sum());
        let l = next.iter().fold(0f32, |a, v| a.max(v.abs()));
        if l < 1e-6 { break; }
        way = next.map(|v| v / l);
    }
    let l = way.iter().map(|v| v * v).sum::<f32>();
    if l < 1e-9 { return [mid; 2]; }
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for p in b { let t = (0..N).map(|c| (p[c] - mid[c]) * way[c]).sum::<f32>() / l; (low, high) = (low.min(t), high.max(t)); }
    [low, high].map(|t| std::array::from_fn(|c| (mid[c] + way[c] * t).clamp(0.0, 255.0)))
}
/// Better ends for the steps that the points have taken: least squares
fn better<const N: usize>(b: &Block, at: &[u8; 16], steps: &[u32]) -> Option<[[f32; N]; 2]> {
    let (mut aa, mut ab, mut bb, mut pa, mut pb) = (0f32, 0f32, 0f32, [0f32; N], [0f32; N]);
    for (p, i) in b.iter().zip(at) {
        let v = steps[*i as usize] as f32 / 64.0;
        let u = 1.0 - v;
        (aa, ab, bb) = (aa + u * u, ab + u * v, bb + v * v);
        for c in 0..N { pa[c] += u * p[c]; pb[c] += v * p[c]; }
    }
    let det = aa * bb - ab * ab;
    (det > 1e-3).then(|| [std::array::from_fn(|c| ((pa[c] * bb - pb[c] * ab) / det).clamp(0.0, 255.0)), std::array::from_fn(|c| ((pb[c] * aa - pa[c] * ab) / det).clamp(0.0, 255.0))])
}
/// The step of every point between two colours, and how far off all are together
fn steps<const N: usize>(b: &Block, from: usize, e: [[u32; N]; 2], table: &[u32]) -> ([u8; 16], f32) {
    let shades: [[f32; N]; 16] = std::array::from_fn(|k| std::array::from_fn(|c| mix(e[0][c], e[1][c], table[k.min(table.len() - 1)]) as f32));
    let way: [f32; N] = std::array::from_fn(|c| e[1][c] as f32 - e[0][c] as f32);
    let l = way.iter().map(|v| v * v).sum::<f32>().max(1e-6);
    let top = table.len() as f32 - 1.0;
    let (mut at, mut off) = ([0u8; 16], 0.0);
    for (p, i) in b.iter().zip(&mut at) {
        let t: f32 = (0..N).map(|c| (p[from + c] - e[0][c] as f32) * way[c]).sum();
        *i = (t / l * top + 0.5).clamp(0.0, top) as u8;
        off += (0..N).map(|c| { let d = p[from + c] - shades[*i as usize][c]; d * d }).sum::<f32>();
    }
    (at, off)
}

struct Bits(u128, u32);
impl Bits { fn put(&mut self, v: u32, n: u32) { self.0 |= (v as u128) << self.1; self.1 += n; } }

/// BC7. Mode 6: one line through all four channels in 16 steps; where alpha goes its own way (glass in a wall, the edge of a leaf) mode 5: colour and alpha apart
fn full(b: &Block) -> [u8; 16] {
    let whole = |e: [[f32; 4]; 2]| { // 7 bits for each channel and one more bit that all four share
        let e = e.map(|e| [1u32, 0].map(|p| { let q = e.map(|v| (((v - p as f32) / 2.0 + 0.5).max(0.0) as u32).min(127) << 1 | p); (q, (0..4).map(|c| (q[c] as f32 - e[c]).powi(2)).sum::<f32>()) })).map(|[a, b]| if b.1 < a.1 { b.0 } else { a.0 });
        let (at, off) = steps::<4>(b, 0, e, &FINE);
        (e, at, off)
    };
    let mut best = whole(ends::<4>(b));
    if best.2 > 16.0 && let Some(e) = better::<4>(b, &best.1, &FINE) { let next = whole(e); if next.2 < best.2 { best = next; } }
    let (low, high) = b.iter().fold((255f32, 0f32), |a, p| (a.0.min(p[3]), a.1.max(p[3])));
    if best.2 > 200.0 && high > low {
        let whole = |e: [[f32; 3]; 2]| { let e = e.map(|e| e.map(|v| { let q = (v * 127.0 / 255.0 + 0.5) as u32; q << 1 | q >> 6 })); let (at, off) = steps::<3>(b, 0, e, &COARSE); (e, at, off) };
        let mut c = whole(ends::<3>(b));
        if let Some(e) = better::<3>(b, &c.1, &COARSE) { let next = whole(e); if next.2 < c.2 { c = next; } }
        let mut ae = [[low as u32], [high as u32]];
        let (mut aat, aoff) = steps::<1>(b, 3, ae, &COARSE);
        if c.2 + aoff < best.2 {
            let (mut e, mut at) = (c.0, c.1);
            if at[0] > 1 { e.swap(0, 1); at = at.map(|i| 3 - i); } // the first point's step has one bit less
            if aat[0] > 1 { ae.swap(0, 1); aat = aat.map(|i| 3 - i); }
            let mut o = Bits(1 << 5, 8); // mode 5, channels as they are
            for c in 0..3 { for e in &e { o.put(e[c] >> 1, 7); } }
            for a in ae { o.put(a[0], 8); }
            for at in [at, aat] { for (i, v) in at.into_iter().enumerate() { o.put(v as u32, if i == 0 { 1 } else { 2 }); } }
            return o.0.to_le_bytes();
        }
    }
    let (mut e, mut at, _) = best;
    if at[0] > 7 { e.swap(0, 1); at = at.map(|i| 15 - i); }
    let mut o = Bits(1 << 6, 7);
    for c in 0..4 { for e in &e { o.put(e[c] >> 1, 7); } }
    for e in &e { o.put(e[0] & 1, 1); }
    for (i, v) in at.into_iter().enumerate() { o.put(v as u32, if i == 0 { 3 } else { 4 }); }
    o.0.to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Read back as the graphics card does it
    fn open(d: [u8; 16]) -> Block {
        let (d, mut at) = (u128::from_le_bytes(d), 0u32);
        let mut get = |n: u32| { let v = (d >> at) as u32 & ((1 << n) - 1); at += n; v };
        let (mut e, mut out) = ([[0u32; 4]; 2], [[0f32; 4]; 16]);
        if d & 0x7f == 0x40 {
            get(7);
            for c in 0..4 { for e in &mut e { e[c] = get(7) << 1; } }
            for e in &mut e { let p = get(1); for v in e { *v |= p; } }
            for (i, o) in out.iter_mut().enumerate() { let w = FINE[get(if i == 0 { 3 } else { 4 }) as usize]; *o = std::array::from_fn(|c| mix(e[0][c], e[1][c], w) as f32); }
        } else {
            assert_eq!(get(8), 0x20);
            for c in 0..3 { for e in &mut e { let q = get(7); e[c] = q << 1 | q >> 6; } }
            for e in &mut e { e[3] = get(8); }
            for r in [0..3, 3..4] { for (i, o) in out.iter_mut().enumerate() { let w = COARSE[get(if i == 0 { 1 } else { 2 }) as usize]; for c in r.clone() { o[c] = mix(e[0][c], e[1][c], w) as f32; } } }
        }
        out
    }
    fn off(b: &Block, c: std::ops::Range<usize>) -> f32 { let o = open(full(b)); b.iter().zip(o).flat_map(|(a, b)| c.clone().map(move |c| (a[c] - b[c]).abs())).fold(0.0, f32::max) }
    #[test]
    fn pressed() {
        assert!(off(&[[201.0, 188.0, 163.0, 255.0]; 16], 0..4) <= 1.0, "one colour");
        for k in 0..200 { // plaster: a slow change of a few steps; it must not turn into stairs
            let b: Block = std::array::from_fn(|i| { let v = k as f32 + (i % 4) as f32 + (i / 4) as f32; [v + 9.0, v + 5.0, v, 255.0] });
            assert!(off(&b, 0..4) <= 1.5, "plaster {k}: {}", off(&b, 0..4));
        }
        // glass beside a wall, and a leaf's edge over changing green: alpha stays what it was
        let glass: Block = std::array::from_fn(|i| if i % 4 < 2 { [90.0, 104.0, 120.0, 0.0] } else { [200.0, 180.0, 150.0, 255.0] });
        assert!(off(&glass, 3..4) <= 1.0 && off(&glass, 0..3) <= 2.0, "glass");
        let leaf: Block = std::array::from_fn(|i| { let g = 60.0 + (i * 7 % 16) as f32 * 5.0; [g * 0.6, g, g * 0.3, if i / 4 < 2 { 255.0 } else { 0.0 }] });
        assert!(off(&leaf, 3..4) <= 2.0 && off(&leaf, 0..3) <= 16.0, "leaf {} {}", off(&leaf, 3..4), off(&leaf, 0..3));
    }
    #[test]
    fn whole_pictures() {
        let (w, h) = (16, 8); // 16 x 8, 8 x 4, 4 x 2, 2 x 1
        let mut data = Vec::new();
        for _ in 0..2 { let l: Vec<u8> = (0..w * h * 4).map(|i| i as u8).collect(); assert_eq!(crate::look::with_mips(&l, w as u32, h as u32, false, &mut data), 4); }
        let out = squeeze(&data, w, h, 2, 4, 3, false);
        assert_eq!(out.len(), 2 * 16 * (8 + 2 + 1 + 1));
        assert_eq!(out[..out.len() / 2], out[out.len() / 2..]);
        assert_eq!(out, squeeze(&data, w, h, 2, 4, 1, false));
        let r: Block = std::array::from_fn(|i| [i as f32 * 10.0, 7.0, 0.0, 0.0]);
        let d = u64::from_le_bytes(one(&r, 0));
        assert_eq!((d & 255, d >> 8 & 255, d >> 16 & 7, d >> 61), (150, 0, 1, 0)); // the first is the lowest, the last the highest
    }
}
