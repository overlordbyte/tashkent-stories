//! The city, cars, people and pictures, packed into the program itself by `tools/pack.mjs`.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::VertexFormat;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;

#[cfg(not(target_os = "macos"))]
static FILES: [&[u8]; 7] = [include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/city.pak")), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/cars.pak")), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/people.pak")), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/arms.pak")),
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/metro.pak")), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/police.pak")), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/medics.pak"))];
/// On a Mac the packs lie in the app's folder: the program is in there twice, for Apple's and for Intel's processors, and they need to be there only once
#[cfg(target_os = "macos")]
static FILES: LazyLock<[&[u8]; 7]> = LazyLock::new(|| {
    let exe = std::env::current_exe().expect("the place of the program");
    let app = exe.parent().and_then(|d| d.parent()).map(|d| d.join("Resources")).filter(|d| d.join("city.pak").exists());
    let dir = app.unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into());
    ["city", "cars", "people", "arms", "metro", "police", "medics"].map(|n| {
        let f = dir.join(n).with_extension("pak");
        // SAFETY: nobody writes into the packs of an app; an update puts a new folder in its place and leaves this file alone
        let m = std::fs::File::open(&f).and_then(|f| unsafe { memmap2::Mmap::map(&f) }).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        &**Box::leak(Box::new(m))
    })
});

/// name -> which file, where it starts there, its packed length, its real length
static INDEX: LazyLock<HashMap<String, (&'static [u8], usize, usize, bool)>> = LazyLock::new(|| {
    FILES.iter().flat_map(|file| {
        let zstd = &file[..4] == b"TSH2"; // the city, which is opened while the game goes on
        assert!(zstd || &file[..4] == b"TSH1", "a pack is damaged: run tools/pack.mjs again");
        let n = u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize;
        let list: HashMap<String, (usize, usize, usize)> = serde_json::from_slice(&file[8..8 + n]).expect("index of the pack");
        list.into_iter().map(move |(name, (at, packed, len))| (name, (&file[8 + n + at..], packed, len, zstd)))
    }).collect()
});

/// The names of parts that begin so
pub fn names(start: &str) -> Vec<&'static str> { INDEX.keys().map(String::as_str).filter(|n| n.starts_with(start)).collect() }

/// One part of the packs. They are inside the program, so a missing part is a mistake in the build, not in the player's computer.
pub fn read(name: &str) -> Vec<u8> {
    let &(data, packed, len, zstd) = INDEX.get(name).unwrap_or_else(|| panic!("{name} is not in the packs"));
    let b = &data[..packed];
    if packed == len && (name.ends_with(".jpg") || name.ends_with(".webp")) { return b.to_vec(); }
    let mut out = Vec::with_capacity(len);
    if zstd { ruzstd::decoding::StreamingDecoder::new(b).unwrap_or_else(|e| panic!("{name}: {e}")).read_to_end(&mut out).unwrap_or_else(|e| panic!("{name}: {e}")); return out; }
    flate2::read::DeflateDecoder::new(b).read_to_end(&mut out).unwrap_or_else(|e| panic!("{name}: {e}"));
    out
}

/// A JSON header followed by arrays of numbers
pub struct Parts<H> { pub head: H, arrays: Vec<(usize, usize)>, data: Vec<u8>, start: usize }

#[derive(Deserialize)]
struct Head<H> { arrays: Vec<(usize, usize)>, #[serde(flatten)] rest: H }

#[derive(Deserialize)]
struct Nothing {}
impl Parts<()> {
    /// Parts without a header of their own
    pub fn open_plain(name: &str) -> Self { let p = Parts::<Nothing>::open(name); Parts { head: (), arrays: p.arrays, data: p.data, start: p.start } }
}

impl<H: for<'a> Deserialize<'a>> Parts<H> {
    pub fn open(name: &str) -> Self {
        let data = read(name);
        let n = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        let h: Head<H> = serde_json::from_slice(&data[4..4 + n]).unwrap_or_else(|e| panic!("{name}: {e}"));
        Parts { head: h.rest, arrays: h.arrays, data, start: 4 + n }
    }
}
impl<H> Parts<H> {
    pub fn bytes(&self, i: usize) -> &[u8] { let (at, n) = self.arrays[i]; &self.data[self.start + at..][..n] }
    pub fn floats(&self, i: usize) -> Vec<f32> { bytemuck::pod_collect_to_vec(self.bytes(i)) }

