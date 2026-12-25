//! Lines, timetable and walkable places of the metro, after `public/city/metro/track.js`. No drawing here.
//! Every train follows from the clock alone, so all players see the same trains without any message about them.

use crate::physics::{Hit, World};

pub const RAIL: f64 = 1.1; // rail below platform
const NEAR: f64 = 6.1; // track middle at a station
const FAR: f64 = 2.15; // and between stations
pub const CAR: f64 = 19.4;
pub const CARS: usize = 4;
const HALF: f64 = 1.35;
pub const PLAT: f64 = 4.6; // half width of a platform
pub const ENDZ: f64 = 46.0;
pub const BOX: f64 = 54.0; // half length of the hall with the tracks
pub const DOORS: [f64; 4] = [-6.9, -2.3, 2.3, 6.9];
const DOOR: f64 = 0.68;
const VMAX: f64 = 28.0;
const ACC: f64 = 1.15;
const DWELL: f64 = 16.0;
const HEADWAY: f64 = 88.0;
const TURN: f64 = 20.0;
/// The long seats of a car: from, to along it
pub const SEATS: [[f64; 2]; 3] = [[-5.95, -3.25], [-1.35, 1.35], [3.25, 5.95]];
pub const SEAT_X: f64 = 0.93;

fn smooth(a: f64, b: f64, v: f64) -> f64 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

#[derive(Clone, Copy, Debug)]
enum What { /// at which station of the line; the end of the line
    Stop(usize, bool), /// from, to, seconds, metres
    Run(usize, usize, f64, f64) }
#[derive(Clone, Copy, Debug)]
struct Event { from: f64, to: f64, dir: f64, what: What }

pub struct Line {
    pub name: String, /// red, green, blue
    pub colour: [u8; 3], /// indices of its stations
    pub stations: Vec<usize>, pub len: f64, pub count: usize,
    ds: f64, points: Vec<[f64; 2]>, heights: Vec<f64>, at: Vec<f64>, events: Vec<Event>, round: f64,
}

/// A point on a line: the rails, and the way the line goes
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot { pub x: f64, pub y: f64, pub z: f64, pub tx: f64, pub tz: f64 }

/// What a train does at a moment. `s`: its middle along the line; `station`: counted along the line
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub i: usize, pub s: f64, pub dir: f64, pub v: f64, pub acc: f64, pub station: Option<usize>, /// doors, 0 to 1
    pub open: f64, /// seconds until it leaves or arrives
    pub left: f64, /// share of the way to the next station
    pub way: f64, pub next: usize, /// the side of the platform: 1 is left of the way the line goes
    pub side: f64, /// the doors are about to close
    pub chime: bool, /// stands at the end of the line and will go back
    pub last: bool, turned: bool,
}

impl Line {
    /// `points`: x, z every `ds` metres; `at`: where along it the stations are
    pub fn new(name: String, colour: [u8; 3], ds: f64, points: Vec<[f64; 2]>, heights: Vec<f64>, stations: Vec<usize>, at: Vec<f64>) -> Line {
        let (mut events, mut t, n) = (Vec::new(), 0.0, at.len());
        let mut put = |long: f64, dir: f64, what: What| { events.push(Event { from: t, to: t + long, dir, what }); t += long; };
        let ride = |a: usize, b: usize| { let d = (at[b] - at[a]).abs(); let long = if d > VMAX * VMAX / ACC { d / VMAX + VMAX / ACC } else { 2.0 * (d / ACC).sqrt() }; (long, What::Run(a, b, long, d)) };
        // one round of a train: every stop there and back; it leaves the last station from the same side where it came in
        for i in 0..n - 1 { put(if i == 0 { TURN } else { DWELL }, 1.0, What::Stop(i, i == 0)); let (l, w) = ride(i, i + 1); put(l, 1.0, w); }
        for i in (1..n).rev() { put(if i == n - 1 { TURN } else { DWELL }, -1.0, What::Stop(i, i == n - 1)); let (l, w) = ride(i, i - 1); put(l, -1.0, w); }
        Line { name, colour, stations, len: (points.len() - 1) as f64 * ds, count: (t / HEADWAY).round() as usize, ds, points, heights, at, events, round: t }
    }

