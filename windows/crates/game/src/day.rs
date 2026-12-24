//! The time of day and the weather, after `HOURS` in look.js, `setClock` in city.js and vibe.js of the browser game.
//! Both follow from one clock, so everybody on the local network has the same hour and the same rain, and nothing is sent.
//! Whoever needs to know asks `Day`: `hour`, `rain`, `wet` (the street dries slowly) and `lamps` (0 to 1, how far the street lamps are on).

use crate::city::Eye;
use crate::garage::Garage;
use crate::lan::Net;
use crate::look::{self, CityMaterial, Look, Quality, SkyDome, SkyLight, SkyMaterial, Solid, Sun};
use crate::ui::Mode;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::f32::consts::PI;

/// Real seconds for an hour of the city: by day, and by night, which passes quicker
const DAY_HOUR: f64 = 132.0;
const NIGHT_HOUR: f64 = DAY_HOUR / 1.7;
/// The sun and the moon change places here, while neither gives light
const DAWN: f64 = 5.6;
const DUSK: f64 = 19.0;
const LIGHT: f64 = (DUSK - DAWN) * DAY_HOUR;
const ROUND: f64 = LIGHT + (24.0 - DUSK + DAWN) * NIGHT_HOUR;

/// The hour after so many seconds; the clock begins at dawn
fn hour_of(t: f64) -> f64 { let t = t.rem_euclid(ROUND); (if t < LIGHT { DAWN + t / DAY_HOUR } else { DUSK + (t - LIGHT) / NIGHT_HOUR }) % 24.0 }
/// The other way round
fn seconds_of(hour: f64) -> f64 { let h = (hour - DAWN).rem_euclid(24.0); if h < DUSK - DAWN { h * DAY_HOUR } else { LIGHT + (h - (DUSK - DAWN)) * NIGHT_HOUR } }

/// top, low: the sky overhead and at the horizon; env: strength of its light; exp: exposure
struct Line { hour: f32, top: u32, low: u32, sun: u32, sun_i: f32, env: f32, night: f32, exp: f32, cloud: f32 }
const fn line(hour: f32, [top, low, sun]: [u32; 3], [sun_i, env, night, exp, cloud]: [f32; 5]) -> Line { Line { hour, top, low, sun, sun_i, env, night, exp, cloud } }
/// The same table as in look.js; test it against that file when it changes
const HOURS: [Line; 12] = [
    line(0.0, [0x080c1a, 0x343a4c, 0x93abf0], [1.1, 3.1, 1.0, 2.0, 0.38]),
    line(4.6, [0x0a1022, 0x363c50, 0x93abf0], [0.9, 2.9, 1.0, 1.95, 0.4]),
    line(5.6, [0x26396f, 0xc98a78, 0xff9a62], [0.0, 1.5, 0.6, 1.25, 0.5]),
    line(6.5, [0x4f86c8, 0xe6cdb0, 0xffc794], [3.6, 1.7, 0.06, 1.08, 0.4]),
    line(7.6, [0x4781f0, 0xaecbf6, 0xffe9cf], [4.8, 1.25, 0.0, 1.0, 0.3]),
    line(12.0, [0x3f7aee, 0xa9c9f8, 0xfff4e4], [5.0, 1.2, 0.0, 1.0, 0.26]),
    line(16.9, [0x4781f0, 0xb4cdf2, 0xffeace], [4.9, 1.3, 0.0, 1.0, 0.34]),
    line(17.9, [0x4a80c4, 0xe8cfae, 0xffc58a], [4.4, 1.7, 0.08, 1.06, 0.42]),
    line(18.5, [0x3c5c9c, 0xeca67c, 0xff9a58], [3.0, 2.0, 0.4, 1.2, 0.48]),
    line(19.0, [0x2b4274, 0xbb8478, 0xff7a4a], [0.0, 2.1, 0.75, 1.5, 0.55]),
    line(20.2, [0x0f1730, 0x464a62, 0x93abf0], [0.9, 2.9, 1.0, 1.95, 0.42]),
    line(24.0, [0x080c1a, 0x343a4c, 0x93abf0], [1.1, 3.1, 1.0, 2.0, 0.38]),
];

/// Everything the city is lit with at one moment
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light { pub top: Vec3, pub low: Vec3, /// colour times strength
    pub sun: Vec3, pub dir: Vec3, pub env: f32, pub night: f32, pub exp: f32, pub cloud: f32, /// how much brighter the sky is shown than the light it gives
    pub bright: f32, pub rain: f32, pub wet: f32 }

