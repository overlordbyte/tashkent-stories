//! The water of the canals and ponds: how it looks, the rings, drops and sounds of whatever moves in it, and cars that end up there.
//! Where it is and how deep: `shared/src/water.rs` (`Town::city.water`); how people swim: `people/swim.rs`.
//!
//! Whoever makes a splash writes it into `Splashes`; nothing else is needed.

use crate::arms::{Hand, fx::Fx};
use crate::car::{Mine, Paused, Ride};
use crate::city::{Eye, Town};
use crate::day::Day;
use crate::people::{People, Person, body::{Mode as Does, Pace, Want}, hero::Me};
use crate::ui::{Mode, Settings};
use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use rodio::{ChannelCount, SampleRate, buffer::SamplesBuffer};
use shared::physics::World as _;
use std::collections::HashMap;
use std::f32::consts::TAU;

const RINGS: usize = 16;
#[derive(Clone, Copy, Debug, ShaderType)]
struct Numbers { sky: Vec4, top: Vec4, low: Vec4, rings: [Vec4; RINGS] }
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Wavy { #[uniform(100)] sea: Numbers, #[texture(101)] #[sampler(102)] lamps: Handle<Image> }
impl MaterialExtension for Wavy {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/water.wesl".into() }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = &mut d.fragment { f.shader_defs.retain(|s| *s != "LOAD_PREPASS_NORMALS".into()); }
        Ok(())
    }
}
type WaterMaterial = ExtendedMaterial<StandardMaterial, Wavy>;
/// What the water of the tiles is made of
#[derive(Resource)]
pub struct Sheet(pub Handle<WaterMaterial>);

/// Something has just hit the water: where, and how hard, 0 to 1
#[derive(Resource, Default)]
pub struct Splashes(pub Vec<(Vec3, f32)>);

/// Swims by itself, for trying it out
#[derive(Resource, Default)]
pub struct Trial(pub bool);

pub struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default()).init_resource::<Splashes>().init_resource::<Trial>().init_resource::<Soaked>().insert_resource(Drops::new())
            .add_systems(Startup, setup.after(crate::look::setup).before(crate::city::start))
            .add_systems(Update, warm).add_systems(Update, (trial.after(crate::people::hero::command).in_set(People::Think), (swimmers, rings).chain().in_set(People::After)).run_if(resource_exists::<Me>));
    }
}

fn setup(mut commands: Commands, mut store: ResMut<Assets<WaterMaterial>>) {
    let base = StandardMaterial { perceptual_roughness: 0.07, reflectance: 0.36, ..default() };
    commands.insert_resource(Sheet(store.add(WaterMaterial { base, extension: Wavy { sea: Numbers { sky: Vec4::ZERO, top: Vec4::ZERO, low: Vec4::ZERO, rings: [Vec4::ZERO; RINGS] }, lamps: crate::lamps::MAP } })));
}

/// Behind the loading screen a little water stands before the camera: its shader is ready when the first canal comes into view
fn warm(mut commands: Commands, mode: Res<State<Mode>>, camera: Query<&Transform, With<Camera3d>>, water: Query<&Mesh3d, With<MeshMaterial3d<WaterMaterial>>>, sheet: Res<Sheet>, mut shown: Local<Option<Entity>>) {
    if *mode.get() != Mode::Loading { if let Some(e) = shown.take() { commands.entity(e).despawn(); } return; }
    if shown.is_none() && let (Ok(c), Some(m)) = (camera.single(), water.iter().next()) { *shown = Some(commands.spawn((m.clone(), MeshMaterial3d(sheet.0.clone()), Transform::from_translation(c.translation + c.forward() * 2.0).with_scale(Vec3::splat(1e-4)), bevy::camera::visibility::VisibilityRange::abrupt(0.0, 9e3), bevy::camera::visibility::NoFrustumCulling, bevy::light::NotShadowCaster)).id()); }
}