    /// The middle between the tracks
    pub fn mid(&self, s: f64) -> Spot {
        let n = self.points.len();
        let f = (s / self.ds).clamp(0.0, n as f64 - 1.0001);
        let (i, u) = (f as usize, f.fract());
        let p = |i: isize, k: usize| {
            let l = &self.points;
            if i < 0 { l[0][k] + (l[0][k] - l[1][k]) * -i as f64 } else if i as usize >= n { l[n - 1][k] + (l[n - 1][k] - l[n - 2][k]) * (i as usize - n + 1) as f64 } else { l[i as usize][k] }
        };
        let (u2, u3) = (u * u, u * u * u);
        let (mut r, mut d) = ([0.0; 2], [0.0; 2]);
        for k in 0..2 {
            let [a, b, c, e] = [-1, 0, 1, 2].map(|o| p(i as isize + o, k));
            let (m0, m1) = ((c - a) / 2.0, (e - b) / 2.0);
            r[k] = (2.0 * u3 - 3.0 * u2 + 1.0) * b + (u3 - 2.0 * u2 + u) * m0 + (3.0 * u2 - 2.0 * u3) * c + (u3 - u2) * m1;
            d[k] = (6.0 * u2 - 6.0 * u) * (b - c) + (3.0 * u2 - 4.0 * u + 1.0) * m0 + (3.0 * u2 - 2.0 * u) * m1;
        }
        let q = d[0].hypot(d[1]).max(1e-9);
        let (a, b) = (self.heights[i], self.heights[(i + 1).min(n - 1)]);
        Spot { x: r[0], z: r[1], tx: d[0] / q, tz: d[1] / q, y: a + (b - a) * u }
    }

    /// Metres to the closest station
    pub fn gap(&self, s: f64) -> f64 { self.at.iter().fold(f64::MAX, |b, a| b.min((a - s).abs())) }
    /// From the middle of the line to the middle of a track
    pub fn wide(&self, s: f64) -> f64 { NEAR + (FAR - NEAR) * smooth(64.0, 170.0, self.gap(s)) }

    fn within(&self, i: usize, now: f64) -> f64 { (now + i as f64 * self.round / self.count as f64).rem_euclid(self.round) }

    pub fn train(&self, i: usize, now: f64) -> Run {
        let w = self.within(i, now);
        let e = self.events[self.events.partition_point(|e| e.from <= w).max(1) - 1];
        let (x, left, dir) = (w - e.from, e.to - w, e.dir);
        let first = if dir > 0.0 { 0 } else { self.at.len() - 1 };
        match e.what {
            What::Stop(st, last) => {
                let long = e.to - e.from;
                Run { i, dir, left, s: self.at[st], v: 0.0, acc: 0.0, station: Some(st), open: smooth(1.0, 2.6, x).min(1.0 - smooth(long - 3.4, long - 2.0, x)), way: 0.0,
                    next: if dir > 0.0 { st + 1 } else { st - 1 }, side: if last { -dir } else { dir }, chime: x > long - 6.0, last, turned: last && st == first }
            }
            What::Run(a, b, long, d) => {
                let v = VMAX.min(ACC * long / 2.0);
                let ta = v / ACC;
                let (go, v, acc) = if x < ta { (ACC * x * x / 2.0, ACC * x, ACC) } else if x > long - ta { (d - ACC * (long - x).powi(2) / 2.0, ACC * (long - x), -ACC) } else { (v * ta / 2.0 + v * (x - ta), v, 0.0) };
                Run { i, dir, left, s: self.at[a] + dir * go, v, acc, station: None, open: 0.0, way: x / long, next: b, side: dir, chime: false, last: false, turned: a == first }
            }
        }
    }

