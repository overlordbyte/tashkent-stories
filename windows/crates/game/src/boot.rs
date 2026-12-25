//! The first pictures: the loading screen stands on the window before the city, the vehicles and the sounds are read,
//! because reading them takes seconds in which nothing else would be drawn.

use bevy::app::{MainScheduleOrder, PreStartup};
use bevy::ecs::error::{FallbackErrorHandler, ignore, warn};
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use std::time::{Duration, Instant};

/// The game does not wait longer than this for its first picture
const LONGEST: Duration = Duration::from_secs(4);

/// Runs in place of `Main`, which begins a few pictures later
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Boot;
/// What the loading screen itself needs
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Curtain;

pub fn begin(app: &mut App) {
    app.init_schedule(Curtain).init_schedule(Boot).add_systems(Boot, step);
    app.world_mut().resource_mut::<MainScheduleOrder>().startup_labels.retain(|l| *l != PreStartup.intern());
    app.main_mut().update_schedule = Some(Boot.intern());
}

fn step(world: &mut World, mut pictures: Local<u32>, mut since: Local<Option<Instant>>) {
    if *pictures == u32::MAX { world.run_schedule(Main); return; }
    let begun = *since.get_or_insert_with(Instant::now);
    if *pictures == 0 {
        world.insert_resource(FallbackErrorHandler(ignore));
        world.run_schedule(PreStartup);
        world.run_schedule(Curtain);
    }
    // the shaders and letters come in through PreUpdate; what belongs to the city is not there yet and says so to nobody
    world.run_schedule(First);
    world.run_schedule(PreUpdate);
    world.run_schedule(PostUpdate);
    world.run_schedule(Last);
    *pictures += 1;
    // the shaders of the screen are made meanwhile; three pictures later it has been seen
    let waiting = world.resource::<crate::warm::Warm>().waiting();
    if *pictures > 3 && waiting == 0 || begun.elapsed() > LONGEST {
        info!("the loading screen is seen after {:.1} s and {} pictures", begun.elapsed().as_secs_f32(), *pictures);
        world.insert_resource(FallbackErrorHandler(warn));
        *pictures = u32::MAX;
        world.run_schedule(Main);
        info!("everything is read after {:.1} s", begun.elapsed().as_secs_f32());
    }
}
