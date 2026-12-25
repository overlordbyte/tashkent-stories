//! What the two do once the van stands.

use super::*;

/// Seconds spent on somebody who is hurt, and on somebody whose heart has stopped
const TEND: f32 = 6.5;
const PRESS: f32 = 10.0;

pub(super) fn work(time: Res<Time>, me: Option<Res<Me>>, mut m: ResMut<Medics>, mut base: Base, mut fights: MessageReader<Violence>, rides: Query<&Ride>, mut people: Folk) {
    let m = &mut *m;
    let Some(me) = me else { fights.clear(); return };
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let Some(hero) = people.get(me.hero).ok().map(|q| q.1.body.place) else { return };
    let cars: Vec<Vehicle> = rides.iter().map(|r| r.vehicle).filter(|v| gap(v.place, hero) < 170.0).collect();

    // ---------- those without a van run away, and are forgotten once out of sight
    m.strays.retain_mut(|(e, t)| {
        let Ok((_, mut p, Some(mut o), _, claimed, _)) = people.get_mut(*e) else { return false };
        *t += dt;
        let (at, p) = (p.body.place, &mut *p);
        if !claimed && (gap(at, hero) > 55.0 || *t > 40.0) && !base.shown(at) { base.commands.entity(*e).try_despawn(); return false; }
        if let Some(c) = &mut p.body.care { c.task = Task::None; }
        if let Some(s) = p.body.seat && p.body.mode == Mode::Seat { if let Ok(r) = rides.get(s.car) { p.body.leave(r); } return true; }
        let away = at + ((at - hero).with_y(0.0).normalize_or(DVec3::X)) * 12.0;
        if *t < 9.0 { o.follow(dt, p, away, Pace::Sprint, 1.0, None, None, &cars, &base.town); } else { p.want = default(); }
        true
    });

    let Some(mut u) = m.unit.take() else { fights.clear(); return };
    for v in fights.read() { if v.to.is_some_and(|e| u.crew.contains(&Some(e))) && let Ok(q) = people.get(v.by) { (u.fear, u.from) = (9.0, q.1.body.place); } }
    m.unit = shift(m, &mut u, dt, &mut base, &rides, &cars, &mut people).then_some(u);
}

/// Who can still work: the driver, the doctor
fn able(u: &Unit, people: &Folk) -> [bool; 2] { u.crew.map(|e| e.and_then(|e| people.get(e).ok()).is_some_and(|q| q.1.body.alive)) }