/// Rings run out on the surface, drops fly, and it is heard
fn rings(time: Res<Time>, day: Res<Day>, eye: Res<Eye>, sheet: Res<Sheet>, mut splashes: ResMut<Splashes>, mut store: ResMut<Assets<WaterMaterial>>, mut fx: ResMut<Fx>, drops: Res<Drops>, ear: Ear, mut list: Local<Vec<Vec4>>, mut was: Local<(Vec4, usize)>) {
    let dt = time.delta_secs();
    for r in &mut *list { r.z += dt; }
    list.retain(|r| r.z < 4.5);
    for (at, k) in splashes.0.drain(..) {
        let d = at.distance(eye.0);
        if d > 200.0 { continue; }
        ear.say(drops.pick(k, fx.dice.roll()), at, (0.25 + k).min(1.2), 0.94 + fx.dice.roll() * 0.12);
        if list.len() >= RINGS { list.remove(0); }
        list.push(Vec4::new(at.x, at.z, 0.0, k.clamp(0.12, 1.0)));
        if d > 90.0 { continue; }
        for _ in 0..(k * 46.0) as usize { let v = Vec3::new(fx.r(-2.2, 2.2), 0.0, fx.r(-2.2, 2.2)) * k; fx.shard(at.with_y(0.05) + Vec3::Y * k * 0.3, v + Vec3::Y * 1.5, -0.02); }
        if k > 0.25 { for _ in 0..(k * 9.0) as usize { let v = Vec3::new(fx.r(-1.5, 1.5), k * 2.0, fx.r(-1.5, 1.5)); fx.steam(at.with_y(0.1), v, k * 0.9); } }
    }
    let sky = Vec4::new(if day.rain > 0.02 { day.rain } else { 0.0 }, day.lamps, day.light.top.element_sum() * day.light.bright, day.light.low.element_sum() * day.light.bright);
    if list.is_empty() && was.1 == 0 && sky.distance(was.0) < 0.004 { return; }
    *was = (sky, list.len());
    let Some(mut m) = store.get_mut(&sheet.0) else { return };
    m.extension.sea.sky = Vec4::new(sky.x, sky.y, list.len() as f32, 0.0);
    (m.extension.sea.top, m.extension.sea.low) = (day.light.top.extend(day.light.bright), day.light.low.extend(day.light.night));
    for (a, b) in m.extension.sea.rings.iter_mut().zip(&*list) { *a = *b; }
}

/// What swimming people leave behind them; the player puts the weapon away and is told how to get out
fn swimmers(time: Res<Time>, town: Res<Town>, mut me: ResMut<Me>, mut splashes: ResMut<Splashes>, mut hand: ResMut<Hand>, mut people: Query<(Entity, &mut Person, Option<&mut crate::arms::Fighter>)>, mut steps: MessageReader<crate::people::Happened>, mut wake: Local<f32>, mut since: Local<f32>) {
    *wake -= time.delta_secs();
    let due = *wake < 0.0;
    if due { *wake = 0.42; }
    for h in steps.read() { // wading
        if let crate::people::body::Event::Foot(v) = h.what && h.at.y > -1.0 && town.city.water.depth(h.at.x as f64, h.at.z as f64) > 0.12 && h.at.y < 1.2 { splashes.0.push((h.at.with_y(0.0), (0.1 + v * 0.05).min(0.4))); }
    }
    for (e, mut p, fighter) in &mut people {
        if let Some(k) = p.body.swim.splash.take() {
            let b = &p.body;
            let ahead = if k < 0.3 { Vec3::new(b.heading.sin(), 0.0, b.heading.cos()) * 0.75 } else { Vec3::ZERO };
            splashes.0.push((b.place.as_vec3().with_y(0.0) + ahead, k));
        }
        if !p.body.swims() { continue; }
        if due && p.body.speed < 0.6 { splashes.0.push((p.body.place.as_vec3().with_y(0.0), 0.12)); }
        if e != me.hero { continue; }
        if hand.armed && let Some(mut f) = fighter { hand.away(&mut f, &mut p.body); }
        *since += time.delta_secs();
        if me.hint.is_none() { me.hint = if p.body.swim.wind < 0.15 { Some("Nafas qolmadi, Shift ni qo‘yib yuboring") } else if *since < 7.0 { Some("Suzish: W A S D, tez suzish: Shift. Chiqish uchun qirg‘oqqa suzing") } else { None }; }
        return;
    }
    if people.get(me.hero).is_ok_and(|p| p.1.body.mode == Does::Walk && p.1.body.swim.depth <= 0.0) { *since = 0.0; }
}

