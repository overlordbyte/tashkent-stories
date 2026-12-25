//! The camera of the telephone: what it sees fills the screen, the wheel brings it nearer, C turns it to the player. Photos are written beside the game as PNG in the player's folder for pictures.

use super::{Apps, Page, Phone, Row};
use crate::city::Town;
use crate::missions::{chime::{Chimes, Tune}, hud::Show, marks::{Mark, Part}, save::Save};
use crate::people::{People, Person, body::{Mode as Moving, Pace}, crowd::Passer, hero::Me};
use crate::ui::{Face, font};
use crate::view::{Chase, Chased, Pace as Size, Screen, ScreenMaterial};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilitySystems;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::render::gpu_readback::{ReadbackComplete, ReadbackOnce};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use shared::physics::World as _;
use std::path::PathBuf;

/// `on`: the picture of the camera is on the screen
#[derive(Resource, Default)]
pub struct Camera { pub on: bool, selfie: bool, zoom: f32, near: f32, yaw: f32, pitch: f32, height: Option<f32>, take: bool, flash: f32, waiting: Option<(Entity, f32)>, saved: Option<(String, f32)> }
/// The camera has been put where it belongs
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Shot;

struct Print { name: String, wide: f32, size: UVec2, data: Vec<u8> }
#[derive(Resource, Default)]
struct Album { prints: Vec<(String, Handle<Image>, f32)>, read: Option<Task<Vec<Print>>>, looked: bool, saving: Vec<Task<Result<Print, String>>> }

#[derive(Component, Clone, Copy, PartialEq)]
enum Glass { Root, Edge, Zoom, Saved, Hint }

pub fn plugin(app: &mut App) {
    app.init_resource::<Camera>().init_resource::<Album>()
        .add_systems(PostStartup, setup.after(crate::view::ViewSetup))
        .add_systems(PreUpdate, keys.after(super::keys))
        .add_systems(Update, (page, album).chain().in_set(Apps))
        .add_systems(Update, (frame.run_if(resource_exists::<Me>).in_set(Shot).after(People::Move).before(Chased), glass.after(Shot), shoot.after(Chased)))
        .add_systems(PostUpdate, seen.before(VisibilitySystems::VisibilityPropagate));
}

fn setup(mut commands: Commands, face: Res<Face>, screen: Res<Screen>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    let thin = Color::srgba(1.0, 1.0, 1.0, 0.22);
    let full = || Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    // the city once more, over everything that is written on it
    commands.spawn((Glass::Root, GlobalZIndex(30), MaterialNode::<ScreenMaterial>(screen.material.clone()), Node { display: Display::None, ..full() })).with_children(|p| {
        for i in [1.0, 2.0] {
            p.spawn((BackgroundColor(thin), Node { position_type: PositionType::Absolute, left: percent(i * 100.0 / 3.0), width: px(1), height: percent(100), ..default() }));
            p.spawn((BackgroundColor(thin), Node { position_type: PositionType::Absolute, top: percent(i * 100.0 / 3.0), height: px(1), width: percent(100), ..default() }));
        }
        for (right, low) in [(false, false), (true, false), (false, true), (true, true)] {
            let (a, b) = (px(36), auto());
            let side = |on: bool| if on { px(3) } else { px(0) };
            p.spawn((BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.8)), Node { position_type: PositionType::Absolute, left: if right { b } else { a }, right: if right { a } else { b }, top: if low { b } else { a }, bottom: if low { a } else { b }, width: px(44), height: px(44), border: UiRect { left: side(!right), right: side(right), top: side(!low), bottom: side(low) }, ..default() }));
        }
        p.spawn((Glass::Edge, BorderColor::all(Color::NONE), Node { border: UiRect::all(px(22)), ..full() }));
        p.spawn(Node { position_type: PositionType::Absolute, bottom: px(44), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), ..default() }).with_children(|p| {
            p.spawn((Glass::Saved, Text::new(""), font(&face, 18.0), shadow));
            p.spawn((BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), Node { padding: UiRect::axes(px(14), px(5)), border_radius: BorderRadius::MAX, ..default() })).with_children(|p| { p.spawn((Glass::Zoom, Text::new(""), font(&face, 19.0))); });
            p.spawn((Glass::Hint, Text::new("Chap tugma: suratga olish    G‘ildirak: yaqinlashtirish    C: selfi    O‘ng tugma: yopish"), font(&face, 15.0), TextColor(Color::srgba(1.0, 1.0, 1.0, 0.85)), shadow));
        });
    });
}