    /// A point on the track of a train. Trains keep to the right, except where one leaves the end of the line and changes to the other track.
    pub fn on(&self, t: &Run, s: f64) -> Spot {
        let mut p = self.mid(s);
        let first = self.at[if t.dir > 0.0 { 0 } else { self.at.len() - 1 }];
        let o = t.dir * self.wide(s) * if t.turned { 2.0 * smooth(80.0, 250.0, ((s - first) * t.dir).max(0.0)) - 1.0 } else { 1.0 };
        p.x -= p.tz * o;
        p.z += p.tx * o;
        p
    }

    /// Seconds until the next train stands at a station of the line and goes that way; 0 while it is there. None where no train goes that way
    pub fn wait(&self, station: usize, dir: f64, now: f64) -> Option<f64> {
        self.events.iter().filter(|e| e.dir == dir && matches!(e.what, What::Stop(s, _) if s == station)).flat_map(|e| (0..self.count).map(move |k| {
            let w = self.within(k, now);
            if w >= e.from && w < e.to - 3.0 { 0.0 } else { (e.from - w).rem_euclid(self.round) }
        })).min_by(f64::total_cmp)
    }
}

// ---------- stations

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { Platform, Stairs, Hall, Corridor, Exit }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Along { Flat, X, Z }

/// A floor in the frame of its station: z along the platform, the stairs always at +z, x to the left of +z.
/// `y`: height at both ends of `along`; `high`: room above it; `open`: how far it goes on into the next one, at low x, high x, low z, high z
#[derive(Clone, Copy, Debug)]
pub struct Floor { pub part: Part, pub x: [f64; 2], pub z: [f64; 2], pub y: [f64; 2], pub along: Along, pub high: f64, pub open: [f64; 4] }
impl Floor {
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let u = match self.along { Along::Flat => return self.y[0], Along::X => (x - self.x[0]) / (self.x[1] - self.x[0]), Along::Z => (z - self.z[0]) / (self.z[1] - self.z[0]) };
        self.y[0] + (self.y[1] - self.y[0]) * u.clamp(0.0, 1.0)
    }
    fn holds(&self, x: f64, z: f64) -> bool { x > self.x[0] && x < self.x[1] && z > self.z[0] && z < self.z[1] }
}

/// Stairs to the street. `mid`: their middle; `top`: the pavement before them, both in the world; `out`: which way they lead, in the station's frame
#[derive(Clone, Copy, Debug)]
pub struct Exit { pub floor: usize, pub out: [f64; 2], pub mid: [f64; 2], pub top: [f64; 2] }

pub struct Station {
    pub name: String, pub line: usize, /// which one along the line
    pub k: usize, pub change: Option<usize>, /// the way the stairs lie along the line, 1 or -1
    pub e: f64, pub x: f64, pub z: f64, pub turn: f64, sin: f64, cos: f64, /// platform, entrance hall
    pub y: f64, pub hall: f64, pub gate: f64, pub floors: Vec<Floor>, pub exits: Vec<Exit>, /// x, x, z, z, y, y
    pub blocks: Vec<[f64; 6]>, /// x, z, radius, y, y
    pub posts: Vec<[f64; 5]>, /// the stairs to the street can be used
    pub open: bool,
}
impl Station {
    pub fn new(name: String, line: usize, change: Option<usize>, e: f64, at: [f64; 2], turn: f64, y: f64, hall: f64, gate: f64, floors: Vec<Floor>, exits: Vec<(usize, [f64; 2])>, blocks: Vec<[f64; 6]>, posts: Vec<[f64; 5]>) -> Station {
        let mut s = Station { name, line, k: 0, change, e, x: at[0], z: at[1], turn, sin: turn.sin(), cos: turn.cos(), y, hall, gate, floors, exits: Vec::new(), blocks, posts, open: true };
        s.exits = exits.into_iter().map(|(floor, out)| {
            let f = s.floors[floor];
            let mid = [(f.x[0] + f.x[1]) / 2.0, (f.z[0] + f.z[1]) / 2.0];
            let end = |o: f64, r: [f64; 2], m: f64| if o > 0.0 { r[1] + 2.4 } else if o < 0.0 { r[0] - 2.4 } else { m };
            Exit { floor, out, mid: s.world(mid[0], mid[1]), top: s.world(end(out[0], f.x, mid[0]), end(out[1], f.z, mid[1])) }
        }).collect();
        s
    }
    pub fn world(&self, x: f64, z: f64) -> [f64; 2] { [self.x + x * self.cos + z * self.sin, self.z - x * self.sin + z * self.cos] }
    pub fn local(&self, x: f64, z: f64) -> [f64; 2] { let (a, b) = (x - self.x, z - self.z); [a * self.cos - b * self.sin, a * self.sin + b * self.cos] }

