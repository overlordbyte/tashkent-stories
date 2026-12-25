//! The arsenal: the numbers of `weapons.js` of the browser game. A model has its barrel along +Z, up +Y, metres, its origin in the right palm.

use bevy::math::{Vec3, vec3};

/// How a weapon is held
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grip { Pistol, Rifle, Shotgun, Knife, Bat, Throw }
impl Grip {
    pub fn gun(self) -> bool { matches!(self, Grip::Pistol | Grip::Rifle | Grip::Shotgun) }
    pub fn long(self) -> bool { matches!(self, Grip::Rifle | Grip::Shotgun) }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thrown { Frag, Smoke, Flash }
/// A shot to the ear: pitch of the body, length, length of the echo, loudness
#[derive(Clone, Copy, Debug)]
pub struct Bark { pub body: f32, pub len: f32, pub tail: f32, pub gain: f32 }

pub struct Weapon {
    /// name of the model's file; empty for bare hands
    pub file: &'static str, pub name: &'static str, /// the number key
    pub slot: u8, pub grip: Option<Grip>, pub damage: f32, /// blows: how far, and shots or blows a second
    pub reach: f32, pub rate: f32, pub push: f32, pub cuts: bool,
    pub range: f32, /// up to here a bullet keeps its force
    pub near: f32, pub auto: bool, pub mag: u16, pub spare: u16, pub spread: f32, /// wider when not looking through the scope
    pub hip: f32, pub bloom: f32, pub kick: f32, pub pellets: u8, pub reload: f32, pub pump: bool, /// loaded one by one
    pub shells: bool, /// the bolt is worked by hand
    pub cycle: bool, /// the spent case: radius, length, colour
    pub shell: Option<(f32, f32, u32)>, pub flash: f32, pub bark: Bark, /// magnification
    pub scope: f32, pub throws: Option<Thrown>, pub radius: f32, pub lasts: f32, pub fuse: f32,
    pub muzzle: Vec3, pub support: Vec3, pub eject: Vec3,
}
/// What a bullet of weapon `id` does to a vehicle, as in the browser game
pub fn joules(id: u8) -> f32 { match ARMS[id as usize % ARMS.len()].file { "pistol" => 480.0, "revolver" => 1100.0, "micro" => 450.0, "smg" => 520.0, "shotgun" => 260.0, "autoshotgun" => 240.0, "rifle" => 1000.0, "carbine" => 900.0, "bullpup" => 880.0, "dmr" => 1700.0, "sniper" => 3300.0, "lmg" => 1050.0, _ => 500.0 } }
impl Weapon {
    pub fn melee(&self) -> bool { self.reach > 0.0 }
    /// Short enough to use from a car seat
    pub fn short(&self) -> bool { self.slot == 2 || self.slot == 3 && !self.shells }
    pub fn gun(&self) -> bool { self.pellets > 0 }
}

const O: Vec3 = Vec3::ZERO;
const BRASS: u32 = 0xb08a45;
const RED: u32 = 0x9c2720;
const NONE: Weapon = Weapon { file: "", name: "", slot: 1, grip: None, damage: 0.0, reach: 0.0, rate: 1.0, push: 0.0, cuts: false, range: 0.0, near: 0.0, auto: false, mag: 0, spare: 0, spread: 0.0, hip: 0.0, bloom: 0.0, kick: 0.0, pellets: 0, reload: 0.0, pump: false, shells: false, cycle: false, shell: None, flash: 0.0, bark: Bark { body: 0.0, len: 0.0, tail: 0.0, gain: 0.0 }, scope: 0.0, throws: None, radius: 0.0, lasts: 0.0, fuse: 0.0, muzzle: O, support: O, eject: O };
const fn bark(body: f32, len: f32, tail: f32, gain: f32) -> Bark { Bark { body, len, tail, gain } }

pub const FISTS: u8 = 0;
pub const PISTOL: u8 = 3;
/// Their places in this list are what other computers are told, so new ones go to the end
pub static ARMS: [Weapon; 18] = [
    Weapon { name: "Musht", damage: 11.0, reach: 0.95, rate: 2.1, ..NONE },
    Weapon { file: "knife", name: "Pichoq", grip: Some(Grip::Knife), damage: 42.0, reach: 1.05, rate: 1.7, push: 40.0, cuts: true, muzzle: vec3(0.0, 0.0, 0.23), ..NONE },
    Weapon { file: "bat", name: "Beysbol tayog‘i", grip: Some(Grip::Bat), damage: 34.0, reach: 1.35, rate: 1.2, muzzle: vec3(0.0, 0.0, 0.65), support: vec3(0.0, 0.0, -0.07), ..NONE },
    Weapon { file: "pistol", name: "To‘pponcha", slot: 2, grip: Some(Grip::Pistol), damage: 26.0, range: 90.0, near: 14.0, rate: 5.0, mag: 15, spare: 60, spread: 0.006, bloom: 0.011, kick: 0.017, push: 34.0, pellets: 1, reload: 1.7, shell: Some((0.0047, 0.018, BRASS)), flash: 0.75, bark: bark(190.0, 0.16, 0.9, 0.8), muzzle: vec3(0.0, 0.0595, 0.142), support: vec3(0.02, -0.012, 0.014), eject: vec3(-0.014, 0.066, 0.05), ..NONE },
    Weapon { file: "revolver", name: "Revolver", slot: 2, grip: Some(Grip::Pistol), damage: 55.0, range: 110.0, near: 22.0, rate: 1.9, mag: 6, spare: 30, spread: 0.004, bloom: 0.03, kick: 0.042, push: 62.0, pellets: 1, reload: 2.6, flash: 1.2, bark: bark(120.0, 0.24, 1.3, 1.05), muzzle: vec3(0.0, 0.0628, 0.243), support: vec3(0.02, -0.012, 0.012), eject: vec3(-0.014, 0.05, 0.046), ..NONE },
    Weapon { file: "micro", name: "Mikro avtomat", slot: 3, grip: Some(Grip::Pistol), damage: 17.0, range: 60.0, near: 9.0, rate: 15.5, auto: true, mag: 32, spare: 128, spread: 0.014, bloom: 0.0065, kick: 0.0095, push: 24.0, pellets: 1, reload: 2.0, shell: Some((0.0047, 0.018, BRASS)), flash: 0.7, bark: bark(210.0, 0.12, 0.7, 0.7), muzzle: vec3(0.0, 0.06, 0.18), support: vec3(0.016, 0.004, 0.092), eject: vec3(-0.022, 0.068, 0.03), ..NONE },
    Weapon { file: "smg", name: "Pistolet-pulemyot", slot: 3, grip: Some(Grip::Rifle), damage: 23.0, range: 90.0, near: 18.0, rate: 12.5, auto: true, mag: 30, spare: 120, spread: 0.007, bloom: 0.0055, kick: 0.0085, push: 28.0, pellets: 1, reload: 2.1, shell: Some((0.0047, 0.018, BRASS)), flash: 0.7, bark: bark(185.0, 0.13, 0.8, 0.72), muzzle: vec3(0.0, 0.058, 0.368), support: vec3(0.012, 0.02, 0.215), eject: vec3(-0.02, 0.074, 0.08), ..NONE },
    Weapon { file: "shotgun", name: "Pompali miltiq", slot: 3, grip: Some(Grip::Shotgun), damage: 13.0, range: 45.0, near: 7.0, rate: 1.15, mag: 6, spare: 30, spread: 0.034, bloom: 0.01, kick: 0.05, push: 15.0, pellets: 8, reload: 2.9, pump: true, shells: true, shell: Some((0.0103, 0.062, RED)), flash: 1.5, bark: bark(92.0, 0.3, 1.6, 1.15), muzzle: vec3(0.0, 0.062, 0.714), support: vec3(0.012, 0.004, 0.35), eject: vec3(-0.02, 0.064, 0.1), ..NONE },
    Weapon { file: "autoshotgun", name: "Yarim avtomat miltiq", slot: 3, grip: Some(Grip::Rifle), damage: 10.0, range: 40.0, near: 6.0, rate: 3.0, mag: 8, spare: 32, spread: 0.042, bloom: 0.016, kick: 0.04, push: 12.0, pellets: 8, reload: 3.4, shells: true, shell: Some((0.0103, 0.062, RED)), flash: 1.4, bark: bark(100.0, 0.27, 1.5, 1.1), muzzle: vec3(0.0, 0.068, 0.674), support: vec3(0.012, 0.012, 0.31), eject: vec3(-0.022, 0.068, 0.11), ..NONE },
    Weapon { file: "rifle", name: "Avtomat", slot: 4, grip: Some(Grip::Rifle), damage: 34.0, range: 160.0, near: 40.0, rate: 10.0, auto: true, mag: 30, spare: 120, spread: 0.005, bloom: 0.0075, kick: 0.013, push: 60.0, pellets: 1, reload: 2.4, shell: Some((0.0056, 0.039, 0x7d7a4e)), flash: 1.1, bark: bark(135.0, 0.2, 1.35, 1.0), muzzle: vec3(0.0, 0.074, 0.582), support: vec3(0.012, 0.029, 0.29), eject: vec3(-0.02, 0.084, 0.09), ..NONE },
    Weapon { file: "carbine", name: "Karabin", slot: 4, grip: Some(Grip::Rifle), damage: 30.0, range: 170.0, near: 45.0, rate: 11.5, auto: true, mag: 30, spare: 120, spread: 0.0035, bloom: 0.0055, kick: 0.0095, push: 48.0, pellets: 1, reload: 2.3, shell: Some((0.0048, 0.044, BRASS)), flash: 0.95, bark: bark(160.0, 0.17, 1.2, 0.95), muzzle: vec3(0.0, 0.076, 0.486), support: vec3(0.012, 0.036, 0.215), eject: vec3(-0.018, 0.073, 0.06), ..NONE },
    Weapon { file: "bullpup", name: "Ixcham avtomat", slot: 4, grip: Some(Grip::Rifle), damage: 28.0, range: 170.0, near: 45.0, rate: 11.0, auto: true, mag: 30, spare: 120, spread: 0.004, bloom: 0.0055, kick: 0.0088, push: 46.0, pellets: 1, reload: 2.7, scope: 1.8, shell: Some((0.0048, 0.044, BRASS)), flash: 0.9, bark: bark(165.0, 0.17, 1.15, 0.92), muzzle: vec3(0.0, 0.066, 0.436), support: vec3(0.016, 0.018, 0.158), eject: vec3(-0.028, 0.066, -0.115), ..NONE },
    Weapon { file: "dmr", name: "Nishonchi miltig‘i", slot: 5, grip: Some(Grip::Rifle), damage: 56.0, range: 260.0, near: 90.0, rate: 3.2, mag: 10, spare: 50, spread: 0.0012, hip: 0.03, bloom: 0.012, kick: 0.024, push: 80.0, pellets: 1, reload: 2.7, scope: 4.0, shell: Some((0.0056, 0.05, BRASS)), flash: 1.1, bark: bark(118.0, 0.23, 1.6, 1.05), muzzle: vec3(0.0, 0.076, 0.655), support: vec3(0.012, 0.04, 0.27), eject: vec3(-0.018, 0.073, 0.06), ..NONE },
    Weapon { file: "sniper", name: "Snayper miltig‘i", slot: 5, grip: Some(Grip::Rifle), damage: 96.0, range: 400.0, near: 220.0, rate: 0.75, mag: 5, spare: 25, spread: 0.0003, hip: 0.055, bloom: 0.02, kick: 0.055, push: 130.0, pellets: 1, reload: 3.2, scope: 8.0, cycle: true, shell: Some((0.006, 0.07, BRASS)), flash: 1.4, bark: bark(88.0, 0.32, 2.1, 1.2), muzzle: vec3(0.0, 0.07, 0.728), support: vec3(0.014, 0.012, 0.22), eject: vec3(-0.02, 0.078, 0.075), ..NONE },
    Weapon { file: "lmg", name: "Pulemyot", slot: 5, grip: Some(Grip::Rifle), damage: 31.0, range: 190.0, near: 50.0, rate: 12.0, auto: true, mag: 100, spare: 200, spread: 0.009, hip: 0.014, bloom: 0.0042, kick: 0.0125, push: 58.0, pellets: 1, reload: 5.2, shell: Some((0.0056, 0.045, BRASS)), flash: 1.15, bark: bark(122.0, 0.21, 1.4, 1.05), muzzle: vec3(0.0, 0.076, 0.67), support: vec3(0.014, 0.018, 0.29), eject: vec3(-0.026, 0.06, 0.07), ..NONE },
    Weapon { file: "frag", name: "Granata", slot: 6, grip: Some(Grip::Throw), throws: Some(Thrown::Frag), damage: 135.0, radius: 8.5, fuse: 3.0, mag: 3, push: 330.0, muzzle: vec3(0.0, 0.0, 0.03), ..NONE },
    Weapon { file: "smoke", name: "Tutun granatasi", slot: 6, grip: Some(Grip::Throw), throws: Some(Thrown::Smoke), radius: 4.2, lasts: 15.0, fuse: 1.8, mag: 3, muzzle: vec3(0.0, 0.0, 0.03), ..NONE },
    Weapon { file: "flash", name: "Yorug‘lik granatasi", slot: 6, grip: Some(Grip::Throw), throws: Some(Thrown::Flash), radius: 16.0, fuse: 1.6, mag: 3, muzzle: vec3(0.0, 0.0, 0.03), ..NONE },
];
pub fn arm(id: u8) -> &'static Weapon { &ARMS[(id as usize).min(ARMS.len() - 1)] }

#[cfg(test)]
mod tests {
    use super::*;

