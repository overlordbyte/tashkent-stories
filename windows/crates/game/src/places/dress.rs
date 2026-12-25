//! The player's clothes: the look is made anew in the background and put on when it is ready.

use super::Shops;
use crate::look::Solid;
use crate::missions::save::Save;
use crate::people::{Person, attire::{self, Attire}, hero::Me, looks::{self, Looks, Raw, Worn}, redress};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

#[derive(Resource, Default)]
pub struct Dress { /// whom, and what they have on
    on: Option<(Entity, Attire)>, making: Option<(Attire, Task<Raw>)>, /// the clothes from before leave when the new ones are drawn
    old: Vec<Entity>, wait: u8, asked: Option<(Attire, f32)> }

/// Going through a list with the arrow held down makes only the last one
const PATIENCE: f32 = 0.12;

pub fn step(mut commands: Commands, time: Res<Time<Real>>, me: Res<Me>, save: Res<Save>, shops: Res<Shops>, mut d: ResMut<Dress>, mut looks: ResMut<Looks>, mut people: Query<&mut Person>, worn: Query<(Entity, &ChildOf), With<Worn>>,
    mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>, mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>) {
    if d.wait > 0 { d.wait -= 1; if d.wait == 0 { for e in std::mem::take(&mut d.old) { commands.entity(e).try_despawn(); } } return; }
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    if d.on.is_none_or(|o| o.0 != me.hero) { *d = Dress { on: Some((me.hero, Attire::default())), ..default() }; }
    let wish = attire::fitting(p.look, shops.open.as_ref().and_then(|o| o.desk.draft).unwrap_or(save.shops.wear));
    let on = d.on.unwrap().1;
    if d.making.is_none() {
        if wish == on { d.asked = None; return; }
        let since = d.asked.filter(|a| a.0 == wish).map_or(0.0, |a| a.1 + time.delta_secs());
        d.asked = Some((wish, since));
        if since < PATIENCE { return; }
        let look = p.look;
        d.making = Some((wish, AsyncComputeTaskPool::get().spawn(async move { let t = std::time::Instant::now(); let raw = attire::read(look, &wish); info!("clothes were made in {:.0} ms", t.elapsed().as_secs_f32() * 1e3); raw })));
        return;
    }
    let plain = wish == Attire::default();
    let model = if plain { let Some(m) = looks.get(p.look, true) else { return }; d.making = None; m } else {
        let Some(raw) = block_on(poll_once(&mut d.making.as_mut().unwrap().1)) else { return };
        let (made, _) = d.making.take().unwrap();
        let m = std::sync::Arc::new(looks::finish(raw, true, &mut meshes, &mut images, &mut store, &mut binds));
        d.on = Some((me.hero, made));
        m
    };
    if plain { d.on = Some((me.hero, wish)); }
    d.old = worn.iter().filter(|w| w.1.0 == me.hero).map(|w| w.0).collect();
    d.wait = 2;
    redress(&mut commands, me.hero, &mut p, model);
}