// ---------- the app and its album

fn page(mut phone: ResMut<Phone>, mut eye: ResMut<Camera>, mut album: ResMut<Album>, me: Option<Res<Me>>, people: Query<&Person>, chase: Res<Chase>) {
    const ID: &str = "kamera";
    if !phone.shows(ID) || eye.on { return; }
    if phone.asks(ID) {
        let p = if phone.path().is_empty() { Page { title: "Kamera".into(), note: "Suratlar rasmlaringiz papkasiga, «Tashkent Stories» ichiga tushadi".into(), rows: vec![Row::new("Suratga olish").small("G‘ildirak bilan yaqinlashtirasiz"), Row::new("Selfi").small("Shahar orqada, siz oldinda"), Row::new("Suratlar").more()] } }
        else {
            if !album.looked { album.looked = true; album.read = Some(AsyncComputeTaskPool::get().spawn(async { latest() })); }
            let rows: Vec<Row> = album.prints.iter().map(|(n, h, w)| Row::new(n.clone()).picture(h.clone(), *w).off()).collect();
            Page { title: "Suratlar".into(), note: if album.read.is_some() { "Ochilmoqda...".into() } else if rows.is_empty() { "Hali surat yo‘q. Shahar esa tayyor turibdi, sochini ham tarab olgan.".into() } else { "So‘nggi suratlar".into() }, rows }
        };
        phone.page(p);
    }
    let Some(i) = phone.picked(ID).filter(|_| phone.path().is_empty()) else { return };
    let Some(b) = me.and_then(|m| people.get(m.hero).ok()).map(|p| &p.body) else { return };
    if b.mode != Moving::Walk || b.pinned { phone.say("Avval tushing. Qimirlab turgan joydan surat chaplanib chiqadi."); return; }
    let selfie = i == 1;
    *eye = Camera { on: true, selfie, zoom: 1.0, near: 1.0, yaw: if selfie { b.heading } else { chase.yaw() }, waiting: eye.waiting, ..default() };
}

fn album(mut album: ResMut<Album>, mut images: ResMut<Assets<Image>>, mut eye: ResMut<Camera>, mut save: ResMut<Save>) {
    let a = &mut *album;
    if a.read.is_none() && a.saving.is_empty() { return; }
    let mut new = Vec::new();
    if let Some(l) = a.read.as_mut().and_then(|t| block_on(poll_once(t))) { a.read = None; a.prints = l.into_iter().map(|p| hang(p, &mut images)).collect(); }
    a.saving.retain_mut(|t| match block_on(poll_once(t)) { Some(r) => { new.push(r); false } None => true });
    for r in new {
        match r {
            Ok(p) => {
                info!("a photo: {}", p.name);
                save.phone.photos += 1;
                save.write();
                eye.saved = Some((format!("Saqlandi: {}", p.name), 3.0));
                // when the album has not been opened yet, it reads this one from the disk with the others
                if a.looked && a.read.is_none() { a.prints.insert(0, hang(p, &mut images)); a.prints.truncate(MOST); }
            }
            Err(e) => { warn!("the photo was not saved: {e}"); eye.saved = Some(("Surat saqlanmadi: diskda joy bormi?".into(), 4.0)); }
        }
    }
}
const MOST: usize = 8;
fn hang(p: Print, images: &mut Assets<Image>) -> (String, Handle<Image>, f32) { (p.name, images.add(Image::new(Extent3d { width: p.size.x, height: p.size.y, depth_or_array_layers: 1 }, TextureDimension::D2, p.data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)), p.wide) }

// ---------- looking through it

