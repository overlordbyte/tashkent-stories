//! Number plates: every vehicle carries an Uzbek number of its own, the same one on every computer.

use crate::car::{KINDS, Ride};
use crate::city::Eye;
use crate::garage::Shown;
use crate::look::{Solid, solid, with_mips};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use shared::style::plate_ok;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const LETTERS: &[u8] = b"ABCDEFGHJKLMNOPQRSTUVXYZ";
const REGIONS: [&str; 12] = ["20", "25", "30", "40", "50", "60", "70", "75", "80", "85", "90", "95"]; // 01 is Tashkent city, 10 Tashkent region
/// Middle of each letter in the picture, and the size of one letter there; as in plates.js of the browser game
const COMPANY: [usize; 8] = [31, 71, 134, 176, 218, 290, 332, 374];
const AT: [usize; 8] = [31, 71, 134, 206, 248, 290, 362, 404];
const CW: usize = 44;
const CH: usize = 92;
const ROW: usize = 23;
const TOP: usize = 212;
/// The plate, and how tall its picture is: a power of two
const W: usize = 512;
const H: usize = 112;
const TALL: usize = 128;
/// The square one of a motorcycle, with two rows of letters: how wide and tall it is, the picture is as tall as it is wide
const SQUARE: [usize; 2] = [256, 196];

/// What a player's plate is made from: their name
pub fn of_name(name: &str) -> u32 { name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) }

/// The number of a vehicle that nobody has had tuned
pub fn text(ride: &Ride) -> [u8; 8] { number(ride.plate, KINDS[ride.kind as usize].entry.street.as_ref().is_some_and(|s| s.company)).into_bytes().try_into().unwrap_or_default() }

/// Private: 01 A 123 BC. Firms (buses, lorries): 01 123 ABC. By the rules of plates.js, so the same vehicle has the same number in both games
fn number(id: u32, company: bool) -> String {
    let mut x = id ^ 0x9e37_79b9;
    let mut r = |n: usize| { x = x.wrapping_add(0x6d2b_79f5); let mut t = (x ^ (x >> 15)).wrapping_mul(1 | x); t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t; (t ^ (t >> 14)) as usize % n };
    let k = r(100);
    let region = if k < 58 { "01" } else if k < 78 { "10" } else { REGIONS[r(12)] };
    let n = 1 + r(999);
    let mut l = || LETTERS[r(LETTERS.len())] as char;
    let (a, b, c) = (l(), l(), l());
    if company { format!("{region}{n:03}{a}{b}{c}") } else { format!("{region}{a}{n:03}{b}{c}") }
}

/// The empty plate with the letters written on it
fn picture(sheet: &image::RgbImage, number: &str) -> Vec<u8> {
    let mut out = vec![255; W * TALL * 4];
    for y in 0..H { for x in 0..W { out[(y * W + x) * 4..][..3].copy_from_slice(&sheet.get_pixel(x as u32, y as u32).0); } }
    for (c, at) in number.bytes().zip(if number.as_bytes()[2].is_ascii_digit() { COMPANY } else { AT }) { write(&mut out, W, sheet, c, [at, 57]); }
    out
}
/// The same for a motorcycle: the plate is put together from the corners and the flag of the long one
fn square(sheet: &image::RgbImage, number: &str) -> Vec<u8> {
    let [w, h] = SQUARE;
    let mut out = vec![255; w * w * 4];
    let (over, wide) = (h - H, W - w);
    for y in 0..h { for x in 0..w {
        let from = (if x < 90 { x } else if x < 166 { 110 } else { x + wide }, if y < 80 { y } else if y < 80 + over { 90 } else { y - over });
        out[(y * w + x) * 4..][..3].copy_from_slice(&sheet.get_pixel(from.0 as u32, from.1 as u32).0);
    } }
    let company = number.as_bytes()[2].is_ascii_digit();
    let at: [[usize; 2]; 8] = if company { [[28, 56], [64, 56], [104, 56], [140, 56], [176, 56], [84, 144], [128, 144], [172, 144]] } else { [[40, 56], [80, 56], [142, 56], [36, 144], [78, 144], [120, 144], [174, 144], [216, 144]] };
    for (c, at) in number.bytes().zip(at) { write(&mut out, w, sheet, c, at); }
    out
}
/// One letter with its middle at a point of a picture that is `wide`
fn write(out: &mut [u8], wide: usize, sheet: &image::RgbImage, c: u8, at: [usize; 2]) {
    let n = if c.is_ascii_digit() { c - b'0' } else { c - b'A' + 10 } as usize;
    for y in 0..CH { for x in 1..CW - 1 {
        let ink = sheet.get_pixel((n % ROW * CW + x) as u32, (TOP + n / ROW * CH + y) as u32).0;
        let to = &mut out[((at[1] - CH / 2 + y) * wide + at[0] - CW / 2 + x) * 4..][..3];
        for i in 0..3 { to[i] = (to[i] as u32 * ink[i] as u32 / 255) as u8; }
    } }
}

