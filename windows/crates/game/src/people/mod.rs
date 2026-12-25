//! People: the player, the others on the network and everybody in the street are all a `Person` and move by the same rules.
//! Whoever wants a person to do something fills in `Person::want`, or calls `enter`, `leave`, `hurt` or `knock` of its `body`, before `Move`;
//! what came of it is told afterwards by `Happened`.

pub mod attire;
pub mod body;
pub mod crowd;
pub mod doors;
mod fall;
pub mod hero;
pub mod looks;
pub mod motion;
pub mod matching;
mod moves;
pub mod rig;
pub mod tablet;
pub mod theft;

pub use crate::car::{Ride, Vehicle};
use crate::car::Driving;
use crate::garage::Shown;
use crate::city::{Eye, Town};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::math::DVec3;
use bevy::prelude::*;
use body::{Body, Event, Mode, Paces, Want};
use looks::{Looks, Model, WHO};
use moves::Library;
use rig::Rig;
use std::sync::Arc;

/// Chance, the same after the same seed
#[derive(Clone, Copy, Debug)]
pub struct Dice(u32);
impl Dice {
    pub fn new(seed: u32) -> Dice { let mut d = Dice(seed.wrapping_mul(0x9e37_79b9) | 1); for _ in 0..3 { d.roll(); } d }
    /// 0 to 1
    pub fn roll(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / (1 << 24) as f32 }
    pub fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.roll() }
    pub fn below(&mut self, n: usize) -> usize { ((self.roll() * n as f32) as usize).min(n - 1) }
}

/// Recordings and what was worked out from them, one copy for everybody
#[derive(Resource)]
pub struct Moves(pub Arc<Library>);

#[derive(Component)]
#[component(on_remove = forget)]
pub struct Person {
    pub body: Body, pub want: Want, pub look: u8,
    /// Moved by another player's game: nothing here knocks them over
    pub remote: bool,
    pub joints: Vec<Entity>, /// kept so that the look is not forgotten while somebody has it
    _model: Arc<Model>, late: f32,
}
/// The bones are not under the person in the scene, because they are placed directly; they go when the person goes
fn forget(mut world: DeferredWorld, on: HookContext) {
    let joints = std::mem::take(&mut world.get_mut::<Person>(on.entity).unwrap().joints);
    let mut commands = world.commands();
    for j in joints { commands.entity(j).despawn(); }
}

/// Medics are on their way to this person: nobody else takes them off the street
#[derive(Component)]
pub struct Claimed;

/// Something that a person did or that was done to them, in the last step
#[derive(Message, Clone, Copy, Debug)]
pub struct Happened { pub who: Entity, pub at: Vec3, pub what: Event }

/// Filling in what people want, then moving them, then using what came of it
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum People { Think, Move, After }

pub struct PeoplePlugin;
impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        let motion = motion::load();
        // any grown person's joints do for what is worked out for everybody
        let rig = Rig::new(&motion, &motion.rest, 1.0);
        let library = Library::new(motion, &rig);
        app.insert_resource(Moves(Arc::new(library))).init_resource::<Looks>().add_message::<Happened>()
            .configure_sets(Update, (People::Think, People::Move, People::After).chain().after(Driving))
            .add_systems(Update, (looks::arrive, warm).before(People::Think))
            .add_systems(Update, (step, (show, doors)).chain().in_set(People::Move));
        hero::plugin(app);
        crowd::plugin(app);
        tablet::plugin(app);
        theft::plugin(app);
    }
}

/// Somebody new on the stage. `size`: 1 is 1.78 m
pub fn spawn(commands: &mut Commands, moves: &Moves, model: Arc<Model>, look: u8, size: f32, paces: Paces, seed: u32, place: DVec3, heading: f32) -> Entity {
    let woman = WHO[look as usize % WHO.len()].woman();
    let rig = Rig::new(&moves.0.motion, &model.joints, size);
    let walks = &moves.0.ways.walks[woman as usize];
    let walk = (paces.0[1] < 4.0).then(|| walks[Dice::new(seed).below(walks.len())]);
    let mut body = Body::new(&moves.0, rig, woman, walk, paces, seed);
    if looks::medic(look) { body.care = Some(Box::default()); }
    if look == *looks::OFFICER { body.tablet = Some(Box::new(tablet::Tablet::new(&body.rig))); }
    body.stand(place, heading);
    let joints: Vec<Entity> = (0..motion::N).map(|_| commands.spawn(GlobalTransform::default()).id()).collect();
    let person = commands.spawn((Transform::from_translation(place.as_vec3()), Visibility::default())).id();
    looks::wear(commands, person, &model, &joints);
    commands.entity(person).insert(Person { body, want: default(), look, remote: false, joints, _model: model, late: 0.0 });
    person
}

/// The same person in other clothes. What was worn until now is given back: it stays for a moment, until the new things are on the graphics card
pub fn redress(commands: &mut Commands, e: Entity, p: &mut Person, model: Arc<Model>) { looks::wear(commands, e, &model, &p.joints); p._model = model; }