fn keys(phone: Res<Phone>, mut eye: ResMut<Camera>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut wheel: ResMut<AccumulatedMouseScroll>, moved: Res<AccumulatedMouseMotion>, mut pads: Query<&mut Gamepad>, time: Res<Time<Real>>) {
    if !eye.on { return; }
    if !phone.open { eye.on = false; return; }
    let dt = time.delta_secs().min(0.1);
    let pad = |b: GamepadButton| pads.iter().any(|g| g.just_pressed(b));
    let shoot = mouse.just_pressed(MouseButton::Left) || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) || pad(GamepadButton::South) || pad(GamepadButton::RightTrigger2);
    let close = mouse.just_pressed(MouseButton::Right) || keys.any_just_pressed([KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyT]) || pad(GamepadButton::East);
    if keys.just_pressed(KeyCode::KeyC) || pad(GamepadButton::Select) { let e = &mut *eye; (e.selfie, e.zoom, e.pitch, e.yaw) = (!e.selfie, 1.0, 0.0, if e.selfie { e.yaw + std::f32::consts::PI } else { e.yaw }); }
    let step = wheel.delta.y.signum() * (wheel.delta.y != 0.0) as u8 as f32 + (keys.just_pressed(KeyCode::ArrowUp) || pad(GamepadButton::DPadUp)) as u8 as f32 - (keys.just_pressed(KeyCode::ArrowDown) || pad(GamepadButton::DPadDown)) as u8 as f32;
    let most = if eye.selfie { 1.6 } else { 8.0 };
    if step != 0.0 { eye.zoom = (eye.zoom * 1.25f32.powf(step)).clamp(1.0, most); }
    let mut look = moved.delta * 0.0022;
    for g in &pads { let s = g.right_stick(); if s.length() > 0.12 { look += Vec2::new(s.x, -s.y) * dt * 2.0; } }
    look /= eye.near.max(1.0).powf(0.85);
    eye.yaw -= look.x;
    eye.pitch = (eye.pitch + if eye.selfie { -look.y } else { look.y }).clamp(if eye.selfie { -0.35 } else { -1.2 }, if eye.selfie { 0.6 } else { 1.2 });
    if shoot && eye.waiting.is_none() { eye.take = true; }
    if close { eye.on = false; }
    for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space, KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyT, KeyCode::KeyC, KeyCode::KeyM, KeyCode::KeyF, KeyCode::KeyE] { keys.reset(k); }
    for b in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] { mouse.reset(b); }
    wheel.delta = Vec2::ZERO;
    for mut g in &mut pads { for b in [GamepadButton::DPadUp, GamepadButton::DPadDown, GamepadButton::South, GamepadButton::East, GamepadButton::North, GamepadButton::Select, GamepadButton::RightTrigger2] { g.digital_mut().reset(b); } }
}

/// How high the picture is at this magnification, in degrees
fn field(selfie: bool, near: f32) -> f32 { let half = if selfie { 30.0f32 } else { 27.0 }; ((half.to_radians().tan() / near).atan() * 2.0).to_degrees() }

/// Eyes of the player, or their outstretched arm
fn frame(time: Res<Time>, mut eye: ResMut<Camera>, me: Res<Me>, town: Res<Town>, show: Res<Show>, mut chase: ResMut<Chase>, mut people: Query<&mut Person, Without<Passer>>, mut was: Local<bool>) {
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    if !eye.on || p.body.mode != Moving::Walk {
        if std::mem::take(&mut *was) { eye.on = false; p.body.reach = None; chase.field = None; if show.talk.is_none() { chase.scene = None; } let (y, q) = (if eye.selfie { p.body.heading } else { eye.yaw }, eye.pitch.clamp(-0.6, 1.2)); chase.look(y, if eye.selfie { 0.15 } else { q }); }
        return;
    }
    *was = true;
    let dt = time.delta_secs().min(0.1);
    eye.near += (eye.zoom - eye.near) * (1.0 - (-dt * 10.0).exp());
    let b = &p.body;
    // up and down slower than along: kerbs and steps do not shake the picture
    let y = match eye.height { Some(h) if (h - b.place.y as f32).abs() < 1.0 => h + (b.place.y as f32 - h) * (1.0 - (-dt * 9.0).exp()), _ => b.place.y as f32 };
    eye.height = Some(y);
    let foot = b.place.as_vec3().with_y(y);
    let ahead = Vec3::new(eye.yaw.sin(), 0.0, eye.yaw.cos());
    let head = foot + Vec3::Y * 1.62;
    let t = if eye.selfie {
        let side = Vec3::new(ahead.z, 0.0, -ahead.x);
        let (s, c) = eye.pitch.sin_cos();
        let at = head + (ahead * c + Vec3::Y * s) * 0.74 - side * 0.2 + Vec3::Y * 0.03;
        Transform::from_translation(at).looking_at(head - side * 0.02 - Vec3::Y * 0.05, Vec3::Y)
    } else {
        let mut far = 0.24;
        while far > 0.0 && town.city.collide((head.x + ahead.x * far) as f64, (head.z + ahead.z * far) as f64, 0.14, b.place.y + 0.9).is_some() { far -= 0.08; }
        let (s, c) = eye.pitch.sin_cos();
        Transform::from_translation(head + ahead * far.max(0.0)).looking_to(ahead * c - Vec3::Y * s, Vec3::Y)
    };
    p.body.reach = eye.selfie.then(|| (t.translation + t.back() * 0.05 - Vec3::Y * 0.12).as_dvec3());
    (chase.scene, chase.field) = (Some(t), Some(field(eye.selfie, eye.near)));
    chase.look(if eye.selfie { eye.yaw + std::f32::consts::PI } else { eye.yaw }, 0.1);
}
/// Walks slowly while looking through it, and for a photo of themselves turns to the camera
pub(super) fn gait(eye: &Camera, p: &mut Person) {
    if !eye.on { return; }
    p.want.pace = Pace::Walk;
    p.want.jump = false;
    if eye.selfie { p.want.go = Vec2::ZERO; p.want.face = Some(eye.yaw); p.want.look_at = Some(p.body.place + (Vec3::new(eye.yaw.sin(), 0.0, eye.yaw.cos()) * 3.0).as_dvec3() + bevy::math::DVec3::Y * 1.65); } else { p.want.face = Some(eye.yaw); }
}
/// The player is in their own photo and in no other
fn seen(eye: Res<Camera>, me: Option<Res<Me>>, mut people: Query<&mut Visibility, (With<Person>, Without<Mark>, Without<Part>)>) {
    if !eye.on { return; }
    if let Some(mut v) = me.and_then(|m| people.get_mut(m.hero).ok()) { v.set_if_neq(if eye.selfie { Visibility::Inherited } else { Visibility::Hidden }); }
}

