//! What the missions are: who gives them, where, what is said, and the steps. The words are the site's (`story.json`, written by tools/story.mjs);
//! `centre.json` says what is different on Windows, and moves a mission into the centre while its own places lie outside the city that is in the game.

use crate::car::COLOURS;
use crate::people::looks::WHO;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub type Said = (String, String);

#[derive(Deserialize, Clone, Debug)]
pub struct Mission {
    pub id: String, pub title: String, pub giver: String, look: String, pub at: String, #[serde(rename = "where")] pub place: String, pub needs: Vec<String>,
    pub talk: Vec<Said>, pub steps: Vec<Step>, pub done: Option<Said>, /// the first time, and every time after
    pub pay: [u64; 2],
}
impl Mission { pub fn look(&self) -> u8 { look(&self.look) } }

#[derive(Deserialize, Clone, Debug)]
pub struct Step { pub text: String, /// share of the way, who, what
    #[serde(default)] pub lines: Vec<(f64, String, String)>, #[serde(flatten)] pub what: What }

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum What {
    /// Get in, perhaps with the giver as a passenger
    Seat { #[serde(default)] rider: bool, time: Option<f32> },
    /// Drive somewhere. `time`: as a multiple of the planned drive
    Go { to: String, time: Option<f64>, meet: Option<String>, thanks: Option<Said>, #[serde(default)] drop: bool, cargo: Option<String>, #[serde(default)] giver: bool },
    Race { via: Vec<String>, to: String, rival: Rival },
    Chase { #[serde(flatten)] who: Rival, places: Vec<String>, #[serde(default = "tower")] flee: String },
    Search { button: String },
    Tail { #[serde(flatten)] who: Rival, via: Vec<String>, to: String },
    Photo { look: String, button: String },
}
fn tower() -> String { "minora".into() }

/// Somebody who drives a car of their own
#[derive(Deserialize, Clone, Debug)]
pub struct Rival { pub car: String, pub name: String, look: String, color: String }
impl Rival {
    pub fn look(&self) -> u8 { look(&self.look) }
    /// The nearest of the paints that the game has
    pub fn colour(&self) -> u8 {
        let c = u32::from_str_radix(self.color.trim_start_matches('#'), 16).unwrap_or(0);
        let far = |a: u32| [16, 8, 0].iter().map(|s| ((a >> s & 255) as i32 - (c >> s & 255) as i32).pow(2)).sum::<i32>();
        (0..COLOURS.len()).min_by_key(|i| far(COLOURS[*i].1)).unwrap_or(0) as u8
    }
}
pub fn look(id: &str) -> u8 { WHO.iter().position(|w| w.id == id).unwrap_or(1) as u8 }

pub struct Story { pub places: HashMap<String, [f64; 2]>, pub missions: Vec<Arc<Mission>> }

/// Lays `over` upon `base`: objects by name, lists by position; null leaves things as they are
fn lay(base: &mut Value, over: &Value) {
    match (base, over) {
        (_, Value::Null) => {}
        (Value::Object(b), Value::Object(o)) => for (k, v) in o { lay(b.entry(k.clone()).or_insert(Value::Null), v); },
        (Value::Array(b), Value::Array(o)) if o.iter().any(Value::is_null) || o.iter().any(|v| v.is_object() || v.is_array()) => for (i, v) in o.iter().enumerate() { if i < b.len() { lay(&mut b[i], v); } else { b.push(v.clone()); } },
        (b, o) => *b = o.clone(),
    }
}

impl Story {
    /// `low` and `high`: the city that is in the game
    pub fn new(low: [f64; 2], high: [f64; 2]) -> Story {
        let read = |t: &str| -> Value { serde_json::from_str(&t.replace(['ʻ', 'ʼ'], "‘")).expect("the missions") }; // the font has no letter turned comma
        let (mut story, own) = (read(include_str!("story.json")), read(include_str!("centre.json")));
        let mut places = story["places"].take();
        lay(&mut places, &own["places"]);
        let places: HashMap<String, [f64; 2]> = serde_json::from_value(places).expect("places");
        let outside = |v: &Value| v.as_str().and_then(|n| places.get(n)).is_some_and(|p| (0..2).any(|k| p[k] < low[k] + 60.0 || p[k] > high[k] - 60.0));
        let missions = story["missions"].as_array_mut().expect("missions").iter_mut().map(|m| {
            let id = m["id"].as_str().unwrap_or("").to_string();
            lay(m, &own["looks"][&id]);
            if outside(&m["at"]) || m["steps"].as_array().is_some_and(|s| s.iter().any(|s| outside(&s["to"]))) { lay(m, &own["centre"][&id]); }
            Arc::new(serde_json::from_value(m.take()).unwrap_or_else(|e| panic!("mission {id}: {e}")))
        }).collect();
        Story { places, missions }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missions_fit_the_city() {
        for r in [2960.0, 5960.0, 7460.0] {
            let s = Story::new([-r; 2], [r; 2]);
            assert_eq!(s.missions.len(), 7);
            let inside = |n: &str| { let p = s.places.get(n).unwrap_or_else(|| panic!("no place {n}")); assert!(p.iter().all(|v| v.abs() < r), "{n} is outside {r}"); };
            for m in &s.missions {
                inside(&m.at);
                assert!(m.needs.iter().all(|n| s.missions.iter().any(|m| m.id == *n)) && m.talk.len() > 3 && m.pay[0] > m.pay[1]);
                assert!(WHO[m.look() as usize].id == m.look, "{}", m.look);
                for step in &m.steps { match &step.what {
                    What::Go { to, .. } => inside(to),
                    What::Race { via, to, .. } | What::Tail { via, to, .. } => { inside(to); via.iter().for_each(|n| inside(n)); }
                    What::Chase { places, flee, .. } => { places.iter().filter(|_| r < 3000.0).for_each(|n| inside(n)); inside(flee); }
                    _ => {}
                } }
            }
            println!("{r}: {:?}", s.missions.iter().map(|m| (&m.id[..], &m.place[..])).collect::<Vec<_>>());
        }
    }
}