/// Everybody moves; far away or behind the camera less often, but by the same rules
fn step(time: Res<Time>, town: Res<Town>, eye: Res<Eye>, camera: Query<&Transform, (With<Camera3d>, Without<Person>)>, rides: Query<(Entity, &Ride)>, mut people: Query<(Entity, &mut Person)>, mut told: MessageWriter<Happened>, mut frame: Local<u32>) {
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    *frame = frame.wrapping_add(1);
    let cars: Vec<Vehicle> = rides.iter().map(|r| r.1.vehicle).collect();
    let ahead = camera.single().map_or(Vec3::Z, |t| *t.forward());
    let (city, eye, frame) = (&town.ground(), eye.0, *frame);
    people.par_iter_mut().for_each(|(e, mut p)| {
        let p = &mut *p;
        p.late += dt;
        let to = p.body.place.as_vec3() - eye;
        let d = to.length();
        let busy = p.body.in_car() || matches!(p.body.mode, Mode::Fall | Mode::ToCar | Mode::Pull | Mode::Pulled) || p.remote;
        let every = if busy || d < 8.0 { 1 } else if to.dot(ahead) < d * 0.3 { 6 } else if d > 45.0 { 3 } else if d > 25.0 { 2 } else { 1 };
        if !(frame.wrapping_add(e.index_u32())).is_multiple_of(every) { return; }
        let late = std::mem::take(&mut p.late);
        let near: Vec<Vehicle> = if p.remote { Vec::new() } else { let at = p.body.chest(); cars.iter().filter(|c| c.place.distance_squared(at) < (c.size.y as f64 / 2.0 + 6.0 + c.speed.length() as f64 * 0.1).powi(2)).copied().collect() };
        let ride = p.body.seat.and_then(|s| rides.get(s.car).ok()).map(|r| r.1);
        p.body.near = d < 40.0;
        p.body.step(late, &p.want, city, &near, ride);
        p.want.jump = false;
    });
    for (who, mut p) in &mut people { if !p.body.events.is_empty() { let at = p.body.chest().as_vec3(); for what in p.body.events.drain(..) { told.write(Happened { who, at, what }); } } }
}

/// Bones to the graphics card
fn show(mut people: Query<(&Person, &mut Transform)>, mut joints: Query<&mut GlobalTransform, Without<Person>>) {
    for (p, mut t) in &mut people {
        let (at, turn) = p.body.root;
        *t = Transform::from_translation(at.as_vec3()).with_rotation(turn);
        for (k, e) in p.joints.iter().enumerate() { if let Ok(mut j) = joints.get_mut(*e) { *j = GlobalTransform::from(*t * p.body.rig.joint(k, &p.body.shape)); } }
    }
}

/// The driver's door follows the hand of whoever opens it
fn doors(people: Query<&Person>, mut cars: Query<(Entity, &mut Shown)>) {
    for (e, mut s) in &mut cars {
        let to = people.iter().filter(|p| p.body.seat.is_some_and(|s| s.car == e) && p.body.by == 0).map(|p| p.body.door).fold(0.0, f32::max);
        if s.door != to { s.door = to; }
    }
}

/// Behind the loading screen two people stand before the camera, so that their shaders are ready before the game begins
#[derive(Component)]
struct Dummy;
fn warm(mut commands: Commands, mode: Res<State<crate::ui::Mode>>, moves: Res<Moves>, mut looks: ResMut<Looks>, camera: Query<&Transform, With<Camera3d>>, mut dummies: Query<(Entity, &mut Person), With<Dummy>>) {
    if *mode.get() != crate::ui::Mode::Loading { for (e, _) in &dummies { commands.entity(e).despawn(); } return; }
    let Ok(t) = camera.single() else { return };
    if dummies.is_empty() && let Some(m) = looks.get(0, true) {
        for i in 0..2 { let e = spawn(&mut commands, &moves, m.clone(), 0, 1.0, body::HERO, i, DVec3::ZERO, 0.0); commands.entity(e).insert(Dummy); }
    }
    for (i, (_, mut p)) in dummies.iter_mut().enumerate() { let at = (t.translation + t.forward() * [4.0, 20.0][i % 2] - Vec3::Y).as_dvec3(); p.remote = true; p.body.stand(at, 0.0); }
}
impl Looks { /// The main character is there, so the game can begin
    pub fn begun(&mut self) -> bool { self.get(0, true).is_some() } }

/// A place on the pavement near a point: beside a road, free, on the ground. `side`: metres from the kerb
pub fn pavement(town: &Town, x: f64, z: f64, side: f64) -> Option<DVec3> {
    use shared::physics::World as _;
    let (mut x, mut z) = (x, z);
    for _ in 0..6 {
        let e = edge(town, x, z)?;
        if (e - side).abs() < 0.5 {
            let y = town.city.height_at(x, z, 0.0);
            return (y.abs() < 0.4 && town.city.collide(x, z, 0.5, y + 0.9).is_none()).then_some(DVec3::new(x, y, z));
        }
        let g = slope(town, x, z)?;
        x += g[0] * (side - e);
        z += g[1] * (side - e);
    }
    None
}
/// Metres outside the edge of the nearest road
pub fn edge(town: &Town, x: f64, z: f64) -> Option<f64> { town.city.road_at(x, z, 0.0).map(|(r, d)| d - r.width as f64 / 2.0) }
/// The way that leads away from the road
pub fn slope(town: &Town, x: f64, z: f64) -> Option<[f64; 2]> {
    const H: f64 = 0.6;
    let (x, z) = (edge(town, x + H, z)? - edge(town, x - H, z)?, edge(town, x, z + H)? - edge(town, x, z - H)?);
    let l = x.hypot(z);
    (l > 0.15).then(|| [x / l, z / l])
}


