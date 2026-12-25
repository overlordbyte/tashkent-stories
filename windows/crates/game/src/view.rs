//! The camera, the picture it draws into, and the choice of a size that the graphics card can keep up with.
//! The city is drawn into a picture of its own size and shown on the window; the text above it always has full sharpness.

use crate::car::{KINDS, Mine, Paused, Ride};
use crate::people::{People, Person, body::Mode as Body, hero::Me, motion::bone::{CLAVICLE, FOREARM, HEAD, HIPS, SPINE, UPPER_ARM, side}};
use crate::city::{Eye, Loading, Town};
use crate::look::{self, Level, Quality, SkyLight};
use crate::ui::{Mode, Settings};
use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass};
use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel};
use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::asset::embedded_asset;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;
use shared::metro::Place;
use shared::physics::World as _;
use std::f32::consts::{PI, TAU};

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct ScreenMaterial {
    #[uniform(0)]
    sharp: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}
impl UiMaterial for ScreenMaterial {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/screen.wesl".into() }
}

/// How large the picture is drawn, as a share of the window
#[derive(Resource)]
pub struct Pace { pub scale: f32, sum: f32, n: u32, calm: f32, hold: f32, before: Option<f32>, /// the size before a larger one was tried, and how long to wait before the next try
    tried: Option<f32>, wait: f32, pub size: UVec2 }
impl Default for Pace { fn default() -> Self { Pace { scale: 0.8, sum: 0.0, n: 0, calm: 0.0, hold: 0.0, before: None, tried: None, wait: 6.0, size: UVec2::ONE } } }

#[derive(Resource)]
pub struct Screen { pub material: Handle<ScreenMaterial> }

#[derive(Resource)]
pub struct Chase { yaw: f32, pitch: f32, still: f32, reach: f32, surge: f32, was: f32, pub kind: u8, /// in a vehicle: from behind, from further behind, on the bonnet, through the driver's eyes
    pub drive: u8, head: Option<f32>, wide: f32, height: Option<f32>, bump: f32, focus: Vec3, in_car: bool, glide: f32, from: (Vec3, Quat), /// looks from this side only, for trying the game out
    pub fixed: Option<[f32; 2]>, /// stands at the first three numbers and looks at the last three
    pub post: Vec<[f32; 6]>, /// looks over a weapon at the shoulder, 0 to 1
    pub zoom: f32, /// through a scope of this magnification
    pub lens: Option<f32>, /// how many degrees narrower the picture gets with it
    pub deep: f32, /// set from outside for a talk; afterwards the camera glides back
    pub scene: Option<Transform>, /// goes round the player from this side, as during an arrest
    pub orbit: Option<f32>, /// degrees that the picture of a scene is high, 44 if not said
    pub field: Option<f32> }
impl Default for Chase { fn default() -> Self { Chase { yaw: 0.0, pitch: 0.15, still: 9.0, reach: 5.0, surge: 0.0, was: 0.0, kind: 0, drive: 0, head: None, wide: 0.0, height: None, bump: 0.0, focus: Vec3::ZERO, in_car: false, glide: 0.0, from: (Vec3::ZERO, Quat::IDENTITY), fixed: None, post: Vec::new(), zoom: 0.0, lens: None, deep: 14.0, scene: None, orbit: None, field: None } } }
impl Chase { pub fn behind(&mut self, heading: f32) { *self = Chase { yaw: heading, kind: self.kind, drive: self.drive, fixed: self.fixed, post: std::mem::take(&mut self.post), ..default() }; } }

/// Measures the speed of this computer: every quality level, at the size of the window and at 4K
#[derive(Resource, Default)]
pub struct Bench { pub on: bool, pub quit: bool, step: usize, t: f32, times: Vec<f32>, rows: Vec<(Level, UVec2, f32, f32)>, pub report: Option<String> }
const SPOTS: [[f32; 3]; 3] = [[0.0, 90.0, 0.4], [-900.0, -500.0, 2.0], [700.0, 900.0, -1.2]];
const WARM: f32 = 1.2;
const MEASURE: f32 = 1.8;

/// The picture and its material are there
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct ViewSetup;

/// The camera stands where it will be for this picture
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Chased;

pub struct ViewPlugin;
impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "screen.wesl");
        app.add_plugins(UiMaterialPlugin::<ScreenMaterial>::default()).init_resource::<Pace>().init_resource::<Chase>().init_resource::<Bench>()
            .add_systems(crate::boot::Curtain, |mut commands: Commands| { commands.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera)); })
            .add_systems(PostStartup, setup.in_set(ViewSetup))
            .add_systems(Update, (pace, resize, (chase, stroll, bench).chain().in_set(Chased).after(People::Move), hide.after(Chased)).chain())
            .add_systems(Update, (headless.after(People::After), crate::garage::see_through).after(Chased));
    }
}

