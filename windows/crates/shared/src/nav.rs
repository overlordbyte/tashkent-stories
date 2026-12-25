//! Ways through the city, after `missions/nav.js` of the browser game: which streets to take, where to turn, and where on the way somebody is.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::f64::consts::PI;

/// Usual speed in a street of each rank, km/h
const KMH: [f64; 8] = [19.0, 19.0, 19.0, 38.0, 48.0, 58.0, 68.0, 68.0];
const GRID: f64 = 250.0;

/// An angle between -PI and PI
pub fn wrap(a: f64) -> f64 { a.sin().atan2(a.cos()) }

struct Edge { ends: [u32; 2], name: i16, rank: u8, one_way: bool, width: f64, /// a building stands in the lane: go round if possible
    tight: bool, length: f64, shape: Vec<[f64; 2]> }

#[derive(Default)]
pub struct Nav { names: Vec<String>, nodes: Vec<[f64; 2]>, edges: Vec<Edge>, /// edges that leave a node: edge * 2, plus 1 if backwards
    out: Vec<Vec<u32>>, grid: HashMap<(i32, i32), Vec<u32>> }

/// The nearest point of a street. `s`: metres from the start of the edge; `heading` from its start to its end
#[derive(Clone, Copy, Debug)]
pub struct Snap { edge: usize, pub x: f64, pub z: f64, pub distance: f64, s: f64, pub heading: f64, pub width: f64, pub one_way: bool }

