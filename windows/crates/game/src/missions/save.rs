//! Money and finished missions, kept in the player's own folder (`missiyalar.json`) in the shape that the site uses.

use crate::tuning::keep::Keep;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

/// The copy of the last good file
const SPARE: &str = "zaxira.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Done { pub times: u32, /// seconds
    pub best: Option<f32>, pub paid: u64, /// seconds since 1970
    pub at: u64 }

#[derive(Resource, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Save { v: u32, pub money: u64, pub done: BTreeMap<String, Done>, pub failed: BTreeMap<String, u32>, /// the player's cars
    #[serde(deserialize_with = "garage")] pub garage: Keep, /// letters, incomes and photos of the telephone
    #[serde(deserialize_with = "phone")] pub phone: crate::phone::Kept, /// clothes, homes and businesses
    #[serde(deserialize_with = "shops")] pub shops: crate::places::keep::Kept, /// what has been found, done and counted
    #[serde(deserialize_with = "feats")] pub feats: crate::feats::Kept, /// best results of the ball games, and the stakes of today
    #[serde(deserialize_with = "balls")] pub balls: crate::balls::Kept, /// until when the bank is shut
    #[serde(deserialize_with = "bank")] pub bank: crate::bank::Kept, /// what newer versions keep here
    #[serde(flatten)] rest: serde_json::Map<String, serde_json::Value>, #[serde(skip)] file: Option<PathBuf>, /// what the player must know about it
    #[serde(skip)] pub note: Option<&'static str> }
impl Default for Save { fn default() -> Self { Save { v: 1, money: 0, done: default(), failed: default(), garage: default(), phone: default(), shops: default(), feats: default(), balls: default(), bank: default(), rest: default(), file: None, note: None } } }

/// Trouble in the garage must not cost the player their money
fn garage<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Keep, D::Error> { serde_json::Value::deserialize(d).map(Keep::from_json) }
fn phone<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::phone::Kept, D::Error> { serde_json::Value::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default()) }
fn shops<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::places::keep::Kept, D::Error> { serde_json::Value::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default()) }
fn feats<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::feats::Kept, D::Error> { serde_json::Value::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default()) }
fn balls<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::balls::Kept, D::Error> { serde_json::Value::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default()) }
fn bank<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::bank::Kept, D::Error> { serde_json::Value::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default()) }

impl Save {
    pub fn read(folder: Option<PathBuf>) -> Save {
        let file = folder.map(|d| d.join("missiyalar.json"));
        let Some(f) = file.as_deref() else { return Save::default() };
        let spare = || std::fs::read(f.with_extension(SPARE)).ok().and_then(|b| serde_json::from_slice::<Save>(&b).ok());
        // another program may hold it for a moment
        let mut got = std::fs::read(f);
        for _ in 0..10 { if got.as_ref().is_err_and(|e| e.kind() != ErrorKind::NotFound) { std::thread::sleep(std::time::Duration::from_millis(50)); got = std::fs::read(f); } }
        match got.map(|b| serde_json::from_slice::<Save>(&b)) {
            Ok(Ok(s)) => Save { file, ..s },
            Ok(Err(e)) => {
                warn!("the saved missions cannot be read, they are put aside: {e}");
                let _ = std::fs::rename(f, f.with_extension("eski.json"));
                let Some(s) = spare() else { return Save { file, note: Some("Saqlangan o‘yin buzilgan ekan, boshidan boshlandi"), ..default() } };
                let mut s = Save { file, note: Some("Saqlangan o‘yin buzilgan ekan, zaxira nusxasi tiklandi"), ..s };
                s.write();
                s
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Save { file, ..default() },
            // what is there may be good, so it is not written over
            Err(e) => { warn!("the saved missions cannot be opened: {e}"); Save { file: None, note: Some("Saqlangan o‘yinni ochib bo‘lmadi. Bu safar yutuqlar saqlanmaydi"), ..spare().unwrap_or_default() } }
        }
    }
    /// Written beside the old file first, so that a power cut never leaves half of it, and copied once more. A full disk must not stop the game.
    pub fn write(&mut self) {
        let Some(f) = &self.file else { return };
        let new = f.with_extension("yangi");
        let put = || -> std::io::Result<()> {
            let mut o = std::fs::File::create(&new)?;
            o.write_all(&serde_json::to_vec_pretty(self)?)?;
            o.sync_all()?;
            drop(o);
            std::fs::rename(&new, f)
        };
        match put() {
            Ok(()) => { let _ = std::fs::copy(f, f.with_extension(SPARE)); }
            Err(e) => { warn!("missions were not saved: {e}"); self.note = Some("O‘yin saqlanmadi. Diskda joy borligini tekshiring"); }
        }
    }
    /// For trying the game out: so much money, and from now on nothing is written
    pub fn trial(&mut self, money: u64) { self.file = None; self.money = self.money.max(money); }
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
        std::fs::write(dir.join("missiyalar.json"), "{\"money\": 5, ").unwrap(); // broken file: the copy comes back, the old one stays
        let t = Save::read(Some(dir.clone()));
        assert!(t.money == 250000 && t.note.is_some());
        assert_eq!(Save::read(Some(dir.clone())), Save { note: None, ..t });
        assert!(dir.join("missiyalar.eski.json").exists());
        for f in ["missiyalar.json", "missiyalar.zaxira.json"] { std::fs::write(dir.join(f), "{").unwrap(); } // both broken: begins again
        assert_eq!(Save::read(Some(dir.clone())).money, 0);
        // it cannot be written: the player is told
        let _ = std::fs::remove_file(dir.join("missiyalar.json"));
        std::fs::create_dir_all(dir.join("missiyalar.json/x")).unwrap();
        let mut s = Save { file: Some(dir.join("missiyalar.json")), ..default() };
        s.earn("issiq-non", 5, None);
        assert!(s.note.is_some() && s.money == 5);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