#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::car::KINDS;
    use body::{HERO, Pace, Seat};
    use shared::physics::{Hit, Surface, World as Ground};

    struct Flat;
    impl Ground for Flat {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }
    const DT: f32 = 1.0 / 60.0;

    fn library() -> &'static (Rig, Arc<Library>) {
        static ONE: std::sync::OnceLock<(Rig, Arc<Library>)> = std::sync::OnceLock::new();
        ONE.get_or_init(|| { let motion = motion::load(); let rig = Rig::new(&motion, &motion.rest, 1.0); let lib = Arc::new(Library::new(motion, &rig)); (rig, lib) })
    }
    pub fn somebody() -> Body {
        let (rig, lib) = library();
        let mut b = Body::new(lib, rig.clone(), false, None, HERO, 5);
        b.stand(DVec3::ZERO, 0.0);
        b
    }
    fn whole(b: &Body) { for (p, d) in b.shape.p.iter().zip(&b.shape.d) { assert!(p.is_finite() && p.length() < 6.0 && (d.length() - 1.0).abs() < 1e-3, "{p} {d} in {:?}", b.mode); } }

    /// Every joint sixty times a second, for looking at the movement: cargo test dump -- --ignored
    #[test] #[ignore]
    fn deaths() {
        for (what, pace, go) in [("standing", Pace::Walk, 0.0), ("walking", Pace::Walk, 1.0), ("running", Pace::Run, 1.0), ("sprinting", Pace::Sprint, 1.0)] {
            let mut high = 0; let mut list = String::new();
            for n in 0..16 {
                let mut b = somebody();
                for _ in 0..(90 + n * 7) { b.step(DT, &Want { go: Vec2::Y * go, pace, ..default() }, &Flat, &[], None); }
                let a = n as f32 * 0.3927;
                b.hurt(1000.0, Vec3::new(a.sin(), 0.0, a.cos()));
                for _ in 0..60 * 6 { b.step(DT, &default(), &Flat, &[], None); }
                let h = b.joint(0).y; let c = b.joint(3).y;
                if h > 0.3 || c > 0.4 { high += 1; }
                list += &format!(" {:.2}/{:.2}", h, c);
            }
            println!("RES {what}: {high} of 16 rest with hips over 0.30 m or chest over 0.40 m | hips/chest:{list}");
        }
        let k = &KINDS[0];
        for n in 0..12 {
            let mut b = somebody();
            let a = n as f64 * 0.5236;
            let vehicle = Vehicle { place: DVec3::ZERO, heading: 0.4, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
            let ride = Ride::test(vehicle, 0);
            b.stand(DVec3::new(a.sin() * 3.6, 0.0, a.cos() * 3.6), 0.0);
            if !b.enter(Seat { car: Entity::PLACEHOLDER, n: 0 }, &ride) { println!("RES enter from {n}: refused"); continue; }
            let (mut was, mut vel, mut pop, mut at, mut t) = (b.joint(5), DVec3::ZERO, 0.0f64, 0.0, 0.0f32);
            while b.mode != Mode::Seat && t < 6.0 { let m = b.mode; b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); let v = b.joint(5) - was; let j = (v - vel).length(); if j > pop && t > 0.0 { pop = j; at = t; if j > 0.05 { println!("RES   head jumps {:.0} cm at {t:.2} s, {m:?} to {:?}", j * 100.0, b.mode); } } was = b.joint(5); vel = v; t += DT; }
            println!("RES enter from {:.0} deg: in after {t:.2} s, biggest head jump {:.0} cm at {at:.2}", a.to_degrees(), pop * 100.0);
        }
    }

    /// Gestures follow each other without a jerk, and one that is over starts anew
    #[test]
    fn gestures_follow_each_other() {
        let mut b = somebody();
        let lib = library().1.clone();
        let (mut was, mut speed, mut most) = ([DVec3::ZERO; motion::N], [DVec3::ZERO; motion::N], 0.0f64);
        for i in 0..3000 {
            if b.act_left() < 0.3 { let list = &lib.acts[0].says[i / 1000]; b.act = Some(list[(i / 97) % list.len()]); }
            b.step(DT, &default(), &Flat, &[], None);
            whole(&b);
            for j in 0..motion::N { let p = b.joint(j); let v = p - was[j]; if i > 2 { most = most.max((v - speed[j]).length()); } (was[j], speed[j]) = (p, v); }
        }
        assert!(most < 0.06, "a joint jumps {most} m");
    }

    /// Trees, lamps and streets are not in a building
    #[test]
    fn the_city_is_outside() {
        let (city, things, _) = crate::city::ground();
        let t = std::time::Instant::now();
        let wrong: Vec<_> = things.iter().step_by(things.len() / 1500).filter(|p| city.inside(p[0], p[1])).collect();
        println!("RES {} of 1500 trees and lamps are in buildings, {:?} each, {:?}", wrong.len(), t.elapsed() / 1500, &wrong[..wrong.len().min(8)]);
        assert!(wrong.len() < 15);
        let out = wrong.iter().filter(|p| city.way_out(p[0], p[1]).is_some()).count();
        assert_eq!(out, wrong.len());
    }

    /// What sixty walking people cost a picture
    #[test] #[ignore]
    fn cost() {
        let t = std::time::Instant::now();
        let mut all: Vec<Body> = (0..60).map(|i| { let (rig, lib) = library(); let mut b = Body::new(lib, rig.clone(), i % 2 == 1, Some(lib.ways.walks[i % 2][i % 3]), body::STREET, i as u32); b.stand(DVec3::new(i as f64 * 3.0, 0.0, 0.0), i as f32); b.near = i < 20; b }).collect();
        println!("RES sixty bodies made in {:?}", t.elapsed());
        for (what, go) in [("standing", Vec2::ZERO), ("walking", Vec2::Y)] {
            let (mut all_t, mut worst) = (0.0f32, 0.0f32);
            for f in 0..600 {
                let t = std::time::Instant::now();
                for (i, b) in all.iter_mut().enumerate() { let a = (f / 90 + i) as f32; let go = if go == Vec2::ZERO { go } else { Vec2::new(a.sin(), a.cos()) }; b.step(DT, &Want { go, pace: Pace::Walk, ..default() }, &Flat, &[], None); b.events.clear(); }
                let e = t.elapsed().as_secs_f32() * 1000.0; all_t += e; worst = worst.max(e);
            }
            println!("RES {what}: {:.2} ms a picture for sixty, worst {worst:.2}", all_t / 600.0);
        }
        println!("RES {:?} takes and moments", all[0].lib_size());
    }

    #[test] #[ignore]
    fn dump() {
        use std::io::Write;
        let mut f = std::fs::File::create(std::env::var("TG_MOTION").unwrap_or("motion.txt".into())).unwrap();
        writeln!(f, "parent {}", motion::load().parent.iter().map(|p| if *p == motion::NO_PARENT { -1 } else { *p as i64 }.to_string()).collect::<Vec<_>>().join(" ")).unwrap();
        let k = &KINDS[0];
        let w = |x: f32, y: f32, pace| Want { go: Vec2::new(x, y), pace, ..default() };
        let mut rec = |name: &str, b: &mut Body, secs: f32, want: Want, cars: &[Vehicle], ride: Option<&Ride>| {
            for i in 0..(secs / DT) as usize {
                let mut q = want; q.jump = want.jump && i == 0;
                b.step(DT, &q, &Flat, cars, ride);
                b.events.clear();
                write!(f, "{name} {:?}{} {:.4} {:.4} {:.4} {:.4} {:.4}", b.mode, b.what(), b.place.x, b.place.y, b.place.z, b.heading, b.speed).unwrap();
                for j in 0..motion::N { let p = b.joint(j); write!(f, " {:.4} {:.4} {:.4}", p.x, p.y, p.z).unwrap(); }
                writeln!(f).unwrap();
            }
        };
        let mut b = somebody();
        rec("idle", &mut b, 4.0, default(), &[], None);
        rec("walk", &mut b, 3.0, w(0.0, 1.0, Pace::Walk), &[], None);
        rec("run", &mut b, 3.0, w(0.0, 1.0, Pace::Run), &[], None);
        rec("sprint", &mut b, 3.0, w(0.0, 1.0, Pace::Sprint), &[], None);
        rec("stop", &mut b, 2.0, default(), &[], None);
        rec("walk2", &mut b, 2.0, w(0.0, 1.0, Pace::Walk), &[], None);
        rec("turn180walk", &mut b, 2.0, w(0.0, -1.0, Pace::Walk), &[], None);
        rec("run2", &mut b, 2.0, w(0.0, -1.0, Pace::Run), &[], None);
        rec("turn180run", &mut b, 2.0, w(0.0, 1.0, Pace::Run), &[], None);
        rec("turn90run", &mut b, 2.0, w(1.0, 0.0, Pace::Run), &[], None);
        rec("sprint2", &mut b, 2.0, w(1.0, 0.0, Pace::Sprint), &[], None);
        rec("turn180sprint", &mut b, 2.0, w(-1.0, 0.0, Pace::Sprint), &[], None);
        rec("jumprun", &mut b, 1.5, Want { jump: true, ..w(-1.0, 0.0, Pace::Run) }, &[], None);
        rec("stop2", &mut b, 1.5, default(), &[], None);
        rec("jumpstand", &mut b, 1.5, Want { jump: true, ..default() }, &[], None);
        b.stand(DVec3::ZERO, 0.0);
        rec("idle3", &mut b, 0.5, default(), &[], None);
        let vehicle = Vehicle { place: DVec3::new(-3.0, 0.0, 1.0), heading: 0.4, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
        let ride = Ride::test(vehicle, 0);
        b.stand(ride.vehicle.outside(k.cabin.door(0) * 1.4), 0.0);
        b.enter(Seat { car: Entity::PLACEHOLDER, n: 0 }, &ride);
        rec("enter", &mut b, 2.2, default(), &[vehicle], Some(&ride));
        b.leave(&ride);
        rec("leave", &mut b, 2.0, default(), &[vehicle], Some(&ride));
        b.stand(DVec3::ZERO, 0.0);
        rec("idle4", &mut b, 0.5, default(), &[], None);
        b.knock(Vec3::new(3.0, 1.0, 2.0));
        rec("knock", &mut b, 7.0, default(), &[], None);
        b.hurt(1000.0, Vec3::X);
        rec("die", &mut b, 3.0, default(), &[], None);
    }

    /// A street that climbs three metres in ten, forever
    struct Hill;
    impl Ground for Hill {
        fn height_at(&self, _: f64, z: f64, _: f64) -> f64 { z * 0.3 }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }

    /// Moving behind a pistol and on a slope: how far the hands go in a frame, how high the lower toe is and how much it slides
    #[test]
    fn behind_a_weapon_and_uphill() {
        fn go(name: &str, b: &mut Body, x: f32, z: f32, pace: Pace, aim: bool, secs: f32, land: &(dyn Ground + Sync)) -> (f32, f32, f32) {
            let toes = [0, 1].map(|s| motion::bone::side(motion::bone::TOE, s));
            let hands = [0, 1].map(|s| motion::bone::side(motion::bone::HAND, s));
            if let Some(h) = &mut b.hold { h.aiming = aim; h.target = b.place + if name == "close" { DVec3::new(0.6, 1.2, 1.0) } else { DVec3::new(0.0, 1.4, 20.0) }; }
            let want = Want { go: Vec2::new(x, z), pace, face: aim.then_some(0.0), ..default() };
            let (mut most, mut second, mut high, mut slides) = (0.0f32, 0.0f32, f32::MIN, vec![]);
            let mut last: Option<([Vec3; 2], [DVec3; 2])> = None;
            let mut was = [0.0f32; 2];
            for i in 0..(secs / DT) as usize {
                b.step(DT, &want, land, &[], None);
                b.events.clear();
                whole(b);
                let h = hands.map(|k| (b.joint(k) - b.place).as_vec3());
                let t = toes.map(|k| b.joint(k));
                let over = |p: DVec3| (p.y - land.height_at(p.x, p.z, 0.0)) as f32;
                if let Some((h0, t0)) = last {
                    for s in 0..2 { let v = h[s].distance(h0[s]); most = most.max(v); if i > 1 { second = second.max(v - was[s]); } was[s] = v; }
                    let low = if over(t[0]) < over(t[1]) { 0 } else { 1 };
                    high = high.max(over(t[low]));
                    slides.push((t[low] - t0[low]).with_y(0.0).length() as f32 / DT);
                }
                last = Some((h, t));
            }
            slides.sort_by(f32::total_cmp);
            let slide = slides[slides.len() * 3 / 4];
            println!("{name:10} {:?} v {:.1} hand most {:.0} cm, gains {:.0} cm a frame; lower toe up to {:.1} cm, slides p50 {:.2} p75 {slide:.2} m/s", b.what(), b.speed, most * 100.0, second * 100.0, high * 100.0, slides[slides.len() / 2]);
            (second, high, slide)
        }
        for woman in [false, true] {
            let (rig, lib) = library();
            let mut b = Body::new(lib, rig.clone(), woman, None, HERO, 5);
            b.stand(DVec3::ZERO, 0.0);
            let mut h = crate::arms::hold::Hold::new(rig);
            h.take(crate::arms::kinds::ARMS.iter().position(|a| a.grip == Some(crate::arms::kinds::Grip::Pistol)).unwrap() as u8);
            b.hold = Some(Box::new(h));
            go("idle", &mut b, 0.0, 0.0, Pace::Run, false, 1.5, &Flat);
            for (name, x, z, aim) in [("raise", 0.0, 0.0, true), ("close", 0.0, 0.0, true), ("far", 0.0, 0.0, true), ("lower", 0.0, 0.0, false), ("run", 0.0, 1.0, false), ("run aim", 0.0, 1.0, true), ("run lower", 0.0, 1.0, false)] {
                let (gain, ..) = go(name, &mut b, x, z, Pace::Run, aim, 0.8, &Flat);
                assert!(gain < 0.08, "{name}: hands start with a jerk");
            }
            for (name, x, z) in [("side", 1.0, 0.0), ("diagonal", 0.7, 0.7), ("back", 0.0, -1.0), ("ahead", 0.0, 1.0)] {
                go(name, &mut b, x, z, Pace::Run, true, 1.0, &Flat);
                let (_, high, slide) = go(name, &mut b, x, z, Pace::Run, true, 3.0, &Flat);
                assert!(slide < 0.1 && high < 0.1, "{name}: no foot on the ground");
            }
            b.hold = None;
            for (name, z) in [("uphill", 1.0), ("downhill", -1.0)] {
                b.stand(DVec3::ZERO, 0.0);
                go(name, &mut b, 0.0, z, Pace::Walk, false, 1.0, &Hill);
                go(name, &mut b, 0.0, z, Pace::Walk, false, 3.0, &Hill);
            }
        }
    }

    /// A wall along the driver's side of a car, and one on the other side as well if wanted
    struct Alley(f64, f64);
    impl Ground for Alley {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn collide(&self, x: f64, z: f64, r: f64, _: f64) -> Option<Hit> {
            for w in [self.0, self.1] { let d = x - w; if d.abs() < r { let n = if d < 0.0 { -1.0 } else { 1.0 }; return Some(Hit { x: w + r * n, z, nx: n, nz: 0.0 }); } }
            None
        }
        fn crosses(&self, a: [f64; 2], b: [f64; 2], _: f64) -> bool { [self.0, self.1].iter().any(|w| (a[0] < *w) != (b[0] < *w)) }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }
    #[test]
    fn never_out_into_a_wall() {
        let k = &KINDS[0];
        let w = k.cabin.size.x as f64 / 2.0;
        let vehicle = Vehicle { place: DVec3::ZERO, heading: 0.0, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
        let ride = Ride::test(vehicle, 0);
        let seat = Seat { car: Entity::PLACEHOLDER, n: 0 };
        for (city, side) in [(Alley(w + 0.15, 99.0), -1.0), (Alley(99.0, -w - 0.15), 1.0), (Alley(w + 0.15, -w - 0.15), 0.0)] {
            let mut b = somebody();
            b.sit(seat);
            b.step(DT, &default(), &city, &[vehicle], Some(&ride));
            assert!(b.leave(&ride));
            let mut jump = 0.0f64;
            let mut was = b.joint(5);
            for _ in 0..180 { b.step(DT, &default(), &city, &[vehicle], Some(&ride)); whole(&b); jump = jump.max(b.joint(5).distance(was)); was = b.joint(5); }
            if side == 0.0 { assert_eq!(b.mode, Mode::Seat); continue; }
            assert!(b.mode == Mode::Walk && b.place.x * side > w && b.place.x < city.0 && b.place.x > city.1.min(-w - 9.0), "{side} {}", b.place);
            assert!(jump < 0.1, "{jump}");
            // and in again
            assert!(b.enter(seat, &ride));
            for _ in 0..240 { b.step(DT, &default(), &city, &[vehicle], Some(&ride)); whole(&b); }
            assert!(b.mode == Mode::Seat && b.joint(0).x > 0.0, "{:?} {}", b.mode, b.joint(0));
        }
    }

    #[test]
    fn a_medic_kneels_and_carries() {
        let mut b = somebody();
        b.care = Some(default());
        b.care.as_mut().unwrap().case = true;
        let mut run = |b: &mut Body, task, secs: f32| { b.care.as_mut().unwrap().task = task; for _ in 0..(secs / DT) as i32 { b.step(DT, &Want::default(), &Flat, &[], None); whole(b); } };
        run(&mut b, body::Task::None, 1.0);
        assert!(b.shape.p[motion::bone::HIPS].y > 0.8);
        for task in [body::Task::Tend, body::Task::Press] {
            run(&mut b, task, 3.0);
            let (hips, hand, case) = (b.shape.p[motion::bone::HIPS], b.shape.p[motion::bone::side(motion::bone::HAND, 1)], b.care.as_ref().unwrap().at);
            assert!((0.3..0.6).contains(&hips.y), "kneels: {hips}");
            assert!(hand.y < 0.45 && hand.z > 0.3, "the hand is on the patient: {hand}");
            assert!(case.y < 0.4, "the case stands on the ground: {case}");
        }
        run(&mut b, body::Task::None, 2.0);
        assert!(b.shape.p[motion::bone::HIPS].y > 0.8, "up again");
        // what a friend's game is told about them says the same
        let mut c = somebody();
        c.care = Some(default());
        b.care.as_mut().unwrap().task = body::Task::Push;
        c.noted(b.note(), (DVec3::ZERO, 0.0));
        assert!(c.care.as_ref().is_some_and(|c| c.task == body::Task::Push && c.case));
    }

    #[test]
    fn the_dead_go_on_the_stretcher_and_the_hurt_get_up() {
        let fallen = |ball: f32| { let mut b = somebody(); b.waits = true; b.wound(ball, Vec3::X); b.knock(Vec3::new(2.4, 0.6, 0.5)); for _ in 0..240 { b.step(DT, &Want::default(), &Flat, &[], None); } b };
        let mut b = fallen(200.0);
        assert!(!b.alive);
        b.bed = Some(body::Bed::new(DVec3::new(2.0, 0.0, 1.0), 1.0));
        for _ in 0..150 { b.step(DT, &Want::default(), &Flat, &[], None); whole(&b); }
        for i in [motion::bone::HIPS, motion::bone::HEAD, motion::bone::FOOT] { let y = b.shape.p[i].y; assert!((0.65..1.1).contains(&y), "lies on the mattress: {i} at {y}"); }
        assert!(b.place.distance(DVec3::new(2.0, 0.0, 1.0)) < 0.01);
        let mut b = fallen(82.0);
        assert!(b.alive && matches!(b.mode, body::Mode::Fall), "waits for help: {:?}", b.mode);
        b.revive(55.0, &Flat);
        for _ in 0..600 { b.step(DT, &Want::default(), &Flat, &[], None); whole(&b); }
        assert!(b.alive && b.health > 50.0 && matches!(b.mode, body::Mode::Walk), "on the feet: {:?}", b.mode);
    }

    #[test]
    fn walks_runs_and_jumps() {
        let mut b = somebody();
        for (pace, speed) in [(Pace::Walk, 1.4), (Pace::Run, 4.7), (Pace::Sprint, 8.0)] {
            let mut steps = 0;
            let mut slip = Vec::new();
            let mut was = [DVec3::ZERO; 2];
            for i in 0..240 {
                b.step(DT, &Want { go: Vec2::Y, pace, ..default() }, &Flat, &[], None);
                whole(&b);
                let toes = [bone_toe(&b, 0), bone_toe(&b, 1)];
                // whichever foot is lower stands still on the ground
                let low = (toes[1].y < toes[0].y) as usize;
                if i > 120 && toes[low].y < 0.05 { slip.push(((toes[low] - was[low]).with_y(0.0).length() / DT as f64) as f32); }
                was = toes;
                if i > 120 { steps += b.events.iter().filter(|e| matches!(e, Event::Foot(_))).count(); }
                b.events.clear();
            }
            slip.sort_by(f32::total_cmp);
            println!("{pace:?}: {:.2} m/s, {steps} steps in 2 s, a standing foot moves {:.2} m/s", b.speed, slip[slip.len() / 2]);
            assert!(slip[slip.len() / 2] < speed * 0.2);
            assert!((b.speed - speed).abs() < 0.1 && (3..14).contains(&steps), "{pace:?} {} {steps}", b.speed);
        }
        let mut high = 0.0f64;
        for i in 0..120 { b.step(DT, &Want { go: Vec2::Y, jump: i == 0, ..default() }, &Flat, &[], None); high = high.max(b.place.y); whole(&b); }
        assert!((0.3..0.7).contains(&high) && b.grounded, "{high}");
    }
    fn bone_toe(b: &Body, s: usize) -> DVec3 { b.root.0 + (b.root.1 * b.shape.p[motion::bone::side(motion::bone::TOE, s)]).as_dvec3() }

    #[test]
    fn gets_in_and_out_in_time() {
        let mut b = somebody();
        let k = &KINDS[0];
        let vehicle = Vehicle { place: DVec3::new(-3.0, 0.0, 1.0), heading: 0.4, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
        for n in 0..4 {
            let ride = Ride::test(vehicle, 0);
            let seat = Seat { car: Entity::PLACEHOLDER, n };
            b.stand(ride.vehicle.outside(k.cabin.door(n) * 1.4), 0.0);
            assert!(b.enter(seat, &ride));
            let mut t = 0.0;
            let mut door = 0.0f32;
            while b.mode != Mode::Seat { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); whole(&b); door = door.max(b.door); t += DT; assert!(t < 4.0, "seat {n}: {:?} {}", b.mode, b.place); }
            println!("seat {n}: in after {t:.2} s");
            assert!(door > 0.95 && b.door == 0.0);
            // the head is under the roof, the hands of the driver are on the wheel
            let head = b.shape.p[motion::bone::HEAD];
            assert!(head.y < k.cabin.size.z - 0.12 && head.x.abs() < 0.55 && head.x.signum() == k.cabin.side(n), "{head}");
            for _ in 0..24 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); } // from the door to the wheel
            if n == 0 { for s in 0..2 { let h = b.shape.p[motion::bone::side(motion::bone::HAND, s)]; assert!(h.distance(k.cabin.wheel) < 0.32, "{h}"); } }
            assert!(b.leave(&ride));
            let mut t = 0.0;
            while b.mode != Mode::Walk { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); whole(&b); t += DT; }
            assert!((1.0..1.5).contains(&t), "{t}");
            assert!(vehicle.blocks(b.place).is_none() || b.place.distance(vehicle.outside(k.cabin.door(n))) < 0.1);
        }
    }

    /// Onto a motorcycle, one that stands and one that lies, the hands and feet where they belong, and off again; thrown off, the rider flies on and gets up
    #[test]
    fn rides_a_motorcycle() {
        use motion::bone::{FOOT, HAND, HEAD, HIPS, side};
        let kind = crate::car::kind("jawa");
        let k = &KINDS[kind as usize];
        let bike = k.cabin.bike.unwrap();
        let vehicle = Vehicle { place: DVec3::new(-3.0, 0.0, 1.0), heading: 0.4, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
        let seat = Seat { car: Entity::PLACEHOLDER, n: 0 };
        for lies in [false, true] {
            let mut b = somebody();
            let mut ride = Ride::test(vehicle, kind);
            let lean = |a: f32| Quat::from_rotation_y(0.4) * Quat::from_rotation_z(-a);
            ride.turn = lean(if lies { 1.45 } else { 0.17 });
            b.stand(ride.vehicle.outside(k.cabin.door(0) * 2.2), 0.0);
            assert!(b.enter(seat, &ride));
            let (mut t, mut up, mut jump, mut was) = (0.0, None, 0.0f32, b.joint(HEAD));
            while b.mode != Mode::Seat {
                if b.picks_up() { up = Some(t); }
                if lies { ride.turn = lean(1.45 * (1.0 - up.map_or(0.0, |u: f32| ((t - u) / 0.95).min(1.0)))); }
                b.step(DT, &default(), &Flat, &[vehicle], Some(&ride));
                whole(&b);
                jump = jump.max(b.joint(HEAD).distance(was) as f32 / DT);
                was = b.joint(HEAD);
                t += DT;
                assert!(t < 5.0, "{:?}", b.mode);
            }
            println!("lies {lies}: rides after {t:.2} s, the head at most {jump:.1} m/s");
            assert!(up.is_some() == lies && jump < 4.0);
            // rolling, leaning to the left with turned bars
            ride.vehicle.speed = Quat::from_rotation_y(0.4) * Vec3::Z * 12.0;
            (ride.turn, ride.steer) = (lean(0.35), 0.2);
            for _ in 0..90 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); whole(&b); }
            let inside = |k: usize| ride.turn.inverse() * (b.joint(k) - ride.vehicle.place).as_vec3();
            let (head, q) = ride.bars(bike);
            for (s, m) in [(0, 1.0f32), (1, -1.0)] {
                let grip = head + q * (Vec3::new(m * bike.grip[0] as f32, bike.grip[1] as f32, bike.grip[2] as f32) - head);
                assert!(inside(side(HAND, s)).distance(grip) < 0.13, "hand {s}: {} {grip}", inside(side(HAND, s)));
                assert!((inside(side(FOOT, s)).y - 0.37).abs() < 0.08 && inside(side(FOOT, s)).x * m > 0.15, "foot {s}: {}", inside(side(FOOT, s)));
            }
            assert!(inside(HIPS).x.abs() < 0.05 && inside(HEAD).y > 1.3, "{} {}", inside(HIPS), inside(HEAD));
            if lies { // thrown off
                b.thrown(&ride, ride.vehicle.speed);
                let from = b.place;
                for _ in 0..60 * 12 { b.step(DT, &default(), &Flat, &[], None); whole(&b); }
                println!("lay {:.1} m further, health {:.0}", b.place.distance(from), b.health);
                assert!(b.alive && b.mode == Mode::Walk && b.place.distance(from) > 3.0);
            } else {
                (ride.vehicle.speed, ride.turn, ride.steer) = (Vec3::ZERO, lean(0.0), 0.0);
                for _ in 0..60 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); }
                assert!(b.joint(side(FOOT, 0)).y < 0.14, "the left foot is on the road: {} {:?} at {}, stretched {:.2}", b.joint(side(FOOT, 0)), b.root, b.joint(side(motion::bone::THIGH, 0)), b.joint(side(FOOT, 0)).distance(b.joint(side(motion::bone::THIGH, 0))));
                assert!(b.leave(&ride));
                let mut t = 0.0;
                while b.mode != Mode::Walk { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); whole(&b); t += DT; }
                assert!((1.0..1.5).contains(&t) && b.place.distance(vehicle.outside(k.cabin.door(0))) < 0.1, "{t}");
            }
        }
    }

    /// The feet stay on the pedals while they turn, sitting and in a sprint, which tires; standing, the left foot is on the road
    #[test]
    fn pedals_a_bicycle() {
        use motion::bone::{FOOT, HEAD, side};
        let kind = crate::car::kind("chigirtka");
        let k = &KINDS[kind as usize];
        let l = k.cabin.bike.unwrap().legs.as_ref().unwrap();
        let vehicle = Vehicle { place: DVec3::new(-3.0, 0.0, 1.0), heading: 0.4, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
        let (mut b, mut ride) = (somebody(), Ride::test(vehicle, kind));
        b.stand(ride.vehicle.outside(k.cabin.door(0) * 2.2), 0.0);
        assert!(b.enter(Seat { car: Entity::PLACEHOLDER, n: 0 }, &ride));
        for _ in 0..240 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); whole(&b); }
        assert!(b.mode == Mode::Seat && b.joint(side(FOOT, 0)).y < 0.14, "{:?} {}", b.mode, b.joint(side(FOOT, 0)));
        let mut heads = [0.0f32; 2];
        for (i, load) in [0.2, 1.0].into_iter().enumerate() {
            ride.load = load;
            ride.vehicle.speed = Quat::from_rotation_y(0.4) * Vec3::Z * 7.0;
            for n in 0..240 {
                ride.crank = (ride.crank + 0.14) % std::f32::consts::TAU;
                b.step(DT, &default(), &Flat, &[vehicle], Some(&ride));
                whole(&b);
                if n < 90 { continue; }
                heads[i] += b.joint(HEAD).y as f32 / 150.0;
                for (s, m) in [(0, 1.0f32), (1, -1.0)] {
                    let foot = ride.turn.inverse() * (b.joint(side(FOOT, s)) - ride.vehicle.place).as_vec3();
                    let pedal = Vec3::new(m * l.x as f32, l.at[1] as f32 - m * l.arm as f32 * ride.crank.sin(), l.at[2] as f32 + m * l.arm as f32 * ride.crank.cos());
                    assert!(foot.distance(pedal) < 0.23 && foot.y > pedal.y, "foot {s} at {:.2}: {foot} {pedal}", ride.crank);
                }
            }
        }
        println!("head at {heads:.2?}, breath {:.2}", b.swim.wind);
        assert!(heads[1] > heads[0] + 0.02 && b.swim.wind < 0.8 && !b.spent());
        for _ in 0..60 * 16 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); }
        assert!(b.spent() && b.pedal_tip().is_some());
        ride.load = 0.2;
        for _ in 0..60 * 16 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); }
        assert!(!b.spent());
        ride.vehicle.speed = Vec3::ZERO;
        assert!(b.leave(&ride));
        for _ in 0..90 { b.step(DT, &default(), &Flat, &[vehicle], Some(&ride)); whole(&b); }
        assert!(b.mode == Mode::Walk);
    }

    /// One opens the door, drags the driver out and sits down in their place, as theft.rs has it; in a low car as well as in a lorry
    #[test]
    fn drags_a_driver_out_and_drives_off() {
        for (kind, k) in KINDS.iter().enumerate().filter(|(_, k)| k.cabin.bike.is_none() && !k.entry.street.as_ref().is_some_and(|s| s.bus)) {
            let vehicle = Vehicle { place: DVec3::new(-3.0, 0.0, 1.0), heading: 0.4, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
            let ride = Ride::test(vehicle, kind as u8);
            let seat = Seat { car: Entity::PLACEHOLDER, n: 0 };
            let (mut thief, mut driver) = (somebody(), somebody());
            driver.sit(seat);
            thief.stand(vehicle.outside(k.cabin.door(0)), 0.0);
            assert!(thief.enter(seat, &ride));
            let (mut t, mut far, mut won) = (0.0, 0.0f64, 0.0);
            while thief.mode != Mode::Seat {
                (thief.grip, thief.soon) = (driver.in_car().then(|| driver.grasp()), false);
                if thief.tears() { thief.torn(); assert!(driver.pulled()); won = t; }
                for b in [&mut thief, &mut driver] { let r = b.seat.is_some().then_some(&ride); b.step(DT, &default(), &Flat, &[vehicle], r); whole(b); }
                if driver.mode == Mode::Fall { far = far.max(driver.place.distance(vehicle.place)); }
                t += DT;
                assert!(t < 5.0, "{}: {:?}", k.entry.id, thief.mode);
            }
            println!("{}: hands closed after {won:.2} s, sits after {t:.2} s, the driver lies {far:.1} m from the middle", k.entry.id);
            assert!((1.8..2.6).contains(&t) && won > 0.4 && driver.alive && (1.2..5.0).contains(&far), "{}", k.entry.id);
            for _ in 0..60 * 12 { driver.step(DT, &default(), &Flat, &[vehicle], None); whole(&driver); }
            assert!(driver.mode == Mode::Walk && vehicle.blocks(driver.place).is_none(), "{}: {:?}", k.entry.id, driver.mode);
        }
    }
    /// Walking away lets go again as long as the hands have not closed; without a driver it is an ordinary way in
    #[test]
    fn a_theft_can_be_called_off() {
        let k = &KINDS[0];
        let vehicle = Vehicle { place: DVec3::ZERO, heading: 0.0, speed: Vec3::ZERO, size: k.cabin.size, mid: k.cabin.mid };
        let ride = Ride::test(vehicle, 0);
        for (go, ends) in [(true, Mode::Walk), (false, Mode::Seat)] {
            let mut b = somebody();
            b.stand(vehicle.outside(k.cabin.door(0)), 0.0);
            b.enter(Seat { car: Entity::PLACEHOLDER, n: 0 }, &ride);
            b.soon = true;
            for i in 0..60 * 5 { b.step(DT, &Want { go: if go && i > 12 { Vec2::X } else { Vec2::ZERO }, ..default() }, &Flat, &[vehicle], Some(&ride)); whole(&b); assert!(!go || !b.has_won()); }
            assert_eq!(b.mode, ends);
        }
    }

    #[test]
    fn a_car_knocks_over_and_people_get_up() {
        for (speed, dies) in [(3.0, false), (8.0, false), (30.0, true)] {
            let mut b = somebody();
            let mut c = Vehicle { place: DVec3::new(0.2, 0.0, -8.0), heading: 0.0, speed: Vec3::Z * speed, size: KINDS[0].cabin.size, mid: 0.0 };
            let mut fell = false;
            for i in 0..60 * 14 {
                c.place.z += (c.speed.z * DT) as f64;
                if c.place.z > -2.0 { c.speed.z = (c.speed.z - 7.0 * DT).max(0.0); }
                b.step(DT, &default(), &Flat, &[c], None);
                whole(&b);
                fell |= b.mode == Mode::Fall;
                if i > 60 * 12 && b.alive { assert_eq!(b.mode, Mode::Walk, "at {speed} m/s"); }
            }
            println!("{speed} m/s: fell {fell}, health {:.0}, {:.1} m away", b.health, b.place.length());
            assert_eq!((fell, !b.alive), (speed > 3.2, dies), "at {speed} m/s, health {}", b.health);
        }
    }

    /// Nothing is thrown about by a parked car it falls on
    #[test]
    fn falls_on_a_parked_car_and_comes_to_rest() {
        for (dx, dz, turn) in [(-1.3, 0.0, 0.0f32), (-1.3, -1.6, 0.0), (-1.4, -2.0, 2.0), (0.0, -2.9, 1.0), (-1.0, 2.0, 3.0), (-1.2, 0.8, 4.0)] {
            let mut b = somebody();
            b.stand(DVec3::ZERO, turn);
            let car = Vehicle { place: DVec3::new(-dx, 0.0, -dz), heading: 0.0, speed: Vec3::ZERO, size: KINDS[0].cabin.size, mid: 0.0 };
            b.knock(Vec3::new(-dx as f32, 0.3, -dz as f32).normalize() * 3.7);
            let (mut wild, mut high, mut up) = (0.0f32, 0.0f64, 0);
            for i in 0..60 * 14 {
                b.step(DT, &default(), &Flat, &[car], None);
                whole(&b);
                if let Some(f) = &b.fall { if i > 5 { wild = wild.max(f.energy); } high = high.max(f.chest().y); }
                if b.mode == Mode::Walk && up == 0 { up = i; }
            }
            println!("from {dx} {dz}: fastest {wild:.1} m/s, highest {high:.2} m, on the feet after {:.1} s, health {:.0}", up as f32 * DT, b.health);
            assert!(wild < 6.0 && high < 1.9 && up > 0);
        }
    }
}