    /// The walls around the stairs at the street and the row of posts before them, as cars feel them: five numbers each for `City::add`
    pub fn walls(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let mut put = |a: [f64; 2], b: [f64; 2]| { let (a, b) = (self.world(a[0], a[1]), self.world(b[0], b[1])); out.extend([a[0], a[1], b[0], b[1], 1.15].map(|v| v as f32)); };
        for b in self.blocks.iter().filter(|b| b[5] > 0.5) { for (p, q) in [([b[0], b[2]], [b[1], b[2]]), ([b[1], b[2]], [b[1], b[3]]), ([b[1], b[3]], [b[0], b[3]]), ([b[0], b[3]], [b[0], b[2]])] { put(p, q); } }
        for p in self.posts.iter().filter(|p| p[4] > 0.5).collect::<Vec<_>>().chunks(3) { if let (Some(a), Some(b)) = (p.first(), p.last()) { put([a[0], a[1]], [b[0], b[1]]); } }
        out
    }
    /// The four corners of the hole that each stairway makes in the ground
    pub fn holes(&self) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
        self.exits.iter().map(|q| { let f = self.floors[q.floor]; [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[i, k]| self.world(f.x[i], f.z[k])) })
    }

    /// Out of the blocks and posts, for a circle with radius r at height y
    fn free(&self, mut x: f64, mut z: f64, r: f64, y: f64) -> [f64; 2] {
        for b in &self.blocks {
            if y < b[4] || y > b[5] + 0.35 { continue; }
            let (nx, nz) = (x.clamp(b[0], b[1]), z.clamp(b[2], b[3]));
            let d = (x - nx).hypot(z - nz);
            if d >= r { continue; }
            if d > 1e-6 { x = nx + (x - nx) / d * r; z = nz + (z - nz) / d * r; continue; }
            let o = [x - b[0], b[1] - x, z - b[2], b[3] - z];
            match (0..4).min_by(|a, c| o[*a].total_cmp(&o[*c])).unwrap() { 0 => x = b[0] - r, 1 => x = b[1] + r, 2 => z = b[2] - r, _ => z = b[3] + r }
        }
        for p in &self.posts {
            if y < p[3] || y > p[4] + 0.35 { continue; }
            let d = (x - p[0]).hypot(z - p[1]);
            if d < r + p[2] && d > 1e-6 { x = p[0] + (x - p[0]) / d * (r + p[2]); z = p[1] + (z - p[1]) / d * (r + p[2]); }
        }
        [x, z]
    }
    fn usable(&self, f: &Floor) -> bool { self.open || f.part != Part::Exit }
}

// ---------- trains on their tracks

/// One car. Its own frame: z along the line, x to the left of it
#[derive(Clone, Copy, Debug, Default)]
pub struct Car { pub x: f64, pub z: f64, pub floor: f64, pub turn: f64, pub pitch: f64, pub sin: f64, pub cos: f64, /// the end with the driver, 0 without one
    pub cab: f64, /// the side whose doors open, 0 on the way
    pub door: f64 }
