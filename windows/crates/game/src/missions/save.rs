//! Money and finished missions, kept in the player's own folder (`missiyalar.json`) in the shape that the site uses.

use crate::tuning::keep::Keep;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Done { pub times: u32, /// seconds
    pub best: Option<f32>, pub paid: u64, /// seconds since 1970
    pub at: u64 }

#[derive(Resource, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Save { v: u32, pub money: u64, pub done: BTreeMap<String, Done>, pub failed: BTreeMap<String, u32>, /// the player's cars
    #[serde(deserialize_with = "garage")] pub garage: Keep, /// letters, incomes and photos of the telephone
    #[serde(deserialize_with = "phone")] pub phone: crate::phone::Kept, /// what newer versions keep here
    #[serde(flatten)] rest: serde_json::Map<String, serde_json::Value>, #[serde(skip)] file: Option<PathBuf> }
impl Default for Save { fn default() -> Self { Save { v: 1, money: 0, done: default(), failed: default(), garage: default(), phone: default(), rest: default(), file: None } } }

/// Trouble in the garage must not cost the player their money
fn garage<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Keep, D::Error> { serde_json::Value::deserialize(d).map(Keep::from_json) }
fn phone<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::phone::Kept, D::Error> { serde_json::Value::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default()) }

impl Save {
    pub fn read(folder: Option<PathBuf>) -> Save {
        let file = folder.map(|d| d.join("missiyalar.json"));
        let mut s = file.as_deref().and_then(|f| std::fs::read(f).ok().map(|b| (f, b))).and_then(|(f, b)| match serde_json::from_slice::<Save>(&b) {
            Ok(s) => Some(s),
            Err(e) => { warn!("the saved missions cannot be read, they are put aside: {e}"); let _ = std::fs::rename(f, f.with_extension("eski.json")); None }
        }).unwrap_or_default();
        s.file = file;
        s
    }
    /// Written beside the old file first, so that a power cut never leaves half of it. A full disk must not stop the game.
    pub fn write(&self) {
        let Some(f) = &self.file else { return };
        let new = f.with_extension("yangi");
        let put = |new: &Path| -> std::io::Result<()> { std::fs::write(new, serde_json::to_vec_pretty(self)?)?; std::fs::rename(new, f) };
        if let Err(e) = put(&new) { warn!("missions were not saved: {e}"); }
    }
    pub fn earn(&mut self, id: &str, pay: u64, best: Option<f32>) {
        self.money = self.money.saturating_add(pay);
        let d = self.done.entry(id.into()).or_default();
        d.times += 1;
        d.paid += pay;
        d.best = match (d.best, best) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) };
        d.at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
        self.write();
    }
    /// Takes money away if there is enough
    #[allow(dead_code)] // for the garage and the police
    pub fn spend(&mut self, n: u64) -> bool { if self.money < n { return false; } self.money -= n; self.write(); true }
}

/// 1 250 000 so‘m
pub fn som(n: u64) -> String {
    let t = n.to_string();
    let mut o = String::new();
    for (i, c) in t.chars().enumerate() { if i > 0 && (t.len() - i).is_multiple_of(3) { o.push(' '); } o.push(c); }
    o + " so‘m"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_kept() {
        assert_eq!((som(0), som(900), som(1250000)), ("0 so‘m".into(), "900 so‘m".into(), "1 250 000 so‘m".into()));
        let dir = std::env::temp_dir().join(format!("missions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Save::read(Some(dir.clone()));
        s.rest.insert("later".into(), serde_json::json!({ "a": [1] }));
        s.earn("issiq-non", 200000, Some(140.0));
        s.earn("issiq-non", 100000, Some(120.0));
        assert!(!s.spend(300001) && s.spend(50000));
        let t = Save::read(Some(dir.clone()));
        assert_eq!(t, s);
        assert_eq!((t.money, t.done["issiq-non"].times, t.done["issiq-non"].best), (250000, 2, Some(120.0)));
        std::fs::write(dir.join("missiyalar.json"), "{\"money\": 5, ").unwrap(); // broken file: begins again, the old one stays
        assert_eq!(Save::read(Some(dir.clone())).money, 0);
        assert!(dir.join("missiyalar.eski.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