fn glass(time: Res<Time<Real>>, mut eye: ResMut<Camera>, mut all: Query<(&Glass, &mut Node, Option<&mut Text>, Option<&mut BorderColor>)>, mut was: Local<bool>) {
    if !eye.on && !*was { return; }
    *was = eye.on;
    let dt = time.delta_secs().min(0.1);
    eye.flash = (eye.flash - dt * 3.0).max(0.0);
    if let Some((_, t)) = &mut eye.saved { *t -= dt; if *t < 0.0 { eye.saved = None; } }
    for (g, mut node, text, edge) in &mut all {
        let on = match g { Glass::Root => eye.on, Glass::Saved => eye.saved.is_some(), Glass::Edge => eye.flash > 0.0, _ => true };
        let d = if on { Display::Flex } else { Display::None };
        if node.display != d { node.display = d; }
        let words = match g { Glass::Zoom => Some(format!("{:.1}x", eye.zoom).replace('.', ",")), Glass::Saved => eye.saved.as_ref().map(|s| s.0.clone()), _ => None };
        if let (Some(w), Some(mut t)) = (words, text) && t.0 != w { t.0 = w; }
        if *g == Glass::Edge && on && let Some(mut e) = edge { *e = BorderColor::all(Color::WHITE.with_alpha(eye.flash)); }
    }
}

// ---------- the photo

fn shoot(mut commands: Commands, time: Res<Time<Real>>, mut eye: ResMut<Camera>, screen: Res<Screen>, materials: Res<Assets<ScreenMaterial>>, size: Res<Size>, mut chimes: ResMut<Chimes>) {
    if let Some((e, t)) = &mut eye.waiting { *t += time.delta_secs(); if *t > 5.0 { warn!("the graphics card gave no photo"); commands.entity(*e).try_despawn(); eye.waiting = None; } }
    if !std::mem::take(&mut eye.take) || !eye.on { return; }
    let Some(m) = materials.get(&screen.material) else { return };
    let size = size.size;
    let e = commands.spawn(ReadbackOnce::texture(m.picture.clone())).observe(move |on: On<ReadbackComplete>, mut commands: Commands, mut eye: ResMut<Camera>, mut album: ResMut<Album>, save: Res<Save>| {
        let e = on.entity;
        commands.entity(e).try_despawn();
        if eye.waiting.is_none_or(|w| w.0 != e) { return; }
        eye.waiting = None;
        let (data, n) = (on.data.clone(), save.phone.photos + 1 + album.saving.len() as u32);
        album.saving.push(AsyncComputeTaskPool::get().spawn(async move { develop(data, size, n) }));
    }).id();
    eye.waiting = Some((e, 0.0));
    eye.flash = 1.0;
    chimes.0.push(Tune::Shutter);
}

