//! Lanes, junctions and traffic lights: `traffic/network.js` of the browser game. Metres, x east, z south. A lane is a line in driving direction; lane 0 is
//! the one nearest the middle of the road. The data are `traffic/nav/*.json`, in blocks of 6 km.

use serde::Deserialize;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;

/// Numbers that look random but are the same after the same seed, also in the browser game
#[derive(Clone, Copy, Debug)]
pub struct Dice(u32);
impl Dice {
    pub fn new(seed: u32) -> Dice { Dice(seed) }
    /// 0 to 1
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
    pub fn between(&mut self, a: f64, b: f64) -> f64 { a + self.roll() * (b - a) }
    pub fn below(&mut self, n: usize) -> usize { ((self.roll() * n as f64) as usize).min(n.max(1) - 1) }
}
pub fn mix(a: u32, b: u32) -> u32 {
    let mut h = (a ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b) ^ b.wrapping_add(0x7f4a_7c15).wrapping_mul(0xc2b2_ae35);
    h = (h ^ (h >> 13)).wrapping_mul(0x27d4_eb2f);
    h ^ (h >> 15)
}

const YELLOW: f64 = 3.0;
const CLEAR: f64 = 2.0;
/// Beside a row of parked cars the outer lane keeps this far from the edge of the road
pub const EDGE: f64 = 2.4;
pub fn smooth(t: f64) -> f64 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// An angle brought to between half a turn left and right
pub fn wrap(a: f64) -> f64 { (a + PI).rem_euclid(2.0 * PI) - PI }