impl Light {
    pub fn at(hour: f64, rain: f32, wet: f32) -> Light {
        let h = hour.rem_euclid(24.0) as f32;
        let i = HOURS.iter().rposition(|l| l.hour <= h).unwrap_or(0).min(HOURS.len() - 2);
        let (a, b) = (&HOURS[i], &HOURS[i + 1]);
        let u = ((h - a.hour) / (b.hour - a.hour)).clamp(0.0, 1.0);
        let mix = |f: fn(&Line) -> f32| f(a) + (f(b) - f(a)) * u;
        let tint = |f: fn(&Line) -> u32| look::srgb(f(a)).lerp(look::srgb(f(b)), u);
        let (night, gloom) = (mix(|l| l.night), rain * 0.75);
        let up = ((hour.rem_euclid(24.0) - DAWN) / (DUSK - DAWN)) as f32;
        let dir = if up > 0.0 && up < 1.0 { let (s, c) = (PI * up).sin_cos(); Vec3::new(c, (s * 1.05).max(0.035), 0.2 + 0.34 * s) } else { Vec3::new(0.4, 0.7, -0.5) };
        // clouds take the colour out of everything
        let grey = |c: Vec3| c.lerp(Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722))), gloom);
        Light {
            top: grey(tint(|l| l.top)).lerp(Vec3::splat(0.30 * (1.0 - night) + 0.03), gloom),
            low: grey(tint(|l| l.low)).lerp(Vec3::new(0.42, 0.45, 0.5) * (1.0 - night * 0.88), gloom),
            sun: grey(tint(|l| l.sun)) * mix(|l| l.sun_i) * (1.0 - gloom) * (1.0 - 0.55 * night), dir: dir.normalize(),
            env: mix(|l| l.env) * 1.08 * (1.0 - 0.28 * night), // with the browser game's separate fill light added. At night less than there, because here every lamp lights the street
            night: (night + rain * 0.12).min(1.0), exp: mix(|l| l.exp), cloud: mix(|l| l.cloud) + rain * 0.42,
            bright: 1.0 + 0.95 * (1.0 - night) * (1.0 - gloom), rain, wet,
        }
    }
    /// Too little to see; saves work on the graphics card
    fn near(&self, o: &Light) -> bool {
        let all = |l: &Light| [l.top, l.low, l.sun, l.dir * 0.6].into_iter().flat_map(|v| v.to_array()).chain([l.night, l.cloud, l.bright * 0.5, l.wet * 0.5, l.rain * 0.5]).collect::<Vec<_>>();
        all(self).iter().zip(all(o)).all(|(a, b)| (a - b).abs() < 0.0035)
    }
}

// ---------- weather: dry most of the time, a shower now and then

const SLOT: f64 = 480.0;
fn dice(n: i64, k: u64) -> f64 { let mut h = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03); h = (h ^ (h >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9); (h ^ (h >> 29)) as u32 as f64 / u32::MAX as f64 }
/// How hard it rains then, 0 to 1
fn rain_at(t: f64) -> f32 {
    let n = (t / SLOT).floor() as i64;
    if n < 1 || dice(n, 1) > 0.6 { return 0.0; }
    let (from, long, most) = (30.0 + dice(n, 2) * 240.0, 90.0 + dice(n, 3) * 90.0, 0.55 + dice(n, 4) * 0.45);
    let at = t - n as f64 * SLOT - from;
    ((at / 18.0).min((long - at) / 14.0).clamp(0.0, 1.0) * most) as f32
}

#[derive(Resource)]
pub struct Day { pub hour: f64, pub rain: f32, pub wet: f32, /// street lamps and the lamps of cars, 0 to 1
    pub lamps: f32, /// a flash of lightning, 1 to 0, and for the thunder: how near the last one was, 0 to 1, and how many there have been
    pub flash: f32, pub near: f32, pub flashes: u32, pub light: Light, /// seconds the player's own clock is ahead, and its time when playing alone
    ahead: f64, own: f64, /// for trying the game out
    pub fixed: (Option<f64>, Option<f32>), until: f32, moved: bool }
impl Default for Day {
    fn default() -> Self {
        let light = Light::at(9.0, 0.0, 0.0);
        Day { hour: 9.0, rain: 0.0, wet: 0.0, lamps: 0.0, flash: 0.0, near: 0.0, flashes: 0, light, ahead: seconds_of(9.0), own: 0.0, fixed: (None, None), until: 8.0, moved: false }
    }
}
#[allow(dead_code)] // for the phone and the homes
impl Day {
    /// The player slept, or waited: the clock goes on by so many hours. Only alone; together everybody goes by the host's clock
    pub fn pass(&mut self, hours: f64) { self.ahead += seconds_of(self.hour + hours) - seconds_of(self.hour) + if seconds_of(self.hour + hours) < seconds_of(self.hour) { ROUND } else { 0.0 }; self.moved = true; }
    /// 09:05
    pub fn clock(&self) -> String { let m = (self.hour * 60.0) as u32; format!("{:02}:{:02}", m / 60 % 24, m % 60) }
}