// ---------- cars

/// How long each car has been in the water, and whether it can still swim
#[derive(Resource, Default)]
pub struct Soaked(HashMap<Entity, Sink>);
#[derive(Default)]
struct Sink { t: f32, was: f32 }
/// Seconds until the cabin is full
const FLOATS: f32 = 9.0;

/// A car in deep water: the engine dies, it floats a little, turns and goes down slowly. Runs between the pedals and the physics
pub fn cars(time: Res<Time>, town: Res<Town>, mut soaked: ResMut<Soaked>, mut splashes: ResMut<Splashes>, mut me: ResMut<Me>, mut people: Query<&mut Person>, mut cars: Query<(Entity, &mut Mine, &mut Ride)>) {
    if town.city.water.is_empty() { return; }
    let dt = time.delta_secs().min(0.1) as f64;
    for (e, mut m, mut r) in &mut cars {
        let o = m.car.origin();
        let bed = town.city.water_at(o[0], o[2], o[1]);
        // how much of the body is under water
        let sunk = ((-o[1] - 0.25) / 1.1).clamp(0.0, 1.0);
        if bed < 0.45 || sunk <= 0.0 { soaked.0.remove(&e); continue; }
        let s = soaked.0.entry(e).or_default();
        let speed = m.car.v.iter().map(|v| v * v).sum::<f64>().sqrt() as f32;
        if s.t == 0.0 || speed > 2.5 && s.t - s.was > 0.5 { s.was = s.t; splashes.0.push((r.vehicle.place.as_vec3().with_y(0.0) + r.turn * Vec3::Z * r.vehicle.size.y * 0.4 * speed.min(1.0), (speed / 11.0).clamp(0.15, 1.0))); }
        s.t += dt as f32;
        if s.t % 2.0 < dt as f32 { debug!("in the water for {:.0} s: at {:.1} m, {speed:.1} m/s, bed {bed:.1}", s.t, o[1]); }
        let bubbling = s.t > FLOATS * 0.6 && s.t < FLOATS * 2.0;
        if bubbling && s.t - s.was > 0.7 { s.was = s.t; splashes.0.push((r.vehicle.place.as_vec3().with_y(0.0), 0.2)); }
        let air = (1.0 - (s.t / FLOATS) as f64).clamp(0.0, 1.0);
        let deep = bed > 0.9;
        if deep {
            m.controls = shared::physics::Controls { handbrake: 0.0, ..default() };
            (r.rpm, r.load, r.horn) = (0.0, 0.0, false);
            // carried by its air, which bubbles out; the water holds it back
            let lift = 9.81 * (sunk * (0.55 + 1.15 * air)).min(1.6);
            m.car.v[1] += (lift - m.car.v[1] * 2.6 * sunk) * dt;
        }
        let k = 1.0 - (dt * sunk * if deep { 1.3 } else { 0.8 }).min(0.6);
        (m.car.v[0], m.car.v[2]) = (m.car.v[0] * k, m.car.v[2] * k);
        m.car.w = m.car.w.map(|w| w * k * k);
        if deep { // floats the right way up, the heavy engine first
            let (up, ahead) = (m.car.dir([0.0, 1.0, 0.0]), m.car.dir([0.0, 0.0, 1.0]));
            let nose = 0.22 * air.min(4.0 * (1.0 - air));
            let to = [ahead[0] * nose, 1.0, ahead[2] * nose];
            m.car.w[0] += (up[1] * to[2] - up[2] * to[1]) * 5.0 * sunk * dt;
            m.car.w[2] += (up[0] * to[1] - up[1] * to[0]) * 5.0 * sunk * dt;
        }
        m.still = 0.0;
        if me.rides != Some(e) { continue; }
        if deep && r.pedals().is_some() { me.leaving = true; continue; } // nothing holds a rider on a bicycle that sinks
        if deep && me.hint.is_none() { me.hint = Some("Mashina cho‘kyapti! F: suzib chiqish"); }
        // nobody breathes under water
        if s.t > FLOATS * 1.8 && deep && let Ok(mut p) = people.get_mut(me.hero) && p.body.alive { p.body.hurt(9.0 * dt as f32, Vec3::Y); }
    }
    soaked.0.retain(|e, _| cars.contains(*e));
}

