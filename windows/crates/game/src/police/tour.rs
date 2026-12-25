//! `--tour 70`: the player's car drives round the city by itself at up to so many km/h, for trying out what happens in a chase.

use super::*;
use shared::pursuit::{Car as Own, Path, Thing, bend_speed};

#[derive(Resource)]
pub struct Tour { limit: f64, pilot: Chaser, route: Option<Route>, dice: Dice }
impl Tour { pub fn new(kmh: f64) -> Tour { Tour { limit: kmh / 3.6, pilot: Chaser::default(), route: None, dice: Dice::new(7) } } }

pub(super) fn tour(time: Res<Time>, ways: Option<Res<Ways>>, town: Res<Town>, me: Option<Res<Me>>, t: Option<ResMut<Tour>>, mut auto: ResMut<car::Auto>, cars: Query<(Entity, &Ride)>) {
    let (Some(me), Some(mut t), Some(ways)) = (me, t, ways) else { return };
    let Some((e, r)) = me.drives.and_then(|e| cars.get(e).ok()) else { return };
    let t = &mut *t;
    let v = r.vehicle;
    let (at, speed) = (v.place, v.speed.dot(r.turn * Vec3::Z) as f64);
    if t.route.as_mut().is_none_or(|r| { let l = r.locate(at.x, at.z); l.left < 60.0 || l.off > 30.0 }) {
        let to = at + ahead(v.heading + t.dice.between(-0.7, 0.7)) * 700.0;
        t.route = ways.0.route([at.x, at.z], Some(v.heading as f64), [to.x, to.z], 2);
    }
    let Some(r) = &mut t.route else { return };
    let s = r.locate(at.x, at.z).s;
    let road = r.at(s).road;
    let side = if road.one_way { 0.0 } else { road.width * 0.2 };
    let [x, z, h] = r.point(s + 5.0 + speed.abs() * 0.55);
    let want = bend_speed(r, s, speed.abs(), 7.0).min(t.limit);
    let others: Vec<Thing> = cars.iter().filter(|c| c.0 != e && gap(c.1.vehicle.place, at) < 60.0).map(|(_, c)| { let v = c.vehicle; let m = v.place + ahead(v.heading) * v.mid as f64; Thing { at: [m.x, m.z], speed: [v.speed.x as f64, v.speed.z as f64], width: v.size.x as f64, length: v.size.y as f64, person: false } }).collect();
    let own = Own { at: at.to_array(), heading: v.heading as f64, speed, width: v.size.x as f64, length: v.size.y as f64 };
    auto.0 = Some(vec![(0.0, t.pilot.step(time.delta_secs_f64(), &town.city, own, [x - h.cos() * side, z + h.sin() * side], want, &others))]);
}
