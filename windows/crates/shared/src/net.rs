//! Play over a local network. One player hosts, from inside the same program; the others find the game by a broadcast or type its address.
//!
//! Every game works out its own player and the vehicles it moves, so the wheel answers at once. It sends their state up to 128 times a second to the host,
//! which passes it on the moment it arrives, on a thread of its own that never waits for a picture to be drawn.
//! The host's own game is an ordinary player that talks to it through the same door.

use crate::damage::Wear;
use crate::style::Style;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const PORT: u16 = 27115;
pub const MAX_PLAYERS: usize = 16;
/// States a second that a game sends at most
pub const RATE: f64 = 128.0;
const MAGIC: [u8; 4] = *b"TSH\x08"; // the last byte is the version: games of different versions do not meet
const SILENT: Duration = Duration::from_secs(5);
const NAME: usize = 20;

const FIND: u8 = 1;
const HERE: u8 = 2;
const JOIN: u8 = 3;
const WELCOME: u8 = 4;
const REFUSED: u8 = 5;
const STATE: u8 = 6;
const CAR: u8 = 7;
const ROSTER: u8 = 8;
const BUMP: u8 = 9;
const LEAVE: u8 = 10;
const PING: u8 = 11;
const PONG: u8 = 12;
const UNKNOWN: u8 = 13;
const CROWD: u8 = 14;
const TRAFFIC: u8 = 15;
const ARMED: u8 = 16;
const DEED: u8 = 17;
const RIDE: u8 = 18;
const WEAR: u8 = 19;
const GAME: u8 = 20;
const VOICE: u8 = 21;
/// Bytes of a match that go into one packet; a match has at most `PIECES` of them
const PIECE: usize = 1100;
const PIECES: usize = 4;
pub const MOST_GAME: usize = PIECE * PIECES;
/// Bytes of speech in one packet
pub const MOST_VOICE: usize = 1024;

// ---------- writing and reading packets

struct Out(Vec<u8>);
impl Out {
    fn new(kind: u8) -> Self { let mut v = MAGIC.to_vec(); v.push(kind); Out(v) }
    fn u8(mut self, v: u8) -> Self { self.0.push(v); self }
    fn u16(mut self, v: u16) -> Self { self.0.extend(v.to_le_bytes()); self }
    fn u32(mut self, v: u32) -> Self { self.0.extend(v.to_le_bytes()); self }
    fn f32s(mut self, v: &[f32]) -> Self { for a in v { self.0.extend(a.to_le_bytes()); } self }
    fn i16s(mut self, v: &[f32], scale: f32) -> Self { for a in v { self.0.extend(((a * scale).clamp(-32767.0, 32767.0) as i16).to_le_bytes()); } self }
    fn text(mut self, s: &str) -> Self { let s = clean_name(s); self.0.push(s.len() as u8); self.0.extend(s.as_bytes()); self }
}

struct In<'a>(&'a [u8]);
impl<'a> In<'a> {
    fn open(b: &'a [u8]) -> Option<(u8, In<'a>)> { (b.len() >= 5 && b[..4] == MAGIC).then(|| (b[4], In(&b[5..]))) }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { if self.0.len() < n { return None; } let (a, b) = self.0.split_at(n); self.0 = b; Some(a) }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?)) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    fn f32s<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut o = [0.0; N];
        for a in &mut o { *a = f32::from_le_bytes(self.take(4)?.try_into().ok()?); if !a.is_finite() { return None; } }
        Some(o)
    }
    fn i16s<const N: usize>(&mut self, scale: f32) -> Option<[f32; N]> {
        let mut o = [0.0; N];
        for a in &mut o { *a = i16::from_le_bytes(self.take(2)?.try_into().ok()?) as f32 / scale; }
        Some(o)
    }
    fn text(&mut self) -> Option<String> { let n = self.u8()? as usize; Some(clean_name(std::str::from_utf8(self.take(n)?).ok()?)) }
}

/// A name that is safe to show: no control characters, not too long, never empty
pub fn clean_name(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).take(NAME).collect();
    let s = s.trim();
    if s.is_empty() { "O‘yinchi".into() } else { s.into() }
}

/// A car as the others see it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarState {
    /// Origin of the car, metres
    pub place: [f32; 3],
    pub turn: [f32; 4],
    pub speed: [f32; 3],
    /// Rate of turn, radians a second, world axes
    pub spin: [f32; 3],
    pub steer: f32,
    pub rpm: f32,
    pub load: f32,
    pub braking: bool, pub horn: bool, /// indicators: 1 left, 2 right, 3 both
    pub blink: u8, /// siren and lights of a patrol car
    pub siren: bool, /// and whether it is heard
    pub wail: bool,
}

impl CarState {
    fn write(&self, o: Out) -> Out {
        o.f32s(&self.place).i16s(&self.turn, 32767.0).i16s(&self.speed, 200.0).i16s(&self.spin, 1000.0).i16s(&[self.steer, self.load], 16000.0).i16s(&[self.rpm], 1.0).u8(self.braking as u8 | (self.horn as u8) << 1 | (self.blink & 3) << 2 | (self.siren as u8) << 4 | (self.wail as u8) << 5)
    }
    fn read(i: &mut In) -> Option<Self> {
        let place = i.f32s()?;
        let turn: [f32; 4] = i.i16s(32767.0)?;
        let l = turn.iter().map(|a| a * a).sum::<f32>().sqrt();
        if l < 0.5 || place.iter().any(|a: &f32| a.abs() > 50000.0) { return None; }
        let (speed, spin, [steer, load], [rpm]) = (i.i16s(200.0)?, i.i16s(1000.0)?, i.i16s(16000.0)?, i.i16s(1.0)?);
        let f = i.u8()?;
        Some(CarState { place, turn: turn.map(|a| a / l), speed, spin, steer, load, rpm, braking: f & 1 != 0, horn: f & 2 != 0, blink: f >> 2 & 3, siren: f & 16 != 0, wail: f & 32 != 0 })
    }
}

/// The name of a vehicle that is the same in every game: the player whose game moves it, and a number that this game gave
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Key { pub owner: u8, pub number: u16 }

/// A vehicle that a player's game moves: their own car, and everything else that they were the last to drive
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleState {
    pub number: u16, pub model: u8, pub colour: u8, /// What its number plate is made from
    pub plate: u32, pub car: CarState,
    /// The name it had before this player took it over; whoever moved it until then lets go when they read this
    pub was: Option<Key>,
    /// What its owner has had done to it. It does not travel with the vehicles of the street, so that they fit into their packets
    pub style: Option<Style>,
}