fn tick(time: Res<Time>, net: Res<Net>, mode: Res<State<Mode>>, mut day: ResMut<Day>, mut seed: Local<u32>) {
    let (d, dt) = (&mut *day, time.delta_secs());
    if *mode.get() == Mode::Playing { d.own += time.delta_secs_f64(); }
    let t = net.clock().unwrap_or(d.own) + if net.client.is_some() { seconds_of(9.0) } else { d.ahead };
    d.hour = d.fixed.0.unwrap_or(hour_of(t));
    d.rain = d.fixed.1.unwrap_or(rain_at(t));
    let jump = std::mem::take(&mut d.moved) || d.fixed.1.is_some();
    if jump { d.wet = d.rain; } else { d.wet = (d.wet + if d.rain > 0.08 { dt * d.rain / 22.0 } else { -dt / 110.0 }).clamp(0.0, 1.0); }
    // lightning only in a heavy shower
    d.flash = (d.flash - dt * 3.2).max(0.0);
    d.until -= dt;
    if d.until < 0.0 {
        *seed = seed.wrapping_add(1);
        let r = |k| dice(*seed as i64 + 77, k) as f32;
        d.until = 9.0 + r(1) * 22.0;
        if d.rain > 0.6 { (d.flash, d.near) = (1.0, r(2)); d.flashes += 1; }
    }
    d.light = Light::at(d.hour, d.rain, d.wet);
    d.lamps = ((d.light.night - 0.2) / 0.35).clamp(0.0, 1.0);
}

// ---------- the city follows

/// The light the sky throws on everything is worked out on another thread, over and over while it changes
#[derive(Resource, Default)]
struct Baking { task: Option<(Light, Task<[Image; 2]>)>, has: Option<Light> }

fn bake(day: Res<Day>, sky: Res<SkyLight>, mut baking: ResMut<Baking>, mut images: ResMut<Assets<Image>>) {
    let b = &mut *baking;
    if let Some((l, t)) = &mut b.task {
        if let Some([soft, sharp]) = block_on(poll_once(t)) {
            let _ = images.insert(&sky.0.diffuse_map, soft);
            let _ = images.insert(&sky.0.specular_map, sharp);
            b.has = Some(*l);
            b.task = None;
        }
        return;
    }
    let l = day.light;
    if b.has.is_some_and(|h| h.near(&l)) { return; }
    b.task = Some((l, AsyncComputeTaskPool::get().spawn(async move { look::light_of(64, 64, &|v| look::sky(v, &l)) })));
}

/// How strong the ready-made light of the sky has to be now: it was worked out a moment ago
fn strength(day: &Day, has: Option<Light>) -> f32 {
    let mean = |l: &Light| { let s = [Vec3::Y, Vec3::new(0.8, 0.6, 0.0), Vec3::new(-0.8, 0.6, 0.0), Vec3::new(0.0, 0.6, 0.8), Vec3::new(0.0, 0.6, -0.8)].iter().map(|v| look::sky(*v, l)).sum::<Vec3>(); s.element_sum().max(1e-4) };
    let now = day.light;
    now.env * has.map_or(1.0, |h| mean(&now) / mean(&h)).clamp(0.5, 2.0) * (1.0 + day.flash * day.flash * (0.5 + 3.5 * now.night))
}

#[derive(Default)]
struct Shown { light: Option<Light>, flash: f32, level: Option<Quality> }