#[derive(Clone, Copy, PartialEq)]
struct Open(f64, u32);
impl Eq for Open {}
impl Ord for Open { fn cmp(&self, o: &Self) -> Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)) } }
impl PartialOrd for Open { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

#[derive(serde::Deserialize)]
struct Head { names: Vec<String>, nodes: usize, edges: usize, points: usize }

impl Nav {
    /// Reads `roads.bin`. Only streets between `low` and `high` count, and of those only the ones from which every other can be reached and left again.
    pub fn new(file: &[u8], low: [f64; 2], high: [f64; 2]) -> Nav {
        let n = u32::from_le_bytes(file[..4].try_into().unwrap()) as usize;
        let head: Head = serde_json::from_slice(&file[4..4 + n]).expect("the head of roads.bin");
        let mut at = 4 + n;
        let mut long = |n: usize| -> Vec<i32> { let v = file[at..at + n * 4].as_chunks().0.iter().map(|b| i32::from_le_bytes(*b)).collect(); at += n * 4; v };
        let (xy, ab) = (long(head.nodes * 2), long(head.edges * 2));
        let mut short = |n: usize| -> Vec<i16> { let v = file[at..at + n * 2].as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)).collect(); at += n * 2; v };
        let (info, steps) = (short(head.edges * 3), short(head.points * 2));
        let nodes: Vec<[f64; 2]> = xy.as_chunks::<2>().0.iter().map(|p| p.map(|v| v as f64 / 10.0)).collect();
        let mut from = 0;
        let mut edges: Vec<Edge> = info.as_chunks::<3>().0.iter().zip(ab.as_chunks::<2>().0).map(|([name, bits, count], ends)| {
            let mut p = [xy[ends[0] as usize * 2], xy[ends[0] as usize * 2 + 1]];
            let mut shape = vec![p.map(|v| v as f64 / 10.0)];
            for s in steps[from * 2..(from + *count as usize) * 2].as_chunks::<2>().0 { p = [p[0] + s[0] as i32, p[1] + s[1] as i32]; shape.push(p.map(|v| v as f64 / 10.0)); }
            from += *count as usize;
            let length = shape.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
            Edge { ends: ends.map(|v| v as u32), name: *name, rank: (bits & 7) as u8, one_way: bits & 8 != 0, width: ((bits & 0x3ff0) >> 4) as f64 / 10.0, tight: bits & 0x4000 != 0, length, shape }
        }).collect();
        edges.retain(|e| e.shape.len() > 1 && e.shape.iter().all(|p| (0..2).all(|k| p[k] > low[k] && p[k] < high[k])));
        let core = core(&edges, nodes.len());
        edges.retain(|e| e.ends.iter().all(|n| core[*n as usize]));
        let mut nav = Nav { names: head.names, out: vec![Vec::new(); nodes.len()], nodes, edges, grid: HashMap::new() };
        for (i, e) in nav.edges.iter().enumerate() {
            nav.out[e.ends[0] as usize].push(i as u32 * 2);
            if !e.one_way { nav.out[e.ends[1] as usize].push(i as u32 * 2 + 1); }
            for w in e.shape.windows(2) {
                let c = |v: f64| (v / GRID).floor() as i32;
                for x in c(w[0][0].min(w[1][0]))..=c(w[0][0].max(w[1][0])) { for z in c(w[0][1].min(w[1][1]))..=c(w[0][1].max(w[1][1])) {
                    let g = nav.grid.entry((x, z)).or_default();
                    if g.last() != Some(&(i as u32)) { g.push(i as u32); }
                } }
            }
        }
        nav
    }

    /// Every street as points, width and rank, for drawing a map
    pub fn streets(&self) -> impl Iterator<Item = (&[[f64; 2]], f64, u8)> { self.edges.iter().map(|e| (&e.shape[..], e.width, e.rank)) }

    /// The street nearest to a point, of at least this rank; with a heading, better one that goes that way
    pub fn snap(&self, x: f64, z: f64, least: u8, heading: Option<f64>) -> Option<Snap> {
        let (mut best, mut low) = (None, f64::MAX);
        let (cx, cz) = ((x / GRID).floor() as i32, (z / GRID).floor() as i32);
        let mut seen = HashSet::new();
        for r in 0i32..=6 {
            if best.is_some() && low < (r - 1) as f64 * GRID { break; }
            for i in -r..=r { for j in -r..=r {
                if i.abs().max(j.abs()) != r { continue; }
                for &k in self.grid.get(&(cx + i, cz + j)).into_iter().flatten() {
                    let e = &self.edges[k as usize];
                    if e.rank < least || !seen.insert(k) { continue; }
                    let mut s = 0.0;
                    for w in e.shape.windows(2) {
                        let ([ax, az], dx, dz) = (w[0], w[1][0] - w[0][0], w[1][1] - w[0][1]);
                        let q = dx * dx + dz * dz;
                        let l = q.sqrt();
                        let u = if q > 0.0 { (((x - ax) * dx + (z - az) * dz) / q).clamp(0.0, 1.0) } else { 0.0 };
                        let (px, pz, h) = (ax + dx * u, az + dz * u, dx.atan2(dz));
                        let distance = (px - x).hypot(pz - z);
                        let turn = heading.map_or(0.0, |g| { let a = wrap(h - g).abs(); 5.0 * if e.one_way { a } else { a.min(PI - a) } });
                        if distance + turn < low { low = distance + turn; best = Some(Snap { edge: k as usize, x: px, z: pz, distance, s: s + l * u, heading: h, width: e.width, one_way: e.one_way }); }
                        s += l;
                    }
                }
            } }
        }
        best
    }

    fn cost(&self, e: usize, length: f64) -> f64 { let e = &self.edges[e]; length / KMH[e.rank as usize] * if e.tight { 12.0 } else { 3.6 } }
    /// Which way an edge goes at its start or end; `h` as in `out`
    fn way(&self, h: u32, end: bool) -> f64 {
        let s = &self.edges[h as usize >> 1].shape;
        let n = s.len();
        let (a, b) = match (h & 1 == 0, end) { (true, true) => (s[n - 2], s[n - 1]), (true, false) => (s[0], s[1]), (false, true) => (s[1], s[0]), (false, false) => (s[n - 1], s[n - 2]) };
        (b[0] - a[0]).atan2(b[1] - a[1])
    }
    fn end(&self, h: u32) -> usize { self.edges[h as usize >> 1].ends[(h & 1 == 0) as usize] as usize }

    /// The quickest way. With a `heading` turning back at the start costs time. `least`: rank of the smallest streets to use at both ends
    pub fn route(&self, from: [f64; 2], heading: Option<f64>, to: [f64; 2], least: u8) -> Option<Route> {
        let (a, b) = (self.snap(from[0], from[1], least, heading)?, self.snap(to[0], to[1], least, None)?);
        let left = |n: usize| (self.nodes[n][0] - b.x).hypot(self.nodes[n][1] - b.z) / KMH[6] * 3.6;
        let ahead = |f: bool| heading.map_or(0.0, |h| if wrap(a.heading + if f { 0.0 } else { PI } - h).abs() > 1.9 { 14.0 } else { 0.0 });
        let (ea, eb) = (&self.edges[a.edge], &self.edges[b.edge]);
        // the last leg: the step before it, and whether the goal's street is driven backwards
        let mut done: Option<(Option<u32>, bool)> = None;
        let mut low = f64::MAX;
        if a.edge == b.edge {
            if b.s >= a.s { low = self.cost(a.edge, b.s - a.s) + ahead(true); done = Some((None, false)); }
            else if !ea.one_way { low = self.cost(a.edge, a.s - b.s) + ahead(false); done = Some((None, true)); }
        }
        let mut best: HashMap<u32, (f64, Option<u32>)> = HashMap::new();
        let mut open = BinaryHeap::new();
        let first = a.edge as u32 * 2;
        for (h, c) in [(first, self.cost(a.edge, ea.length - a.s) + ahead(true)), (first + 1, self.cost(a.edge, a.s) + ahead(false))] {
            if h & 1 == 1 && ea.one_way { continue; }
            best.insert(h, (c, None));
            open.push(Open(c + left(self.end(h)), h));
        }
        while let Some(Open(f, h)) = open.pop() {
            if f >= low { break; }
            let (c, n) = (best[&h].0, self.end(h));
            if f > c + left(n) + 1e-6 { continue; }
            let (before, all) = (self.way(h, true), &self.out[n]);
            for &next in all {
                let e = next as usize >> 1;
                if e == h as usize >> 1 && all.len() > 1 { continue; }
                let turn = wrap(self.way(next, false) - before).abs();
                let t = c + if turn > 2.6 { 12.0 } else if turn > 0.6 { 4.0 } else if all.len() > 2 { 0.6 } else { 0.0 };
                if e == b.edge { let c = t + self.cost(e, if next & 1 == 1 { eb.length - b.s } else { b.s }); if c < low { low = c; done = Some((Some(h), next & 1 == 1)); } }
                let t = t + self.cost(e, self.edges[e].length);
                if best.get(&next).is_none_or(|b| t < b.0) { best.insert(next, (t, Some(h))); open.push(Open(t + left(self.end(next)), next)); }
            }
        }
        let (mut step, back) = done?;
        let mut legs = Vec::new(); // edge and way, from where to where on it
        if step.is_none() { legs.push(if back { (first + 1, ea.length - a.s, ea.length - b.s) } else { (first, a.s, b.s) }); }
        else {
            legs.push((b.edge as u32 * 2 + back as u32, 0.0, if back { eb.length - b.s } else { b.s }));
            while let Some(h) = step {
                step = best[&h].1;
                legs.push((h, if step.is_some() { 0.0 } else if h & 1 == 0 { a.s } else { ea.length - a.s }, self.edges[h as usize >> 1].length));
            }
            legs.reverse();
        }
        Some(self.build(&legs, low, [b.x, b.z]))
    }

    fn name(&self, e: &Edge) -> &str { usize::try_from(e.name).ok().and_then(|i| self.names.get(i)).map_or("", |s| s) }

    fn build(&self, legs: &[(u32, f64, f64)], seconds: f64, end: [f64; 2]) -> Route {
        let mut r = Route { seconds, points: Vec::new(), dist: Vec::new(), roads: Vec::new(), turns: Vec::new(), last: 0.0 };
        let mut before: Option<f64> = None;
        for &(h, s0, s1) in legs {
            let e = &self.edges[h as usize >> 1];
            let mut shape = e.shape.clone();
            if h & 1 == 1 { shape.reverse(); }
            let (mut part, mut c): (Vec<[f64; 2]>, f64) = (Vec::new(), 0.0);
            for w in shape.windows(2) {
                let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]).max(1e-6);
                let (a, b) = (((s0 - c) / l).max(0.0), ((s1 - c) / l).min(1.0));
                if a < 1.0 && b > 0.0 && b >= a {
                    let q = |u: f64| [w[0][0] + (w[1][0] - w[0][0]) * u, w[0][1] + (w[1][1] - w[0][1]) * u];
                    if part.is_empty() { part.push(q(a)); }
                    part.push(q(b));
                }
                c += l;
            }
            let n = part.len();
            if n < 2 { continue; }
            let s = r.length();
            if let Some(d) = before {
                let a = wrap((part[1][0] - part[0][0]).atan2(part[1][1] - part[0][1]) - d);
                let node = e.ends[(h & 1) as usize] as usize;
                let ways = self.edges_at(node);
                if ways > 2 && a.abs() > 0.55 { r.turns.push(Turn { s, side: if a.abs() > 2.6 { Side::Back } else if a > 0.0 { Side::Left } else { Side::Right }, name: self.name(e).into() }); }
            }
            let road = On { rank: e.rank, width: e.width, one_way: e.one_way };
            for (i, p) in part.iter().enumerate() {
                if i == 0 && !r.points.is_empty() { continue; }
                let s = r.points.last().map_or(0.0, |q| r.length() + (p[0] - q[0]).hypot(p[1] - q[1]));
                r.points.push(*p); r.dist.push(s); r.roads.push(road);
            }
            before = Some((part[n - 1][0] - part[n - 2][0]).atan2(part[n - 1][1] - part[n - 2][1]));
        }
        while r.points.len() < 2 { // already there
            let p = r.points.last().map_or(end, |p| [p[0], p[1] + 0.1]);
            r.dist.push(r.points.len() as f64 * 0.1); r.points.push(p); r.roads.push(On { rank: 2, width: 5.0, one_way: false });
        }
        r
    }
    fn edges_at(&self, node: usize) -> usize { self.out[node].len() + self.nodes_in(node) }
    /// One-way streets that only lead here
    fn nodes_in(&self, node: usize) -> usize {
        let [x, z] = self.nodes[node];
        let c = |v: f64| (v / GRID).floor() as i32;
        self.grid.get(&(c(x), c(z))).map_or(0, |g| g.iter().filter(|e| { let e = &self.edges[**e as usize]; e.one_way && e.ends[1] as usize == node }).count())
    }
}