/// Metres at which a plate can be read at all; further off it is not there
const NEAR: f32 = 48.0;
/// The two plates of a vehicle while it is close
#[derive(Component)]
pub struct Plated(pub [Option<Entity>; 2]);

pub fn put_on(mut commands: Commands, eye: Res<Eye>, cars: Query<(Entity, &Ride, &Shown, Option<&Plated>, Has<crate::tuning::OnShow>)>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>, mut images: ResMut<Assets<Image>>, mut kept: Local<Option<(image::RgbImage, [Handle<Mesh>; 2])>>) {
    let mut next: Option<(f32, Entity, &Ride)> = None;
    for (e, r, body, has, shown) in &cars {
        let d = if shown { 0.0 } else { r.vehicle.place.as_vec3().distance(eye.0) };
        if let Some(p) = has { if d > NEAR * 1.3 { for q in p.0.into_iter().flatten() { commands.entity(q).despawn(); } commands.entity(e).remove::<Plated>(); } continue; }
        if d < NEAR && body.dressed && !(shown && r.style.is_none_or(|s| !plate_ok(&s.plate))) && next.is_none_or(|n| d < n.0) { next = Some((d, e, r)); }
    }
    let Some((_, car, ride)) = next else { return }; // one in a picture: writing it takes about a millisecond
    let kind = KINDS[ride.kind as usize].entry;
    let (sheet, shape) = kept.get_or_insert_with(|| {
        let mut shape = |size: [f32; 2], v: f32| { let mut m = Mesh::from(Rectangle::new(size[0], size[1])); m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0, 0.0], [0.0, 0.0], [0.0, v], [1.0, v]]); meshes.add(m) };
        let both = [shape([0.52, 0.112], H as f32 / TALL as f32), shape([0.19, 0.145], SQUARE[1] as f32 / SQUARE[0] as f32)];
        (image::load_from_memory(include_bytes!("../../../assets/plates.jpg")).expect("the picture of the plates").into_rgb8(), both)
    });
    let mut data = Vec::new();
    let bike = kind.spec.bike.is_some();
    let number: String = ride.style.filter(|s| plate_ok(&s.plate)).map_or_else(|| number(ride.plate, kind.street.as_ref().is_some_and(|s| s.company)), |s| s.plate().into());
    let (picture, [w, h]) = if bike { (square(sheet, &number), [SQUARE[0]; 2]) } else { (picture(sheet, &number), [W, TALL]) };
    let mips = with_mips(&picture, w as u32, h as u32, true, &mut data);
    let mut im = Image::new_uninit(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(data);
    im.texture_descriptor.mip_level_count = mips;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
    let material = store.add(solid(StandardMaterial { base_color_texture: Some(images.add(im)), perceptual_roughness: 0.45, ..default() }));
    let mut put = |at: Option<[f64; 4]>, rear: bool| at.map(|a| {
        let [x, y, z, tilt] = a.map(|v| v as f32);
        let turn = Quat::from_rotation_y(if rear { std::f32::consts::PI } else { 0.0 }) * Quat::from_rotation_x(-tilt);
        commands.spawn((Mesh3d(shape[bike as usize].clone()), MeshMaterial3d(material.clone()), NotShadowCaster, Transform::from_xyz(x, y, z + if rear { -0.007 } else { 0.007 }).with_rotation(turn), ChildOf(car))).id()
    });
    let both = kind.plates.as_ref().map_or([None; 2], |p| [put(p.front, false), put(p.rear, true)]);
    commands.entity(car).try_insert(Plated(both));
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_are_uzbek_and_stay_the_same() {
        for n in ["Ali", "Vali", "O‘yinchi", ""] {
            let p = super::number(super::of_name(n), false);
            let b = p.as_bytes();
            assert!(b.len() == 8 && [0, 1, 3, 4, 5].iter().all(|i| b[*i].is_ascii_digit()) && [2, 6, 7].iter().all(|i| b[*i].is_ascii_uppercase()), "{p}");
        }
        assert_ne!(super::number(super::of_name("Ali"), false), super::number(super::of_name("Vali"), false));
        assert!(super::number(5, true).as_bytes()[2..5].iter().all(u8::is_ascii_digit));
    }
}