/// One picture of their work; false once nobody is left
fn shift(m: &mut Medics, u: &mut Unit, dt: f32, base: &mut Base, rides: &Query<&Ride>, cars: &[Vehicle], people: &mut Folk) -> bool {
    let Ok(ride) = rides.get(u.car) else { return true };
    u.t += dt;
    u.fear = (u.fear - dt).max(0.0);
    let fit = able(u, people);
    // shot at in the moving van: whoever is left runs away
    let shot = u.age > 0.5 && u.job != Job::Work && (0..2).any(|i| u.crew[i].is_some() && !fit[i]);
    for i in 0..2 { if !fit[i] && u.age > 0.5 && let Some(e) = u.crew[i].take() && people.get(e).is_ok() { m.strays.push((e, 60.0)); } }
    if shot || u.age > 0.5 && fit == [false; 2] {
        for e in u.crew.iter_mut().filter_map(|e| e.take()) { m.strays.push((e, 0.0)); }
        base.commands.entity(u.car).remove::<(Beat, Robot)>().insert(Borrowed);
        if let Some(p) = u.patient { base.commands.entity(p).try_remove::<Claimed>(); }
        return false;
    }
    let driver = if fit[0] { 0 } else { 1 };
    let doctor = if fit[1] { 1 } else { 0 };
    // ---------- in and out of the van
    let mut ready = [false; 2]; // on the feet
    let mut sits = [true; 2];
    for i in 0..2 {
        let Some((_, mut p, Some(mut o), ..)) = u.crew[i].and_then(|e| people.get_mut(e).ok()) else { continue };
        let p = &mut *p;
        p.want = default();
        sits[i] = p.body.mode == Mode::Seat;
        if u.job != Job::Work { if let Some(c) = &mut p.body.care { (c.task, c.case) = (Task::None, false); } continue; }
        let home = u.step == Step::Home && u.t > 0.5 && u.fear <= 0.0;
        match p.body.mode {
            Mode::Seat if !home => { p.body.leave(ride); }
            Mode::Walk if u.fear > 0.0 => { // under cover first
                if let Some(c) = &mut p.body.care { c.task = Task::None; }
                let at = p.body.place;
                let to = at + (at - u.from).with_y(0.0).normalize_or(DVec3::X) * 12.0;
                if gap(at, u.from) < 45.0 { o.follow(dt, p, to, Pace::Sprint, 1.0, None, None, cars, &base.town); }
            }
            Mode::Walk if home => {
                let seat = Seat { car: u.car, n: if i == driver { 0 } else { 1 } };
                let door = ride.vehicle.outside(ride.cabin.door(seat.n));
                if let Some(c) = &mut p.body.care { c.task = Task::None; }
                if gap(p.body.place, door) < 1.3 { p.body.enter(seat, ride); } else { o.follow(dt, p, door, if gap(p.body.place, door) > 9.0 { Pace::Run } else { Pace::Walk }, 0.4, None, None, cars, &base.town); }
                if u.t > 40.0 { p.body.sit(seat); }
            }
            Mode::Walk => ready[i] = true,
            _ => {}
        }
    }
    if u.job != Job::Work { return true; }
    if u.fear > 0.0 { // begins again afterwards
        if matches!(u.step, Step::Walk | Step::Treat | Step::Fetch | Step::Roll) { (u.step, u.t) = (Step::Walk, 0.0); } else { u.t = 0.0; }
        return true;
    }
    // ---------- the next one
    if u.patient.is_none_or(|e| !people.contains(e)) {
        u.patient = None;
        let next = people.iter().filter(|q| q.0 != u.crew[0].unwrap_or(q.0) || u.crew[0].is_none()).filter(|q| m.down.contains_key(&q.0) && (!q.1.body.alive || q.1.body.waits) && q.1.body.bed.is_none() && q.1.body.still().is_some_and(|s| s > 0.3)).map(|q| (gap(q.1.body.place, u.at.place), q.0)).filter(|q| q.0 < if u.step == Step::Home && u.t < 0.5 { 48.0 } else { ROUND }).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, e)) = next && (u.step != Step::Home || u.t < 0.5 || !sits.iter().all(|s| *s)) {
            base.commands.entity(e).try_insert(Claimed);
            (u.patient, u.step, u.t, u.save) = (Some(e), Step::Walk, 0.0, m.dice.roll() < if m.film { 0.0 } else { SAVED });
        } else if u.step != Step::Home { (u.step, u.t) = (Step::Home, 0.0); }
        if u.step == Step::Home && u.t > 1.0 && sits.iter().all(|s| *s) {
            info!("medics: they drive off");
            (u.job, u.route, u.route_t, u.age, u.lost) = (Job::Leave, None, -1.0, 1.0, 0.0);
        }
        if u.patient.is_none() { return true; }
    }
    let e = u.patient.unwrap();
    let Ok((_, q, ..)) = people.get(e) else { return true };
    let alive = q.body.alive;
    if q.body.bed.is_none() { // lies as they fell
        let (head, hips) = (q.body.joint(bone::HEAD), q.body.joint(bone::HIPS));
        let axis = flat(hips - head);
        u.lies = (q.body.joint(bone::SPINE2).with_y(q.body.place.y), axis.x.atan2(axis.y));
    }
    if alive && !q.body.waits { // got up by themselves
        base.commands.entity(e).try_remove::<Claimed>();
        (u.patient, u.step, u.t) = (None, Step::Walk, 0.0);
        return true;
    }
    let (chest, axis) = u.lies;
    let free = |p: DVec3| base.town.city.collide(p.x, p.z, 0.3, p.y + 0.9).is_none() && !cars.iter().any(|c| { let l = c.inside(p) - Vec3::Z * c.mid; l.x.abs() < c.size.x / 2.0 + 0.25 && l.z.abs() < c.size.y / 2.0 + 0.25 });
    let beside = |side: f32, along: f64, far: f64| chest + left(axis) * side as f64 * far + ahead(axis) * along;
    if u.step == Step::Walk && u.t <= dt { // the doctor on the side that is nearer and free
        let side = if (u.at.place - chest).dot(left(axis)) > 0.0 { 1.0 } else { -1.0 };
        u.side = if free(beside(side, 0.0, 0.62)) || !free(beside(-side, 0.0, 0.62)) { side } else { -side };
    }
    let rear = u.at.place + ahead(u.at.heading) * (u.at.mid - u.at.size.y / 2.0) as f64;
    // where they stand with the stretcher at the van: behind it, or at one of its rear corners when a car is in the way there
    let half = u.at.size.x as f64 / 2.0;
    let r = REACH as f64;
    let load = [(0.0, r + 1.02), (half, r + 0.6), (-half, r + 0.6), (half + 0.8, 0.2), (-half - 0.8, 0.2)].iter().map(|(x, z)| rear + left(u.at.heading) * *x - ahead(u.at.heading) * *z).find(|p| free(*p)).unwrap_or(rear - ahead(u.at.heading) * 1.02);
    // the stretcher stands beside the patient, its foot end at their feet
    let (bed, turn) = { let c = chest + ahead(axis) * 0.38; let (a, b) = (c - left(axis) * u.side as f64 * 0.72, c + left(axis) * u.side as f64 * 0.72); let ok = |c: DVec3| free(c) && free(c - ahead(axis) * REACH as f64); (if ok(a) || !ok(b) { a } else { b }, axis) };
    let (crew, town) = (u.crew, &base.town);
    let walk = |i: usize, people: &mut Folk, goal: DVec3, pace: Pace, stop: f32, face: f32, task: Option<Task>, case: bool| -> bool {
        let Some((_, mut p, Some(mut o), ..)) = crew[i].and_then(|e| people.get_mut(e).ok()) else { return false };
        if !ready[i] { return false; }
        let p = &mut *p;
        let d = o.follow(dt, p, goal, pace, stop, Some(face), None, cars, town);
        let near = d < stop + 0.12;
        if let Some(c) = &mut p.body.care { c.case = case; c.task = task.filter(|t| near || *t == Task::Push).unwrap_or_default(); }
        near && wrap(face - p.body.heading).abs() < 0.35
    };
    let to = |from: DVec3, at: DVec3| { let d = flat(at - from); d.x.atan2(d.y) };
    let helper = driver != doctor;
    let (one, two) = (beside(u.side, 0.0, 0.62), beside(-u.side, 0.22, 0.66));
    let next = |u: &mut Unit, s: Step| { debug!("medics: {s:?} after {:.1} s", u.t); (u.step, u.t) = (s, 0.0); };
    let kneel = if alive { Task::Tend } else { Task::Press };
    // no nearer for a while: something stands in the way
    if u.t <= dt * 1.5 { (u.near, u.idle) = (f32::MAX, 0.0); }
    if let Some((_, q, ..)) = u.crew[driver].and_then(|e| people.get(e).ok()) {
        let d = gap(q.body.place, if u.step == Step::Roll { bed - ahead(turn) * REACH as f64 } else { load });
        if d < u.near - 0.25 { (u.near, u.idle) = (d, 0.0); } else { u.idle += dt; }
    }
    let stalled = u.idle > 6.0;
    match u.step {
        Step::Home => {}
        Step::Walk => {
            let pace = if gap(chest, u.at.place) > 6.0 { Pace::Run } else { Pace::Walk };
            let there = walk(doctor, people, one, pace, 0.14, to(one, chest), Some(kneel), true);
            if helper { walk(driver, people, two, pace, 0.14, to(two, chest), Some(Task::Tend), false); }
            if there || u.t > 24.0 { next(u, Step::Treat); }
        }
        Step::Treat => {
            let done = u.t > if alive { TEND } else { PRESS } + 1.0;
            let down = !(done && (alive || u.save));
            walk(doctor, people, one, Pace::Walk, 0.14, to(one, chest), down.then_some(kneel), true);
            // for the worst the other one fetches the stretcher meanwhile
            if !alive && !u.save && helper && u.t > 3.0 { next(u, Step::Fetch); return true; }
            if helper { walk(driver, people, two, Pace::Walk, 0.14, to(two, chest), down.then_some(Task::Tend), false); }
            if !done { return true; }
            if alive || u.save {
                let mut p = people.get_mut(e).unwrap().1;
                info!("medics: {}", if alive { "somebody hurt is on the feet again" } else { "somebody came round" });
                p.body.revive(62.0, &base.town.ground());
                m.down.remove(&e);
                base.commands.entity(e).try_remove::<Claimed>();
                u.patient = None;
                next(u, Step::Walk);
            } else { next(u, Step::Fetch); }
        }
        Step::Fetch => {
            if helper { walk(doctor, people, one, Pace::Walk, 0.14, to(one, chest), Some(Task::Press), true); }
            if walk(driver, people, load, Pace::Run, 0.25, u.at.heading, None, false) || u.t > 16.0 { next(u, Step::Roll); }
        }
        Step::Roll => {
            if helper { walk(doctor, people, one, Pace::Walk, 0.14, to(one, chest), Some(Task::Press), true); }
            let stand = bed - ahead(turn) * REACH as f64;
            if u.t < 0.6 { walk(driver, people, load, Pace::Walk, 0.4, u.at.heading, Some(Task::Push), false); return true; }
            if walk(driver, people, stand, Pace::Walk, 0.16, turn, Some(Task::Push), false) || u.t > 26.0 || stalled {
                info!("medics: onto the stretcher");
                next(u, Step::Lift);
            }
        }
        Step::Lift | Step::Back => {
            let lift = u.step == Step::Lift;
            if helper { let door = ride.vehicle.outside(ride.cabin.door(1)); if lift { walk(doctor, people, one, Pace::Walk, 0.14, to(one, chest), Some(Task::Tend), true); } else { walk(doctor, people, door, Pace::Walk, 0.5, u.at.heading, None, true); } }
            let done = if lift { let stand = bed - ahead(turn) * REACH as f64; walk(driver, people, stand, Pace::Walk, 0.3, turn, Some(Task::Push), false); u.t > 1.7 }
                else { walk(driver, people, load, Pace::Walk, 0.3, u.at.heading, Some(Task::Push), false) || u.t > 30.0 || stalled };
            // the stretcher is wherever its bar is
            let Some((at, h)) = u.crew[driver].and_then(|e| people.get(e).ok()).map(|q| (q.1.body.place, q.1.body.heading)) else { return true };
            let mut p = people.get_mut(e).unwrap().1;
            let mid = at + ahead(h) * REACH as f64;
            let b = p.body.bed.get_or_insert_with(|| Bed::new(mid, h));
            (b.place, b.heading) = (mid, h);
            p.want = default();
            if !done { return true; }
            if lift { next(u, Step::Back); return true; }
            info!("medics: somebody was taken away");
            m.down.remove(&e);
            base.commands.entity(e).try_despawn();
            if let Some(Ok(mut q)) = u.crew[driver].map(|e| people.get_mut(e)) && let Some(c) = &mut q.1.body.care { c.task = Task::None; }
            u.patient = None;
            next(u, Step::Walk);
        }
    }
    true
}