    /// The browser's own list, read from `weapons.js`: the same weapons with the same force
    #[test]
    fn same_as_on_the_site() {
        let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../public/city/combat/weapons.js")).expect("weapons.js");
        let mut n = 0;
        for line in js.lines().filter(|l| l.starts_with("  ") && l.contains("name:")) {
            let id = line.trim().split(':').next().unwrap();
            let w = &ARMS[n];
            assert!(id == w.file || id == "fists" && n == 0, "{id} is not number {n}");
            let inside = line.split_once('{').unwrap().1;
            let num = |key: &str| inside.split(&format!(" {key}: ")).nth(1).map(|s| s.split([',', ' ', '}']).next().unwrap().parse::<f32>().unwrap()).unwrap_or(0.0);
            for (key, have) in [("slot", w.slot as f32), ("damage", w.damage), ("reach", w.reach), ("rate", w.rate), ("range", w.range), ("near", w.near), ("mag", w.mag as f32), ("spare", w.spare as f32), ("spread", w.spread), ("hip", w.hip), ("bloom", w.bloom), ("kick", w.kick), ("push", w.push), ("pellets", w.pellets as f32), ("reload", w.reload), ("scope", w.scope), ("flash", w.flash), ("radius", w.radius), ("fuse", w.fuse), ("lasts", w.lasts)] { assert!((num(key) - have).abs() < 1e-6, "{id}.{key}: {} there, {have} here", num(key)); }
            assert_eq!((line.contains("auto: true"), line.contains("cuts: true"), line.contains("pump: true"), line.contains("cycle: true"), line.contains("shells: true")), (w.auto, w.cuts, w.pump, w.cycle, w.shells), "{id}");
            n += 1;
        }
        assert_eq!(n, ARMS.len());
    }
}
