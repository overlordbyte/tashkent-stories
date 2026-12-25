//! Where the player is to be led, for whoever wants it: the arrow and the line on the small map come from `Missions::guide`.
//! A mission that is on goes first, then a job, then the player's own mark on the big map, then the next giver of a mission.

use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct Way { /// put on the map by the player
    pub mark: Option<[f64; 2]>, /// where a taxi ride, a delivery and so on goes now
    pub job: Option<[f64; 2]> }
impl Way { pub fn wish(&self) -> Option<[f64; 2]> { self.job.or(self.mark) } }