/// A person as the others see them
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PersonState {
    pub place: [f32; 3],
    pub speed: [f32; 3],
    pub heading: f32,
    /// Walking, sitting, falling ...: the numbers belong to the game
    pub mode: u8,
    pub look: u8,
    pub alive: bool,
    pub grounded: bool,
    /// The vehicle they sit in or walk to, and the seat; 0 drives
    pub seat: Option<(Key, u8)>,
    /// Of a player: how many stars the police give them. Of an officer: how far the fine is written, 1 to 251
    pub note: u8,
}

/// Everything that one player's game moves
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerState { pub person: PersonState, pub vehicles: Vec<VehicleState> }
/// So that a state always fits into one packet
pub const MAX_VEHICLES: usize = 16;

impl Out {
    fn key(self, k: Option<Key>) -> Self { let k = k.unwrap_or(Key { owner: 255, number: 0 }); self.u8(k.owner).u16(k.number) }
}
impl In<'_> {
    fn key(&mut self) -> Option<Option<Key>> { let k = Key { owner: self.u8()?, number: self.u16()? }; Some((k.owner != 255).then_some(k)) }
}

impl PersonState {
    fn write(&self, o: Out) -> Out {
        o.f32s(&self.place).i16s(&self.speed, 200.0).i16s(&[self.heading], 10000.0).u8(self.mode).u8(self.look).u8(self.alive as u8 | (self.grounded as u8) << 1).key(self.seat.map(|s| s.0)).u8(self.seat.map_or(0, |s| s.1)).u8(self.note)
    }
    fn read(i: &mut In) -> Option<Self> {
        let place = i.f32s()?;
        if place.iter().any(|a: &f32| a.abs() > 50000.0) { return None; }
        let (speed, [heading], mode, look, flags, car, n, note) = (i.i16s(200.0)?, i.i16s(10000.0)?, i.u8()?, i.u8()?, i.u8()?, i.key()?, i.u8()?, i.u8()?);
        Some(PersonState { place, speed, heading, mode, look, alive: flags & 1 != 0, grounded: flags & 2 != 0, seat: car.map(|k| (k, n)), note })
    }
}

impl VehicleState {
    fn write(&self, o: Out) -> Out {
        let mut o = self.car.write(o.u16(self.number).u8(self.model).u8(self.colour).u32(self.plate).key(self.was)).u8(self.style.is_some() as u8);
        if let Some(s) = &self.style { o.0.extend(s.to_bytes()); }
        o
    }
    fn read(i: &mut In) -> Option<Self> {
        let (number, model, colour, plate, was) = (i.u16()?, i.u8()?, i.u8()?, i.u32()?, i.key()?);
        let car = CarState::read(i)?;
        let style = if i.u8()? != 0 { Some(Style::from_bytes(i.take(16)?.try_into().ok()?)) } else { None };
        Some(VehicleState { number, model, colour, plate, was, car, style })
    }
}

impl PlayerState {
    fn write(&self, o: Out) -> Out {
        let list = &self.vehicles[..self.vehicles.len().min(MAX_VEHICLES)];
        let mut o = self.person.write(o).u8(list.len() as u8);
        for v in list { o = v.write(o); }
        o
    }
    fn read(i: &mut In) -> Option<Self> {
        let (person, count) = (PersonState::read(i)?, i.u8()? as usize);
        if count > MAX_VEHICLES { return None; }
        let vehicles = (0..count).map(|_| VehicleState::read(i)).collect::<Option<_>>()?;
        Some(PlayerState { person, vehicles })
    }
}

/// People in the street that a player's game moves, by their number there
pub type Crowd = Vec<(u16, PersonState)>;
pub const MAX_CROWD: usize = 32;
fn write_crowd(c: &[(u16, PersonState)], o: Out) -> Out { let c = &c[..c.len().min(MAX_CROWD)]; c.iter().fold(o.u8(c.len() as u8), |o, (n, p)| p.write(o.u16(*n))) }
fn read_crowd(i: &mut In) -> Option<Crowd> { let n = i.u8()? as usize; if n > MAX_CROWD { return None; } (0..n).map(|_| Some((i.u16()?, PersonState::read(i)?))).collect() }

/// Vehicles of the street that a player's game moves. They come in parts of this many, each part a packet of its own
pub const PART: usize = 24;
fn write_traffic(c: &[VehicleState], o: Out) -> Out { let c = &c[..c.len().min(PART)]; c.iter().fold(o.u8(c.len() as u8), |o, v| VehicleState { style: None, ..*v }.write(o)) }
fn read_traffic(i: &mut In) -> Option<Vec<VehicleState>> { let n = i.u8()? as usize; if n > PART { return None; } (0..n).map(|_| VehicleState::read(i)).collect() }

/// The place of a player in a train of the metro, in the frame of the car: the train is so fast that a place in the city would be old by metres when it arrives
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RideState { pub line: u8, pub train: u8, pub car: u8, /// across the car, above its floor, along it
    pub at: [f32; 3], /// from the way the car looks
    pub heading: f32, pub sits: bool }
impl RideState {
    fn write(r: Option<Self>, o: Out) -> Out { match r { Some(r) => o.u8(1).u8(r.line).u8(r.train).u8(r.car).f32s(&r.at).f32s(&[r.heading]).u8(r.sits as u8), None => o.u8(0) } }
    fn read(i: &mut In) -> Option<Option<Self>> {
        if i.u8()? == 0 { return Some(None); }
        let (line, train, car, at, [heading], sits) = (i.u8()?, i.u8()?, i.u8()?, i.f32s::<3>()?, i.f32s()?, i.u8()? != 0);
        (at.iter().all(|a| a.abs() < 12.0) && heading.abs() < 10.0).then_some(Some(RideState { line, train, car, at, heading, sits }))
    }
}

/// How battered a vehicle is, by the number that its game gave it. Told when it changes and again once a second, a packet for each vehicle, never for one that is whole
#[derive(Clone, Debug, PartialEq)]
pub struct WearState { pub number: u16, pub wear: Wear }
impl WearState {
    fn write(&self, o: Out) -> Out { let mut o = o.u16(self.number); o.0.extend(self.wear.write()); o }
    fn read(i: &mut In) -> Option<Self> { let (number, mut wear) = (i.u16()?, Wear::default()); wear.read(std::mem::take(&mut i.0))?; Some(WearState { number, wear }) }
}

/// A blow that one vehicle gave another, number `car` of the player who gets this: the push (N s) and the place it hit, world axes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bump { pub from: u8, pub car: u16, pub push: [f32; 3], pub at: [f32; 3] }

/// The weapon in a player's hands and what they do with it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Armed { pub weapon: u8, pub aiming: bool, pub guarding: bool, pub loading: bool, pub target: [f32; 3] }
impl Armed {
    fn write(&self, o: Out) -> Out { o.u8(self.weapon).u8(self.aiming as u8 | (self.guarding as u8) << 1 | (self.loading as u8) << 2).f32s(&self.target) }
    fn read(i: &mut In) -> Option<Self> { let (weapon, f, target) = (i.u8()?, i.u8()?, i.f32s()?); Some(Armed { weapon, aiming: f & 1 != 0, guarding: f & 2 != 0, loading: f & 4 != 0, target }) }
}