#[derive(Deserialize, Default, Clone)]
struct Extra {
    /// lights at the two ends: which, which of its two phases, how far before the end
    s0: Option<(u32, usize, f64)>, s1: Option<(u32, usize, f64)>,
    /// lights along the road, bus stops (true: for the way back), turns that are not allowed, how far a one-way road reaches to the left
    #[serde(default)] m: Vec<(u32, f64)>, #[serde(default)] b: Vec<(u8, f64)>, #[serde(default)] x: Vec<(i8, u32, i8)>, l: Option<f64>,
}
#[derive(Deserialize)]
struct RawEdge(u32, u32, u32, u8, f64, u8, f64, f64, f64, Vec<f64>, #[serde(default)] Extra);
#[derive(Deserialize)]
struct Block { e: Vec<RawEdge>, c: HashMap<u32, (f64, f64, f64, f64, u8)> }

/// Lights of one junction: two groups take turns
#[derive(Clone, Copy, Debug)]
pub struct Light { green: [f64; 2], shift: f64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Green, Yellow, Red }
impl Light {
    pub fn phase(&self, clock: f64, group: usize) -> Phase {
        let [a, b] = self.green;
        let whole = a + b + 2.0 * (YELLOW + CLEAR);
        let mut t = (clock + self.shift) % whole;
        if group == 1 { t = (t - a - YELLOW - CLEAR + whole) % whole; }
        let g = self.green[group];
        if t < g { Phase::Green } else if t < g + YELLOW { Phase::Yellow } else { Phase::Red }
    }
}

/// The part of the road one direction uses: lanes, width of one, right edge from the middle line, width of all
#[derive(Clone, Copy, Debug)]
pub struct Span { pub n: usize, pub w: f64, pub r: f64, pub all: f64, two: bool }

pub struct Edge { pub id: u32, a: u32, b: u32, pub rank: u8, pub width: f64, pub one_way: bool, /// metres a second
    pub speed: f64, trim: [f64; 2], pub points: Vec<[f64; 3]>, pub length: f64, pub low: [f64; 2], pub high: [f64; 2], pub span: Span, extra: Extra,
    /// parked cars on the side of the way there and of the way back
    park: [Park; 2] }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Park { None, Some, Full }

/// A measured line; at every point the distance from its start and the speed its bend allows
#[derive(Debug, Default)]
pub struct Line { pub points: Vec<[f64; 3]>, pub s: Vec<f64>, pub cap: Vec<f64>, pub length: f64 }
/// Where somebody has to stop at red
#[derive(Clone, Copy, Debug)]
pub struct Stop { pub light: Light, pub group: usize, pub s: f64, pub end: bool }

#[derive(Debug)]
pub struct Lane { pub line: Line, pub edge: usize, pub dir: i8, pub i: usize, pub n: usize, pub rank: u8, pub speed: f64, pub one_way: bool, pub width: f64, to: u32, pub stops: Vec<Stop>, pub bus: Vec<f64> }
/// Leads over a junction from one lane into the next. `angle` > 0: to the right
#[derive(Debug)]
pub struct Turn { pub line: Line, pub angle: f64, pub from: Arc<Lane>, pub next: Arc<Lane>, pub junction: bool, /// the lane it has to be made from
    pub want: Option<usize> }
#[derive(Clone, Debug)]
pub enum Way { Lane(Arc<Lane>), Turn(Arc<Turn>) }
impl Way {
    pub fn line(&self) -> &Line { match self { Way::Lane(l) => &l.line, Way::Turn(t) => &t.line } }
    pub fn lane(&self) -> Option<&Arc<Lane>> { match self { Way::Lane(l) => Some(l), _ => None } }
    pub fn turn(&self) -> Option<&Arc<Turn>> { match self { Way::Turn(t) => Some(t), _ => None } }
}

/// A place on a line and the way it leads there
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot { pub x: f64, pub z: f64, pub h: f64, pub dx: f64, pub dz: f64 }

impl Line {
    fn new(points: Vec<[f64; 3]>) -> Line {
        let n = points.len();
        let (mut s, mut cap) = (vec![0.0; n], vec![99.0f64; n]);
        for i in 1..n { s[i] = s[i - 1] + (points[i][0] - points[i - 1][0]).hypot(points[i][1] - points[i - 1][1]).max(1e-3); }
        for i in 1..n.max(1) - 1 {
            let way = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]).atan2(b[1] - a[1]);
            let d = wrap(way(points[i], points[i + 1]) - way(points[i - 1], points[i])).abs();
            if d > 0.03 { cap[i] = (2.4 * ((s[i + 1] - s[i - 1]) / 2.0).clamp(1.0, 14.0) / d).sqrt(); }
        }
        Line { length: s[n - 1], points, s, cap }
    }
    /// The place at a distance along it; before the start and after the end it goes straight on
    pub fn at(&self, d: f64) -> Spot {
        let k = self.s.partition_point(|s| *s <= d).clamp(1, self.s.len() - 1);
        let (p, q) = (self.points[k - 1], self.points[k]);
        let l = self.s[k] - self.s[k - 1];
        let t = (d - self.s[k - 1]) / l;
        Spot { x: p[0] + (q[0] - p[0]) * t, z: p[1] + (q[1] - p[1]) * t, h: p[2] + (q[2] - p[2]) * t.clamp(0.0, 1.0), dx: (q[0] - p[0]) / l, dz: (q[1] - p[1]) / l }
    }
    /// The nearest place: how far along, how far to the right of it, and the distance
    pub fn project(&self, x: f64, z: f64) -> (f64, f64, f64) {
        let mut best = (0.0, 0.0, f64::MAX);
        for i in 1..self.points.len() {
            let (p, q) = (self.points[i - 1], self.points[i]);
            let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
            let l = dx.hypot(dz).max(1e-9);
            let u = (((x - p[0]) * dx + (z - p[1]) * dz) / l / l).clamp(0.0, 1.0);
            let (ex, ez) = (x - p[0] - dx * u, z - p[1] - dz * u);
            let d = ex.hypot(ez);
            if d < best.2 { best = (self.s[i - 1] + u * l, (dx * ez - dz * ex) / l, d); }
        }
        best
    }
    /// Direction at the start or the end
    pub fn way(&self, end: bool) -> [f64; 2] {
        let n = self.points.len();
        let (a, b) = if end { (self.points[n - 2], self.points[n - 1]) } else { (self.points[0], self.points[1]) };
        let d = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        [(b[0] - a[0]) / d, (b[1] - a[1]) / d]
    }
}
/// Angle from one direction to another, positive to the right
pub fn angle(d: [f64; 2], f: [f64; 2]) -> f64 { (d[0] * f[1] - d[1] * f[0]).atan2(d[0] * f[0] + d[1] * f[1]) }

fn cut(p: &[[f64; 3]], a: f64, b: f64) -> Vec<[f64; 3]> {
    let (mut o, mut s) = (Vec::new(), 0.0);
    for w in p.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let e = s + l;
        if e > a && s < b && l > 0.0 {
            let f = |d: f64| { let t = (d - s) / l; std::array::from_fn(|k| w[0][k] + (w[1][k] - w[0][k]) * t) };
            if o.is_empty() { o.push(f(a.max(s))); }
            o.push(f(b.min(e)));
        }
        s = e;
    }
    o
}
fn dense(p: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut o = vec![p[0]];
    for w in p.windows(2) {
        let n = ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / 4.0).ceil() as usize;
        for k in 1..=n { o.push(std::array::from_fn(|j| w[0][j] + (w[1][j] - w[0][j]) * k as f64 / n as f64)); }
    }
    o
}

