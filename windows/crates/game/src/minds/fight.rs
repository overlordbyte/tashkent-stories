//! What somebody does who was wronged by the player, and how they fight if it comes to that: with footwork and timing that they get better at.

use super::{Mind, Minds, Reported, drive::Out};
use crate::arms::{Control, Fight, Fighter, Harm, hold_of};
use crate::people::{Moves, People, Person, body::{Mode, Pace, Want}, crowd::{Passer, part}, hero::Me, looks::WHO, theft::Robbed};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::minds::folk::{Choice, Decision};
use shared::minds::gyms::{Boxer, Habits, Lesson, REACH, Skill, see_foe};
use shared::minds::lines::Say;
use shared::minds::net::forward;

/// A fist fight with the player
pub struct Bout { left: f32, look: f32, go: f32, round: f32, punch: bool, decision: Option<Decision>, watch: Watch, begun: f32 }
/// How the player fights, so that it can be practised against
#[derive(Default)]
struct Watch { time: f32, close: f32, blows: u32, swung: bool, ahead: f32, back: f32, side: f32, range: f32 }
impl Watch {
    fn habits(&self) -> Habits {
        let t = self.time.max(0.5);
        let k = |v: f32| (v / t).clamp(0.0, 1.0);
        Habits { rush: k(self.ahead).max(0.2), rate: (self.blows as f32 / self.close.max(1.0) / 1.9).clamp(0.05, 1.0), back: k(self.back).min(0.7), side: k(self.side).min(0.5), range: if self.blows > 0 { (self.range / self.blows as f32).clamp(0.9, 1.4) } else { 1.1 } }
    }
}

/// The player holds something that kills
pub fn armed(f: Option<&Fighter>) -> bool { f.is_some_and(|f| !f.arm().melee()) }

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (make_up, box_them).chain().after(People::Think).before(Control)).add_systems(Update, harmed.in_set(People::After).after(Fight));
}

/// The player hurt somebody
fn harmed(mut told: MessageReader<Harm>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, mut people: Query<(Entity, &mut Mind, &Person)>) {
    let minds = &mut *minds;
    for h in told.read() {
        if me.as_ref().is_none_or(|m| m.hero != h.by) { continue; }
        let Ok((e, mut m, p)) = people.get_mut(h.who) else { continue };
        let at = p.body.chest().as_vec3();
        if !p.body.alive { minds.folk.suffer(m.who, 1.0); }
        else if let Some(b) = &mut m.bout { b.left = b.left.max(14.0); if minds.roll() < 0.2 { minds.say(e, m.who, Some(p.look), at, Say::Hurt, default()); } }
        else { m.wronged(minds, (h.much / 20.0).clamp(0.3, 1.0)); }
        // somebody who sees it does not like it
        if h.fists && minds.roll() < 0.12 && let Some((e, m, p)) = people.iter().filter(|q| q.0 != h.who && q.2.body.free() && q.1.bout.is_none() && q.2.body.place.as_vec3().distance(at) < 9.0).min_by(|a, b| a.2.body.place.as_vec3().distance(at).total_cmp(&b.2.body.place.as_vec3().distance(at))) { minds.say(e, m.who, Some(p.look), p.body.chest().as_vec3(), Say::Calmdown, default()); }
    }
}