/// The largest set of nodes that all reach each other
fn core(edges: &[Edge], nodes: usize) -> Vec<bool> {
    let (mut on, mut back) = (vec![Vec::new(); nodes], vec![Vec::new(); nodes]);
    let mut join = |a: u32, b: u32| { on[a as usize].push(b); back[b as usize].push(a); };
    for e in edges { let [a, b] = e.ends; join(a, b); if !e.one_way { join(b, a); } }
    let flood = |from: usize, ways: &[Vec<u32>]| { let mut seen = vec![false; nodes]; let mut list = vec![from]; seen[from] = true; while let Some(n) = list.pop() { for &m in &ways[n] { if !seen[m as usize] { seen[m as usize] = true; list.push(m as usize); } } } seen };
    // streets of a city hang together: the largest set holds one of the busiest crossings
    let mut most: Vec<usize> = (0..nodes).filter(|n| !on[*n].is_empty()).collect();
    most.sort_by_key(|n| std::cmp::Reverse(on[*n].len() + back[*n].len()));
    let mut best = (0, vec![false; nodes]);
    for &n in most.iter().take(8) {
        if best.1[n] { continue; }
        let (a, b) = (flood(n, &on), flood(n, &back));
        let both: Vec<bool> = a.iter().zip(&b).map(|(a, b)| *a && *b).collect();
        let count = both.iter().filter(|b| **b).count();
        if count > best.0 { best = (count, both); }
    }
    best.1
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Left, Right, Back }
#[derive(Clone, Debug)]
pub struct Turn { /// metres from the start of the way
    pub s: f64, pub side: Side, /// of the street after it
    pub name: String }