/// Something done with a weapon
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    /// `seed` spreads the pellets the same way in every game
    Shot { weapon: u8, from: [f32; 3], dir: [f32; 3], seed: u32 },
    Strike { right: bool },
    Throw { weapon: u8, from: [f32; 3], speed: [f32; 3], fuse: f32 },
    /// Person number `to` of the player who gets this is hit; their game takes the health
    Hit { to: u16, part: u8, weapon: u8, damage: f32, push: f32, dir: [f32; 3], at: [f32; 3] },
    /// The answer: it was their last
    Down { who: u16 },
    /// In a match with friends: a player tells the referee something, or the referee tells a player. What it means belongs to the match
    Word { game: u32, what: u8, n: i32, at: [f32; 3] },
}
impl Deed {
    fn write(&self, o: Out) -> Out {
        match self {
            Deed::Shot { weapon, from, dir, seed } => o.u8(0).u8(*weapon).f32s(from).f32s(dir).u32(*seed),
            Deed::Strike { right } => o.u8(1).u8(*right as u8),
            Deed::Throw { weapon, from, speed, fuse } => o.u8(2).u8(*weapon).f32s(from).f32s(speed).f32s(&[*fuse]),
            Deed::Hit { to, part, weapon, damage, push, dir, at } => o.u8(3).u16(*to).u8(*part).u8(*weapon).f32s(&[*damage, *push]).f32s(dir).f32s(at),
            Deed::Down { who } => o.u8(4).u16(*who),
            Deed::Word { game, what, n, at } => o.u8(5).u32(*game).u8(*what).u32(*n as u32).f32s(at),
        }
    }
    fn read(i: &mut In) -> Option<Self> {
        Some(match i.u8()? {
            0 => Deed::Shot { weapon: i.u8()?, from: i.f32s()?, dir: i.f32s()?, seed: i.u32()? },
            1 => Deed::Strike { right: i.u8()? != 0 },
            2 => { let (weapon, from, speed, [fuse]) = (i.u8()?, i.f32s()?, i.f32s()?, i.f32s()?); Deed::Throw { weapon, from, speed, fuse } }
            3 => { let (to, part, weapon, [damage, push]) = (i.u16()?, i.u8()?, i.u8()?, i.f32s()?); Deed::Hit { to, part, weapon, damage, push, dir: i.f32s()?, at: i.f32s()? } }
            4 => Deed::Down { who: i.u16()? },
            5 => Deed::Word { game: i.u32()?, what: i.u8()?, n: i.u32()? as i32, at: i.f32s()? },
            _ => return None,
        })
    }
}

/// A lock that another thread broke by failing is still good to use: the data are plain numbers.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// The clock of the host, which everybody goes by
static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

fn random() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() as u32
}

/// Windows reports an earlier packet that nobody received as an error of the next read; that and a time-out are no reason to stop.
fn read<'a>(s: &UdpSocket, buf: &'a mut [u8]) -> Option<(&'a [u8], SocketAddr)> { s.recv_from(buf).ok().map(|(n, a)| (&buf[..n], a)) }

// ---------- the host

struct Guest { addr: SocketAddr, nonce: u32, key: u32, name: String, colour: u8, heard: Instant, seq: u32 }

/// A running game that others can join. It ends when this is dropped.
pub struct Host { stop: Arc<AtomicBool>, thread: Option<JoinHandle<()>>, pub port: u16 }

impl Host {
    /// `port`: normally `PORT`; 0 takes any free one
    pub fn start(name: &str, port: u16) -> io::Result<Host> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_read_timeout(Some(Duration::from_millis(100)))?;
        let port = socket.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let (end, name) = (stop.clone(), clean_name(name));
        let thread = std::thread::Builder::new().name("host".into()).spawn(move || serve(socket, name, end))?;
        Ok(Host { stop, thread: Some(thread), port })
    }
}
impl Drop for Host {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

fn serve(socket: UdpSocket, name: String, stop: Arc<AtomicBool>) {
    let mut guests: HashMap<u8, Guest> = HashMap::new();
    let mut buf = [0; 1500];
    let mut told = Instant::now();
    let send = |o: &Out, to: SocketAddr| { let _ = socket.send_to(&o.0, to); };
    while !stop.load(Ordering::Relaxed) {
        let mut changed = false;
        if let Some((b, from)) = read(&socket, &mut buf) { changed = handle(b, from, &mut guests, &name, &send).unwrap_or(false); }
        let before = guests.len();
        guests.retain(|_, g| g.heard.elapsed() < SILENT);
        if changed || guests.len() != before || told.elapsed() > Duration::from_secs(1) {
            told = Instant::now();
            let mut o = Out::new(ROSTER).u8(guests.len() as u8);
            for (id, g) in &guests { o = o.u8(*id).u8(g.colour).text(&g.name); }
            for g in guests.values() { send(&o, g.addr); }
        }
    }
    for g in guests.values() { send(&Out::new(LEAVE), g.addr); }
}

/// Answers one packet. True: the list of players changed. None: the packet made no sense and is ignored.
fn handle(b: &[u8], from: SocketAddr, guests: &mut HashMap<u8, Guest>, name: &str, send: &impl Fn(&Out, SocketAddr)) -> Option<bool> {
    let (kind, mut i) = In::open(b)?;
    match kind {
        FIND => { send(&Out::new(HERE).u32(i.u32()?).u8(guests.len() as u8).u8(MAX_PLAYERS as u8).text(name), from); return Some(false); }
        JOIN => {
            let (nonce, colour, name) = (i.u32()?, i.u8()?, i.text()?);
            if let Some((id, g)) = guests.iter().find(|(_, g)| g.addr == from && g.nonce == nonce) { // the answer got lost: say it again
                send(&Out::new(WELCOME).u32(nonce).u8(*id).u32(g.key), from);
                return Some(false);
            }
            guests.retain(|_, g| g.addr != from);
            let Some(id) = (0..MAX_PLAYERS as u8).find(|id| !guests.contains_key(id)) else { send(&Out::new(REFUSED).u32(nonce), from); return Some(false); };
            let key = random();
            guests.insert(id, Guest { addr: from, nonce, key, name, colour, heard: Instant::now(), seq: 0 });
            send(&Out::new(WELCOME).u32(nonce).u8(id).u32(key), from);
            return Some(true);
        }
        _ => {}
    }
    // everything else must come from somebody who joined
    let (id, key) = (i.u8()?, i.u32()?);
    let Some(g) = guests.get_mut(&id).filter(|g| g.key == key && g.addr == from) else { send(&Out::new(UNKNOWN).u32(key), from); return Some(false); };
    g.heard = Instant::now();
    match kind {
        STATE => {
            let (seq, state) = (i.u32()?, PlayerState::read(&mut i)?);
            if seq <= g.seq { return Some(false); } // overtaken by a newer one
            g.seq = seq;
            let o = state.write(Out::new(CAR).u8(id).u32(seq));
            for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } }
        }
        CROWD => {
            let (seq, crowd) = (i.u32()?, read_crowd(&mut i)?);
            let o = write_crowd(&crowd, Out::new(CROWD).u8(id).u32(seq));
            for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } }
        }
        TRAFFIC => {
            let (seq, list) = (i.u32()?, read_traffic(&mut i)?);
            let o = write_traffic(&list, Out::new(TRAFFIC).u8(id).u32(seq));
            for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } }
        }
        BUMP => {
            let (to, n, car, push, at) = (i.u8()?, i.u32()?, i.u16()?, i.f32s::<3>()?, i.f32s::<3>()?);
            if let Some(g) = guests.get(&to) { send(&Out::new(BUMP).u8(id).u32(n).u16(car).f32s(&push).f32s(&at), g.addr); }
        }
        ARMED => {
            let (seq, armed) = (i.u32()?, Armed::read(&mut i)?);
            let o = armed.write(Out::new(ARMED).u8(id).u32(seq));
            for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } }
        }
        DEED => {
            let (to, n, deed) = (i.u8()?, i.u32()?, Deed::read(&mut i)?);
            let o = deed.write(Out::new(DEED).u8(id).u32(n));
            for (k, g) in guests.iter() { if *k == to || to == 255 && *k != id { send(&o, g.addr); } }
        }
        RIDE => { let (seq, r) = (i.u32()?, RideState::read(&mut i)?); let o = RideState::write(r, Out::new(RIDE).u8(id).u32(seq)); for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } } }
        WEAR => { let (seq, w) = (i.u32()?, WearState::read(&mut i)?); let o = w.write(Out::new(WEAR).u8(id).u32(seq)); for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } } }
        GAME => { // only the player who opened the game is the referee
            let (seq, part, parts) = (i.u32()?, i.u8()?, i.u8()?);
            if id != 0 || i.0.len() > PIECE || parts as usize > PIECES || part >= parts { return None; }
            let mut o = Out::new(GAME).u8(id).u32(seq).u8(part).u8(parts);
            o.0.extend(i.0);
            for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } }
        }
        VOICE => {
            let (seq, all) = (i.u32()?, i.u8()?);
            if i.0.len() > MOST_VOICE { return None; }
            let mut o = Out::new(VOICE).u8(id).u32(seq).u8(all);
            o.0.extend(i.0);
            for (k, g) in guests.iter() { if *k != id { send(&o, g.addr); } }
        }
        PING => send(&Out::new(PONG).u32(i.u32()?).u32(START.elapsed().as_millis() as u32), from),
        LEAVE => { guests.remove(&id); return Some(true); }
        _ => {}
    }
    Some(false)
}