/// Let it go, shout, fight, run or call the police: by character, by mood, and by how that ended before
fn make_up(time: Res<Time>, me: Option<Res<Me>>, moves: Res<Moves>, mut minds: ResMut<Minds>, mut commands: Commands, heroes: Query<(&Person, Option<&Fighter>), Without<Passer>>, mut people: Query<(Entity, &mut Mind, &mut Passer, &mut Person, Option<&mut Fighter>, Has<Robbed>, Option<&mut Out>)>, mut calls: MessageWriter<Reported>) {
    let Some(Ok((hero, gun))) = me.map(|m| heroes.get(m.hero)) else { return };
    let minds = &mut *minds;
    let dt = time.delta_secs();
    for (e, mut m, mut w, mut p, f, robbed, out) in &mut people {
        let (m, w, p) = (&mut *m, &mut *w, &mut *p);
        // how did it end?
        if let Some((d, t, health)) = &mut m.since {
            *t += dt;
            if *t > 14.0 || !p.body.alive { let r = if p.body.alive { 0.3 - (*health - p.body.health).max(0.0) / 40.0 } else { -1.5 }; let d = *d; m.since = None; minds.end(&d, r); }
        }
        if !p.body.alive { m.upset = 0.0; continue; }
        if m.upset <= 0.0 || !p.body.free() || m.bout.is_some() { continue; }
        m.upset = 0.0;
        let to = (hero.body.place - p.body.place).as_vec3();
        let far = to.length();
        if far > 40.0 || !hero.body.alive { continue; }
        let (foot, holds) = (!hero.body.in_car(), armed(gun));
        // whoever has tried to be patient and is struck again has only two ways left
        let again = m.since.as_ref().is_some_and(|s| s.1 < 9.0);
        let allowed: &[Choice] = if again && foot && far < 5.0 && !holds { &[Choice::Fight, Choice::Flee] } else if holds && foot && far < 30.0 { &[Choice::Flee] } else if foot && far < 18.0 { &Choice::ALL } else { &[Choice::Go, Choice::Shout, Choice::Flee, Choice::Police] };
        let d = minds.chooser.choose(&minds.folk.all[m.who], holds, minds.strength, allowed, &mut minds.folk.rand);
        if let Some((d, ..)) = m.since.take() { minds.end(&d, -0.6); }
        debug!("{}: {:?}", minds.folk.all[m.who].name, d.choice);
        part(w, p);
        let at = p.body.chest().as_vec3();
        let acts = &moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize];
        let face = Some(to.x.atan2(to.z));
        match d.choice {
            Choice::Fight => { fight(&mut commands, minds, e, m, p, f, Some(d)); continue; }
            Choice::Flee => { let long = 6.0 + 3.0 * minds.roll(); w.run_from(p, hero.body.place, long); minds.say(e, m.who, Some(p.look), at, Say::Flee, default()); }
            // whoever got out of a car, or was dragged out of one, has something better to do than to stand there
            _ if robbed || out.is_some() => {}
            Choice::Go => { minds.say(e, m.who, Some(p.look), at, Say::Leave, default()); }
            Choice::Shout => { (w.stop, w.face, p.body.act) = (3.5, face, Some(acts.talk[m.who % 2])); minds.say(e, m.who, Some(p.look), at, Say::Shout, default()); }
            Choice::Police => { (w.stop, w.face, p.body.act) = (9.0, face, Some(acts.phone[0])); calls.write(Reported { by: e, at }); minds.say(e, m.who, Some(p.look), at, Say::Police, default()); }
        }
        m.since = Some((d, 0.0, p.body.health));
    }
}

/// Puts the fists up
pub fn fight(commands: &mut Commands, minds: &mut Minds, e: Entity, m: &mut Mind, p: &Person, f: Option<Mut<Fighter>>, decision: Option<Decision>) {
    m.bout = Some(Bout { left: 16.0, look: 0.0, go: 1.0, round: 0.0, punch: false, decision, watch: default(), begun: p.body.health });
    minds.stats.fights += 1;
    match f { Some(mut f) => f.anger(1e3), None => { let mut f = Fighter::default(); f.anger(1e3); commands.entity(e).try_insert(f); } }
    minds.say(e, m.who, Some(p.look), p.body.chest().as_vec3(), Say::Fight, default());
}

