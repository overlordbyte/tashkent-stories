//! How many shaders are still being prepared, told by the drawing side to the game.

use bevy::prelude::*;
use bevy::render::{Render, RenderApp, render_resource::PipelineCache};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Resource, Clone)]
pub struct Warm(Arc<AtomicUsize>);
impl Warm { pub fn waiting(&self) -> usize { self.0.load(Ordering::Relaxed) } }

pub struct WarmPlugin;
impl Plugin for WarmPlugin {
    fn build(&self, app: &mut App) {
        let warm = Warm(Arc::new(AtomicUsize::new(1)));
        app.insert_resource(warm.clone());
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.insert_resource(warm).add_systems(Render, |cache: Res<PipelineCache>, warm: Res<Warm>| warm.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed));
        }
    }
    fn finish(&self, app: &mut App) { crate::bc::ask(app.world().get_resource(), app.world().get_resource()); }
}
