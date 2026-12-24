//! For trying the metro out without anybody at the keys: walks from the street into a station, rides some stops and comes up again.

use super::{Aboard, Here};
use crate::city::Town;
use crate::people::{People, Person, body::{Pace, Want}, hero::Me};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::metro::{Along, Metro, Part, Place};
use std::collections::VecDeque;

/// Station, how many stops (below 0: the other way), and whether to sit; `--tour 5,2,1`.
/// `--tour 5,0,20` only stands on the platform, 20 m from its middle
#[derive(Resource, Default)]
pub struct Tour { pub plan: Option<[i32; 3]>, step: u8, way: VecDeque<[f64; 2]>, to: usize, said: f32, wait: f32 }

/// Points to walk through from the pavement down to the platform of a station
pub fn way_down(m: &Metro, station: usize, exit: usize) -> Vec<[f64; 2]> {
    let s = &m.stations[station];
    // floors that meet, from the exit to the platform
    let touch = |a: usize, b: usize| {
        let (f, g) = (&s.floors[a], &s.floors[b]);
        let over = |p: [f64; 2], q: [f64; 2]| [p[0].max(q[0]), p[1].min(q[1])];
        let (x, z) = (over(f.x, g.x), over(f.z, g.z));
        let mid = [(x[0] + x[1]) / 2.0, (z[0] + z[1]) / 2.0];
        let wide = (x[1] - x[0]).max(z[1] - z[0]);
        (x[1] - x[0] > -0.05 && z[1] - z[0] > -0.05 && wide > 1.0 && (f.height(mid[0], mid[1]) - g.height(mid[0], mid[1])).abs() < 0.3).then_some(mid)
    };
    let from = s.exits[exit].floor;
    let mut came: Vec<Option<(usize, [f64; 2])>> = vec![None; s.floors.len()];
    let mut queue = VecDeque::from([from]);
    while let Some(a) = queue.pop_front() { for b in 0..s.floors.len() { if b != from && came[b].is_none() && let Some(p) = touch(a, b) { came[b] = Some((a, p)); queue.push_back(b); } } }
    let last = s.floors.iter().position(|f| f.part == Part::Platform).expect("a platform");
    let mut out = vec![[1.6, 40.0], [1.6, 45.0]];
    let mut at = last;
    while let Some((a, p)) = came[at] {
        let f = &s.floors[a];
        out.push(if f.part == Part::Stairs && p[1] < 47.0 || s.floors[at].part == Part::Stairs && a == last { [1.6, p[1]] } else { p });
        if f.part == Part::Hall { out.push([-1.47, s.gate - 1.6]); out.push([-1.47, s.gate + 1.7]); }
        if f.part == Part::Exit { // beside the post in the middle of the pavement
            let (m, q) = ([(f.x[0] + f.x[1]) / 2.0, (f.z[0] + f.z[1]) / 2.0], s.exits[exit].out);
            let ends = |o: f64, r: [f64; 2]| if o > 0.0 { r[1] + 2.4 } else { r[0] - 2.4 };
            out.push(m);
            out.push(if f.along == Along::X { [ends(q[0], f.x), m[1] + 0.52] } else { [m[0] + 0.52, ends(q[1], f.z)] });
        }
        at = a;
    }
    out.reverse();
    out.into_iter().map(|p| s.world(p[0], p[1])).collect()
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Tour>().add_systems(Update, tour.run_if(resource_exists::<Me>).after(People::Think).before(super::sit));
}