/// One step of everybody who fights the player
fn box_them(time: Res<Time>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, heroes: Query<(&Person, Option<&Fighter>), Without<Passer>>, mut people: Query<(Entity, &mut Mind, &mut Passer, &mut Person, &mut Fighter)>) {
    let hero = me.and_then(|m| heroes.get(m.hero).ok().map(|h| (m.hero, h.0, h.1)));
    let (dt, minds) = (time.delta_secs(), &mut *minds);
    for (e, mut m, mut w, mut p, mut f) in &mut people {
        let (m, w, p, f) = (&mut *m, &mut *w, &mut *p, &mut *f);
        let Some(b) = &mut m.bout else { continue };
        let Some((foe, hero, arms)) = hero else { (m.bout, w.stop) = (None, 0.0); f.calm_down(&mut p.body); continue };
        let bat = arms.is_some_and(|f| f.arm().grip.is_some() && f.arm().melee());
        let d = (hero.body.place - p.body.place).as_vec3().with_y(0.0);
        let l = d.length().max(1e-3);
        let at = p.body.chest().as_vec3();
        let t = minds.folk.all[m.who].traits;
        b.left -= dt;
        // ---------- is it over?
        let beaten = p.body.alive && p.body.health < 18.0 + 18.0 * (1.0 - t.courage);
        let won = !hero.body.alive;
        if !p.body.alive || beaten || won || b.left < 0.0 || l > 24.0 || hero.body.in_car() || armed(arms) && t.courage < 0.8 {
            let b = m.bout.take().unwrap();
            f.calm_down(&mut p.body);
            w.stop = 0.0;
            let lost = beaten || !p.body.alive;
            minds.strength = (minds.strength + if lost { 0.12 } else if won { -0.2 } else { 0.0 }).clamp(0.0, 1.0);
            if let Some(d) = &b.decision { minds.end(d, if !p.body.alive { -1.5 } else if beaten { -0.9 } else if won { 1.0 } else { 0.1 - (b.begun - p.body.health).max(0.0) / 60.0 }); }
            if lost { minds.stats.lost += 1; if b.watch.close > 1.5 && b.watch.blows > 0 { minds.teach(Lesson::Fighter { habits: b.watch.habits(), bat }); } }
            if !p.body.alive { continue; }
            if beaten { minds.say(e, m.who, Some(p.look), at, Say::Giveup, default()); w.run_from(p, hero.body.place, 7.0); } else { minds.say(e, m.who, Some(p.look), at, if won { Say::Won } else { Say::Leave }, default()); if armed(arms) { w.run_from(p, hero.body.place, 6.0); } }
            continue;
        }
        if w.flee > 0.0 { continue; } // a car comes at them
        // ---------- how the player fights
        let (cool, swings) = arms.map_or((0.0, false), Fighter::blows);
        let way = d / l;
        let v = hero.body.velocity;
        let s = &mut b.watch;
        if l < 3.0 {
            s.time += dt;
            if v.dot(-way) > 0.4 || l < 1.2 { s.ahead += dt; } else if v.dot(way) > 0.4 { s.back += dt; }
            if v.dot(way.cross(Vec3::Y)).abs() > 0.5 { s.side += dt; }
            if l < 1.7 { s.close += dt; }
            if swings && !s.swung { s.blows += 1; s.range += l; }
        }
        s.swung = swings;
        // ---------- what to do next
        let reach = if bat { 1.7 } else { REACH };
        let (wait, busy) = f.blows();
        b.look -= dt;
        if b.look <= 0.0 {
            b.look = 0.1;
            let closing = v.dot(-way) + p.body.velocity.dot(way);
            let x = see_foe(&Boxer { health: p.body.health, cool: wait, ..default() }, &Boxer { health: hero.body.health, cool, swing: swings, down: hero.body.mode != Mode::Walk }, l, closing, reach, t.temper);
            let mut o = [0.0; 3];
            forward(&minds.brains.fighter, Skill::Fighter.sizes(), &x, &mut o);
            (b.go, b.round, b.punch) = (o[0], o[1], o[2] > 0.0);
        }
        f.stay = true;
        f.face = Some(way.x.atan2(way.z));
        let h = hold_of(&mut p.body);
        (h.guarding, h.target) = (true, hero.body.place + DVec3::Y * 1.4);
        p.body.act = None;
        w.stop = 0.5;
        let (ahead, side) = (Vec2::new(way.x, way.z), Vec2::new(-way.z, way.x) * if m.who % 2 == 0 { 1.0 } else { -1.0 });
        // whoever lies on the ground is left alone
        let fair = hero.body.mode == Mode::Walk;
        p.want = if l > 3.2 { Want { go: ahead, pace: Pace::Run, ..default() } } else {
            let b = if fair { b.go } else if l < 1.6 { -0.6 } else { 0.0 };
            let v = ahead * if b > 0.0 { b * 2.7 } else { b * 1.8 } + side * m.bout.as_ref().unwrap().round * 0.9;
            // a crawl looks like dancing on the spot
            let k = v.length() / 3.05;
            Want { go: if k < 0.09 { Vec2::ZERO } else { v / 3.05 / k.max(1.0) }, pace: Pace::Run, ..default() }
        };
        if m.bout.as_ref().unwrap().punch && fair && l < REACH + 0.25 && wait <= 0.0 && !busy && p.body.mode == Mode::Walk { f.punch = Some(Some(foe)); }
    }
}