fn picture(size: UVec2) -> Image {
    let mut i = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8Unorm, Some(TextureFormat::Rgba8UnormSrgb));
    i.texture_descriptor.usage |= TextureUsages::COPY_SRC; // the telephone takes photos of it
    i
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<ScreenMaterial>>, light: Res<SkyLight>, quality: Res<Quality>, day: Res<crate::day::Day>) {
    let image = images.add(picture(UVec2::new(1280, 720)));
    let material = materials.add(ScreenMaterial { sharp: Vec4::ZERO, picture: image.clone() });
    commands.spawn((
        Camera3d::default(), bevy::camera::ShadowLodOrigin, Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() }, RenderTarget::Image(image.into()),
        Projection::Perspective(PerspectiveProjection { fov: 58f32.to_radians(), near: 0.12, far: 9000.0, ..default() }),
        Tonemapping::AcesFitted, DebandDither::Enabled, look::exposure(1.0), light.0.clone(), look::fog(quality.0.values().view, &day.light), Msaa::Off,
        Transform::from_xyz(0.0, 40.0, 60.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, MaterialNode(material.clone()), GlobalZIndex(-10)));
    commands.insert_resource(Screen { material });
}

/// Draws smaller when pictures take too long, larger again when there is time to spare
fn pace(time: Res<Time<Real>>, settings: Res<Settings>, bench: Res<Bench>, loading: Res<Loading>, window: Query<&Window, With<PrimaryWindow>>, mut p: ResMut<Pace>) {
    if settings.scale > 0 { p.scale = settings.scale as f32 / 100.0; return; }
    if bench.on || !loading.done() || window.single().is_ok_and(|w| !w.focused) { (p.sum, p.n) = (0.0, 0); return; }
    let dt = time.delta_secs();
    if dt > 0.25 { return; } // the window was moved or the computer slept
    p.sum += dt; p.n += 1; p.hold -= dt;
    if p.sum < 0.7 { return; }
    let mean = p.sum / p.n as f32;
    (p.sum, p.n) = (0.0, 0);
    p.step(mean);
}
impl Pace {
  /// `mean`: seconds a picture took on average over the last 0.7 s
  fn step(&mut self, mean: f32) {
    let p = self;
    if let Some(was) = p.before.take() && mean > was * 0.96 { p.scale = (p.scale + 0.1).min(1.0); p.hold = 25.0; return; } // a smaller picture did not help: something else is slow
    const LEAST: f32 = 0.6; // smaller than this is no longer sharp: then the quality level is too high for this card
    const GOAL: f32 = 1.0 / 62.0;
    if let Some(was) = p.tried.take() {
        if mean > GOAL * 1.06 { (p.scale, p.calm, p.wait) = (was, 0.0, (p.wait * 2.0).min(120.0)); return; }
        p.wait = 6.0;
    }
    if mean > GOAL * 1.12 && p.scale > LEAST && p.hold <= 0.0 {
        p.before = Some(mean);
        p.scale = ((p.scale * (GOAL / mean).sqrt().max(0.75)) * 20.0).floor() / 20.0;
        p.scale = p.scale.max(LEAST);
        p.calm = 0.0;
    } else if mean < GOAL * 0.8 && p.scale < 1.0 {
        p.calm += 0.7;
        if p.calm > 2.5 { p.scale = (p.scale + 0.05).min(1.0); p.calm = 0.0; }
    } else if mean < GOAL * 1.06 && p.scale < 1.0 {
        // the screen sets the pace and hides how much time is left: a little larger is tried, and taken back when it was too much
        p.calm += 0.7;
        if p.calm > p.wait { p.tried = Some(p.scale); p.scale = (p.scale + 0.05).min(1.0); p.calm = 0.0; }
    } else { p.calm = 0.0; }
  }
}