// ---------- the ear

/// What is heard at a place: how loud and from which side, as in foley.rs
#[derive(bevy::ecs::system::SystemParam)]
pub struct Ear<'w, 's> { speaker: Res<'w, crate::speaker::Speaker>, settings: Res<'w, Settings>, paused: Res<'w, Paused>, mode: Res<'w, State<Mode>>, camera: Query<'w, 's, &'static Transform, (With<Camera3d>, Without<Person>)> }
impl Ear<'_, '_> {
    pub fn volume(&self) -> f32 { if *self.mode.get() == Mode::Playing && !self.paused.0 { self.settings.volume as f32 * self.settings.effects as f32 / 1e4 } else { 0.0 } }
    /// Loudness left and right of something, 1 when close
    pub fn of(&self, at: Vec3, reach: f32) -> (f32, f32) {
        let Ok(t) = self.camera.single() else { return (0.0, 0.0) };
        let to = at - t.translation;
        let d = (to.length() - reach * 0.4).max(0.0);
        (1.0 / (1.0 + d / reach), to.normalize_or_zero().dot(*t.right()) * (to.length() / 10.0).min(1.0))
    }
    pub fn say(&self, sound: &[f32], at: Vec3, gain: f32, fast: f32) {
        let (near, pan) = self.of(at, 11.0);
        let g = gain * near * self.volume();
        if g < 0.012 { return; }
        let (l, r) = (g * (1.0 - pan.max(0.0) * 0.7), g * (1.0 + pan.min(0.0) * 0.7));
        self.speaker.once(SamplesBuffer::new(ChannelCount::new(2).unwrap(), SampleRate::new((SR * fast) as u32).unwrap(), sound.iter().flat_map(|v| [v * l, v * r]).collect::<Vec<f32>>()));
    }
}

const SR: f32 = 48000.0;
/// Splashes made once at the start: three small ones of a hand, three of a body, two of a car
#[derive(Resource)]
pub struct Drops(Vec<Vec<f32>>);
impl Drops {
    fn new() -> Drops { Drops([(0.12, 1), (0.14, 2), (0.1, 3), (0.5, 4), (0.55, 5), (0.45, 6), (1.0, 7), (0.95, 8)].map(|(k, seed)| splash(k, seed)).into()) }
    fn pick(&self, k: f32, luck: f32) -> &[f32] { let (from, n) = if k < 0.25 { (0, 3) } else if k < 0.7 { (3, 3) } else { (6, 2) }; &self.0[from + ((luck * n as f32) as usize).min(n - 1)] }
}
/// Water pushed aside, which is noise that grows darker, and then many small bubbles, each a short rising tone
fn splash(k: f32, seed: u32) -> Vec<f32> {
    let mut dice = crate::people::Dice::new(seed * 31 + 7);
    let long = 0.35 + k * 1.3;
    let n = (SR * (long + 0.3)) as usize;
    let mut o = vec![0.0f32; n];
    let (mut a, mut b) = (0.0, 0.0);
    for (i, v) in o.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let e = (t / (0.006 + 0.03 * k)).min(1.0) * ((-t / (0.05 + 0.2 * k)).exp() + 0.22 * (-t / (0.3 * long)).exp());
        let (hi, lo) = (900.0 + 5200.0 * (-t / (0.07 + 0.16 * k)).exp(), 130.0 + 260.0 * (1.0 - k));
        a += (1.0 - (-TAU * hi / SR).exp()) * (dice.roll() * 2.0 - 1.0 - a);
        b += (1.0 - (-TAU * lo / SR).exp()) * (a - b);
        *v = (a - b) * e * (0.5 + 0.7 * k);
    }
    for _ in 0..(14.0 + k * 70.0) as usize {
        let (at, f, d) = (dice.roll().powf(1.4) * long, dice.between(420.0, 2300.0) * (1.3 - 0.6 * k), dice.between(0.008, 0.035));
        let (amp, mut ph) = (dice.between(0.02, 0.09) * (1.0 - at / long * 0.7), 0.0f32);
        let from = ((at + 0.02) * SR) as usize;
        for i in 0..((d * 5.0 * SR) as usize).min(n - from.min(n)) { let t = i as f32 / SR; ph += TAU * f * (1.0 + t / d * 0.12) / SR; o[from + i] += ph.sin() * amp * (-t / d).exp() * (i as f32 / 40.0).min(1.0); }
    }
    // the loudest moment as loud as the size asks for
    let top = o.iter().fold(0.01f32, |m, v| m.max(v.abs()));
    let g = (0.35 + 0.6 * k) / top;
    for v in &mut o { *v *= g; }
    for i in 0..480.min(n) { let j = n - 1 - i; o[j] *= i as f32 / 480.0; }
    o
}

