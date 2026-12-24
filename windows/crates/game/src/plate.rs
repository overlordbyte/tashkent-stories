//! Number plates: every player's car carries an Uzbek number of its own, the same one on every computer.

use crate::look::{Solid, solid, with_mips};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const LETTERS: &[u8] = b"ABCDEFGHJKLMNOPQRSTUVXYZ";
const REGIONS: [&str; 12] = ["20", "25", "30", "40", "50", "60", "70", "75", "80", "85", "90", "95"]; // 01 is Tashkent city, 10 Tashkent region
/// Middle of each letter in the picture, and the size of one letter there; as in plates.js of the browser game
const AT: [usize; 8] = [31, 71, 134, 206, 248, 290, 362, 404];
const CW: usize = 44;
const CH: usize = 92;
const ROW: usize = 23;
const TOP: usize = 212;
/// The plate, and how tall its picture is: a power of two
const W: usize = 512;
const H: usize = 112;
const TALL: usize = 128;

/// The player this car belongs to; given to a car, it gets its plates
#[derive(Component)]
pub struct Owner(pub String);

/// 01 A 123 BC
fn number(name: &str) -> String {
    let mut x = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let mut r = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 33) as usize % n };
    let k = r(100);
    let region = if k < 58 { "01" } else if k < 78 { "10" } else { REGIONS[r(12)] };
    let mut l = || LETTERS[r(LETTERS.len())] as char;
    let (a, b, c) = (l(), l(), l());
    format!("{region}{a}{:03}{b}{c}", 1 + r(999))
}

/// The empty plate with the letters written on it
fn picture(sheet: &image::RgbImage, number: &str) -> Vec<u8> {
    let mut out = vec![255; W * TALL * 4];
    for y in 0..H { for x in 0..W { out[(y * W + x) * 4..][..3].copy_from_slice(&sheet.get_pixel(x as u32, y as u32).0); } }
    for (c, at) in number.bytes().zip(AT) {
        let n = if c.is_ascii_digit() { c - b'0' } else { c - b'A' + 10 } as usize;
        for y in 0..CH { for x in 1..CW - 1 {
            let ink = sheet.get_pixel((n % ROW * CW + x) as u32, (TOP + n / ROW * CH + y) as u32).0;
            let to = &mut out[((57 - CH / 2 + y) * W + at - CW / 2 + x) * 4..][..3];
            for i in 0..3 { to[i] = (to[i] as u32 * ink[i] as u32 / 255) as u8; }
        } }
    }
    out
}

pub fn put_on(mut commands: Commands, new: Query<(Entity, &Owner), Added<Owner>>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>, mut images: ResMut<Assets<Image>>, mut kept: Local<Option<(image::RgbImage, Handle<Mesh>)>>) {
    for (car, owner) in &new {
        let (sheet, shape) = kept.get_or_insert_with(|| {
            let mut m = Mesh::from(Rectangle::new(0.52, 0.112));
            let v = H as f32 / TALL as f32;
            m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0, 0.0], [0.0, 0.0], [0.0, v], [1.0, v]]);
            (image::load_from_memory(include_bytes!("../../../assets/plates.jpg")).expect("the picture of the plates").into_rgb8(), meshes.add(m))
        });
        let mut data = Vec::new();
        let mips = with_mips(&picture(sheet, &number(&owner.0)), W as u32, TALL as u32, true, &mut data);
        let mut im = Image::new_uninit(Extent3d { width: W as u32, height: TALL as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        im.data = Some(data);
        im.texture_descriptor.mip_level_count = mips;
        im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
        let material = store.add(solid(StandardMaterial { base_color_texture: Some(images.add(im)), perceptual_roughness: 0.45, ..default() }));
        for (y, z, turn) in [(0.43, 2.207, 0.0), (0.475, -2.219, std::f32::consts::PI)] {
            commands.spawn((Mesh3d(shape.clone()), MeshMaterial3d(material.clone()), NotShadowCaster, VisibilityRange::abrupt(0.0, 90.0), Transform::from_xyz(0.0, y, z).with_rotation(Quat::from_rotation_y(turn)), ChildOf(car)));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_are_uzbek_and_stay_the_same() {
        for n in ["Ali", "Vali", "O‘yinchi", ""] {
            let p = super::number(n);
            assert_eq!(p, super::number(n));
            let b = p.as_bytes();
            assert!(b.len() == 8 && [0, 1, 3, 4, 5].iter().all(|i| b[*i].is_ascii_digit()) && [2, 6, 7].iter().all(|i| b[*i].is_ascii_uppercase()), "{p}");
        }
        assert_ne!(super::number("Ali"), super::number("Vali"));
    }
}