impl Car {
    pub fn local(&self, x: f64, z: f64) -> [f64; 2] { let (a, b) = (x - self.x, z - self.z); [a * self.cos - b * self.sin, a * self.sin + b * self.cos] }
    pub fn world(&self, x: f64, z: f64) -> [f64; 2] { [self.x + x * self.cos + z * self.sin, self.z - x * self.sin + z * self.cos] }
}

pub struct Train { pub line: usize, pub run: Run, pub cars: [Car; CARS], /// where it stands, and on which side of the platform there
    pub station: Option<usize>, pub side: f64 }
impl Train {
    fn at(line: usize, l: &Line, run: Run, stations: &[Station]) -> Train {
        let cars = std::array::from_fn(|i| {
            let s = run.s + (i as f64 - 1.5) * CAR;
            let (a, b) = (l.on(&run, s - 6.3), l.on(&run, s + 6.3));
            let turn = (b.x - a.x).atan2(b.z - a.z);
            Car { x: (a.x + b.x) / 2.0, z: (a.z + b.z) / 2.0, floor: (a.y + b.y) / 2.0 + RAIL, turn, pitch: (b.y - a.y).atan2(12.6), sin: turn.sin(), cos: turn.cos(), cab: [-1.0, 0.0, 0.0, 1.0][i], door: if run.station.is_some() { run.side } else { 0.0 } }
        });
        let station = run.station.map(|k| l.stations[k]);
        Train { line, run, cars, station, side: station.map_or(0.0, |s| -run.side * stations[s].e) }
    }
    /// The middle of a car along the platform, in the station's frame
    pub fn along(&self, car: usize, e: f64) -> f64 { (car as f64 - 1.5) * CAR * e }
    fn close(&self, x: f64, z: f64, m: f64) -> bool { let (a, b) = (&self.cars[1], &self.cars[2]); ((a.x + b.x) / 2.0 - x).hypot((a.z + b.z) / 2.0 - z) < CAR * 2.0 + m }
}

/// Where somebody is in a train, in the frame of one car
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold { pub line: usize, pub train: usize, pub car: usize, pub x: f64, pub y: f64, pub z: f64, /// the way the car looked
    pub turn: f64 }

/// A floor below or above a point
#[derive(Clone, Copy, Debug)]
pub struct Found { pub station: usize, pub floor: usize, pub x: f64, pub z: f64, pub y: f64 }

/// Where somebody is in the metro
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place { /// line, train, car
    Car(usize, usize, usize), /// station, floor, and where in the station's frame
    Floor(usize, usize, [f64; 2]) }

/// All lines, stations and trains, and what can be stood on or bumped into
#[derive(Default)]
pub struct Metro { pub lines: Vec<Line>, pub stations: Vec<Station>, pub trains: Vec<Vec<Train>>, pub now: f64 }

fn hit(x: f64, z: f64, to: [f64; 2]) -> Option<Hit> {
    let d = (to[0] - x).hypot(to[1] - z);
    (d >= 1e-5).then(|| Hit { x: to[0], z: to[1], nx: (to[0] - x) / d, nz: (to[1] - z) / d })
}

impl Metro {
    pub fn new(lines: Vec<Line>, mut stations: Vec<Station>) -> Metro {
        for l in &lines { for (k, s) in l.stations.iter().enumerate() { stations[*s].k = k; } }
        let mut m = Metro { lines, stations, trains: Vec::new(), now: 0.0 };
        m.run(0.0);
        m
    }
    /// All trains to where they are at `now` seconds
    pub fn run(&mut self, now: f64) {
        self.now = now;
        self.trains = self.lines.iter().enumerate().map(|(k, l)| (0..l.count).map(|i| Train::at(k, l, l.train(i, now), &self.stations)).collect()).collect();
    }
    pub fn all(&self) -> impl Iterator<Item = &Train> { self.trains.iter().flatten() }

