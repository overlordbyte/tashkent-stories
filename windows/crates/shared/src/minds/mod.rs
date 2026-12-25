//! Minds for the people of the city, as in `minds/` of the browser game: residents with a character, a mood and a memory of the player (`folk`), what they say
//! (`lines`), and three small trained networks that move them: out of a car's way, at the wheel and in a fist fight (`net`, `gyms`). What goes wrong in the
//! game is practised in the background (`school`), so the longer it is played, the better they get. Nothing here needs a window.

pub mod folk;
pub mod gyms;
pub mod lines;
pub mod net;
pub mod school;

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub(crate) fn wrap(a: f32) -> f32 { a.sin().atan2(a.cos()) }
