//! Fighting over the network. Every game works out its own player's shots at once and tells the others; whoever's person is hit takes the damage in their own game.

use super::trace::Part;
use super::{Control, Fight, Fighter, Load, control::Hand, hold_of, kinds::{ARMS, arm}};
use crate::lan::{Guest, Net};
use crate::people::{Person, hero::Me};
use bevy::prelude::*;
use shared::net::{Armed, Deed};

#[derive(Resource, Default)]
pub struct Post { pub inbox: Vec<(u8, Deed)>, /// what players tell the referee of a match; games/ takes them
    pub words: Vec<(u8, Deed)>, out: Vec<(Option<u8>, Deed)>, /// seconds that nobody can hurt this player: just arrived
    pub safe: f32, wait: f32, /// what the player wears in a match, 0 to 100, and whether there is a helmet
    pub armour: f32, pub helmet: bool, /// how the player was hurt since a match looked last: by whom, with which weapon, in the head, how much
    pub wounds: Vec<(i32, u8, bool, f32)> }
impl Post {
    /// What gets through helmet and vest
    fn through(&mut self, part: Part, damage: f32) -> f32 {
        if part == Part::Head && self.helmet { self.helmet = false; return damage * 0.5; }
        if !matches!(part, Part::Torso | Part::Arm) || self.armour <= 0.0 { return damage; }
        let held = self.armour.min(damage * 0.5);
        self.armour -= held;
        damage - held
    }
    /// The player is about to be hurt. The answer: how much of it arrives
    pub fn wounded(&mut self, by: i32, weapon: u8, part: Part, damage: f32) -> f32 {
        let much = self.through(part, damage);
        if self.wounds.len() > 40 { self.wounds.remove(0); }
        self.wounds.push((by, weapon, part == Part::Head, much));
        much
    }
    /// To one player, or to everybody
    pub fn tell(&mut self, to: Option<u8>, deed: Deed) { self.out.push((to, deed)); }
    pub fn clear(&mut self) { self.inbox.clear(); self.out.clear(); self.safe = SAFE; }
}
const SAFE: f32 = 5.0;

pub fn plugin(app: &mut App) { app.init_resource::<Post>().add_systems(Update, (receive.in_set(Control).before(super::faces), deliver.after(Fight))); }

/// The others hold and point their weapons as they say
fn receive(mut commands: Commands, time: Res<Time>, net: Res<Net>, me: Option<Res<Me>>, mut post: ResMut<Post>, mut people: Query<(Entity, &mut Person, Option<&mut Fighter>, Option<&Guest>)>) {
    let Some(client) = &net.client else { post.inbox.clear(); post.words.clear(); return };
    let (words, inbox) = client.deeds().into_iter().partition(|d| matches!(d.1, Deed::Word { .. }));
    post.inbox = inbox;
    post.words.extend::<Vec<_>>(words);
    post.safe -= time.delta_secs();
    if me.is_none_or(|m| m.dead > 0.0) { post.safe = SAFE; }
    let held: Vec<(u8, Armed)> = client.others().into_iter().filter_map(|(id, o)| Some((id, o.armed?))).collect();
    for (e, mut p, f, g) in &mut people {
        let Some(s) = g.filter(|g| g.key.number == 0).and_then(|g| held.iter().find(|h| h.0 == g.key.owner)).map(|h| h.1).filter(|s| (s.weapon as usize) < ARMS.len()) else { continue };
        let Some(mut f) = f else { commands.entity(e).try_insert(Fighter::default()); continue };
        if f.id != s.weapon && f.put != Some(s.weapon) { f.equip(s.weapon); }
        if s.loading && !f.loading() && f.id == s.weapon { f.bag[s.weapon as usize] = Some(Load { mag: 0, spare: arm(s.weapon).mag }); f.load = true; }
        let h = hold_of(&mut p.body);
        (h.aiming, h.guarding, h.target) = (s.aiming, s.guarding, Vec3::from_array(s.target).as_dvec3());
    }
}

fn deliver(time: Res<Time>, mut net: ResMut<Net>, me: Option<Res<Me>>, hand: Res<Hand>, mut post: ResMut<Post>, people: Query<(&Person, &Fighter)>) {
    let out = std::mem::take(&mut post.out);
    let (Some(c), Some(me)) = (&mut net.client, me) else { return };
    for (to, deed) in out { c.tell(to, &deed); }
    post.wait -= time.delta_secs();
    let Ok((p, f)) = people.get(me.hero) else { return };
    let Some(h) = p.body.hold.as_ref().filter(|_| post.wait <= 0.0) else { return };
    post.wait = if hand.armed || h.guarding { 1.0 / 30.0 } else { 0.25 };
    c.send_armed(&Armed { weapon: f.id, aiming: h.aiming || h.hot > 0.0, guarding: h.guarding, loading: f.loading(), target: h.target.as_vec3().to_array() });
}