// ---------- a player

/// Another player and the last news of them
#[derive(Clone, Debug)]
pub struct Other { pub name: String, pub colour: u8, pub state: Option<PlayerState>, pub at: Instant, seq: u32, /// The people around them
    pub crowd: Crowd, pub crowd_at: Instant, crowd_seq: u32, /// The vehicles of the street that their game moves, by number: the last news, when it came and in which packet
    pub traffic: HashMap<u16, (VehicleState, Instant, u32)>, pub armed: Option<Armed>, armed_seq: u32, ride: Option<RideState>, ride_seq: u32, /// battered vehicles by number, with the number of the packet, which rises
    pub wears: HashMap<u16, (Arc<Wear>, u32)> }
impl Other {
    /// Where they are in a train; it belongs to the state it was sent with, or one shortly before in case a packet got lost
    pub fn ride(&self) -> Option<RideState> { self.ride.filter(|_| self.ride_seq + 12 > self.seq) }
}

/// A moment of somebody's voice. `all`: for everybody, wherever they are; otherwise only for those nearby
#[derive(Clone, Debug, PartialEq)]
pub struct Speech { pub from: u8, pub seq: u32, pub all: bool, pub sound: Vec<u8> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link { Joining, Playing, Full, Lost, Closed }

struct Shared {
    link: Link,
    id: u8,
    key: u32,
    others: HashMap<u8, Other>,
    bumps: Vec<Bump>,
    seen: Vec<(u8, u32)>,
    deeds: Vec<(u8, Deed)>,
    done: Vec<(u8, u32)>,
    /// The match as the referee last told it, and the pieces of a newer one that are here
    game: Option<(u32, Arc<Vec<u8>>, Instant)>,
    pieces: (u32, Vec<Option<Vec<u8>>>),
    voices: Vec<Speech>,
    heard: Instant,
    /// There and back, milliseconds
    ping: f32,
    /// The host's clock, and when it was that late: the best of the last answers, the one that came back fastest
    clock: Option<(f64, Instant, f32)>,
}

pub struct Client {
    socket: UdpSocket,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    seq: u32,
    bumps: u32,
    crowds: u32,
    parts: u32,
    armed: u32,
    deeds: u32,
    wears: u32,
    games: u32,
    voices: u32,
    start: Instant,
}

impl Client {
    pub fn join(host: SocketAddr, name: &str, colour: u8) -> io::Result<Client> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.connect(host)?; // only the host's packets come through
        socket.set_read_timeout(Some(Duration::from_millis(50)))?;
        let start = Instant::now();
        let shared = Arc::new(Mutex::new(Shared { link: Link::Joining, id: 0, key: 0, others: HashMap::new(), bumps: Vec::new(), seen: Vec::new(), deeds: Vec::new(), done: Vec::new(), game: None, pieces: (0, Vec::new()), voices: Vec::new(), heard: start, ping: 0.0, clock: None }));
        let stop = Arc::new(AtomicBool::new(false));
        let (s, sh, end, name) = (socket.try_clone()?, shared.clone(), stop.clone(), clean_name(name));
        let thread = std::thread::Builder::new().name("network".into()).spawn(move || listen(s, sh, end, name, colour, start))?;
        Ok(Client { socket, shared, stop, thread: Some(thread), seq: 0, bumps: random() / 2, crowds: 0, parts: 0, armed: 0, deeds: random() / 2, wears: 0, games: 0, voices: 0, start }) // the others may remember what this player sent before
    }

    pub fn link(&self) -> Link { lock(&self.shared).link }
    pub fn ping(&self) -> f32 { lock(&self.shared).ping }
    /// The host's clock in seconds
    pub fn clock(&self) -> Option<f64> { lock(&self.shared).clock.map(|(c, at, _)| c + at.elapsed().as_secs_f64()) }
    /// The number the host gave this player
    pub fn id(&self) -> u8 { lock(&self.shared).id }
    pub fn others(&self) -> Vec<(u8, Other)> { lock(&self.shared).others.iter().map(|(k, v)| (*k, v.clone())).collect() }
    /// Blows from other cars since the last call
    pub fn bumps(&self) -> Vec<Bump> { std::mem::take(&mut lock(&self.shared).bumps) }