    /// The car whose inside holds a point; `m` wider
    fn car_at(&self, x: f64, z: f64, y: f64, m: f64) -> Option<(&Train, usize)> {
        if y > -3.0 { return None; }
        self.all().filter(|t| t.close(x, z, 1.0)).find_map(|t| t.cars.iter().position(|c| { let [a, b] = c.local(x, z); (y - c.floor).abs() <= 2.4 && a.abs() < HALF + m && b.abs() < CAR / 2.0 - 0.25 + m }).map(|i| (t, i)))
    }

    /// Inside a car: the aisle, the places at the doors, and the open doors
    fn in_car(&self, t: &Train, i: usize, x: f64, z: f64, r: f64) -> Option<Hit> {
        let c = &t.cars[i];
        let [a, b] = c.local(x, z);
        let (mut best, mut low) = ([a, b], f64::MAX);
        let mut room = |x0: f64, x1: f64, z0: f64, z1: f64| { let p = [a.clamp(x0.min(x1), x0.max(x1)), b.clamp(z0, z1)]; let d = (p[0] - a).hypot(p[1] - b); if d < low { low = d; best = p; } };
        let end = |cab: bool| if cab { 7.95 } else { CAR / 2.0 - 0.7 };
        room(-0.78 + r * 0.5, 0.78 - r * 0.5, r - end(c.cab < 0.0), end(c.cab > 0.0) - r);
        for d in DOORS {
            room(-1.24 + r, 1.24 - r, d - 0.85 + r * 0.6, d + 0.85 - r * 0.6);
            if t.run.open > 0.55 && c.door != 0.0 { room(c.door * 0.6, c.door * 2.4, d - DOOR + r * 0.8, d + DOOR - r * 0.8); }
        }
        if low < 1e-6 { None } else { hit(x, z, c.world(best[0], best[1])) }
    }

    /// The floor whose room holds the height y, at most `m` metres beside it
    pub fn find(&self, x: f64, z: f64, y: f64, m: f64) -> Option<Found> {
        let (mut best, mut low) = (None, f64::MAX);
        for (i, s) in self.stations.iter().enumerate() {
            if (x - s.x).abs() > 160.0 || (z - s.z).abs() > 160.0 { continue; }
            let [a, c] = s.local(x, z);
            if a.abs() > 90.0 || !(-56.0..130.0).contains(&c) { continue; }
            for (k, f) in s.floors.iter().enumerate().filter(|f| s.usable(f.1)) {
                let d = (f.x[0] - a).max(a - f.x[1]).max(0.0).hypot((f.z[0] - c).max(c - f.z[1]).max(0.0));
                let g = f.height(a, c);
                if d > m || y < g - 0.9 || y > g + f.high + 0.4 { continue; }
                let q = d + (y - g - 0.8).abs() * 0.02;
                if q < low { low = q; best = Some(Found { station: i, floor: k, x: a, z: c, y: g }); }
            }
        }
        best
    }

    /// The stairs to the street below a point
    fn stairs(&self, x: f64, z: f64) -> Option<Found> {
        self.stations.iter().enumerate().filter(|s| s.1.open).find_map(|(i, s)| s.exits.iter().find_map(|q| {
            if (q.mid[0] - x).powi(2) + (q.mid[1] - z).powi(2) > 81.0 { return None; }
            let ([a, c], f) = (s.local(x, z), &s.floors[q.floor]);
            f.holds(a, c).then(|| Found { station: i, floor: q.floor, x: a, z: c, y: f.height(a, c) })
        }))
    }