fn resize(mut commands: Commands, window: Query<&Window, With<PrimaryWindow>>, mut p: ResMut<Pace>, bench: Res<Bench>, quality: Res<Quality>, screen: Res<Screen>, mut materials: ResMut<Assets<ScreenMaterial>>,
    mut images: ResMut<Assets<Image>>, mut camera: Query<(Entity, &mut RenderTarget), With<Camera3d>>, mut smooth: Local<Option<Level>>) {
    let (Ok(w), Ok((e, mut target))) = (window.single(), camera.single_mut()) else { return };
    let full = UVec2::new(w.physical_width(), w.physical_height());
    if full.x < 8 || full.y < 8 { return; }
    if *smooth != Some(quality.0) {
        *smooth = Some(quality.0);
        commands.entity(e).insert(Smaa { preset: [SmaaPreset::Low, SmaaPreset::High, SmaaPreset::High, SmaaPreset::Ultra][quality.0 as usize] });
        // soft shade in corners, under trees and cars; it needs the picture's depth first, which costs a little
        let shade = |quality_level, radius| ScreenSpaceAmbientOcclusion { quality_level, radius, constant_object_thickness: 0.35 };
        match quality.0 {
            Level::Low => { commands.entity(e).remove::<(ScreenSpaceAmbientOcclusion, DepthPrepass, NormalPrepass)>(); }
            // leaves and houses cover each other three to five times over: with the depth first, each place is coloured once
            Level::Medium => { commands.entity(e).remove::<(ScreenSpaceAmbientOcclusion, NormalPrepass)>().insert(DepthPrepass); }
            Level::High => { commands.entity(e).insert(shade(ScreenSpaceAmbientOcclusionQualityLevel::Medium, 1.6)); }
            Level::Ultra => { commands.entity(e).insert(shade(ScreenSpaceAmbientOcclusionQualityLevel::High, 1.8)); }
        }
    }
    let want = bench.size(full).unwrap_or_else(|| ((full.as_vec2() * p.scale.min(crate::memory::picture()) / 2.0).round() * 2.0).as_uvec2().max(UVec2::splat(16)));
    if want == p.size { return; }
    p.size = want;
    let image = images.add(picture(want));
    if let Some(mut m) = materials.get_mut(&screen.material) { m.picture = image.clone(); m.sharp.x = if want.x < full.x { 0.5 } else { 0.12 }; }
    *target = RenderTarget::Image(image.into());
}

fn turn_to(a: f32, b: f32) -> f32 { (b - a + PI).rem_euclid(TAU) - PI }

fn smooth(k: f32) -> f32 { k * k * (3.0 - 2.0 * k) }