// ---------- trying it out

/// Walks into the nearest water that is deep enough, across, faster half way, and out on the other side
fn trial(time: Res<Time>, trial: Res<Trial>, town: Res<Town>, me: Res<Me>, mut people: Query<&mut Person>, mut chase: ResMut<crate::view::Chase>, mut t: Local<f32>, mut said: Local<f32>, mut way: Local<Option<Vec2>>) {
    if !trial.0 || town.city.water.is_empty() { return; }
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    if way.is_none() {
        let b = &mut p.body;
        let near = |q: &[f64; 2]| (q[0] - b.place.x).hypot(q[1] - b.place.z);
        let Some(q) = town.city.water.points(6.0).min_by(|a, c| near(a).total_cmp(&near(c))) else { return };
        let Some(g) = town.city.water.ashore(q[0], q[1]) else { return };
        let mut at = q;
        while town.city.water.off(at[0], at[1]) > 0.0 { at = [at[0] + g[0], at[1] + g[1]]; }
        let at = [at[0] + g[0] * 5.0, at[1] + g[1] * 5.0];
        info!("swims at {:.0}, {:.0}", at[0], at[1]);
        b.stand(bevy::math::DVec3::new(at[0], 0.0, at[1]), (-g[0]).atan2(-g[1]) as f32);
        *way = Some(Vec2::new(-g[0] as f32, -g[1] as f32));
        chase.behind(b.heading);
    }
    *t += time.delta_secs();
    let go = way.unwrap();
    let rest = p.body.swims() && (7.0..11.0).contains(&*t);
    p.want = Want { go: if rest { Vec2::ZERO } else { go }, pace: if (11.0..17.0).contains(&*t) { Pace::Sprint } else { Pace::Run }, ..default() };
    if *t > *said { *said += 2.0; let b = &p.body; info!("{:.0} s: {:?} at {:.1}, {:.2}, {:.1}, {:.1} m/s, water {:.1} m, breath {:.2}", *t, b.mode, b.place.x, b.place.y, b.place.z, b.speed, b.swim.depth, b.swim.wind); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::water::SWIM;

    /// SPLASH=/tmp/splash.raw writes all of them, 48 kHz, one channel
    #[test]
    fn splashes_sound() {
        let d = Drops::new();
        for s in &d.0 { let top = s.iter().fold(0.0f32, |m, v| m.max(v.abs())); assert!((0.05..1.01).contains(&top) && s[s.len() - 1].abs() < 0.01, "{top}"); }
        if let Ok(p) = std::env::var("SPLASH") { std::fs::write(p, d.0.concat().iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap(); }
    }

    /// In the real city: streets are dry, the great canal is deep, and from every place where one swims a bank with no wall is reached
    #[test]
    fn there_is_always_a_way_out() {
        let (city, ..) = crate::city::ground();
        let w = &city.water;
        let mut deep: Vec<_> = w.points(0.0).filter(|p| w.depth(p[0], p[1]) as f64 > SWIM).collect();
        println!("{} m2 of water, {} m2 deep enough to swim", w.area(), deep.len());
        assert!(deep.len() > 100_000);
        deep.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let (mut bad, mut all) = (Vec::new(), 0);
        for p in deep.iter().step_by(23) {
            if p.iter().any(|v| v.abs() > 2950.0) || city.collide(p[0], p[1], 0.35, 0.0).is_some() || city.roof_at(p[0], p[1]) > 0.0 { continue; } // a house over the pond
            all += 1;
            // eight straight ways and the shortest one; walls push aside as they do in the game
            let ways = w.ashore(p[0], p[1]).into_iter().chain((0..8).map(|a| { let a = a as f64 * std::f64::consts::TAU / 8.0; [a.sin(), a.cos()] }));
            let out = ways.into_iter().any(|g| { let [mut x, mut z] = *p; for _ in 0..500 { (x, z) = (x + g[0] * 0.2, z + g[1] * 0.2); if let Some(h) = city.collide(x, z, 0.3, 0.0) { (x, z) = (h.x, h.z); } if w.depth(x, z) < 0.4 && city.collide(x, z, 0.3, 0.9).is_none() { return true; } } false });
            if out { continue; }
            // round a corner then
            let mut seen = std::collections::HashSet::from([(0i32, 0i32)]);
            let mut todo = std::collections::VecDeque::from([(0i32, 0i32)]);
            let mut found = false;
            while let Some((i, j)) = todo.pop_front() {
                let (x, z) = (p[0] + i as f64 * 0.7, p[1] + j as f64 * 0.7);
                if w.depth(x, z) < 0.4 { found = true; break; }
                for n in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] { if seen.len() < 60_000 && city.collide(p[0] + n.0 as f64 * 0.7, p[1] + n.1 as f64 * 0.7, 0.3, 0.0).is_none() && seen.insert(n) { todo.push_back(n); } }
            }
            if !found { println!("shut in: {p:?}, {} places, roof {}", seen.len(), city.roof_at(p[0], p[1])); bad.push(*p); }
        }
        println!("{all} places tried, no way out from {:?}", bad);
        assert!(bad.is_empty());
        // no street is under water
        let wet = |x: f64, z: f64| city.water_at(x, z, 0.0);
        assert!(wet(0.0, 0.0) == 0.0);
    }
}
#[cfg(test)]
mod roofs {
    #[test]
    fn streets_have_none() {
        let (city, ..) = crate::city::ground();
        let (mut n, mut bad) = (0, Vec::new());
        for i in -28..=28 { for j in -28..=28 { let Some([x, z, _]) = city.place_on_road(i as f64 * 100.0, j as f64 * 100.0) else { continue }; n += 1; let h = city.roof_at(x, z); if h > 0.0 { bad.push((x as i32, z as i32, h as f32)); } } }
        println!("{} of {n} streets under a roof: {:?}", bad.len(), &bad[..bad.len().min(12)]);
        assert!(bad.len() * 100 < n, "{} of {n}", bad.len());
        // on one side of a wall there is a house, on the other there is not
        let (mut n, mut one, mut both) = (0, 0, 0);
        for i in 0..40_000u64 { let (x, z) = ((i * 7919 % 5800) as f64 - 2900.0, (i * 104_729 % 5800) as f64 - 2900.0); let Some(h) = city.wall_at(x, z, 2.0, 2.5) else { continue }; let r = |d: f64| city.roof_at(h.x - h.nx * d, h.z - h.nz * d) > 0.0; n += 1; match (r(1.0), r(3.0)) { (a, b) if a != b => one += 1, (true, true) => both += 1, _ => {} } }
        println!("of {n} walls {one} have a house on one side, {both} on both");
        assert!((one + both) * 100 > n * 85);
    }
}
