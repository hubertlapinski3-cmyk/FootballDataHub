//! Characters made in the character designer: `<data>/characters.json`, read by the app, the recap videos and the
//! action creator.
//!
//! `look` is the `Look` of `video/src/recap/types.ts`, unchanged, so it can be copied into `players[].look` of any video
//! input. A character may carry a real player (`player`): that player then wears the look in every recap.

use crate::recap::same_player;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// What the designer offers, shared with the video engine that draws it.
pub const STYLES: &str = include_str!("../../../video/src/stage/styles.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Wearer {
    /// id as the match data has it (WhoScored, or StatsBomb for matches from there), without the `p` of a video input
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Character {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub look: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<Wearer>,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    characters: Vec<Character>,
}

pub fn path(root: &Path) -> PathBuf {
    root.join("characters.json")
}

/// Every saved character. A file that cannot be read is set aside as `characters.broken.json`, so saving never writes
/// over it.
pub fn load(root: &Path) -> Vec<Character> {
    let p = path(root);
    let Ok(text) = std::fs::read_to_string(&p) else { return vec![] };
    match serde_json::from_str::<File>(&text) {
        Ok(f) => f.characters,
        Err(_) => {
            let _ = std::fs::rename(&p, root.join("characters.broken.json"));
            vec![]
        }
    }
}

/// Writes all characters: to a second file first, so a crash half way leaves the old one.
pub fn save(root: &Path, characters: &[Character]) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&File { version: 1, characters: characters.to_vec() })?;
    std::fs::create_dir_all(root)?;
    let tmp = root.join("characters.json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path(root))
}

/// An id no character has yet.
pub fn new_id(characters: &[Character]) -> String {
    let n = characters.iter().filter_map(|c| c.id.strip_prefix('c')?.parse::<u32>().ok()).max().unwrap_or(0);
    format!("c{}", n + 1)
}

/// Dresses the real players of a video input in the looks designed for them. The id and the surname must both agree,
/// because ids of two providers can collide. A look without a skin tone keeps the one from the player's portrait.
/// Returns how many players changed.
pub fn apply(v: &mut Value, characters: &[Character]) -> usize {
    let Some(players) = v["input"]["players"].as_array_mut() else { return 0 };
    let mut n = 0;
    for p in players {
        let (id, name) = (p["id"].as_str().unwrap_or("").trim_start_matches('p').to_string(), p["name"].as_str().unwrap_or("").to_string());
        let Some(c) = characters.iter().find(|c| c.player.as_ref().is_some_and(|w| w.id == id && (same_player(&name, &w.name) || same_player(&w.name, &name)))) else { continue };
        let mut look = c.look.clone();
        if let (false, Some(skin)) = (look.contains_key("skin"), p["look"].get("skin")) {
            look.insert("skin".into(), skin.clone());
        }
        p["look"] = Value::Object(look);
        n += 1;
    }
    n
}

/// What a real player looks like in the videos before anything is designed for him: the hand-written look, his portrait,
/// or a haircut from his id.
pub fn look_of(id: &str, name: &str, portraits: &Path) -> Map<String, Value> {
    let look = crate::recap::look(id.parse().unwrap_or(0));
    let mut v = serde_json::json!({ "input": { "players": [{ "id": format!("p{id}"), "name": name, "look": look }] } });
    crate::recap::add_looks(&mut v);
    crate::recap::add_portraits(&mut v, portraits);
    tidy(v["input"]["players"][0]["look"].as_object().cloned().unwrap_or_default())
}

/// A look with its beard said in one way: `beardStyle` instead of the older `facial` and `beard`, as the figure reads them.
pub fn tidy(mut look: Map<String, Value>) -> Map<String, Value> {
    let (facial, beard) = (look.remove("facial"), look.remove("beard"));
    if !look.contains_key("beardStyle") {
        let facial = facial.as_ref().and_then(Value::as_str);
        let b = beard.as_ref().and_then(Value::as_f64).unwrap_or(if facial.is_some() { 1.0 } else { 0.0 });
        let style = if facial == Some("moustache") { "moustache" } else if b > 0.8 { "full" } else if b > 0.0 { "short" } else { "none" };
        look.insert("beardStyle".into(), style.into());
    }
    look
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn made(id: &str, player: Option<(&str, &str)>, look: Value) -> Character {
        Character { id: id.into(), name: "El Toro".into(), look: look.as_object().unwrap().clone(), player: player.map(|(i, n)| Wearer { id: i.into(), name: n.into() }) }
    }
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("characters_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn saved_characters_come_back_and_a_broken_file_is_kept() {
        let d = dir("roundtrip");
        assert!(load(&d).is_empty());
        let all = vec![made("c1", Some(("3042", "Merino")), json!({ "hair": "viking", "build": { "eyes": 1.5 } })), made("c7", None, json!({ "hair": "none" }))];
        save(&d, &all).unwrap();
        assert_eq!(load(&d), all);
        assert_eq!(new_id(&all), "c8");
        std::fs::write(path(&d), "{ not json").unwrap();
        assert!(load(&d).is_empty());
        assert_eq!(std::fs::read_to_string(d.join("characters.broken.json")).unwrap(), "{ not json");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_designed_look_goes_to_the_right_player_only() {
        let mut v = json!({ "input": { "players": [
            { "id": "p3042", "name": "Mikel Merino Zazón", "look": { "hair": "quiff", "beardStyle": "short", "skin": "#e0b090" } },
            { "id": "p9", "name": "Another", "look": { "hair": "short" } } ] } });
        // the same id with another name is somebody else
        assert_eq!(apply(&mut v, &[made("c1", Some(("3042", "Kane")), json!({ "hair": "bob" }))]), 0);
        assert_eq!(apply(&mut v, &[made("c1", None, json!({ "hair": "bob" })), made("c2", Some(("3042", "Merino")), json!({ "hair": "viking" }))]), 1);
        assert_eq!(v["input"]["players"][0]["look"], json!({ "hair": "viking", "skin": "#e0b090" }), "the portrait's skin tone stays when none was chosen");
        assert_eq!(v["input"]["players"][1]["look"]["hair"], "short");
    }

    #[test]
    fn a_real_player_starts_from_his_look_in_the_videos() {
        let l = look_of("3042", "Mikel Merino", Path::new("/nowhere"));
        assert_eq!((l["hair"].as_str(), l["beardStyle"].as_str()), (Some("quiff"), Some("short")));
        let l = tidy(json!({ "hair": "short", "facial": "moustache" }).as_object().unwrap().clone());
        assert_eq!((l["beardStyle"].as_str(), l.contains_key("facial")), (Some("moustache"), false));
    }

    #[test]
    fn fifty_haircuts_and_ten_beards() {
        let s: Value = serde_json::from_str(STYLES).unwrap();
        let ids = |k: &str| s[k].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let (hair, older) = (ids("hair"), ids("older"));
        assert_eq!((hair.len(), ids("beards").len()), (50, 10));
        let all: std::collections::HashSet<_> = hair.iter().chain(&older).collect();
        assert_eq!(all.len(), hair.len() + older.len(), "a haircut is listed twice");
        // every cut a known player or a made-up look uses can be shown in the designer
        let looks: Value = serde_json::from_str(include_str!("looks.json")).unwrap();
        for p in looks["players"].as_object().unwrap().values() {
            let h = p["look"]["hair"].as_str().unwrap().to_string();
            assert!(h == "none" || all.contains(&h), "{h}");
        }
        for i in 0..200 {
            let h = crate::recap::look(i * 7919)["hair"].as_str().unwrap().to_string();
            assert!(h == "none" || all.contains(&h), "{h}");
        }
    }
}