#[derive(Clone, Copy, Debug)]
pub struct On { pub rank: u8, pub width: f64, pub one_way: bool }
#[derive(Clone, Copy, Debug)]
pub struct Place { pub x: f64, pub z: f64, pub heading: f64, pub road: On }
/// Where somebody is on a way: metres from its start, metres beside it, metres left
#[derive(Clone, Copy, Debug)]
pub struct Along { pub s: f64, pub off: f64, pub left: f64 }

#[derive(Clone, Debug)]
pub struct Route { pub points: Vec<[f64; 2]>, pub dist: Vec<f64>, roads: Vec<On>, pub turns: Vec<Turn>, /// how long it should take
    pub seconds: f64, last: f64 }
impl Route {
    /// A way of its own, not looked for in the streets: a race track for whoever drives by themselves
    pub fn line(points: Vec<[f64; 2]>, widths: &[f64]) -> Route {
        let mut dist = vec![0.0; points.len()];
        for i in 1..points.len() { dist[i] = dist[i - 1] + (points[i][0] - points[i - 1][0]).hypot(points[i][1] - points[i - 1][1]); }
        Route { roads: (0..points.len()).map(|i| On { rank: 3, width: widths[i], one_way: true }).collect(), points, dist, turns: Vec::new(), seconds: 0.0, last: 0.0 }
    }
    pub fn length(&self) -> f64 { self.dist.last().copied().unwrap_or(0.0) }
    fn piece(&self, d: f64) -> usize { self.dist.partition_point(|s| *s < d).clamp(1, self.dist.len() - 1) }
    /// Looks only a little back and further ahead, so that crossings do not confuse it
    pub fn locate(&mut self, x: f64, z: f64) -> Along { let a = self.near(x, z, self.last); self.last = a.s; a }
    pub fn near(&self, x: f64, z: f64, s0: f64) -> Along {
        let (mut best, mut low) = (0.0, f64::MAX);
        for i in self.piece((s0 - 60.0).max(0.0))..self.points.len() {
            if self.dist[i - 1] > s0 + 420.0 { break; }
            let ([ax, az], [bx, bz]) = (self.points[i - 1], self.points[i]);
            let (dx, dz) = (bx - ax, bz - az);
            let q = dx * dx + dz * dz;
            let u = if q > 0.0 { (((x - ax) * dx + (z - az) * dz) / q).clamp(0.0, 1.0) } else { 0.0 };
            let d = (ax + dx * u - x).hypot(az + dz * u - z);
            if d < low - 0.01 { low = d; best = self.dist[i - 1] + (self.dist[i] - self.dist[i - 1]) * u; }
        }
        Along { s: best, off: low, left: self.length() - best }
    }
    pub fn at(&self, d: f64) -> Place {
        let d = d.clamp(0.0, self.length());
        let i = self.piece(d);
        let (a, b, l) = (self.points[i - 1], self.points[i], (self.dist[i] - self.dist[i - 1]).max(1e-9));
        let (u, tx, tz) = ((d - self.dist[i - 1]) / l, b[0] - a[0], b[1] - a[1]);
        Place { x: a[0] + tx * u, z: a[1] + tz * u, heading: tx.atan2(tz), road: self.roads[i] }
    }
    /// The next turn after `d` metres, and how far it is
    pub fn turn(&self, d: f64) -> Option<(&Turn, f64)> { self.turns.iter().find(|t| t.s > d + 4.0).map(|t| (t, t.s - d)) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::LazyLock;

    pub static CENTRE: LazyLock<Nav> = LazyLock::new(|| Nav::new(&std::fs::read("../../../public/city/missions/roads.bin").unwrap(), [-2940.0; 2], [2940.0; 2]));

    #[test]
    fn every_way_leads_somewhere() {
        let n = &*CENTRE;
        assert!(n.edges.len() > 2000, "{}", n.edges.len());
        let mut seed = 7u32;
        let mut roll = || { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345); (seed >> 16) as f64 % 5600.0 - 2800.0 };
        for _ in 0..200 {
            let (a, b) = ([roll(), roll()], [roll(), roll()]);
            let mut r = n.route(a, None, b, 2).expect("a way");
            let (from, to) = (n.snap(a[0], a[1], 2, None).unwrap(), n.snap(b[0], b[1], 2, None).unwrap());
            let straight = (from.x - to.x).hypot(from.z - to.z);
            assert!(r.length() >= straight - 1.0 && r.length() < straight * 2.5 + 2500.0, "{} for {straight}", r.length());
            let end = r.at(r.length());
            assert!((end.x - to.x).hypot(end.z - to.z) < 0.5 && r.seconds > 0.0);
            assert!(r.points.windows(2).all(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]) < 900.0));
            // somebody who follows it is found on it
            let mut s = 0.0;
            while s < r.length() { let p = r.at(s); let l = r.locate(p.x, p.z); assert!((l.s - s).abs() < 2.0 && l.off < 0.1, "{} {s}", l.s); s += 23.0; }
        }
    }

    #[test]
    fn turns_are_named_and_in_order() {
        let r = CENTRE.route([58.0, 159.0], None, [626.0, 2110.0], 3).unwrap();
        println!("{:.0} m, {:.0} s, {:?}", r.length(), r.seconds, r.turns);
        assert!(!r.turns.is_empty() && r.turns.windows(2).all(|w| w[0].s < w[1].s));
        assert!(r.turn(0.0).is_some_and(|(t, d)| (t.s - d).abs() < 1e-9));
    }
}