    /// Inside the floors that are joined at this height
    fn within(&self, q: &Found, r: f64) -> [f64; 2] {
        let s = &self.stations[q.station];
        let (mut best, mut low) = ([q.x, q.z], f64::MAX);
        let side = |v: f64, to: [f64; 2], open: [f64; 2]| v.clamp(to[0] - open[0] + if open[0] > 0.0 { 0.0 } else { r }, to[1] + open[1] - if open[1] > 0.0 { 0.0 } else { r });
        for f in s.floors.iter().filter(|f| s.usable(f)) {
            let p = [side(q.x, f.x, [f.open[0], f.open[1]]), side(q.z, f.z, [f.open[2], f.open[3]])];
            let d = (p[0] - q.x).hypot(p[1] - q.z);
            if d < low && (f.height(p[0], p[1]) - q.y).abs() < 1.2 { low = d; best = p; }
        }
        let door = || self.all().any(|t| t.station == Some(q.station) && t.run.open > 0.55 && t.side.signum() == q.x.signum() && (0..CARS).any(|i| DOORS.iter().any(|d| (q.z - t.along(i, s.e) - d).abs() < DOOR - r * 0.8)));
        if low > 0.0 && s.floors[q.floor].part == Part::Platform && q.x.abs() < PLAT + 1.2 && door() { [q.x, q.z] } else { best }
    }

    /// Height of what is below a point, None where the metro has no say
    pub fn height(&self, x: f64, z: f64, y: f64) -> Option<f64> {
        if self.lines.is_empty() { return None; }
        if let Some((t, i)) = self.car_at(x, z, y, 0.12) { return Some(t.cars[i].floor); }
        if y < -1.2 && let Some(q) = self.find(x, z, y + 0.2, 7.0) { return Some(q.y); }
        if let Some(q) = self.stairs(x, z) { return Some(q.y); }
        (y < -4.0).then_some(y)
    }

    /// As `World::collide`. The first is false where the city has to be asked as well
    pub fn collide(&self, x: f64, z: f64, r: f64, y: f64) -> (bool, Option<Hit>) {
        if y > 6.0 || self.lines.is_empty() { return (false, None); }
        if let Some((t, i)) = self.car_at(x, z, y - 0.5, 0.02) && y < t.cars[i].floor + 2.6 { return (true, self.in_car(t, i, x, z, r)); }
        if y < -0.35 && let Some(q) = self.find(x, z, y - 0.1, 7.0) {
            let s = &self.stations[q.station];
            let [a, c] = self.within(&q, r);
            let [a, c] = s.free(a, c, r, y);
            return (true, hit(x, z, s.world(a, c)));
        }
        if y < 0.0 { return (true, None); }
        if let Some(q) = self.stairs(x, z) {
            let (s, f) = (&self.stations[q.station], &self.stations[q.station].floors[q.floor]);
            let (mut a, mut c) = (q.x, q.z);
            if y < 1.6 && r < 1.3 { if f.along == Along::Z { a = a.clamp(f.x[0] + r, f.x[1] - r); } else { c = c.clamp(f.z[0] + r, f.z[1] - r); } }
            [a, c] = s.free(a, c, r, y);
            let h = hit(x, z, s.world(a, c));
            return (y < 1.0, h);
        }
        for s in self.stations.iter().filter(|s| s.open) {
            if s.exits.iter().any(|q| (q.mid[0] - x).powi(2) + (q.mid[1] - z).powi(2) < 100.0) {
                let [a, c] = s.local(x, z);
                let p = s.free(a, c, r, y);
                if p != [a, c] { return (false, hit(x, z, s.world(p[0], p[1]))); }
            }
        }
        (false, None)
    }

    /// Where somebody with their feet at a point is, None above the ground
    pub fn place(&self, x: f64, y: f64, z: f64) -> Option<Place> {
        if y > -0.5 { return None; }
        if let Some((t, i)) = self.car_at(x, z, y + 0.4, 0.1) { return Some(Place::Car(t.line, t.run.i, i)); }
        self.find(x, z, y + 0.4, 7.0).map(|q| Place::Floor(q.station, q.floor, [q.x, q.z]))
    }

