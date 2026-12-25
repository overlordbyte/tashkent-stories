//! What patrols and officers do: who sees the player, where the cars drive, how a fine is written and an arrest is made.

use super::*;
use shared::pursuit::{Car as Own, Path, Thing, bend_speed};

/// A vehicle as it is at the start of the step
#[derive(Clone, Copy)]
struct Seen { e: Entity, v: Vehicle, police: bool, rpm: f32, siren: bool, remote: bool, key: Key }
impl Seen { fn thing(&self) -> Thing { let m = self.v.place + ahead(self.v.heading) * self.v.mid as f64; Thing { at: [m.x, m.z], speed: [self.v.speed.x as f64, self.v.speed.z as f64], width: self.v.size.x as f64, length: self.v.size.y as f64, person: false } } }

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static mut Ride, Option<&'static mut Mine>, Option<&'static mut Robot>, Has<Remote>)>;
type Folk<'w, 's> = Query<'w, 's, (Entity, &'static mut Person, Option<&'static mut Officer>, Option<&'static Guest>)>;

/// Everything that is needed to put cars and officers on the stage
#[derive(SystemParam)]
pub(super) struct Depot<'w, 's> { commands: Commands<'w, 's>, town: Res<'w, Town>, numbers: ResMut<'w, Numbers>, moves: Res<'w, Moves>, looks: ResMut<'w, Looks>, ways: Option<Res<'w, Ways>>, save: ResMut<'w, Save>, show: ResMut<'w, Show>, props: Res<'w, Props>, chase: ResMut<'w, Chase>, camera: Query<'w, 's, (&'static Frustum, &'static GlobalTransform), With<Camera3d>>, claimed: Query<'w, 's, (), With<Claimed>> }

impl Depot<'_, '_> {
    fn nav(&self) -> Option<&Nav> { self.ways.as_ref().map(|w| &*w.0) }
    /// Takes a fine from the player's money, as much as there is: how much it was
    fn pay(&mut self, sum: u64) -> u64 {
        let n = sum.min(self.save.money);
        if n > 0 { self.save.spend(n); self.show.money = self.save.money; }
        n
    }
    /// Inside the picture; walls are not looked at
    fn on_screen(&self, at: DVec3) -> bool { self.camera.single().is_ok_and(|(f, _)| f.intersects_sphere(&Ball { center: (at.as_vec3() + Vec3::Y).into(), radius: 3.0 }, false)) }
    /// Nothing between two points at the height of a person
    fn clear(&self, a: DVec3, b: DVec3) -> bool {
        let n = (gap(a, b) / 3.0).ceil() as i32;
        (1..n).all(|i| { let p = a.lerp(b, i as f64 / n as f64); self.town.city.collide(p.x, p.z, 0.2, (a.y + 1.0).max(1.0)).is_none() })
    }
    /// A place in a street around the player, out of sight, best with the nose towards them
    fn spot(&self, p: &mut Police, t: &Target, cars: &[Seen], near: f32, far: f32, to: Option<f32>) -> Option<[f64; 3]> {
        let nav = self.nav()?;
        let eye = self.camera.single().ok()?.1.translation().as_dvec3();
        let (mut best, mut low) = (None, f32::MAX);
        for i in 0..7 {
            let (a, d) = (match to { Some(h) => h + p.dice.between(-0.6, 0.6), None => p.dice.between(0.0, TAU) }, p.dice.between(near, far));
            let q = t.at + ahead(a) * d as f64;
            let Some(r) = nav.snap(q.x, q.z, if i < 4 { 3 } else { 2 }, None).filter(|r| r.distance < 70.0) else { continue };
            let want = if p.stars > 0 && p.last.speed > 8.0 { p.last.heading } else { let d = flat(t.at - DVec3::new(r.x, 0.0, r.z)); d.x.atan2(d.y) };
            let mut h = r.heading as f32;
            if !r.one_way && wrap(want - h).abs() > PI / 2.0 { h = wrap(h + PI); }
            let at = DVec3::new(r.x, 0.0, r.z) - left(h) * if r.one_way { 0.0 } else { r.width * 0.25 };
            let d = gap(at.with_y(t.at.y), t.at);
            if d < near * 0.75 || d > far * 1.3 || cars.iter().any(|c| gap(c.v.place, at) < 9.0) || self.town.city.collide(at.x, at.z, 1.2, 0.8).is_some() || self.town.city.height_at(at.x, at.z, 3.0).abs() > 0.5 { continue; }
            let shown = self.on_screen(at) && self.clear(at, eye);
            if shown && d < 170.0 { continue; }
            let cost = wrap(want - h).abs() * 60.0 + d * 0.4 + if shown { 60.0 } else { 0.0 };
            if cost < low { low = cost; best = Some([at.x, at.z, h as f64]); }
        }
        best
    }
    fn car(&mut self, p: &mut Police, to: [f64; 3], speed: f64, job: Job) {
        let plate = 0x9e37_79b9u32.wrapping_mul(p.dice.below(1 << 20) as u32 + 1);
        let (e, ride) = car::put(&mut self.commands, &self.town, &mut self.numbers, car::kind("ppx"), OWN_COLOUR, plate, to);
        self.commands.entity(e).insert((Beat, Robot::default())).entry::<Mine>().and_modify(move |mut m| m.launch(speed));
        p.ids += 1;
        let slot = (0..9).find(|s| p.units.iter().all(|u| u.slot != *s)).unwrap_or(0);
        debug!("police: {job:?} {} comes from {:.0}, {:.0}", p.ids, to[0], to[1]);
        p.units.push(Unit { id: p.ids, car: e, job, pilot: Chaser::default(), route: None, route_t: p.dice.roll(), slot, age: 0.0, man: None, rider: None, out: false, sight: false, goal: None, goal_t: 0.0, lost: 0.0, ask: 0.0, held: 0.0, home: 0.0, grab: 0.0, by: 0.0, door: 0.0, gone: 0.0, at: ride.vehicle, speed: speed as f32 });
    }
    /// An officer in a seat; None while the pictures of him are still being read
    fn officer(&mut self, seat: Seat, at: DVec3, heading: f32) -> Option<Entity> {
        let model = self.looks.get(*OFFICER, true)?;
        let number = self.numbers.next();
        let e = people::spawn(&mut self.commands, &self.moves, model, *OFFICER, people::crowd::size(*OFFICER, 0), body::OFFICER, number as u32, at, heading);
        self.commands.entity(e).insert(Officer::new(number)).entry::<Person>().and_modify(move |mut p| p.body.sit(seat));
        Some(e)
    }
    fn drop(&mut self, u: Unit) { for e in [Some(u.car), u.man, u.rider].into_iter().flatten() { self.commands.entity(e).try_despawn(); } }
    fn lift(&mut self, p: &mut Police) {
        let Some(s) = p.strip.take() else { return };
        self.commands.entity(s.e).try_despawn();
        for u in &mut p.units { if u.job == Job::Block { u.job = if p.stars > 0 { Job::Chase } else { Job::Leave }; } }
    }
}

/// Along a way, a little ahead, `side` metres to the right of its middle
pub(crate) fn along(path: &impl Path, s: f64, side: f64, speed: f32) -> ([f64; 2], f32) {
    let v = speed.abs() as f64;
    let [x, z, h] = path.point(s + 5.0 + v * 0.55);
    ([x - h.cos() * side, z + h.sin() * side], bend_speed(path, s, v, 9.0) as f32)
}

pub(super) fn patrol(time: Res<Time>, net: Res<Net>, keys: Res<ButtonInput<KeyCode>>, me: Option<ResMut<Me>>, mut p: ResMut<Police>, mut depot: Depot, mut cars: Cars, mut people: Folk, mut thefts: MessageReader<Stolen>) {
    let p = &mut *p;
    let Some(mut me) = me else { // back in the menu
        if !p.units.is_empty() || !p.strays.is_empty() || p.prev.is_some() {
            depot.lift(p);
            for u in p.units.drain(..) { depot.drop(u); }
            for s in p.strays.drain(..) { depot.commands.entity(s.man).try_despawn(); }
            depot.chase.orbit = None;
            *p = Police { enabled: p.enabled, trial: p.trial, ..default() };
        }
        return;
    };
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let id = net.id();
    let Ok((_, hero, ..)) = people.get(me.hero) else { return };
    let t = Target::of(&me, hero, me.rides.and_then(|e| cars.get(e).ok()).map(|c| c.1));
    let all: Vec<Seen> = cars.iter().map(|(e, r, _, _, remote)| Seen { e, v: r.vehicle, police: KINDS[r.kind as usize].entry.police(), rpm: r.rpm, siren: r.siren, remote, key: r.key }).collect();
    p.clock += dt; p.frame = p.frame.wrapping_add(1); p.plan -= dt;
    p.pop = (p.pop - dt).max(0.0);
    p.text.1 = (p.text.1 - dt).max(0.0);

    // ---------- whose stars count
    p.driver = 0;
    let passenger = t.car.filter(|_| t.drives.is_none()).and_then(|c| cars.get(c).ok()).and_then(|c| c.1.driver()).filter(|d| *d != t.e);
    if let Some(d) = passenger && let Ok((.., Some(g))) = people.get(d) { p.driver = g.stars(); }
    p.guilty = t.alive && passenger.is_none() && !me.hold; // not in the middle of a talk

    if let Some((at, n)) = p.trial && p.clock > at { p.trial = None; p.crime(n as f32, n, "Sinov"); }

    // ---------- an officer is dragged out of his car
    let mut thieves = HashMap::new();
    for s in thefts.read() {
        if !all.iter().any(|c| c.e == s.car && c.police) || p.stolen.contains(&s.car) { continue; }
        thieves.insert(s.car, s.thief);
        if s.thief == t.e { p.dragged = Some((s.car, p.clock)); p.crime(3.0, 3, "Politsiyachini tushirib, mashinasini o‘g‘irladingiz"); }
    }

    // ---------- cars that are gone or that somebody took
    let mut i = 0;
    while i < p.units.len() {
        let u = &mut p.units[i];
        u.age += dt;
        let there = cars.get(u.car).ok();
        if let Some(c) = &there { u.at = c.1.vehicle; u.speed = c.1.vehicle.speed.dot(c.1.turn * Vec3::Z); }
        let (gone, mine) = (there.is_none() && u.age > 0.5, t.drives == Some(u.car));
        let thief = thieves.get(&u.car).copied();
        if !gone && !mine && thief.is_none() && !there.is_some_and(|c| c.4) { i += 1; continue; }
        let u = p.units.remove(i);
        // its officer goes after the thief on foot
        if let Some(m) = u.rider && gone { depot.commands.entity(m).try_despawn(); }
        if let Some(m) = u.man.or(u.rider.filter(|_| !gone)) { p.strays.push(Stray { man: m, thief: thief.filter(|e| *e != t.e), t: 0.0, grab: 0.0, gone: 0.0 }); }
        if p.ticket.as_ref().is_some_and(|k| k.unit == u.id) { p.ticket = None; }
        if !gone { depot.commands.entity(u.car).remove::<(Beat, Robot)>().insert(Borrowed); }
    }
    if let Some(c) = t.drives && !p.stolen.contains(&c) && all.iter().any(|s| s.e == c && s.police && !s.remote) {
        p.stolen.push(c);
        depot.commands.entity(c).insert(Borrowed);
        info!("police: the player took a patrol car");
        if p.dragged.take().is_none_or(|(e, at)| e != c || p.clock - at > 20.0) { p.crime(2.0, 2, "Politsiya mashinasini o‘g‘irladingiz"); }
        p.hint = 6.0;
    }
    p.stolen.retain(|e| cars.get(*e).is_ok_and(|c| !c.4));
    if let Some(c) = t.drives && p.stolen.contains(&c) && let Ok((_, mut r, ..)) = cars.get_mut(c) {
        if keys.just_pressed(KeyCode::KeyH) && !me.caught { r.siren = !r.siren; }
        r.wail = r.siren;
        if p.hint > 0.0 { p.hint -= dt; if p.hint <= 0.0 { p.say("H: sirena va chiroqlar", 5.0); } }
    }

    // ---------- does anybody see the player
    if let Some(was) = p.prev { let d = gap(was, t.at); if d > 60.0 { p.trail.clear(); if d > 300.0 && p.bust.is_none() && p.stars > 0 { p.clear(); } } }
    p.prev = Some(t.at);
    if !t.alive && p.stars > 0 && p.bust.is_none() { p.clear(); }
    p.look -= dt;
    if p.look <= 0.0 && !p.units.is_empty() {
        p.look = 0.12 / (p.units.len() as f32).sqrt();
        p.turn = (p.turn + 1) % p.units.len();
        let range = if p.stars > 0 && p.hidden > 1.5 { 75.0 } else { 120.0 };
        let u = &p.units[p.turn];
        let (from, heading) = u.man.filter(|_| u.out).and_then(|m| people.get(m).ok()).map_or((u.at.place, u.at.heading), |m| (m.1.body.place, m.1.body.heading));
        let (d, way) = (gap(from, t.at), flat(t.at - from));
        let sight = u.age > 0.3 && d < range && (from.y - t.at.y).abs() < 5.0 && (d < 28.0 || wrap(way.x.atan2(way.y) - heading).abs() < 1.75) && depot.clear(from, t.at);
        let k = p.turn;
        p.units[k].sight = sight;
        if sight && p.stars == 0 && p.units[k].job == Job::Patrol && t.drives.is_some() && t.speed > FAST { p.crime(0.5, 1, &format!("Tezlik {:.0} km/soat, patrul ko‘rdi", t.speed * 3.6)); }
    }
    p.seen = p.units.iter().any(|u| u.sight && u.job != Job::Leave);
    if let Some(k) = &p.ticket { // the player waits, or runs off
        let man = p.units.iter().find(|u| u.id == k.unit).and_then(|u| u.man).and_then(|m| people.get(m).ok()).filter(|m| m.1.body.alive).map(|m| m.1.body.place);
        if man.is_none() || p.stars == 0 || p.stars > 2 { p.ticket = None; }
        else if gap(man.unwrap(), t.at) > if t.car.is_some() { 4.2 } else { 3.4 } || t.speed > if t.car.is_some() { 3.0 } else { 5.0 } { p.ticket = None; p.crime(1.0, 2, "Jarimadan qochdingiz, politsiya quvyapti"); }
    }
    if p.stars > 0 && p.bust.is_none() && p.ticket.is_none() {
        p.chase += dt;
        if p.seen || p.sealed { p.hidden = 0.0; } else { p.hidden += dt; }
        if p.hidden < 1.5 {
            p.last = Last { at: t.at, heading: if t.speed > 1.0 { t.velocity.x.atan2(t.velocity.z) } else { t.heading }, speed: t.speed };
            p.trail.add(t.at.x, t.at.z);
            if p.seen && !p.sealed && p.chase > 45.0 && p.heat < 3.0 { p.heat = (p.heat + dt / 45.0).min(3.0); let n = p.heat as u8; if n > p.stars { p.crime(0.0, n, "Yordam chaqirildi, politsiya ko‘paydi"); } }
        } else {
            let hide = HIDE[p.stars as usize];
            if p.hidden > hide + 1.5 && (gap(t.at, p.last.at) > 25.0 || p.hidden > hide * 2.0) { p.clear(); info!("police: lost the player"); p.say("Politsiyadan qochib qutuldingiz", 4.0); }
        }
        p.block -= dt;
        if p.block < 0.0 { let had = p.strip.is_some(); p.block = if had { 6.0 } else { 5.0 }; if !had && road_block(p, &t, &mut depot, &all) { p.block = 40.0; } }
    }
    if std::mem::take(&mut p.gather) { gather(p, &all, &mut depot); }
    manage(p, dt, &t, &all, &mut depot, id, passenger.is_some());

    // ---------- every patrol drives
    let folk: Vec<(DVec3, bool)> = people.iter().filter(|q| q.1.body.alive && !q.1.body.in_car()).map(|q| (q.1.body.place, q.0 == t.e || q.3.is_some_and(|g| !g.name.is_empty()))).collect();
    let claimed: Vec<Entity> = people.iter().filter(|q| matches!(q.1.body.mode, Mode::ToCar | Mode::Pull | Mode::Enter)).filter_map(|q| q.1.body.seat).map(|s| s.car).collect();
    let mut plans = std::mem::take(&mut p.units);
    for u in &mut plans {
        let c = if claimed.contains(&u.car) { Controls { throttle: 0.0, brake: if u.speed.abs() > 0.5 { 1.0 } else { 0.0 }, steer: 0.0, handbrake: 1.0 } } else { drive(p, u, dt, &t, &all, &folk, &depot) };
        let lights = p.stars > 0 && u.job != Job::Leave || p.bust.is_some();
        let near = u.man.is_some() && gap(u.at.place, t.at) < 25.0;
        let wail = u.job == Job::Chase && p.stars > 0 && p.bust.is_none() && p.ticket.is_none() && !near;
        let Ok((_, mut r, _, robot, _)) = cars.get_mut(u.car) else { continue };
        if r.siren != lights { r.siren = lights; }
        if r.wail != wail { r.wail = wail; }
        // nobody at the wheel once he has got out
        match robot { Some(_) if u.out => { depot.commands.entity(u.car).remove::<Robot>(); } Some(mut k) => k.0 = c, None if !u.out => { depot.commands.entity(u.car).insert(Robot(c)); } _ => {} }
    }
    p.units = plans;

    // ---------- the spike strip
    if let Some(s) = &mut p.strip {
        s.t += dt;
        let (way, across) = (ahead(s.heading), left(s.heading));
        for (e, r, mine, ..) in &mut cars {
            let Some(mut m) = mine else { continue };
            if gap(r.vehicle.place, s.at) > 14.0 { continue; }
            for i in 0..4 {
                let w = m.car.wheels[i];
                let o = m.car.dir([w.x, w.rest + w.y, w.z]);
                let d = DVec3::new(m.car.p[0] + o[0], s.at.y, m.car.p[2] + o[2]) - s.at;
                if !w.contact || w.flat > 0.0 || d.dot(way).abs() > 0.35 + m.car.speed().abs() * dt as f64 || d.dot(across).abs() > s.long as f64 / 2.0 { continue; }
                m.car.puncture(i, p.dice.between(0.6, 1.6) as f64);
                if t.drives == Some(e) && !s.said { s.said = true; info!("police: over the spikes"); p.text = ("Balonlar tikanli lentada teshildi. R: mashinani tiklash".into(), 4.0); }
            }
        }
        let (d, past) = (gap(t.at, s.at), (t.at - s.at).dot(way));
        if past > 22.0 || d > 420.0 || s.t > 18.0 && (d > 110.0 || !depot.on_screen(s.at)) || p.stars == 0 { depot.lift(p); }
    }

    // ---------- caught
    let Some(mut b) = p.bust.take() else { return };
    b.t += dt;
    me.caught = true;
    depot.chase.orbit = (!b.moved).then_some(b.side + b.t * 0.16);
    if b.t > 5.0 && !b.moved {
        b.moved = true;
        p.clear();
        for u in std::mem::take(&mut p.units) { depot.drop(u); }
        for s in p.strays.drain(..) { depot.commands.entity(s.man).try_despawn(); }
        let a = p.dice.between(0.0, TAU);
        let to = t.at + ahead(a) * 420.0;
        let to = depot.nav().and_then(|n| n.snap(to.x, to.z, 2, None)).map_or(to, |s| DVec3::new(s.x, 0.0, s.z));
        let town = &depot.town;
        let [x, z, h] = town.city.place_on_road(to.x, to.z).unwrap_or([to.x, to.z, 0.0]);
        // the police car is taken back; the own one waits there
        let taken = t.drives.is_some_and(|c| p.stolen.contains(&c));
        if taken { depot.commands.entity(t.drives.unwrap()).try_despawn(); p.stolen.retain(|c| Some(*c) != t.drives); }
        let with = if taken || t.car.is_none() { me.own } else { t.drives.unwrap_or(me.own) };
        let free = |c: Entity, cars: &Cars| cars.get(c).is_ok_and(|q| q.1.people.iter().flatten().all(|m| *m == t.e));
        if free(with, &cars) && let Ok((_, _, Some(mut m), ..)) = cars.get_mut(with) { m.car.reset(&town.city, x, z, h, 1e3); }
        if (taken || t.car.is_none()) && let Ok((_, mut q, ..)) = people.get_mut(t.e) {
            let side = DVec3::new(x, 0.0, z) - left(h as f32) * 3.0;
            let at = pavement(town, side.x, side.z, 1.6).unwrap_or(DVec3::new(x, 0.0, z) + left(h as f32) * 1.8);
            q.body.stand(at, h as f32);
            me.leaving = false;
        }
        p.prev = None;
        depot.chase.behind(h as f32);
    }
    if b.t > 6.2 { me.caught = false; p.wait = 12.0; p.say("Qo‘yib yuborishdi. Endi ehtiyot bo‘ling", 4.0); } else { p.bust = Some(b); }
}

/// The patrols stand before the door of the bank, as many as there are stars for; the screen is dark
fn gather(p: &mut Police, all: &[Seen], depot: &mut Depot) {
    let places = p.siege.clone();
    for (i, to) in places.iter().enumerate().take(UNITS[p.stars as usize]) {
        let near = |v: DVec3| (v.x - to[0]).hypot(v.z - to[1]) < 5.5;
        if all.iter().any(|c| near(c.v.place)) || p.units.iter().any(|u| near(u.at.place)) { continue; }
        let far = |u: &Unit| u.man.is_none() && u.job != Job::Block && !places.iter().any(|q| (u.at.place.x - q[0]).hypot(u.at.place.z - q[1]) < 5.5);
        if let Some(k) = p.units.iter().position(far) { let u = p.units.remove(k); depot.drop(u); }
        depot.car(p, *to, 0.0, Job::Chase);
        debug!("police: a car waits at the door, {i}");
    }
}

/// Patrols come and go out of the player's sight
fn manage(p: &mut Police, dt: f32, t: &Target, all: &[Seen], depot: &mut Depot, id: u8, passenger: bool) {
    // another player close by already has one; whoever is only a passenger leaves it to the driver
    let covered = passenger || all.iter().any(|c| c.remote && c.police && c.rpm > 0.0 && !c.siren && c.key.owner < id && gap(c.v.place, t.at) < 260.0);
    let need = if !p.enabled || p.stars == 0 && covered { 0 } else { UNITS[p.stars as usize] };
    let mut i = 0;
    while i < p.units.len() {
        let stars = p.stars;
        let u = &mut p.units[i];
        let d = gap(u.at.place, t.at);
        let shown = d < 230.0 && depot.on_screen(u.at.place);
        if u.job == Job::Block { i += 1; continue; } // `lift` ends that
        let far = d > if stars > 0 { if u.sight { 260.0 } else { 185.0 } } else { 230.0 };
        let lame = u.pilot.tries > 3;
        u.lost = if (far || lame) && !shown { u.lost + dt } else { 0.0 };
        let leaves = u.job == Job::Leave && u.man.is_none() && d > 70.0 && !shown;
        if !leaves && u.lost <= if lame { 1.5 } else { 0.8 } { i += 1; continue; }
        // left behind or jammed: comes back from another street
        let again = !leaves && u.job == Job::Chase && u.man.is_none();
        if again {
            let to = (p.last.speed > 6.0).then_some(p.last.heading);
            if let Some(r) = depot.spot(p, t, all, 90.0, 180.0, to) { let u = p.units.remove(i); depot.drop(u); depot.car(p, r, 15.0, Job::Chase); } else { p.units[i].lost = 0.5; i += 1; }
        } else { let u = p.units.remove(i); debug!("police: {} is gone", u.id); depot.drop(u); }
    }
    p.wait -= dt;
    let there = p.units.iter().filter(|u| u.job != Job::Leave && u.gone == 0.0).count(); // others come for one who was killed
    if p.wait <= 0.0 && there < need && p.bust.is_none() {
        let stars = p.stars;
        if let Some(u) = p.units.iter_mut().find(|u| stars > 0 && u.job == Job::Leave && u.man.is_none()) { u.job = Job::Chase; }
        else if p.units.len() < 6 {
            if stars > 0 { if let Some(r) = depot.spot(p, t, all, 95.0, 190.0, None) { depot.car(p, r, 14.0, Job::Chase); } }
            else if let Some(r) = depot.spot(p, t, all, 85.0, 170.0, None) { depot.car(p, r, 10.0, Job::Patrol); }
        }
        p.wait = if stars > 0 { 1.4 } else { 5.0 };
    }
    if p.stars > 0 { for u in &mut p.units { if !matches!(u.job, Job::Chase | Job::Block) { u.job = Job::Chase; u.route = None; u.route_t = 0.0; } } }
    else if !p.enabled || covered { for u in &mut p.units { if u.job == Job::Patrol { u.job = Job::Leave; } } }
}

/// Streets to a point, worked out again every few seconds, one car at a time
fn plan(p: &mut Police, u: &mut Unit, to: [f64; 2], dt: f32, depot: &Depot) {
    u.route_t -= dt;
    let Some(nav) = depot.nav() else { return };
    if u.route_t > 0.0 || p.plan > 0.0 { return; }
    p.plan = 0.12;
    u.route_t = 2.2 + p.dice.roll();
    u.route = nav.route([u.at.place.x, u.at.place.z], Some(u.at.heading as f64), to, 1).filter(|r| r.length() > 4.0);
}

fn drive(p: &mut Police, u: &mut Unit, dt: f32, t: &Target, all: &[Seen], folk: &[(DVec3, bool)], depot: &Depot) -> Controls {
    let (at, h, v) = (u.at.place, u.at.heading, u.speed);
    let d = gap(at, t.at);
    let on_foot = t.car.is_none();
    let own = Own { at: at.to_array(), heading: h as f64, speed: v as f64, width: u.at.size.x as f64, length: u.at.size.y as f64 };
    let nose = { let q = at + ahead(h) * 9.0; [q.x, q.z] };
    let still = |u: &mut Unit| u.pilot.step(dt as f64, &depot.town.city, own, nose, 0.0, &[]);
    u.held = if v.abs() < 0.8 { u.held + dt } else { 0.0 }; // held up in traffic: he goes the rest on foot
    if u.man.is_some() || p.bust.is_some() { return still(u); }
    if u.job == Job::Block { return Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 1.0 }; }
    let mut others: Vec<Thing> = all.iter().filter(|c| c.e != u.car && gap(c.v.place, at) < 60.0).map(|c| (c.e, c.thing())).filter(|c| !(u.job == Job::Chase && Some(c.0) == t.car && p.stars > 1)).map(|c| c.1).collect();
    let person = |q: DVec3, w: f64| Thing { at: [q.x, q.z], speed: [0.0; 2], width: w, length: w, person: true };
    if u.job != Job::Chase { // an easy drive at the limit
        // somebody walks right up to the car: he waits a little to see what they want
        let close = folk.iter().filter(|q| q.1).map(|q| gap(q.0, at)).fold(f32::MAX, f32::min);
        if close < 6.0 && v.abs() < 4.0 { u.ask += dt; if u.ask < 10.0 { return still(u); } }
        if close > 15.0 { u.ask = 0.0; }
        u.goal_t -= dt;
        if u.goal.is_none_or(|g| (g[0] - at.x).hypot(g[1] - at.z) < 40.0) || u.goal_t < 0.0 {
            let o = if u.job == Job::Patrol && d > 120.0 { t.at } else { at };
            let q = o + ahead(h + p.dice.between(-0.8, 0.8)) * 260.0;
            (u.goal, u.goal_t, u.route, u.route_t) = (Some([q.x, q.z]), 60.0, None, 0.0);
        }
        if u.route.is_none() { plan(p, u, u.goal.unwrap(), dt, depot); }
        let Some(r) = &mut u.route else { return still(u) };
        let l = r.locate(at.x, at.z);
        if l.off > 25.0 || l.left < 14.0 { u.goal = None; }
        let road = r.at(l.s).road;
        let (aim, want) = along(r, l.s, road.width * if road.one_way { 0.22 } else { 0.25 }, v);
        others.extend(folk.iter().filter(|q| gap(q.0, at) < 40.0).map(|q| person(q.0, 0.9)));
        return u.pilot.step(dt as f64, &depot.town.city, own, aim, want.min(13.5) as f64, &others);
    }
    // the bank is surrounded: everybody has a place before its door
    if p.sealed && let Some(to) = (!p.siege.is_empty()).then(|| p.siege[u.slot % p.siege.len()]) {
        let left = (to[0] - at.x).hypot(to[1] - at.z);
        if left < 5.0 { return still(u); }
        plan(p, u, [to[0], to[1]], dt, depot);
        let (mut aim, mut want) = ([to[0], to[1]], (left * 0.4).clamp(2.5, 12.0) as f32);
        if let Some(r) = u.route.as_mut().filter(|_| left > 22.0) { let l = r.locate(at.x, at.z); let road = r.at(l.s).road; let (a, w) = along(r, l.s, if road.one_way { 0.0 } else { road.width * 0.16 }, v); (aim, want) = (a, w.min(24.0)); }
        return u.pilot.step(dt as f64, &depot.town.city, own, aim, want as f64, &others);
    }
    // the chase
    if on_foot { others.push(person(t.at, 1.2)); }
    let known = p.seen || p.hidden < 1.5;
    let near = d < 26.0 && u.sight;
    let track = if p.trail.len() > 2 { p.trail.find(at.x, at.z, 11.0) } else { None };
    let (aim, want);
    if known && near { // close: beside or behind the car, or straight at it when the level is high
        let (f, pv) = (ahead(t.heading), t.speed);
        let side = [0.0, 1.0, -1.0, 0.0, 1.0][u.slot % 5];
        let back = [-6.2, -0.5, -0.5, 6.5, 3.0][u.slot % 5];
        let mut q = t.at + (t.velocity.with_y(0.0) * (d / 24.0).clamp(0.1, 0.9)).as_dvec3();
        if on_foot { want = ((d - 8.0) * 0.8).clamp(0.0, 14.0); }
        else if p.stars >= 3 && pv > 6.0 { q -= f * if p.stars > 3 { 0.6 } else { 1.3 }; want = pv + 5.0 + p.stars as f32; }
        else if pv > 2.5 { q += f * back + left(t.heading) * 2.6 * side; want = (pv + (q - at).dot(ahead(h)) as f32 * 0.8).clamp(3.0, pv + 9.0); }
        else { q += f * back * 0.95 + left(t.heading) * 3.0 * side; want = if d < 6.4 || d < 9.0 && v.abs() < 3.0 { 0.0 } else { ((gap(q, at) - 1.0) * 0.9).clamp(0.0, 9.0) }; }
        aim = [q.x, q.z];
    } else if let Some(s) = track.filter(|_| known) {
        let (a, w) = along(&p.trail, s, 0.0, v);
        let w = w.min(50.0).min((t.speed + 4.0 + (d - 18.0) * 0.35).max(6.0));
        (aim, want) = if p.trail.end() - s < 9.0 { ([t.at.x, t.at.z], w.min(9.0)) } else { (a, w) };
    } else {
        let to = if known { u.goal = None; [t.at.x, t.at.z] } else { // looks around where the player was last seen, wider and wider
            u.goal_t -= dt;
            if u.goal.is_none_or(|g| (g[0] - at.x).hypot(g[1] - at.z) < 22.0) || u.goal_t < 0.0 {
                let r = if u.goal.is_some() { 40.0 + p.dice.roll() * (60.0 + p.hidden * 5.0) } else { 5.0 };
                let q = p.last.at + ahead(p.dice.between(0.0, TAU)) * r as f64;
                (u.goal, u.goal_t, u.route_t) = (Some([q.x, q.z]), 14.0, 0.0);
            }
            u.goal.unwrap()
        };
        plan(p, u, to, dt, depot);
        let far = ((to[0] - at.x).hypot(to[1] - at.z)) as f32;
        if let Some(r) = &mut u.route {
            let l = r.locate(at.x, at.z);
            if l.off > 30.0 { u.route_t = u.route_t.min(0.3); }
            let road = r.at(l.s).road;
            let (a, w) = along(r, l.s, if road.one_way { 0.0 } else { road.width * 0.16 }, v);
            let w = w.min(if known { 38.0 } else if gap(at, p.last.at) > 70.0 { 24.0 } else { 15.0 });
            (aim, want) = if l.left < 8.0 { (to, w.min(7.0)) } else { (a, w) };
        } else { (aim, want) = (to, (far * 0.4).clamp(4.0, 16.0)); }
    }
    u.pilot.step(dt as f64, &depot.town.city, own, aim, want as f64, &others)
}

/// Two patrols across the street and a spike strip in front of them, from four stars
fn road_block(p: &mut Police, t: &Target, depot: &mut Depot, all: &[Seen]) -> bool {
    if p.stars < 4 || t.drives.is_none() || t.speed < 11.0 || !p.seen { return false; }
    let free: Vec<u32> = p.units.iter().filter(|u| u.job == Job::Chase && u.man.is_none() && gap(u.at.place, t.at) > 45.0 && !depot.on_screen(u.at.place)).take(2).map(|u| u.id).collect();
    if free.len() < 2 { return false; }
    let to = t.at + ahead(t.heading) * 330.0;
    let Some(r) = depot.nav().and_then(|n| n.route([t.at.x, t.at.z], Some(t.heading as f64), [to.x, to.z], 3)).filter(|r| (260.0..520.0).contains(&r.length())) else { return false };
    let s = r.near(t.at.x, t.at.z, 0.0).s + 215.0 + t.speed as f64 * 2.0;
    let q = r.at(s);
    let mid = DVec3::new(q.x, 0.0, q.z);
    if q.road.width < 6.0 || depot.town.city.height_at(q.x, q.z, 3.0).abs() > 0.3 || depot.on_screen(mid) && gap(mid, t.at) < 170.0 { return false; }
    let h = q.heading as f32;
    let off = (q.road.width * 0.275).max(2.4);
    let places = [(1.0, -1.8), (-1.0, 1.35)].map(|(side, turn)| (mid + left(h) * off * side, h + turn));
    if places.iter().any(|(at, _)| depot.town.city.collide(at.x, at.z, 1.0, 0.8).is_some() || all.iter().any(|c| gap(c.v.place, *at) < 5.0)) { return false; }
    for id in free { let i = p.units.iter().position(|u| u.id == id).unwrap(); let u = p.units.remove(i); depot.drop(u); }
    for (at, turn) in places { depot.car(p, [at.x, at.z, turn as f64], 0.0, Job::Block); }
    let b = r.at(s - 16.0);
    let long = (b.road.width as f32 * 0.62).min(STRIP);
    let side = if p.dice.roll() < 0.5 { 1.0 } else { -1.0 };
    let at = DVec3::new(b.x, 0.0, b.z) + left(b.heading as f32) * ((b.road.width - long as f64) / 2.0 * side);
    let at = at.with_y(depot.town.city.height_at(at.x, at.z, 1.0));
    let e = depot.commands.spawn((Mesh3d(depot.props.strip.clone()), MeshMaterial3d(depot.props.black.clone()), Visibility::default(), Transform::from_translation(at.as_vec3() + Vec3::Y * 0.035).with_rotation(Quat::from_rotation_y(b.heading as f32)).with_scale(Vec3::new(long / STRIP, 1.0, 1.0)))).id();
    depot.commands.spawn((Mesh3d(depot.props.teeth.clone()), MeshMaterial3d(depot.props.steel.clone()), Transform::IDENTITY, ChildOf(e)));
    info!("police: a road block at {:.0}, {:.0}", b.x, b.z);
    p.strip = Some(Strip { e, at, heading: b.heading as f32, long, t: 0.0, said: false });
    true
}

// ---------- officers on foot

fn arrest(p: &mut Police, t: &Target, camera: Option<Vec3>, depot: &mut Depot) {
    if p.bust.is_some() || !p.guilty { return; }
    p.ticket = None;
    let d = camera.map_or(Vec2::Y, |c| (c - t.at.as_vec3()).xz());
    let note = match depot.pay(FINE * p.stars as u64) { n if n > 0 => format!("Jarima: {}", som(n)), _ => "Pulingiz yo‘q, bu safar ogohlantirish bilan qo‘yib yuborishdi".into() };
    info!("police: arrested with {} stars", p.stars);
    p.bust = Some(Bust { t: 0.0, side: d.x.atan2(d.y), moved: false, note });
}

pub(super) fn officers(time: Res<Time>, me: Option<Res<Me>>, mut p: ResMut<Police>, mut depot: Depot, rides: Query<&Ride>, mut people: Folk) {
    let p = &mut *p;
    let Some(me) = me else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let Ok((_, hero, ..)) = people.get(me.hero) else { return };
    let t = Target::of(&me, hero, me.rides.and_then(|e| rides.get(e).ok()));
    let camera = depot.camera.single().ok().map(|c| c.1.translation());
    let cars: Vec<Vehicle> = rides.iter().map(|r| r.vehicle).filter(|v| gap(v.place, t.at) < 90.0).collect();
    let busy = me.rides.filter(|_| matches!(t.mode, Mode::Enter | Mode::Pull));
    let robbed = hero.body.seat.filter(|s| s.n == 0 && matches!(t.mode, Mode::ToCar | Mode::Pull | Mode::Enter)).map(|s| s.car);
    let friends: Vec<DVec3> = people.iter().filter(|q| q.3.is_some_and(|g| !g.name.is_empty())).map(|q| q.1.body.place).collect();
    let mut units = std::mem::take(&mut p.units);
    let first = units.iter().find(|u| u.man.is_some()).map(|u| u.id);
    let mut on_foot = units.iter().filter(|u| u.man.is_some()).count();
    units.retain_mut(|u| {
        let Ok(ride) = rides.get(u.car) else { return true };
        let d = gap(u.at.place, t.at);
        let seat = Seat { car: u.car, n: 0 };
        // shot at the wheel: the car rolls out and stays
        if let Some(m) = u.rider && u.man.is_none() && people.get(m).is_ok_and(|q| !q.1.body.alive) { (u.man, u.rider, u.out, u.gone) = (Some(m), None, true, 0.0); info!("police: an officer was killed at the wheel"); }
        // near the player somebody is seen at the wheel; the same officer gets out later
        if u.man.is_none() {
            let near = friends.iter().map(|f| gap(u.at.place, *f)).fold(d, f32::min);
            if let Some(m) = u.rider { let gone = people.get(m).is_err(); if near > 38.0 || gone { if !gone || u.age > 1.0 { depot.commands.entity(m).try_despawn(); u.rider = None; } } }
            else if near < 30.0 && u.age > 0.2 && ride.driver().is_none() && ride.at_wheel.is_none() { u.rider = depot.officer(seat, u.at.place, u.at.heading); }
            let reach = if u.held > 4.0 { 48.0 } else if t.car.is_some() && u.held < 2.0 { 13.0 } else { 26.0 };
            if robbed == Some(u.car) || p.stars == 0 || !matches!(u.job, Job::Chase | Job::Block) || !t.alive || !p.guilty || p.bust.is_some() || u.speed.abs() > 0.8 || d > reach || !u.sight || t.car.is_some() && t.speed > 2.2 || on_foot >= ON_FOOT || u.rider.is_none_or(|m| people.get(m).is_err()) { return true; }
            on_foot += 1;
            (u.man, u.rider, u.out, u.home, u.grab, u.by, u.door) = (u.rider, None, false, 0.0, 0.0, 0.0, 0.0);
        }
        let Some((_, mut q, Some(mut o), _)) = u.man.and_then(|m| people.get_mut(m).ok()) else {
            if u.gone > 0.0 { depot.commands.entity(u.car).remove::<(Beat, Robot)>().insert(Borrowed); return false; } // the ambulance took him away
            u.man = None; u.out = false; return true
        };
        let (q, man) = (&mut *q, u.man.unwrap());
        let gone = |p: &mut Unit, depot: &mut Depot| { depot.commands.entity(man).try_despawn(); (p.man, p.out) = (None, false); };
        q.want = Want::default();
        if !q.body.alive {
            u.gone += dt;
            write(q, None);
            if u.gone < 20.0 || depot.on_screen(q.body.place) || depot.claimed.contains(man) { return true; }
            depot.commands.entity(man).try_despawn();
            depot.commands.entity(u.car).try_despawn();
            return false;
        }
        u.gone = 0.0;
        if !u.out {
            match q.body.mode { Mode::Seat => { if u.job == Job::Block { u.job = Job::Chase; } q.body.leave(ride); } Mode::Exit => {} _ => u.out = true }
            return true;
        }
        let mine = p.ticket.as_ref().is_some_and(|k| k.unit == u.id);
        if !mine && p.bust.is_none() { write(q, None); }
        match q.body.mode {
            Mode::Walk => {}
            Mode::Seat => { u.rider = u.man.take(); u.out = false; return true; }
            Mode::ToCar => { u.door += dt; if u.door > 6.0 { u.door = 0.0; q.body.sit(seat); } return true; }
            _ => return true,
        }
        let back = p.stars == 0 || !t.alive || gap(q.body.place, t.at) > 65.0 || t.car.is_some() && t.speed > 6.0;
        if back && p.bust.is_none() {
            if d > 60.0 && !depot.on_screen(q.body.place) { gone(u, &mut depot); return true; }
            if busy == Some(u.car) { return true; }
            u.home += dt;
            let door = ride.vehicle.outside(ride.cabin.door(0));
            if gap(q.body.place, door) < 1.3 { u.door = 0.0; q.body.enter(seat, ride); }
            else { o.follow(dt, q, door, if p.stars > 0 { Pace::Run } else { Pace::Walk }, 0.4, None, None, &cars, &depot.town); }
            if u.home > 14.0 && gap(q.body.place, u.at.place) < 4.5 { u.home = 0.0; q.body.sit(seat); } else if u.home > if p.stars > 0 { 14.0 } else { 40.0 } { u.home = 0.0; gone(u, &mut depot); }
            return true;
        }
        u.home = 0.0;
        // to the driver's door, a second officer to the other one; on foot straight up to the player. The last steps he walks when they wait
        let in_car = t.car.is_some();
        let goal = if in_car { t.at + left(t.heading) * ((t.width / 2.0 + 0.75) * if first == Some(u.id) { 1.0 } else { -1.0 }) as f64 } else { t.at };
        let (calm, far) = (p.stars < 3 && t.speed < 1.2, gap(q.body.place, goal));
        let way = flat(t.at - q.body.place);
        let pace = if mine || calm && far < 7.0 { Pace::Walk } else if far > 2.4 { Pace::Sprint } else { Pace::Run };
        let is = o.follow(dt, q, goal, pace, if in_car { 0.35 } else if mine { 1.6 } else { 1.2 }, Some(way.x.atan2(way.y)), Some(t.at + DVec3::Y * 1.5), &cars, &depot.town);
        let close = is < if in_car { 1.1 } else { 1.85 };
        // no way through to a player who stands between cars: he writes from where he got to
        u.by = if !close && calm && gap(q.body.place, t.at) < 3.1 { (u.by + dt).min(6.0) } else { 0.0 };
        let close = close || u.by >= 6.0;
        if let Some(b) = &p.bust { if close { write(q, Some((b.t - 0.4) / 3.4)); } return true; }
        if mine {
            let k = p.ticket.as_mut().unwrap();
            k.t += dt;
            write(q, Some((k.t - 0.5) / WRITE));
            if k.t > WRITE + 1.1 {
                let paid = depot.pay(FINE * p.stars as u64);
                info!("police: a fine for {} stars was written", p.stars);
                p.clear();
                p.wait = 12.0;
                p.say(&match paid { n if n > 0 => format!("Jarima yozildi: {}", som(n)), _ => "Pulingiz yo‘q, bu safar ogohlantirish yozildi".into() }, 5.0);
            }
            return true;
        }
        if close && p.ticket.is_none() && busy.is_none() && (if in_car { t.speed < 1.6 && t.mode == Mode::Seat } else { matches!(t.mode, Mode::Walk | Mode::Rise | Mode::Fall | Mode::ToCar) }) {
            u.grab += dt;
            if p.stars < 3 {
                if u.grab > 0.35 && (in_car || t.speed < 1.2 && t.mode == Mode::Walk) { p.ticket = Some(Ticket { unit: u.id, t: 0.0 }); p.say("PPX jarima yozyapti, joyingizda turing", 4.0); }
                else if u.grab > 3.0 { arrest(p, &t, camera, &mut depot); } // walks on with him at the elbow
            } else if u.grab > if in_car { 1.1 } else { 0.45 } { arrest(p, &t, camera, &mut depot); }
        } else { u.grab = (u.grab + dt).min(0.0); }
        true
    });
    if std::mem::take(&mut p.nab) && t.alive { arrest(p, &t, camera, &mut depot); }
    let blocked = p.units.is_empty();
    if !blocked { units.append(&mut p.units); }
    p.units = units;
    if p.stars == 0 && p.bust.is_none() { for u in &mut p.units { if u.job == Job::Chase { u.job = Job::Leave; } } }

    // ---------- those whose car was stolen
    let mut strays = std::mem::take(&mut p.strays);
    strays.retain_mut(|s| {
        let thief = s.thief.and_then(|e| people.get(e).ok()).map(|q| q.1.body.place);
        let Ok((_, mut q, Some(mut o), _)) = people.get_mut(s.man) else { return false };
        let q = &mut *q;
        q.want = Want::default();
        write(q, None);
        s.t += dt;
        let (d, seen) = (gap(q.body.place, t.at), depot.on_screen(q.body.place));
        s.gone = if q.body.alive { 0.0 } else { s.gone + dt };
        if !depot.claimed.contains(s.man) && (s.gone > 20.0 && !seen || d > 60.0 && !seen || d > 160.0 || p.stars == 0 && p.bust.is_none() && s.t > 8.0 && !seen) { depot.commands.entity(s.man).try_despawn(); return false; }
        // after another player who took it, as long as there is hope; their game counts the stars
        if let Some(at) = thief {
            if q.body.alive && q.body.mode == Mode::Walk && s.t < 14.0 { o.follow(dt, q, at, Pace::Sprint, 2.0, None, Some(at + DVec3::Y * 1.4), &cars, &depot.town); }
            return true;
        }
        if !q.body.alive || q.body.mode != Mode::Walk || p.stars == 0 || p.bust.is_some() || !t.alive || d > 90.0 { return true; }
        let in_car = t.car.is_some();
        let goal = if in_car { t.at + left(t.heading) * (t.width / 2.0 + 0.75) as f64 } else { t.at };
        let way = flat(t.at - q.body.place);
        let is = o.follow(dt, q, goal, Pace::Sprint, if in_car { 0.35 } else { 1.2 }, (d < 3.0).then(|| way.x.atan2(way.y)), Some(t.at + DVec3::Y * 1.4), &cars, &depot.town);
        if is < if in_car { 1.1 } else { 1.85 } && s.t > 7.0 && t.speed < 1.6 && busy.is_none() { s.grab += dt; if s.grab > if in_car { 1.1 } else { 0.6 } { arrest(p, &t, camera, &mut depot); } } else { s.grab = (s.grab + dt).min(0.0); }
        true
    });
    p.strays = strays;
}
fn write(q: &mut Person, w: Option<f32>) { if let Some(t) = &mut q.body.tablet { t.write = w.map(|w| w.clamp(0.0, 1.0)); } }