    fn who(&self) -> Option<(u8, u32)> { let s = lock(&self.shared); (s.link == Link::Playing).then_some((s.id, s.key)) }

    pub fn send(&mut self, state: &PlayerState) {
        let Some((id, key)) = self.who() else { return };
        // starts above anything sent before, also after joining again
        self.seq = (self.seq + 1).max(self.start.elapsed().as_millis() as u32 / 100);
        let _ = self.socket.send(&state.write(Out::new(STATE).u8(id).u32(key).u32(self.seq)).0);
    }

    /// The people in the street; sent less often than the player
    /// The vehicles of the street, a few packets of them
    pub fn send_traffic(&mut self, list: &[VehicleState]) {
        let (id, key) = { let s = lock(&self.shared); if s.link != Link::Playing { return; } (s.id, s.key) };
        for part in list.chunks(PART) {
            self.parts = (self.parts + 1).max(self.start.elapsed().as_millis() as u32);
            let _ = self.socket.send(&write_traffic(part, Out::new(TRAFFIC).u8(id).u32(key).u32(self.parts)).0);
        }
    }
    pub fn send_crowd(&mut self, crowd: &[(u16, PersonState)]) {
        let Some((id, key)) = self.who() else { return };
        self.crowds = (self.crowds + 1).max(self.start.elapsed().as_millis() as u32 / 100);
        let _ = self.socket.send(&write_crowd(crowd, Out::new(CROWD).u8(id).u32(key).u32(self.crowds)).0);
    }

    /// The place in a train, or none; to be sent after each state while the player is below the ground
    pub fn send_ride(&self, ride: Option<RideState>) {
        let Some((id, key)) = self.who() else { return };
        let _ = self.socket.send(&RideState::write(ride, Out::new(RIDE).u8(id).u32(key).u32(self.seq)).0);
    }

    /// What has become of a vehicle of this game. Sent twice, because a packet may get lost
    pub fn send_wear(&mut self, w: &WearState) {
        let Some((id, key)) = self.who() else { return };
        self.wears = (self.wears + 1).max(self.start.elapsed().as_millis() as u32);
        let o = w.write(Out::new(WEAR).u8(id).u32(key).u32(self.wears));
        for _ in 0..2 { let _ = self.socket.send(&o.0); }
    }

    /// Tells the game that moves vehicle `to` that ours hit it. Sent three times, because a packet may get lost; the other side counts it once.
    pub fn bump(&mut self, to: Key, push: [f32; 3], at: [f32; 3]) {
        let Some((id, key)) = self.who() else { return };
        self.bumps += 1;
        let o = Out::new(BUMP).u8(id).u32(key).u8(to.owner).u32(self.bumps).u16(to.number).f32s(&push).f32s(&at);
        for _ in 0..3 { let _ = self.socket.send(&o.0); }
    }