    /// Five arrays from `at` on, as `split()` in pack-page.js writes them
    pub fn mesh(&self, at: usize) -> (Mesh, Aabb) { self.shape(at).mesh() }
    /// The same as numbers that can still be changed
    pub fn shape(&self, at: usize) -> Shape {
        Shape { places: unpack_places(self.bytes(at)), ..self.rest(at) }
    }
    fn rest(&self, at: usize) -> Shape {
        Shape { places: Vec::new(), normals: self.bytes(at + 1).as_chunks().0.to_vec(), colours: self.bytes(at + 2).as_chunks().0.to_vec(), uv: self.floats(at + 3).as_chunks().0.to_vec(), index: unpack_index(self.bytes(at + 4)) }
    }
    /// A mesh of the city, whose places are kept coarser (`packTown` in pack-box.js)
    pub fn town(&self, at: usize) -> Shape { Shape { places: unpack_town(self.bytes(at)), ..self.rest(at) } }
    /// The same for the models of trees and lamps, whose places and index are plain
    pub fn model(&self) -> (Mesh, Aabb) {
        let index = bytemuck::pod_collect_to_vec::<u8, u16>(self.bytes(4)).into_iter().map(u32::from).collect();
        build(self.floats(0).as_chunks().0.to_vec(), self.bytes(1), self.bytes(2), self.floats(3), index)
    }
}

/// A mesh as plain numbers
#[derive(Default, Clone)]
pub struct Shape { pub places: Vec<[f32; 3]>, pub normals: Vec<[u8; 4]>, pub colours: Vec<[u8; 4]>, pub uv: Vec<[f32; 2]>, pub index: Vec<u32> }
impl Shape {
    pub fn mesh(self) -> (Mesh, Aabb) { build(self.places, self.normals.as_flattened(), self.colours.as_flattened(), self.uv.into_flattened(), self.index) }
}

fn planes(b: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let n = b.len() / 4;
    (0..n).map(move |i| u32::from_le_bytes([b[i], b[n + i], b[2 * n + i], b[3 * n + i]]))
}
/// Differences in quarter millimetres, back to metres
fn unpack_places(b: &[u8]) -> Vec<[f32; 3]> {
    let mut was = [0i32; 3];
    let mut out = vec![[0.0; 3]; b.len() / 12];
    for (i, u) in planes(b).enumerate() {
        was[i % 3] += (u >> 1) as i32 ^ -((u & 1) as i32);
        out[i / 3][i % 3] = (was[i % 3] as f64 / 4000.0) as f32;
    }
    out
}
/// How many points back the three lie whose fourth corner a point is; in the order of pack-box.js
static CORNERS: LazyLock<Vec<[usize; 3]>> = LazyLock::new(|| (3..=24usize).flat_map(|s| (1..=8).flat_map(move |a| (a + 1..=8).filter_map(move |b| { let c = s.checked_sub(a + b)?; ((1..=8).contains(&c) && c != a && c != b).then_some([a, b, c]) }))).collect());
const BACK: usize = 80;
/// Places as `packTown` in pack-box.js writes them. Along the ground a step is 2 mm
fn unpack_town(b: &[u8]) -> Vec<[f32; 3]> {
    let [up, n, near, new] = [0, 1, 2, 3].map(|i| u32::from_le_bytes(b[i * 4..][..4].try_into().unwrap()) as usize);
    let step = [1.0 / 500.0, 1.0 / up as f64, 1.0 / 500.0];
    let (kinds, b) = b[16..].split_at(n);
    let (mut off, b) = (b[..near].iter(), &b[near..]);
    let mut rest = [0, 1, 2].map(|c| planes(&b[c * new * 4..][..new * 4]));
    // the last points that were not again an earlier one
    let (mut last, mut l) = ([[0i32; 3]; 128], 0usize);
    kinds.iter().map(|k| {
        let k = *k as usize;
        let ago = |last: &[[i32; 3]; 128], q: usize| last[l.wrapping_sub(q) & 127];
        let p = if (1..=BACK).contains(&k) { ago(&last, k) } else {
            let p = if k == 0 {
                let was = if l == 0 { [0; 3] } else { ago(&last, 1) };
                std::array::from_fn(|c| { let u = rest[c].next().expect("a point"); was[c] + ((u >> 1) as i32 ^ -((u & 1) as i32)) })
            } else {
                let [a, b, c] = CORNERS[k - 1 - BACK].map(|q| ago(&last, q));
                let o = *off.next().expect("an offset") as i32;
                let o = [o / 25 - 2, o / 5 % 5 - 2, o % 5 - 2];
                std::array::from_fn(|i| a[i] + b[i] - c[i] + o[i])
            };
            last[l & 127] = p;
            l += 1;
            p
        };
        std::array::from_fn(|c| (p[c] as f64 * step[c]) as f32)
    }).collect()
}
fn unpack_index(b: &[u8]) -> Vec<u32> {
    let mut top = 0u32;
    planes(b).map(|u| { let i = top.wrapping_sub(u); if i == top { top += 1; } i }).collect()
}

// Small number formats under the names and places that Bevy's own shaders read: a third of the memory of the usual ones
pub const NORMAL: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Normal", 1, VertexFormat::Snorm8x4);
const COLOR: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Color", 5, VertexFormat::Unorm8x4);

pub fn bounds(places: &[[f32; 3]]) -> Aabb {
    let (mut a, mut b) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in places { a = a.min((*p).into()); b = b.max((*p).into()); }
    Aabb::from_min_max(a, b)
}

#[cfg(test)]
mod tests {
    /// Points written by hand as pack-box.js would: a new one, three more, the fourth corner, the first again
    #[test]
    fn corners_follow_from_the_others() {
        assert_eq!(super::CORNERS.len(), 168);
        let k = super::CORNERS.iter().position(|c| *c == [1, 3, 2]).unwrap();
        let mut b: Vec<u8> = [4000u32, 5, 1, 3].iter().flat_map(|v| v.to_le_bytes()).collect();
        b.extend([0, 0, 0, 81 + k as u8, 4, 62]);
        for axis in [[1000u32, 1000, 0], [0, 0, 8000], [0, 0, 0]] { for k in 0..4 { b.extend(axis.map(|v| (v >> (8 * k)) as u8)); } }
        assert_eq!(super::unpack_town(&b), [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]]);
    }
}

pub fn build(places: Vec<[f32; 3]>, normals: &[u8], colors: &[u8], uv: Vec<f32>, index: Vec<u32>) -> (Mesh, Aabb) {
    let (box_, n) = (bounds(&places), places.len());
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(NORMAL, VertexAttributeValues::Snorm8x4(bytemuck::pod_collect_to_vec(normals)))
        .with_inserted_attribute(COLOR, VertexAttributeValues::Unorm8x4(colors.as_chunks().0.to_vec()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv.as_chunks::<2>().0.to_vec())
        .with_inserted_indices(if n > 65535 { Indices::U32(index) } else { Indices::U16(index.into_iter().map(|i| i as u16).collect()) });
    (mesh, box_)
}