    /// May a camera be here, for somebody at `from`?
    pub fn room(&self, from: Place, x: f64, y: f64, z: f64) -> bool {
        let (station, feet) = match from {
            Place::Car(l, t, i) => { let c = &self.trains[l][t].cars[i]; let [a, b] = c.local(x, z); return a.abs() < 1.12 && b.abs() < if c.cab * b > 0.0 { 7.7 } else { CAR / 2.0 - 0.45 } && y > c.floor + 0.2 && y < c.floor + 2.02; }
            Place::Floor(s, f, [a, b]) => (s, self.stations[s].floors[f].height(a, b)),
        };
        let s = &self.stations[station];
        let [a, b] = s.local(x, z);
        s.floors.iter().any(|f| {
            let hall = f.part == Part::Platform;
            let m = if hall { -3.4 } else { 0.42 };
            if !s.usable(f) || a < f.x[0] + m - f.open[0] || a > f.x[1] - m + f.open[1] || b < f.z[0] + 0.2 - f.open[2] || b > f.z[1] - 0.2 + f.open[3] { return false; }
            let g = f.height(a, b);
            if y < g + 0.15 || y > g + f.high - 0.3 && !(f.part == Part::Exit && y < 5.0) { return false; }
            !hall || !s.posts.iter().any(|p| p[3] < -1.0 && (p[0] - a).hypot(p[1] - b) < p[2] + 0.2) && !self.all().any(|t| t.station == Some(station) && t.cars.iter().any(|c| { let [u, v] = c.local(x, z); u.abs() < HALF + 0.2 && v.abs() < CAR / 2.0 }))
        }) || y > 1.2 && feet > -2.2
    }

    // ---------- riding along

    /// Somebody standing in a car
    pub fn hold(&self, p: [f64; 3]) -> Option<Hold> {
        let (t, i) = self.car_at(p[0], p[2], p[1] + 0.4, 0.02)?;
        let c = &t.cars[i];
        let [x, z] = c.local(p[0], p[2]);
        Some(Hold { line: t.line, train: t.run.i, car: i, x, y: p[1] - c.floor, z, turn: c.turn })
    }
    /// Where that is now, and how far the car has turned since
    pub fn carry(&self, k: &Hold) -> ([f64; 3], f64) {
        let c = &self.trains[k.line][k.train].cars[k.car];
        let [x, z] = c.world(k.x, k.z);
        ([x, c.floor + k.y, z], (c.turn - k.turn + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI)
    }
}

/// The ground of the city with the metro below it, as people feel it
pub struct Ground<'a> { pub city: &'a crate::city::City, pub metro: &'a Metro, /// and far below both
    pub vault: &'a crate::vault::Vault }
impl World for Ground<'_> {
    fn water_at(&self, x: f64, z: f64, y: f64) -> f64 { if y < -3.2 || self.metro.height(x, z, y).is_some() { 0.0 } else { self.city.depth_at(x, z, y) } }
    fn side_at(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> { self.city.side_at(x, z, r, y) }
    fn height_at(&self, x: f64, z: f64, y: f64) -> f64 { if self.vault.has(x, z, y) { return crate::vault::DEEP; } self.metro.height(x, z, y).unwrap_or_else(|| self.city.height_at(x, z, y)) }
    fn collide(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        if self.vault.has(x, z, y) { return self.vault.collide(x, z, r, y); }
        let (alone, h) = self.metro.collide(x, z, r, y);
        if alone { return h; }
        let (px, pz) = h.map_or((x, z), |h| (h.x, h.z));
        self.city.collide(px, pz, r, y).or(h)
    }
    fn crosses(&self, a: [f64; 2], b: [f64; 2], y: f64) -> bool { y > -0.5 && self.city.crosses(a, b, y) }
    fn surface_at(&self, x: f64, z: f64, y: f64) -> crate::physics::Surface { if y < -0.5 { crate::physics::Surface::Paving } else { self.city.surface_at(x, z, y) } }
}