fn tour(time: Res<Time>, town: Res<Town>, here: Res<Here>, aboard: Res<Aboard>, mut me: ResMut<Me>, mut t: ResMut<Tour>, mut people: Query<&mut Person>) {
    let (Some([station, stops, seat]), Ok(mut p)) = (t.plan, people.get_mut(me.hero)) else { return };
    let m = &town.metro;
    let station = station as usize;
    let (s, l) = (&m.stations[station], &m.lines[m.stations[station].line]);
    let dir = if stops > 0 { 1.0 } else { -1.0 };
    let dt = time.delta_secs();
    t.said -= dt;
    t.wait += dt;
    let at = p.body.place;
    if t.said < 0.0 { t.said = 2.0; info!("tour {}: {:.1} {:.1} {:.1}, {:?}, health {:.0}{}", t.step, at.x, at.y, at.z, here.place, p.body.health, if t.step == 2 { format!(", waits {:?}", l.wait(s.k, dir, m.now)) } else { String::new() }); }
    match t.step {
        0 if stops == 0 => { // only to look at the platform, from a place along it
            let [x, z] = s.world(1.6, seat as f64);
            p.body.stand(DVec3::new(x, s.y, z), s.turn as f32);
            t.step = 7;
        }
        0 => {
            let q = &s.exits[0];
            let up = DVec3::new(q.top[0], 0.0, q.top[1]);
            p.body.stand(up, (q.mid[0] - q.top[0]).atan2(q.mid[1] - q.top[1]) as f32);
            t.way = way_down(m, station, 0).into();
            t.to = l.stations[(s.k as i32 + stops).clamp(0, l.stations.len() as i32 - 1) as usize];
            t.step = 1;
            info!("tour from {} to {}", s.name, m.stations[t.to].name);
        }
        1 | 5 if t.way.is_empty() => { t.step += 1; t.wait = 0.0; }
        2 => if let Some(tr) = m.all().find(|r| r.station == Some(station) && r.run.dir == dir && r.run.open > 0.9 && r.run.left > 7.0) {
            // to the closest door, in, and to a bench
            let [_, z] = s.local(at.x, at.z);
            let Some(d) = (0..4).flat_map(|i| shared::metro::DOORS.map(|d| tr.along(i, s.e) + d)).min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs())) else { return };
            let side = tr.side.signum();
            t.way = [[side * 3.9, d], [side * 6.0, d], [side * 6.1, d + if d.rem_euclid(19.4) < 9.7 { 1.2 } else { -1.2 }]].map(|q| s.world(q[0], q[1])).into();
            (t.step, t.wait) = (3, 0.0);
            info!("tour: doors open, {:.1} s left", tr.run.left);
        },
        3 => if let Some(Place::Car(..)) = here.place && (t.way.is_empty() || t.wait > 16.0) { t.way.clear(); if seat != 0 && aboard.0.get(&me.hero).is_some_and(|r| r.seat.is_none()) { me.act = true; } t.step = 4; t.wait = 0.0; info!("tour: in the train"); },
        4 => if let Some(Place::Car(a, b, c)) = here.place {
            let tr = &m.trains[a][b];
            if tr.station == Some(t.to) && tr.run.open > 0.95 {
                if aboard.0.get(&me.hero).is_some_and(|r| r.seat.is_some()) { me.act = true; return; }
                let s = &m.stations[t.to];
                let [_, z] = tr.cars[c].local(at.x, at.z);
                let d = shared::metro::DOORS.into_iter().min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs())).unwrap_or(2.3);
                let k = tr.cars[c].door;
                let mut way: VecDeque<_> = [[0.0, d], [k * 1.2, d], [k * 3.0, d]].map(|q| tr.cars[c].world(q[0], q[1])).into();
                if s.open { way.extend(way_down(m, t.to, 0).into_iter().rev()); way.push_back(s.exits[0].top); }
                t.way = way;
                t.step = 5;
                info!("tour: out at {}", s.name);
            }
        },
        6 => { info!("tour done at {:.1} {:.1} {:.1}", at.x, at.y, at.z); t.step = 7; }
        _ => {}
    }
    let Some(to) = t.way.front().copied() else { return };
    let d = Vec2::new((to[0] - at.x) as f32, (to[1] - at.z) as f32);
    if d.length() < 0.4 { t.way.pop_front(); return; }
    p.want = Want { go: d.normalize() * d.length().clamp(0.45, 1.0), pace: if t.step == 3 { Pace::Walk } else { Pace::Run }, ..default() };
}