fn span_of(rank: u8, w: f64, one_way: bool, left: Option<f64>) -> Span {
    let n = ((w / 3.4).round() as usize).max(1);
    if one_way { let all = w / 2.0 + left.map_or(w / 2.0, |l| l / 10.0); let k = ((all / 3.4).round() as usize).max(1); return Span { n: k, w: all / k as f64, r: w / 2.0, all, two: false }; }
    if rank < 4 { return Span { n: 1, w: w / 2.0, r: w / 2.0, all: w / 2.0, two: false }; }
    let m = n.max(2);
    Span { n: m / 2, w: w / m as f64, r: w / 2.0, all: w / 2.0, two: true }
}
/// Where the lanes go beside parked cars, measured from the edge of the road; None: not enough room
fn beside(q: &Span) -> Option<Vec<f64>> {
    let mut y = vec![0.0; q.n];
    let mut last: Option<f64> = None;
    for i in (0..q.n).rev() {
        let own = q.w * ((q.n - 1 - i) as f64 + 0.5);
        y[i] = last.map_or(own.max(EDGE), |l| own.max(l + 2.45));
        last = Some(y[i]);
    }
    let room = if q.two || q.all == q.r { let d = q.r - y[0]; if q.n > 1 { d >= 1.15 } else { d + q.w / 2.0 >= 2.35 && d > 0.6 } } else { q.all - y[0] >= 1.0 };
    room.then_some(y)
}
impl Span {
    /// The middle of a lane, to the right of the middle line
    fn offset(&self, one_way: bool, i: usize) -> f64 { let k = self.w * (i as f64 + 0.5); if one_way { self.r - self.all + k } else { k } }
}

/// The streets as drivers see them
#[derive(Default)]
pub struct Network { pub edges: Vec<Edge>, out: HashMap<u32, Vec<(usize, i8)>>, lights: HashMap<u32, Light>, made: HashMap<(usize, i8, usize), Arc<Lane>>, /// roads by squares of `SQUARE` metres
    grid: HashMap<(i32, i32), Vec<u32>> }
const SQUARE: f64 = 250.0;

fn cell(v: f64) -> i32 { (v / SQUARE).floor() as i32 }

impl Network {
    /// Takes in one block. Roads that leave the square from `low` to `high` stay out of it
    pub fn add(&mut self, [i, j]: [i32; 2], json: &[u8], low: [f64; 2], high: [f64; 2]) -> Result<(), serde_json::Error> {
        let d: Block = serde_json::from_slice(json)?;
        let (x0, z0) = (i as f64 * 6000.0, j as f64 * 6000.0);
        for (id, (_, _, a, b, _)) in d.c { self.lights.entry(id).or_insert(Light { green: [a, b], shift: ((id * 37) % 60) as f64 }); }
        for RawEdge(id, a, b, rank, w, one_way, speed, ta, tb, p, extra) in d.e {
            let points: Vec<[f64; 3]> = p.chunks_exact(3).map(|p| [p[0] / 10.0 + x0, p[1] / 10.0 + z0, p[2] / 10.0]).collect();
            if points.len() < 2 || points.iter().any(|p| p[0] < low[0] || p[0] > high[0] || p[1] < low[1] || p[1] > high[1]) { continue; }
            let length = points.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
            if length < 0.5 { continue; }
            let ends = |k: usize| points.iter().fold([f64::MAX, f64::MIN], |[l, h], p| [l.min(p[k]), h.max(p[k])]);
            let ([lx, hx], [lz, hz]) = (ends(0), ends(1));
            let (width, one_way) = (w / 10.0, one_way != 0);
            let mut e = Edge { id, a, b, rank, width, one_way, speed: speed / 3.6, trim: [ta / 10.0, tb / 10.0], length, low: [lx, lz], high: [hx, hz], span: span_of(rank, width, one_way, extra.l), points, extra, park: [Park::None; 2] };
            e.park = parking(&e);
            let k = self.edges.len();
            self.out.entry(a).or_default().push((k, 1));
            if !one_way { self.out.entry(b).or_default().push((k, -1)); }
            for x in cell(e.low[0])..=cell(e.high[0]) { for z in cell(e.low[1])..=cell(e.high[1]) { self.grid.entry((x, z)).or_default().push(k as u32); } }
            self.edges.push(e);
        }
        Ok(())
    }
    pub fn parking(&self, e: usize, dir: i8) -> Park { self.edges[e].park[(dir < 0) as usize] }
    pub fn offset(&self, e: usize, i: usize) -> f64 { let e = &self.edges[e]; e.span.offset(e.one_way, i) }