/// Sun, sky, haze and the numbers of the shaders. Below the ground the metro and the garage have their own light
fn apply(day: Res<Day>, quality: Res<Quality>, look: Option<Res<Look>>, baking: Res<Baking>, eye: Res<Eye>, time: Res<Time>, mut sky: ResMut<SkyLight>, garage: Option<Res<Garage>>, mut was: Local<Shown>,
    mut city: ResMut<Assets<CityMaterial>>, mut skies: ResMut<Assets<SkyMaterial>>, mut solids: ResMut<Assets<Solid>>, dome: Query<&MeshMaterial3d<SkyMaterial>, With<SkyDome>>,
    mut camera: Query<(&mut EnvironmentMapLight, &mut DistanceFog, &mut bevy::camera::Exposure), With<Camera3d>>, mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>) {
    let Some(look) = look else { return };
    let l = day.light;
    let power = strength(&day, baking.has);
    if (sky.0.intensity - power).abs() > 0.002 * power { sky.0.intensity = power; }
    let under = crate::metro::depth(eye.0.y);
    if let Ok((mut env, mut fog, mut seen)) = camera.single_mut() {
        // a hall has its own light for the exposure of a clear day
        let exp = l.exp + (1.0 - l.exp) * if eye.0.y < crate::metro::GARAGE as f32 { 1.0 } else { under };
        let to = look::exposure(exp);
        if (seen.ev100 - to.ev100).abs() > 1e-4 { *seen = to; }
        if under == 0.0 && env.diffuse_map == sky.0.diffuse_map {
            if env.intensity != sky.0.intensity { env.intensity = sky.0.intensity; }
            *fog = look::fog(quality.0.values().view, &l);
        }
    }
    if let Ok((mut sun, mut at)) = sun.single_mut() && under == 0.0 {
        let i = l.sun.max_element().max(1e-4);
        sun.color = LinearRgba::from_vec3(l.sun / i).into();
        sun.illuminance = i + day.flash * 3.0;
        // the shadows move on in small steps instead of creeping all the time
        let to = Transform::default().looking_to(-l.dir, Vec3::Y);
        if at.rotation.angle_between(to.rotation) > 0.004 { *at = to; }
        let shades = i > 0.02 && (l.rain < 0.8 || l.night > 0.5);
        if sun.shadow_maps_enabled != shades { sun.shadow_maps_enabled = shades; }
    }
    if let Ok(d) = dome.single() && let Some(mut m) = skies.get_mut(&d.0) { m.show(&l, time.elapsed_secs_wrapped(), day.flash); }
    let flash = (day.flash * 8.0).ceil() / 8.0;
    if was.light.is_some_and(|w| w.near(&l)) && was.flash == flash && was.level == Some(*quality) && !look.is_changed() { return; }
    *was = Shown { light: Some(l), flash, level: Some(*quality) };
    for h in look.all() { if let Some(mut m) = city.get_mut(h) { m.extension.lit(&l); } }
    // famous buildings stand in floodlight, shop signs and light boxes shine by themselves
    for (h, by) in [(&look.landmark, [0.30, 0.25, 0.17]), (&look.sign, [0.95, 0.9, 0.82]), (&look.street, [0.10, 0.10, 0.09])] {
        if let Some(mut m) = solids.get_mut(h) { let c = by.map(|v: f32| v * day.lamps); m.base.emissive = LinearRgba::rgb(c[0], c[1], c[2]); }
    }
    if let Some(g) = garage { g.shine(day.lamps, &mut solids); }
}

pub struct DayPlugin;
impl Plugin for DayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Day>().init_resource::<Baking>()
            .add_systems(PreUpdate, tick)
            .add_systems(Update, bake)
            .add_systems(PostUpdate, apply.before(crate::metro::Lit).before(TransformSystems::Propagate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_goes_round() {
        for h in [0.0, 3.3, 5.6, 9.0, 18.99, 19.0, 23.9] { assert!((hour_of(seconds_of(h)) - h).abs() < 1e-6, "{h}"); }
        assert!((hour_of(seconds_of(9.0) + ROUND) - 9.0).abs() < 1e-6);
        let mut d = Day::default();
        d.pass(20.0);
        assert!((hour_of(d.ahead) - 5.0).abs() < 1e-6 && d.ahead > seconds_of(9.0));
    }
    #[test]
    fn it_rains_sometimes() {
        let wet = (0..200_000).filter(|t| rain_at(*t as f64) > 0.05).count() as f64 / 200_000.0;
        assert!((0.08..0.3).contains(&wet), "{wet}");
        assert!((1..200_000).all(|t| (rain_at(t as f64) - rain_at(t as f64 - 1.0)).abs() < 0.08));
    }
    /// The table is the one of the browser game
    #[test]
    fn hours_are_those_of_the_site() {
        let js = include_str!("../../../../game/look.js");
        let part = &js[js.find("export const HOURS").unwrap()..js.find("export const DAWN").unwrap()];
        for l in &HOURS {
            let row = part.lines().find(|r| r.trim_start().starts_with(&format!("[{},", l.hour))).unwrap_or_else(|| panic!("{}", l.hour));
            for c in [l.top, l.low, l.sun] { assert!(row.contains(&format!("#{c:06x}")), "{row}"); }
            for (k, v) in [("sunI", l.sun_i), ("env", l.env), ("night", l.night), ("exp", l.exp), ("cloud", l.cloud)] { assert!(row.contains(&format!("{k}: {v},")) || row.contains(&format!("{k}: {v} }}")), "{k} {v} {row}"); }
        }
    }
    /// A clear early afternoon is as bright as before there was a clock
    #[test]
    fn afternoon_is_as_it_was() {
        let l = Light::at(14.4, 0.0, 0.0);
        assert!((l.sun.max_element() - 4.95).abs() < 0.05 && (l.env - 1.35).abs() < 0.03 && (l.bright - 1.95).abs() < 0.01 && (l.exp - 1.0).abs() < 1e-3);
    }
}