/// Behind the car or over the shoulder, as in the browser game: swings round slowly, gives way to walls, widens with speed
fn chase(time: Res<Time>, clock: Res<Time<Real>>, me: Option<Res<Me>>, mode: Res<State<Mode>>, bench: Res<Bench>, (paused, chart, set, cover): (Res<Paused>, Res<crate::metro::Chart>, Res<Settings>, Res<crate::ui::Cover>), town: Res<Town>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<AccumulatedMouseMotion>, pads: Query<&Gamepad>, people: Query<&Person>, cars: Query<(&Ride, Option<&Mine>)>,
    mut c: ResMut<Chase>, mut camera: Query<(&mut Transform, &mut Projection), With<Camera3d>>, mut eye: ResMut<Eye>) {
    let (Some(me), Ok((mut t, mut lens)), Mode::Playing, false) = (me, camera.single_mut(), mode.get(), bench.on) else { return };
    let Ok(person) = people.get(me.hero) else { return };
    let dt = time.delta_secs().min(0.1);
    if let Some(s) = c.scene { *t = s; eye.0 = s.translation; if let Projection::Perspective(l) = &mut *lens { l.fov = f32::to_radians(c.field.unwrap_or(44.0)); } (c.glide, c.from) = (1.0, (s.translation, s.rotation)); return; }
    if !paused.0 && (keys.any_just_pressed([KeyCode::KeyV, KeyCode::KeyC]) || pads.iter().any(|g| g.just_pressed(GamepadButton::Select))) {
        if c.in_car { (c.drive, c.glide, c.from, c.still, c.pitch) = ((c.drive + 1) % 4, 0.0, (t.translation, t.rotation), 9.0, 0.1); } else { c.kind = (c.kind + 1) % 3; }
    }
    let (aim, over) = (set.aim as f32 / 100.0, if set.invert { -1.0 } else { 1.0 });
    let mut look = if paused.0 || chart.open || cover.0 { Vec2::ZERO } else { mouse.delta * 0.0025 * (set.mouse as f32 / 100.0) * if c.zoom > 0.5 { 0.0014 / 0.0024 * aim } else { 1.0 } / c.lens.map_or(1.0, |l| l.powf(0.8)) };
    if !cover.0 { for g in &pads { let s = g.right_stick(); if s.length() > 0.12 { look += Vec2::new(s.x, -s.y) * dt * 2.4 * (set.pad as f32 / 100.0) * if c.zoom > 0.5 { 0.45 * aim } else { 1.0 } / c.lens.map_or(1.0, |l| l.powf(0.8)); } } }
    if look.length() > 0.0005 { c.still = 0.0; } else { c.still += dt; }
    c.yaw -= look.x;
    c.pitch = (c.pitch + look.y * over).clamp(-0.6, 1.2);
    // the change from one to the other is a short glide, not a cut
    let car = me.rides.and_then(|e| cars.get(e).ok()).filter(|_| person.body.mode != Body::Exit);
    if c.in_car != car.is_some() { (c.in_car, c.glide, c.from, c.height, c.reach) = (car.is_some(), if c.drive > 1 { 0.0 } else { 1.0 }, (t.translation, t.rotation), None, 2.0f32.max(c.reach.min(5.0))); } // from the seat it cuts: a glide would go through the driver's head
    let base = set.fov.clamp(50, 75) as f32;
    // a wide screen sees far to the sides already: there speed widens the view less, and never past 110 degrees from side to side
    let aspect = if let Projection::Perspective(l) = &*lens { l.aspect_ratio.max(1.0) } else { 1.0 };
    let most = ((55f32.to_radians().tan() / aspect).atan() * 2.0).to_degrees();
    let fov;
    let at = if let Some((ride, mine)) = car { fov = base + (c.wide * (16.0 / 9.0 / aspect).min(1.0)).min((most - base).max(3.0)); let seat = ride.people.iter().position(|p| *p == Some(me.hero)).unwrap_or(0); c.behind_car(dt, time.elapsed_secs(), ride, seat, mine, &town) } else { fov = c.lens.map_or(base - c.deep * smooth(c.zoom), |l| (((base / 2.0).to_radians().tan() / l).atan() * 2.0).to_degrees()); c.wide *= (-dt * 3.0).exp(); c.head = None; c.on_foot(dt, person, &town) };
    let near = if c.inside() { 0.05 } else { 0.12 };
    if let Projection::Perspective(l) = &mut *lens { l.fov = f32::to_radians(fov); l.near = near; }
    c.glide = (c.glide - dt / 0.7).max(0.0);
    let g = c.glide * c.glide * (3.0 - 2.0 * c.glide);
    *t = if g > 0.0 { Transform::from_translation(at.translation.lerp(c.from.0, g)).with_rotation(at.rotation.slerp(c.from.1, g)) } else { at };
    if let Some(a) = c.orbit {
        let p = person.body.chest().as_vec3().with_y(person.body.place.y as f32);
        let way = Vec3::new(a.sin(), 0.0, a.cos());
        let r = (4..14).map(|k| k as f32 * 0.5).find(|k| { let q = p + way * *k; town.city.collide(q.x as f64, q.z as f64, 0.4, p.y as f64 + 1.5).is_some() }).map_or(6.5, |k| k - 0.5);
        *t = Transform::from_translation(p + way * r + Vec3::Y * 2.6).looking_at(p + Vec3::Y, Vec3::Y);
    }
    if let Some([x, y, z, a, b, d]) = c.post.get((clock.elapsed_secs() / 6.0) as usize % c.post.len().max(1)).copied() { *t = Transform::from_xyz(x, y, z).looking_at(Vec3::new(a, b, d), Vec3::Y); }
    eye.0 = t.translation;
}