    pub fn lane(&mut self, edge: usize, dir: i8, i: usize) -> Arc<Lane> {
        let e = &self.edges[edge];
        let i = i.min(e.span.n - 1);
        if let Some(l) = self.made.get(&(edge, dir, i)) { return l.clone(); }
        let back: Vec<[f64; 3]>;
        let (p, [t0, t1]) = if dir > 0 { (&e.points, e.trim) } else { back = e.points.iter().rev().copied().collect(); (&back, [e.trim[1], e.trim[0]]) };
        let own = e.span.offset(e.one_way, i);
        let shy = if e.park[(dir < 0) as usize] != Park::None { beside(&e.span).map_or(0.0, |y| (y[i] - (e.span.r - own)).max(0.0)) } else { 0.0 };
        let mut c = cut(p, t0, (t0 + 0.5).max(e.length - t1));
        if c.len() < 2 { c = vec![p[0], p[p.len() - 1]]; }
        if shy > 0.0 { c = dense(&c); }
        let all = e.length - t0 - t1;
        let (mut q, mut run) = (Vec::with_capacity(c.len()), 0.0);
        let to = |a: [f64; 3], b: [f64; 3]| { let (x, z) = (b[0] - a[0], b[1] - a[1]); let l = x.hypot(z); (l > 0.0).then(|| (x / l, z / l)) };
        for k in 0..c.len() { // shift to the right of the driving direction
            if k > 0 { run += (c[k][0] - c[k - 1][0]).hypot(c[k][1] - c[k - 1][1]); }
            let off = own - shy * smooth((run.min(all - run) - 6.0) / 14.0);
            let b = if k + 1 < c.len() { to(c[k], c[k + 1]) } else { None };
            let a = if k > 0 { to(c[k - 1], c[k]) } else { None };
            let (ax, az) = a.or(b).unwrap_or((0.0, 1.0));
            let (bx, bz) = b.unwrap_or((ax, az));
            let (mut tx, mut tz) = (ax + bx, az + bz);
            let l = tx.hypot(tz).max(1e-6);
            tx /= l; tz /= l;
            let m = 1.0 / (tx * ax + tz * az).max(0.6);
            q.push([c[k][0] - tz * m * off, c[k][1] + tx * m * off, c[k][2]]);
        }
        let line = Line::new(q);
        let k = line.length / all.max(0.5);
        let mut stops = Vec::new();
        if let Some((id, group, s)) = if dir > 0 { e.extra.s1 } else { e.extra.s0 } && let Some(l) = self.lights.get(&id) { stops.push(Stop { light: *l, group, s: ((e.length - s / 10.0 - t0) * k).max(0.0), end: true }); }
        for (id, s) in &e.extra.m { if let Some(l) = self.lights.get(id) { stops.push(Stop { light: *l, group: 0, s: ((if dir > 0 { s / 10.0 } else { e.length - s / 10.0 }) - t0) * k - 4.0, end: false }); } }
        stops.sort_by(|a, b| a.s.total_cmp(&b.s));
        let bus = if i == e.span.n - 1 { e.extra.b.iter().filter(|(back, _)| (*back != 0) == (dir < 0)).map(|(_, s)| (s / 10.0 - t0) * k).collect() } else { Vec::new() };
        let end = if dir > 0 { e.b } else { e.a };
        let l = Arc::new(Lane { line, edge, dir, i, n: e.span.n, rank: e.rank, speed: e.speed, one_way: e.one_way, width: e.width, to: end, stops, bus });
        self.made.insert((edge, dir, i), l.clone());
        l
    }