    /// The weapon in the hands; sent about 30 times a second
    pub fn send_armed(&mut self, armed: &Armed) {
        let Some((id, key)) = self.who() else { return };
        self.armed = (self.armed + 1).max(self.start.elapsed().as_millis() as u32 / 100);
        let _ = self.socket.send(&armed.write(Out::new(ARMED).u8(id).u32(key).u32(self.armed)).0);
    }
    /// The referee tells everybody how the match stands. It is said again a few times a second, so a lost packet does no harm
    pub fn send_game(&mut self, b: &[u8]) {
        let Some((id, key)) = self.who() else { return };
        if b.len() > MOST_GAME { return; }
        self.games = (self.games + 1).max(self.start.elapsed().as_millis() as u32);
        let parts = b.len().div_ceil(PIECE).max(1);
        for n in 0..parts {
            let mut o = Out::new(GAME).u8(id).u32(key).u32(self.games).u8(n as u8).u8(parts as u8);
            o.0.extend(&b[n * PIECE..b.len().min((n + 1) * PIECE)]);
            let _ = self.socket.send(&o.0);
        }
    }
    /// The last news of the match, by a number that rises, and when it came
    pub fn game(&self) -> Option<(u32, Arc<Vec<u8>>, Instant)> { lock(&self.shared).game.clone() }
    /// A moment of this player's voice
    pub fn speak(&mut self, all: bool, sound: &[u8]) {
        let Some((id, key)) = self.who() else { return };
        self.voices += 1;
        let mut o = Out::new(VOICE).u8(id).u32(key).u32(self.voices).u8(all as u8);
        o.0.extend(&sound[..sound.len().min(MOST_VOICE)]);
        let _ = self.socket.send(&o.0);
    }
    /// What the others have said since the last call
    pub fn voices(&self) -> Vec<Speech> { std::mem::take(&mut lock(&self.shared).voices) }
    /// A shot, a blow or a hit, to one player or to everybody else; three times like a bump, and counted once
    pub fn tell(&mut self, to: Option<u8>, deed: &Deed) {
        let Some((id, key)) = self.who() else { return };
        self.deeds += 1;
        let o = deed.write(Out::new(DEED).u8(id).u32(key).u8(to.unwrap_or(255)).u32(self.deeds));
        for _ in 0..3 { let _ = self.socket.send(&o.0); }
    }
    /// What the others did since the last call
    pub fn deeds(&self) -> Vec<(u8, Deed)> { std::mem::take(&mut lock(&self.shared).deeds) }
}
impl Drop for Client {
    fn drop(&mut self) {
        if let Some((id, key)) = self.who() { let _ = self.socket.send(&Out::new(LEAVE).u8(id).u32(key).0); }
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn listen(socket: UdpSocket, shared: Arc<Mutex<Shared>>, stop: Arc<AtomicBool>, name: String, colour: u8, start: Instant) {
    let mut buf = [0; 1500];
    let mut nonce = random();
    let (mut asked, mut pinged) = (start - Duration::from_secs(9), start);
    while !stop.load(Ordering::Relaxed) {
        let got = read(&socket, &mut buf);
        let mut s = lock(&shared);
        if let Some((b, _)) = got {
            s.heard = Instant::now();
            if s.link == Link::Lost { s.link = Link::Joining; }
            if take(b, &mut s, nonce, start) == Some(true) { nonce = random(); s.link = Link::Joining; asked = start; }
        } else if s.link == Link::Playing && s.heard.elapsed() > Duration::from_secs(3) || s.link == Link::Joining && s.heard.elapsed() > SILENT {
            s.link = Link::Lost;
            s.others.clear();
        }
        if matches!(s.link, Link::Joining | Link::Lost) && asked.elapsed() > Duration::from_millis(250) {
            asked = Instant::now();
            let _ = socket.send(&Out::new(JOIN).u32(nonce).u8(colour).text(&name).0);
        }
        if s.link == Link::Playing && pinged.elapsed() > Duration::from_millis(500) {
            pinged = Instant::now();
            let _ = socket.send(&Out::new(PING).u8(s.id).u32(s.key).u32(start.elapsed().as_micros() as u32).0);
        }
    }
}

/// Takes in one packet from the host. True: the host does not know us (any more), so join again.
fn take(b: &[u8], s: &mut Shared, nonce: u32, start: Instant) -> Option<bool> {
    let (kind, mut i) = In::open(b)?;
    match kind {
        WELCOME if i.u32()? == nonce => { s.id = i.u8()?; s.key = i.u32()?; s.link = Link::Playing; (s.game, s.pieces) = (None, (0, Vec::new())); }
        REFUSED if i.u32()? == nonce => s.link = Link::Full,
        UNKNOWN => return Some(s.link == Link::Playing && i.u32()? == s.key),
        LEAVE => { s.link = Link::Closed; s.others.clear(); }
        CAR => {
            let (id, seq, state) = (i.u8()?, i.u32()?, PlayerState::read(&mut i)?);
            let o = s.others.get_mut(&id)?;
            if seq > o.seq { (o.seq, o.state, o.at) = (seq, Some(state), Instant::now()); }
        }
        TRAFFIC => {
            let (id, seq, list) = (i.u8()?, i.u32()?, read_traffic(&mut i)?);
            let o = s.others.get_mut(&id)?;
            let now = Instant::now();
            for v in list { if o.traffic.get(&v.number).is_none_or(|t| t.2 < seq) { o.traffic.insert(v.number, (v, now, seq)); } }
            o.traffic.retain(|_, t| now - t.1 < Duration::from_secs(1)); // whatever is no longer told of has gone
        }
        GAME => {
            let (id, seq, part, parts) = (i.u8()?, i.u32()?, i.u8()? as usize, i.u8()? as usize);
            if id != 0 || parts > PIECES || part >= parts || s.game.as_ref().is_some_and(|g| g.0 >= seq) || seq < s.pieces.0 { return None; }
            if seq > s.pieces.0 || s.pieces.1.len() != parts { s.pieces = (seq, vec![None; parts]); }
            s.pieces.1[part] = Some(i.0.to_vec());
            if s.pieces.1.iter().all(Option::is_some) { s.game = Some((seq, Arc::new(s.pieces.1.drain(..).flatten().flatten().collect()), Instant::now())); }
        }
        VOICE => {
            let (from, seq, all) = (i.u8()?, i.u32()?, i.u8()? != 0);
            if s.voices.len() > 400 { s.voices.clear(); } // nobody listens
            s.voices.push(Speech { from, seq, all, sound: i.0.to_vec() });
        }
        RIDE => {
            let (id, seq, ride) = (i.u8()?, i.u32()?, RideState::read(&mut i)?);
            let o = s.others.get_mut(&id)?;
            if seq > o.ride_seq { (o.ride_seq, o.ride) = (seq, ride); }
        }
        WEAR => {
            let (id, seq, w) = (i.u8()?, i.u32()?, WearState::read(&mut i)?);
            let o = s.others.get_mut(&id)?;
            if o.wears.len() > 300 { o.wears.clear(); } // numbers of vehicles that are long gone
            if o.wears.get(&w.number).is_none_or(|w| w.1 < seq) { o.wears.insert(w.number, (Arc::new(w.wear), seq)); }
        }
        CROWD => {
            let (id, seq, crowd) = (i.u8()?, i.u32()?, read_crowd(&mut i)?);
            let o = s.others.get_mut(&id)?;
            if seq > o.crowd_seq { (o.crowd_seq, o.crowd, o.crowd_at) = (seq, crowd, Instant::now()); }
        }
        ROSTER => {
            let (mut now, mut kept) = (HashMap::new(), Vec::new());
            for _ in 0..i.u8()? {
                let (id, colour, name) = (i.u8()?, i.u8()?, i.text()?);
                if id == s.id && s.link == Link::Playing { continue; }
                let old = s.others.remove(&id).filter(|o| o.name == name && o.colour == colour);
                if old.is_some() { kept.push(id); }
                now.insert(id, old.unwrap_or(Other { name, colour, state: None, at: Instant::now(), seq: 0, crowd: Vec::new(), crowd_at: Instant::now(), crowd_seq: 0, traffic: HashMap::new(), armed: None, armed_seq: 0, ride: None, ride_seq: 0, wears: HashMap::new() }));
            }
            s.others = now;
            // whoever takes the place of somebody else begins to count anew
            for l in [&mut s.seen, &mut s.done] { l.retain(|(id, _)| kept.contains(id)); }
        }
        BUMP => {
            let (from, n, car, push, at) = (i.u8()?, i.u32()?, i.u16()?, i.f32s()?, i.f32s()?);
            if !s.seen.contains(&(from, n)) {
                if s.seen.len() > 60 { s.seen.drain(..30); }
                s.seen.push((from, n));
                if s.bumps.len() < 32 { s.bumps.push(Bump { from, car, push, at }); }
            }
        }
        ARMED => {
            let (id, seq, armed) = (i.u8()?, i.u32()?, Armed::read(&mut i)?);
            let o = s.others.get_mut(&id)?;
            if seq > o.armed_seq { (o.armed_seq, o.armed) = (seq, Some(armed)); }
        }
        DEED => {
            let (from, n, deed) = (i.u8()?, i.u32()?, Deed::read(&mut i)?);
            if !s.done.contains(&(from, n)) {
                if s.done.len() > 600 { s.done.drain(..300); }
                s.done.push((from, n));
                if s.deeds.len() < 256 { s.deeds.push((from, deed)); }
            }
        }
        PONG => { let (sent, host) = (i.u32()?, i.u32()?); let ms = (start.elapsed().as_micros() as u32).wrapping_sub(sent) as f32 / 1000.0; if ms < 5000.0 {
            // an old good answer is worth a little less every second, because clocks drift apart
            if s.clock.is_none_or(|(_, at, best)| ms < best + at.elapsed().as_secs_f32() * 0.2) { s.clock = Some((host as f64 / 1000.0 + ms as f64 / 2000.0, Instant::now(), ms)); } s.ping = if s.ping == 0.0 { ms } else { s.ping * 0.7 + ms * 0.3 }; } }
        _ => {}
    }
    Some(false)
}

// ---------- finding games

#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub addr: SocketAddr, pub name: String, pub players: u8, pub most: u8 }

/// Asks every local network of this computer again and again who is hosting.
pub struct Finder { list: Arc<Mutex<Vec<(Found, Instant)>>>, stop: Arc<AtomicBool>, thread: Option<JoinHandle<()>> }

impl Finder {
    pub fn start(port: u16) -> io::Result<Finder> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_broadcast(true)?;
        socket.set_read_timeout(Some(Duration::from_millis(100)))?;
        let list: Arc<Mutex<Vec<(Found, Instant)>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (l, end) = (list.clone(), stop.clone());
        let thread = std::thread::Builder::new().name("finder".into()).spawn(move || {
            let (nonce, mut asked, mut buf) = (random(), None::<Instant>, [0; 1500]);
            while !end.load(Ordering::Relaxed) {
                if asked.is_none_or(|a| a.elapsed() > Duration::from_secs(1)) {
                    asked = Some(Instant::now());
                    for to in broadcasts() { let _ = socket.send_to(&Out::new(FIND).u32(nonce).0, (to, port)); }
                }
                let got = read(&socket, &mut buf).and_then(|(b, addr)| {
                    let (kind, mut i) = In::open(b)?;
                    if kind != HERE || i.u32()? != nonce { return None; }
                    Some(Found { addr, players: i.u8()?, most: i.u8()?, name: i.text()? })
                });
                let mut l = lock(&l);
                l.retain(|(_, t)| t.elapsed() < Duration::from_secs(4));
                if let Some(f) = got {
                    match l.iter().position(|(o, _)| o.addr == f.addr) { Some(k) => l[k] = (f, Instant::now()), None if l.len() < 50 => l.push((f, Instant::now())), None => {} }
                    l.sort_by_key(|(f, _)| f.addr);
                }
            }
        })?;
        Ok(Finder { list, stop, thread: Some(thread) })
    }
    pub fn list(&self) -> Vec<Found> { lock(&self.list).iter().map(|(f, _)| f.clone()).collect() }
}
impl Drop for Finder {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

/// Windows sends a general broadcast through one network card only, often a virtual one, so each network is asked by its own address.
fn broadcasts() -> Vec<Ipv4Addr> {
    let mut to: Vec<_> = if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|i| match i.addr { if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() => a.broadcast, _ => None }).collect();
    to.push(Ipv4Addr::BROADCAST);
    to.push(Ipv4Addr::LOCALHOST);
    to
}

/// Addresses of this computer to tell friends
pub fn my_addresses() -> Vec<IpAddr> {
    if_addrs::get_if_addrs().unwrap_or_default().into_iter().map(|i| i.ip()).filter(|a| a.is_ipv4() && !a.is_loopback() && !matches!(a, IpAddr::V4(v) if v.is_link_local())).collect()
}

/// "192.168.1.5" or "192.168.1.5:27115"
pub fn parse_address(s: &str) -> Option<SocketAddr> {
    let s = s.trim();
    s.parse().ok().or_else(|| s.parse::<IpAddr>().ok().map(|ip| SocketAddr::new(ip, PORT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(what: &str, mut f: impl FnMut() -> bool) {
        let t = Instant::now();
        while !f() { assert!(t.elapsed() < Duration::from_secs(8), "waited too long: {what}"); std::thread::sleep(Duration::from_millis(2)); }
    }
    fn local(h: &Host) -> SocketAddr { SocketAddr::from(([127, 0, 0, 1], h.port)) }
    fn state(x: f32) -> PlayerState { let car = CarState { place: [x, 0.0, -2.5], turn: [0.0, 0.6, 0.0, 0.8], speed: [10.0, 0.0, -3.0], spin: [0.0, 0.5, 0.0], steer: -0.25, rpm: 3000.0, load: 0.5, braking: true, horn: true, blink: 2, siren: true, wail: true };
        PlayerState { person: PersonState { place: [x, 1.0, 2.0], heading: -2.5, mode: 3, look: 7, note: 4, alive: true, seat: Some((Key { owner: 4, number: 900 }, 1)), ..Default::default() }, vehicles: vec![VehicleState { number: 513, model: 2, colour: 3, plate: 0xdead_beef, car, was: Some(Key { owner: 2, number: 77 }), style: Some(Style::read("#c81e1e/23513201A123BC")) }; MAX_VEHICLES] } }

    #[test]
    fn a_full_state_fits_into_one_packet() {
        let (all, street) = (state(1.0).write(Out::new(0)).0.len(), write_traffic(&vec![state(1.0).vehicles[0]; PART], Out::new(0)).0.len());
        println!("{all} and {street} bytes");
        assert!(all < 1390 && street < 1390);
    }

    #[test]
    fn two_players_see_each_other() {
        let host = Host::start("Sinov", 0).unwrap();
        let mut a = Client::join(local(&host), "Ali", 1).unwrap();
        let mut b = Client::join(local(&host), "Vali", 2).unwrap();
        wait("both in", || a.others().len() == 1 && b.others().len() == 1);
        let mut x = 0.0;
        wait("state", || { x += 1.0; a.send(&state(x)); b.others()[0].1.state.is_some() });
        let many: Vec<VehicleState> = (0..60).map(|n| VehicleState { number: n, was: None, ..state(n as f32).vehicles[0] }).collect();
        wait("clock", || a.clock().is_some() && b.clock().is_some());
        assert!((a.clock().unwrap() - b.clock().unwrap()).abs() < 0.05);
        a.send_traffic(&many);
        let mut wear = Wear::default();
        (wear.health, wear.knocks, wear.broken) = (41.0, 3, 5);
        for i in 0..40 { wear.dents.push(crate::damage::Dent { p: [0.5, 0.6, i as f32 * 0.1], d: [0.0, 0.0, -1.0], depth: 0.2, r: 0.8, s: 3.0 }); }
        a.send_wear(&WearState { number: 41, wear });
        wait("wear", || b.others()[0].1.wears.get(&41).is_some_and(|w| w.0.dents.len() == 40 && w.0.broken == 5));
        wait("traffic", || b.others()[0].1.traffic.len() == 60);
        let got = b.others()[0].1.traffic[&41].0;
        assert_eq!((got.car.place, got.plate, got.car.horn, got.car.blink), (many[41].car.place, many[41].plate, true, 2));
        a.send_crowd(&[(9, state(4.0).person); MAX_CROWD]);
        wait("crowd", || b.others()[0].1.crowd.len() == MAX_CROWD);
        let ride = RideState { line: 1, train: 7, car: 3, at: [-0.93, 0.0, 5.5], heading: 1.57, sits: true };
        wait("ride", || { x += 1.0; a.send(&state(x)); a.send_ride(Some(ride)); b.others()[0].1.ride() == Some(ride) });
        wait("out of the train", || { x += 1.0; a.send(&state(x)); a.send_ride(None); b.others()[0].1.ride().is_none() });
        // a match goes from the one who opened the game to the others, and only from there; words and voices go both ways
        let long: Vec<u8> = (0..MOST_GAME).map(|n| n as u8).collect();
        let (first, second) = if a.id() == 0 { (&mut a, &mut b) } else { (&mut b, &mut a) };
        second.send_game(b"no");
        wait("match", || { first.send_game(&long); second.game().is_some_and(|g| *g.1 == long) });
        assert!(first.game().is_none());
        first.speak(true, &[5; MOST_VOICE]);
        wait("voice", || second.voices() == [Speech { from: 0, seq: 1, all: true, sound: vec![5; MOST_VOICE] }]);
        a.send_ride(Some(ride));
        wait("no news of the ride for a while", || { x += 1.0; a.send(&state(x)); b.others()[0].1.ride().is_none() });
        let got = b.others()[0].1.clone();
        assert_eq!((got.crowd[31].0, got.crowd[31].1.place, got.state.as_ref().unwrap().vehicles[3].was), (9, state(4.0).person.place, Some(Key { owner: 2, number: 77 })));
        let (got_all, want_all) = (got.state.unwrap(), state(0.0));
        assert_eq!((got_all.vehicles.len(), got_all.vehicles[15].number, got_all.person.seat, got_all.person.look), (MAX_VEHICLES, 513, want_all.person.seat, 7));
        assert!((got_all.person.heading + 2.5).abs() < 1e-3 && got_all.person.alive && !got_all.person.grounded);
        let (s, want) = (got_all.vehicles[0].car, want_all.vehicles[0].car);
        assert_eq!(got.name, "Ali");
        assert!((s.turn[1] - want.turn[1]).abs() < 1e-3 && (s.speed[0] - 10.0).abs() < 0.01 && s.braking && (s.steer + 0.25).abs() < 1e-3);
        let (from, to) = (b.others()[0].0, a.others()[0].0);
        b.bump(Key { owner: from, number: 513 }, [1.0, 0.0, 2.0], [3.0, 0.0, 4.0]);
        wait("bump", || a.bumps() == [Bump { from: to, car: 513, push: [1.0, 0.0, 2.0], at: [3.0, 0.0, 4.0] }]);
        std::thread::sleep(Duration::from_millis(60));
        assert!(a.bumps().is_empty(), "a bump counts once");
        let armed = Armed { weapon: 9, aiming: true, guarding: false, loading: true, target: [1.0, 2.0, 3.0] };
        b.send_armed(&armed);
        wait("armed", || a.others()[0].1.armed == Some(armed));
        let deeds = [Deed::Shot { weapon: 4, from: [1.0; 3], dir: [0.0, 0.0, 1.0], seed: 77 }, Deed::Strike { right: true }, Deed::Throw { weapon: 15, from: [2.0; 3], speed: [3.0; 3], fuse: 1.5 }, Deed::Hit { to: 600, part: 2, weapon: 9, damage: 33.5, push: 40.0, dir: [1.0, 0.0, 0.0], at: [5.0; 3] }, Deed::Down { who: 600 }];
        for (i, d) in deeds.iter().enumerate() { b.tell((i % 2 == 0).then_some(from), d); }
        let mut got = Vec::new();
        wait("deeds", || { got.extend(a.deeds()); got.len() >= deeds.len() });
        std::thread::sleep(Duration::from_millis(60));
        got.extend(a.deeds());
        assert_eq!(got, deeds.map(|d| (to, d)), "each once, in order");
        assert!(b.deeds().is_empty());
        drop(b);
        wait("left", || a.others().is_empty());
        let mut b = Client::join(local(&host), "Vali", 2).unwrap();
        wait("in again", || a.others().len() == 1 && b.others().len() == 1);
        for d in &deeds { b.tell(None, d); }
        let mut got = Vec::new();
        wait("deeds of a player who came again", || { got.extend(a.deeds()); got.len() >= deeds.len() });
        drop(b);
        wait("left again", || a.others().is_empty());
        drop(host);
        wait("closed", || a.link() == Link::Closed);
    }

    /// News of a car must reach the others in well under a picture's time
    #[test]
    fn passes_on_at_once() {
        let host = Host::start("Sinov", 0).unwrap();
        let mut a = Client::join(local(&host), "Ali", 1).unwrap();
        let b = Client::join(local(&host), "Vali", 2).unwrap();
        wait("both in", || a.others().len() == 1 && b.others().len() == 1);
        let mut times = Vec::new();
        for n in 1..200 {
            let t = Instant::now();
            a.send(&state(n as f32));
            while b.others().first().and_then(|o| o.1.state.clone()).is_none_or(|s| s.person.place[0] != n as f32) { assert!(t.elapsed() < Duration::from_secs(2)); std::thread::yield_now(); }
            times.push(t.elapsed());
        }
        times.sort();
        println!("through the host: middle {:?}, worst {:?}", times[100], times[198]);
        assert!(times[100] < Duration::from_millis(3));
    }

    #[test]
    fn finds_the_game_and_survives_rubbish() {
        let host = Host::start("Ali o‘yini", 0).unwrap();
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        for n in 0..300u32 { let len = (n * 7 % 60) as usize; let mut b: Vec<u8> = (0..len).map(|k| (n as usize * 31 + k * 17) as u8).collect(); if n % 2 == 0 && len > 5 { b[..4].copy_from_slice(&MAGIC); b[4] = (n % 17) as u8; } let _ = s.send_to(&b, local(&host)); }
        let f = Finder::start(host.port).unwrap();
        wait("found", || f.list().iter().any(|g| g.name == "Ali o‘yini" && g.most == 16));
    }

    #[test]
    fn full_game_refuses_and_names_are_clean() {
        let host = Host::start("x", 0).unwrap();
        let all: Vec<_> = (0..MAX_PLAYERS).map(|i| Client::join(local(&host), &format!("p{i}"), 0).unwrap()).collect();
        wait("all in", || all.iter().all(|c| c.link() == Link::Playing));
        let late = Client::join(local(&host), "late", 0).unwrap();
        wait("refused", || late.link() == Link::Full);
        assert_eq!(clean_name("  a\u{7}b\n "), "ab");
        assert_eq!(clean_name("\n"), "O‘yinchi");
        assert_eq!(parse_address("192.168.1.5"), Some("192.168.1.5:27115".parse().unwrap()));
        assert_eq!(parse_address("abc"), None);
    }

    #[test]
    fn joins_again_after_the_host_came_back() {
        let host = Host::start("x", 0).unwrap();
        let port = host.port;
        let mut a = Client::join(local(&host), "Ali", 1).unwrap();
        wait("in", || a.link() == Link::Playing);
        // the host forgets everybody, as after a crash
        let s = Arc::clone(&a.shared);
        lock(&s).key ^= 1;
        wait("known again", || { a.send(&state(1.0)); lock(&s).key != 0 && a.link() == Link::Playing && lock(&s).heard.elapsed() < Duration::from_millis(200) });
        assert_eq!(host.port, port);
    }
}