/// In a narrow place the camera may end up inside the player or somebody next to them, who is not drawn then
fn hide(c: Res<Chase>, me: Option<Res<Me>>, bench: Res<Bench>, eye: Res<Eye>, mut people: Query<(Entity, &Person, &mut Visibility)>) {
    let Some(me) = me else { return };
    let on = !c.in_car && !bench.on && c.post.is_empty();
    for (e, p, mut v) in &mut people {
        let d = eye.0 - p.body.place.as_vec3();
        let inside = d.xz().length() < 0.36 && d.y > -0.2 && d.y < 2.0 || e == me.hero && (c.reach < 0.55 || c.lens.is_some());
        v.set_if_neq(if on && inside { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Whoever looks through their own eyes does not see their own head; hands on the wheel stay
fn headless(c: Res<Chase>, me: Option<Res<Me>>, people: Query<&Person>, rides: Query<&Ride>, mut joints: Query<&mut GlobalTransform, Without<Person>>) {
    if !c.inside() { return; }
    let Some(p) = me.and_then(|m| people.get(m.hero).ok()) else { return };
    if p.body.seat.and_then(|s| rides.get(s.car).ok()).is_some_and(|r| r.cabin.bike.is_some()) {
        // bent over the tank the eyes are where the chest is: only the legs, the forearms and the hands are left, the rest shrinks to points at the hips and elbows
        let at = |k: usize, joints: &Query<&mut GlobalTransform, Without<Person>>| p.joints.get(k).and_then(|e| joints.get(*e).ok()).map(|t| t.translation());
        let (hips, elbows) = (at(HIPS, &joints), [0, 1].map(|s| at(side(FOREARM, s), &joints)));
        for (k, to) in (SPINE..=HEAD).map(|k| (k, hips)).chain([0, 1].into_iter().flat_map(|s| [CLAVICLE, UPPER_ARM].map(|k| (side(k, s), elbows[s])))) {
            if let Some(to) = to && let Some(mut j) = p.joints.get(k).and_then(|e| joints.get_mut(*e).ok()) { *j = GlobalTransform::from(Transform { scale: Vec3::splat(1e-4), ..Transform::from_translation(to) }); }
        }
        return;
    }
    if let Some(mut j) = p.joints.get(HEAD).and_then(|e| joints.get_mut(*e).ok()) { let t = j.compute_transform(); *j = GlobalTransform::from(Transform { scale: Vec3::splat(1e-4), ..t }); }
}

impl Chase {
    /// Sees through the eyes of whoever sits in the vehicle
    pub fn inside(&self) -> bool { self.in_car && self.drive == 3 && self.scene.is_none() && self.post.is_empty() && self.glide < 0.35 }
    pub fn yaw(&self) -> f32 { self.yaw }
    /// A shot throws the view up and a little aside
    pub fn nudge(&mut self, yaw: f32, pitch: f32) { self.yaw += yaw; self.pitch += pitch; }
    /// Does not swing round by itself for a while
    pub fn hold_still(&mut self) { self.still = 0.0; }
    pub fn look(&mut self, yaw: f32, pitch: f32) { (self.yaw, self.pitch, self.still) = (yaw, pitch, 0.0); }
    pub fn forward(&self) -> Vec3 { let (s, k) = self.pitch.sin_cos(); Vec3::new(self.yaw.sin() * k, -s, self.yaw.cos() * k) }
    /// The ground under the player moved along with them, a train for example
    pub fn carried(&mut self, by: Vec3, turn: f32) { self.yaw += turn; self.focus += by; self.from.0 += by; }

    /// How far back there is room, at most `want`
    fn room(&mut self, town: &Town, focus: Vec3, forward: Vec3, want: f32, r: f64, ground: f32, k: f32) {
        let mut free = want;
        let mut d = if want > 4.0 { 1.4 } else { 0.4 };
        while d < want {
            let q = focus - forward * d;
            let up = q.y - ground;
            if up < 2.5 && town.city.collide(q.x as f64, q.z as f64, r, ground.max(0.0) as f64).is_some() || want < 9.0 && !self.in_car && town.city.trunk(q.x as f64, q.z as f64, 0.12, up as f64) { free = (d - 0.1).max(0.3); break; }
            d += 0.25;
        }
        self.reach = if free < self.reach { free } else { self.reach + (free - self.reach) * k };
    }

    fn on_foot(&mut self, dt: f32, person: &Person, town: &Town) -> Transform {
        let c = self;
        let b = &person.body;
        let ease = |k: f32| 1.0 - (-dt * k).exp();
        let falling = matches!(b.mode, Body::Fall | Body::Rise) || !b.alive;
        let p = b.place.as_vec3();
        let metro = &town.metro;
        let below = metro.place(b.place.x, b.place.y, b.place.z);
        let k = smooth(c.zoom);
        let to = if falling { b.chest().as_vec3() + Vec3::Y * 0.5 } else { p + Vec3::Y * if b.pinned { 1.18 } else if b.swims() { 2.05 } else { 1.46 } };
        let focus = if c.focus.distance(to) > 3.0 || c.glide > 0.99 { to } else { c.focus.lerp(to, ease(if falling { 6.0 } else { 14.0 })) };
        // up and down slower than along, so that kerbs and stairs do not shake the picture
        let focus = if falling { focus } else if b.mode == Body::Glide { to } else { Vec3::new(to.x, focus.y, to.z) };
        c.focus = focus;
        if let Some([yaw, pitch]) = c.fixed { (c.yaw, c.pitch) = (b.heading + yaw, pitch); }
        else if c.still > 2.5 && b.speed > 1.0 { let d = turn_to(c.yaw, b.heading); if d.abs() < 2.4 { c.yaw += d * ease(0.9); } }
        let want = [3.8, 6.8, 2.3][c.kind as usize] + (b.speed - 4.0).max(0.0) * 0.12;
        let want = want + (1.45 - want) * k + if b.mode == Body::Glide { 1.5 + 3.5 * b.swim.chute } else { 0.0 };
        let forward = c.forward();
        let right = Vec3::new(-c.yaw.cos(), 0.0, c.yaw.sin());
        let side = if c.kind == 1 { 0.0 } else { 0.4 };
        let side = right * (side + (0.52 - side) * k) + Vec3::Y * 0.13 * k;
        if c.lens.is_some() { return Transform::from_translation(p + Vec3::Y * (1.62 + focus.y - p.y - 1.46) + Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos()) * 0.12).looking_to(forward, Vec3::Y); }
        if let Some(place) = below { return c.in_room(&|p: Vec3| metro.room(place, p.x as f64, p.y as f64, p.z as f64), matches!(place, Place::Car(..)), focus, side, forward, want, ease(5.0)); }
        if town.vault.has(b.place.x, b.place.z, b.place.y) { return c.in_room(&|p: Vec3| town.vault.room(p.x as f64, p.y as f64, p.z as f64), false, focus, side, forward, want, ease(5.0)); }
        let focus = focus + side;
        c.room(town, focus, forward, want, 0.25, p.y, ease(5.0));
        let mut at = focus - forward * c.reach;
        at.y = at.y.max(town.ground().height_at(at.x as f64, at.z as f64, at.y as f64).max(town.city.top_at(at.x as f64, at.z as f64, at.y as f64).min(0.0)) as f32 + 0.3);
        c.bump = 0.0;
        c.was = 0.0;
        Transform::from_translation(at).looking_to(forward, Vec3::Y)
    }

    /// Below the ground there is little room: the camera stays between the walls, whichever way the player looks
    fn in_room(&mut self, free: &dyn Fn(Vec3) -> bool, car: bool, focus: Vec3, side: Vec3, forward: Vec3, want: f32, k: f32) -> Transform {
        // over the shoulder only as far as there is a wall; before the back of a bench no further out than the head
        let side = side * if car { 0.45 } else { 1.0 };
        let over = (0..=8).map(|i| i as f32 / 8.0).take_while(|u| free(focus + side * *u)).last().unwrap_or(0.0);
        let focus = focus + side * over;
        let want = if car { want.min(2.7) } else { want };
        let way = |d: f32| focus - forward * d;
        let mut far = 0.0;
        while far < want && free(way(far + 0.1)) { far += 0.1; }
        let mut far = far.clamp(0.0, want);
        if far < want { far = (far - 0.05).max(0.0); }
        self.reach = if far < self.reach { far } else { self.reach + (far - self.reach) * k };
        (self.bump, self.was) = (0.0, 0.0);
        Transform::from_translation(way(self.reach)).looking_to(forward, Vec3::Y)
    }

    fn behind_car(&mut self, dt: f32, clock: f32, ride: &Ride, seat: usize, mine: Option<&Mine>, town: &Town) -> Transform {
        let c = self;
        let v = &ride.vehicle;
        let p = v.place.as_vec3() + v.mid * Vec3::new(v.heading.sin(), 0.0, v.heading.cos());
        let (heading, speed) = (v.heading, v.speed.dot(ride.turn * Vec3::Z));
        let ease = |k: f32| 1.0 - (-dt * k).exp();
        let near = c.drive >= 2;
        // on the vehicle itself the view turns with it, so that nothing of it swims about in the picture
        if near && let Some(was) = c.head { c.yaw += turn_to(was, heading); }
        c.head = Some(heading);
        c.pitch = if near { c.pitch.clamp(-0.5, 0.75) } else { c.pitch.max(-0.15) };
        if let Some([yaw, pitch]) = c.fixed { (c.yaw, c.pitch) = (heading + yaw, pitch); } else if c.still > 1.3 {
            let mut to = heading;
            if speed > 6.0 && !near { to += turn_to(heading, v.speed.x.atan2(v.speed.z)) * 0.45; }
            let k = if near { 5.0 } else { 1.7 + speed.abs().min(30.0) * 0.15 };
            let yaw = c.yaw;
            c.yaw += turn_to(yaw, to) * ease(k);
            c.pitch += ([0.15, 0.15, 0.06, 0.1][c.drive as usize] - c.pitch) * ease(if near { 5.0 } else { 2.0 });
        }
        let push = if dt > 0.0 { ((speed - c.was) / dt).clamp(-9.0, 9.0) } else { 0.0 };
        c.was = speed;
        c.surge += (push * 0.045 - c.surge) * ease(3.0); // falls back when the car pulls away
        for v in mine.iter().flat_map(|m| &m.crash) { c.bump = c.bump.max((v / 12.0).min(0.5)); }
        c.bump *= (-dt * 7.0).exp();
        let shake = Vec3::new((clock * 71.0).sin(), (clock * 93.0).sin(), 0.0) * c.bump * 0.25;
        let forward = c.forward();
        let wide = (speed.abs() - 6.0).max(0.0) * 0.42;
        c.wide += (wide.min(15.0) * if near { 0.5 } else { 1.0 } - c.wide) * ease(2.6);
        if near {
            c.height = None;
            let kind = &KINDS[ride.kind as usize];
            let of = |a: [f64; 3]| Vec3::from_array(a.map(|v| v as f32));
            // the head turns as far as a neck allows; the vehicle's own pitch and roll carry the view along
            let side = turn_to(heading, c.yaw).clamp(-2.2, 2.2);
            c.yaw = heading + side;
            let look = Quat::from_rotation_y(side) * Quat::from_rotation_x(c.pitch + if kind.cabin.bike.is_some() && c.drive == 3 { 0.2 } else { 0.0 }) * Vec3::Z; // a rider sees their own hands
            let at = if c.drive == 2 { of(kind.entry.hood) } else {
                let own = kind.cabin.seats.get(seat).copied().unwrap_or(kind.cabin.seats[0]) - kind.cabin.seats[0];
                // whoever looks back leans to the middle, past the headrest
                of(kind.entry.eye) + own + Vec3::new(-(kind.entry.eye[0] as f32 + own.x).signum() * 0.12 * ((side.abs() - 1.3) / 0.9).clamp(0.0, 1.0), 0.0, 0.0)
            };
            // over the handlebar of a motorcycle the head stays more upright than the machine
            let bike = kind.cabin.bike.is_some();
            let turn = if bike { ride.turn.slerp(Quat::from_rotation_y(heading), 0.5) } else { ride.turn };
            let at = at + if bike && c.drive == 3 { Vec3::new(0.0, -0.04, 0.13) } else { Vec3::ZERO };
            return Transform::from_translation(v.place.as_vec3() + ride.turn * at + shake * 0.15).looking_to(turn * look, turn * Vec3::Y);
        }
        let y = match c.height { Some(h) if (h - p.y).abs() < 2.5 => h + (p.y - h) * ease(9.0), _ => p.y };
        c.height = Some(y);
        let focus = Vec3::new(p.x, y + (v.size.z * 0.78).max(1.05), p.z);
        let forward = if c.drive == 1 { Quat::from_axis_angle(forward.cross(Vec3::Y).normalize_or(Vec3::X), -0.14) * forward } else { forward };
        let want = (v.size.y * if c.drive == 1 { 2.3 } else { 1.22 } + 0.6).max(4.1) + c.surge + speed.abs() * 0.012;
        c.room(town, focus, forward, want, 0.4, p.y, ease(4.0));
        let mut at = focus - forward * c.reach;
        at.y = at.y.max(town.city.top_at(at.x as f64, at.z as f64, at.y as f64) as f32 + 0.35);
        Transform::from_translation(at + shake).looking_at(focus + shake, Vec3::Y)
    }
}

/// Slow walk around the square behind the menu
fn stroll(time: Res<Time>, mode: Res<State<Mode>>, bench: Res<Bench>, mut camera: Query<&mut Transform, With<Camera3d>>, mut eye: ResMut<Eye>) {
    if *mode.get() == Mode::Playing || bench.on { return; }
    let Ok(mut t) = camera.single_mut() else { return };
    let a = time.elapsed_secs() * 0.03 + 0.6;
    let at = Vec3::new(a.sin() * 210.0, 46.0, a.cos() * 210.0);
    *t = Transform::from_translation(at).looking_at(Vec3::new(0.0, 12.0, 0.0), Vec3::Y);
    eye.0 = at;
}

impl Bench {
    /// Every quality level at the window's size, then at 4K, at each of the places
    fn plan(&self) -> Option<(Level, bool, usize)> {
        let i = self.step;
        let n = SPOTS.len();
        (i < 8 * n).then(|| (Level::ALL[i / (2 * n)], (i / n) % 2 == 1, i % n))
    }
    fn size(&self, full: UVec2) -> Option<UVec2> { if !self.on { return None; } self.plan().map(|(_, uhd, _)| if uhd { UVec2::new(3840, 2160) } else { full }) }
    pub fn progress(&self) -> f32 { self.step as f32 / (8 * SPOTS.len()) as f32 }
    pub fn begin(&mut self) { *self = Bench { on: true, quit: self.quit, ..default() }; }
}

fn bench(time: Res<Time<Real>>, mut b: ResMut<Bench>, mut quality: ResMut<Quality>, mut settings: ResMut<Settings>, pace: Res<Pace>, loading: Res<Loading>, info: Option<Res<RenderAdapterInfo>>,
    mut camera: Query<(&mut Transform, &mut Projection), With<Camera3d>>, mut eye: ResMut<Eye>, mut exit: MessageWriter<AppExit>) {
    if !b.on || !loading.done() { return; }
    let Some((level, _, spot)) = b.plan() else {
        // the best level that stays smooth at the size of this window
        let best = b.rows.chunks(2).filter(|r| r[0].2 >= 60.0).map(|r| r[0].0).last();
        let mut text = String::from("sifat        o‘lcham       o‘rtacha  eng past 1%\n");
        for (l, s, mean, low) in &b.rows { text += &format!("{:<11}  {:>4} x {:<4}  {:>5.0} fps  {:>5.0} fps\n", l.name(), s.x, s.y, mean, low); }
        if let Some(i) = info { text = format!("{} ({:?})\n{text}", i.name, i.backend); }
        text += &match best { Some(l) => format!("Tanlandi: {}", l.name()), None => "60 fps ga hech biri yetmadi: \"Past\" va avtomatik o‘lcham tanlandi".into() };
        let pick = best.unwrap_or(Level::Low);
        (quality.0, settings.quality) = (pick, pick);
        settings.save();
        println!("{text}");
        if let Some(dir) = crate::ui::folder() { let _ = std::fs::write(dir.join("tezlik.txt"), &text); }
        b.on = false;
        b.report = Some(text);
        if b.quit { exit.write(AppExit::Success); }
        return;
    };
    if quality.0 != level { quality.0 = level; }
    let dt = time.delta_secs();
    b.t += dt;
    if b.t > WARM { b.times.push(dt); }
    let Ok((mut t, mut lens)) = camera.single_mut() else { return };
    if let Projection::Perspective(l) = &mut *lens { l.fov = 62f32.to_radians(); }
    let [x, z, turn] = SPOTS[spot];
    let a = turn + b.t * 0.5;
    let at = Vec3::new(x + b.t * 12.0 * turn.sin(), 2.2, z + b.t * 12.0 * turn.cos());
    *t = Transform::from_translation(at).looking_to(Vec3::new(a.sin(), 0.0, a.cos()), Vec3::Y);
    eye.0 = at;
    // the first places of a level also wait for its pictures and shaders
    if b.t < if spot == 0 { WARM + MEASURE + 0.8 } else { WARM + MEASURE } { return; }
    b.t = 0.0;
    b.step += 1;
    if spot + 1 < SPOTS.len() { return; }
    let mut times = std::mem::take(&mut b.times);
    times.sort_by(f32::total_cmp);
    let n = times.len().max(1);
    let mean = n as f32 / times.iter().sum::<f32>().max(1e-6);
    let low = 1.0 / times.get(n * 99 / 100).copied().unwrap_or(1.0).max(1e-6);
    b.rows.push((level, pace.size, mean, low));
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A card that is fast enough up to `fits` of the window, behind a screen of 60 pictures a second
    fn play(fits: f32, from: f32, seconds: f32) -> (f32, u32) {
        let mut p = Pace { scale: from, ..default() };
        let (mut t, mut slow) = (0.0, 0);
        while t < seconds { let need = 1.0 / 60.0 * (p.scale / fits).powi(2); let late = need > 1.0 / 60.0; slow += late as u32; p.hold -= 0.7; p.step(if late { need.max(1.0 / 45.0) } else { 1.0 / 60.0 }); t += 0.7; }
        (p.scale, slow)
    }
    #[test]
    fn grows_behind_a_screen_that_waits() {
        assert!(play(1.2, 0.6, 90.0).0 > 0.99);
        let (scale, slow) = play(0.83, 0.6, 600.0);
        assert!((0.78..0.87).contains(&scale), "{scale}");
        assert!(slow < 14, "too many tries: {slow}");
        assert!(play(0.7, 1.0, 60.0).0 < 0.76);
    }
}