    /// The curve from the end of one lane to the start of the next
    pub fn turn(&self, a: &Arc<Lane>, b: &Arc<Lane>, want: Option<usize>) -> Arc<Turn> {
        let (p, q, d, f) = (a.line.points[a.line.points.len() - 1], b.line.points[0], a.line.way(true), b.line.way(false));
        let far = (q[0] - p[0]).hypot(q[1] - p[1]);
        let ang = angle(d, f);
        let k = if ang.abs() > 2.6 { far.max(6.0) } else { far * (0.34 + 0.09 * ang.abs()) };
        let n = ((far * 1.2 / 1.3).ceil() as usize).max(1);
        let points = (0..=n).map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let c = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [c[0] * p[0] + c[1] * (p[0] + d[0] * k) + c[2] * (q[0] - f[0] * k) + c[3] * q[0], c[0] * p[1] + c[1] * (p[1] + d[1] * k) + c[2] * (q[1] - f[1] * k) + c[3] * q[1], p[2] + (q[2] - p[2]) * t]
        }).collect();
        let e = &self.edges[a.edge].extra;
        let junction = self.out.get(&a.to).map_or(0, Vec::len) > 2 || if a.dir > 0 { e.s1.is_some() } else { e.s0.is_some() };
        Arc::new(Turn { line: Line::new(points), angle: ang, from: a.clone(), next: b.clone(), junction, want })
    }

    /// Where a lane can lead: road, direction, angle
    pub fn options(&mut self, l: &Lane) -> Vec<(usize, i8, f64)> {
        let d = l.line.way(true);
        let bans = self.edges[l.edge].extra.x.clone();
        let list = self.out.get(&l.to).cloned().unwrap_or_default();
        list.into_iter().filter(|(e, dir)| *e != l.edge && !bans.iter().any(|b| b.0 == l.dir && b.1 == self.edges[*e].id && b.2 == *dir)).collect::<Vec<_>>().into_iter()
            .map(|(e, dir)| (e, dir, angle(d, self.lane(e, dir, 0).line.way(false)))).collect()
    }

    /// Roads that come into a square around a point
    pub fn around(&self, x: f64, z: f64, r: f64) -> impl Iterator<Item = usize> + '_ {
        let mut near: Vec<u32> = (cell(x - r)..=cell(x + r)).flat_map(|i| (cell(z - r)..=cell(z + r)).map(move |j| (i, j))).filter_map(|c| self.grid.get(&c)).flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        near.into_iter().map(|i| i as usize).filter(move |i| { let e = &self.edges[*i]; e.low[0] < x + r && e.high[0] > x - r && e.low[1] < z + r && e.high[1] > z - r })
    }

    /// The lane nearest to a place that leads roughly the same way: the lane, how far along, how far to the right of it, how badly it fits
    pub fn nearest(&mut self, x: f64, z: f64, heading: f64, within: f64) -> Option<(Arc<Lane>, f64, f64, f64)> {
        let mut best: Option<(Arc<Lane>, f64, f64, f64)> = None;
        for e in self.around(x, z, within + 3.0).collect::<Vec<_>>() {
            for dir in [1, -1] {
                if dir < 0 && self.edges[e].one_way { continue; }
                for i in 0..self.edges[e].span.n {
                    let l = self.lane(e, dir, i);
                    let (s, side, d) = l.line.project(x, z);
                    if d > within || s > l.line.length - 1.0 { continue; }
                    let o = l.line.at(s);
                    let a = wrap(o.dx.atan2(o.dz) - heading).abs();
                    if a > 1.35 { continue; }
                    let c = d + a * 4.0;
                    if best.as_ref().is_none_or(|b| c < b.3) { best = Some((l, s, side, c)); }
                }
            }
        }
        best
    }
}

/// Which sides of which streets have parked cars; streets of rank 2 to 5 with room to drive past
fn parking(e: &Edge) -> [Park; 2] {
    let mut roll = Dice::new(mix(e.id, 11));
    let a = [roll.roll(), roll.roll(), roll.roll()];
    let mut p = [Park::None; 2];
    if e.rank < 2 || e.rank > 5 || e.length - e.trim[0] - e.trim[1] < 62.0 || !e.extra.m.is_empty() || e.points.iter().any(|o| o[2].abs() > 0.1) || beside(&e.span).is_none() { return p; }
    let (full, some) = match e.rank { 2 => (0.3, 0.6), 5 => (0.35, 0.55), _ => (0.6, 0.85) };
    let kind = |r: f64| if r < full { Park::Full } else if r < some { Park::Some } else { Park::None };
    if e.one_way { p[0] = kind(a[0]); return p; }
    let d = if a[2] < 0.5 { 0 } else { 1 };
    p[d] = kind(a[0]);
    if e.span.n > 1 && p[d] != Park::None { p[1 - d] = if a[1] < 0.4 { Park::Some } else { Park::None }; }
    p
}