/// The graphics card fills every row up to a multiple of 256 bytes, and what it wrote as opacity means nothing
fn rows(data: &[u8], size: UVec2) -> Option<Vec<u8>> {
    let (w, h) = (size.x as usize * 4, size.y as usize);
    let full = if data.len() == w * h { w } else { w.next_multiple_of(256) };
    if data.len() < full * (h - 1) + w { return None; }
    let mut out: Vec<u8> = data.chunks(full).take(h).flat_map(|r| &r[..w]).copied().collect();
    for a in out.iter_mut().skip(3).step_by(4) { *a = 255; }
    Some(out)
}
fn small(i: &image::RgbaImage, name: String) -> Print {
    let wide = i.width() as f32 / i.height() as f32;
    let t = image::imageops::thumbnail(i, 488, ((488.0 / wide).round() as u32).max(1));
    Print { name, wide, size: UVec2::new(t.width(), t.height()), data: t.into_raw() }
}
fn develop(data: Vec<u8>, size: UVec2, n: u32) -> Result<Print, String> {
    let picture = image::RgbaImage::from_raw(size.x, size.y, rows(&data, size).ok_or("too few bytes")?).ok_or("a wrong size")?;
    let dir = folder().ok_or("no folder")?;
    let file = (n..).map(|n| dir.join(format!("Toshkent {n:04}.png"))).find(|f| !f.exists()).ok_or("no name")?;
    image::DynamicImage::ImageRgba8(picture.clone()).to_rgb8().save_with_format(&file, image::ImageFormat::Png).map_err(|e| { let _ = std::fs::remove_file(&file); e.to_string() })?;
    Ok(small(&picture, file.file_stem().unwrap_or_default().to_string_lossy().into()))
}
fn latest() -> Vec<Print> {
    let mut l: Vec<(std::time::SystemTime, PathBuf)> = folder().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect();
    l.sort_by(|a, b| b.cmp(a));
    l.into_iter().take(MOST).filter_map(|(_, p)| Some(small(&image::open(&p).ok()?.to_rgba8(), p.file_stem()?.to_string_lossy().into()))).collect()
}

/// «Tashkent Stories» in the player's own folder for pictures, wherever they have put it
fn folder() -> Option<PathBuf> {
    let dir = pictures().map(|p| p.join("Tashkent Stories")).filter(|d| std::fs::create_dir_all(d).is_ok()).or_else(|| crate::ui::folder().map(|f| f.join("suratlar")))?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}
#[cfg(not(windows))]
fn pictures() -> Option<PathBuf> { std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Pictures")) }
#[cfg(windows)]
fn pictures() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[link(name = "shell32")]
    unsafe extern "system" { fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut core::ffi::c_void, path: *mut *mut u16) -> i32; }
    #[link(name = "ole32")]
    unsafe extern "system" { fn CoTaskMemFree(p: *mut core::ffi::c_void); }
    const PICTURES: Guid = Guid(0x33E2_8130, 0x4E1E, 0x4676, [0x83, 0x5A, 0x98, 0x39, 0x5C, 0x3B, 0xC3, 0xBB]);
    let mut p: *mut u16 = std::ptr::null_mut();
    // SAFETY: Windows writes a string that ends with 0 and that we give back; when it fails the pointer is null or may be freed all the same
    let path = unsafe {
        let ok = SHGetKnownFolderPath(&PICTURES, 0, std::ptr::null_mut(), &mut p) >= 0 && !p.is_null();
        let path = ok.then(|| { let n = (0..).take_while(|i| *p.add(*i) != 0).count(); PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n))) });
        CoTaskMemFree(p.cast());
        path
    };
    path.or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Pictures")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_lose_their_filling() {
        let size = UVec2::new(3, 2);
        let mut data = vec![9u8; 256 + 12];
        for i in 0..12 { data[i] = i as u8; data[256 + i] = 100 + i as u8; }
        let r = rows(&data, size).unwrap();
        assert_eq!((r.len(), r[0], r[3], r[12], r[23]), (24, 0, 255, 100, 255));
        assert!(rows(&data[..200], size).is_none());
        assert_eq!(rows(&[1; 64 * 4 * 2], UVec2::new(64, 2)).unwrap().len(), 512);
    }
    #[test]
    fn nearer_is_narrower() { assert!((field(false, 1.0) - 54.0).abs() < 0.01 && field(false, 8.0) < 8.0 && (field(true, 1.0) - 60.0).abs() < 0.01); }
}
