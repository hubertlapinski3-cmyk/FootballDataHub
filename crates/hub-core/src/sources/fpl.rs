//! Fantasy Premier League API (`fantasy.premierleague.com`): official fixture difficulty (1 to 5) and player availability.
//! Teams are matched through their Opta numeric `code` (the entity map), players through their `code`, an Opta id too.
//! Only sporting fields are read: prices, ownership and transfers are not.

use crate::entities::entities;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BOOTSTRAP_URL: &str = "https://fantasy.premierleague.com/api/bootstrap-static/";
pub const FIXTURES_URL: &str = "https://fantasy.premierleague.com/api/fixtures/?future=1";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FplFixture {
    pub gameweek: Option<u32>,
    pub kickoff: String,
    pub home: String,
    pub away: String,
    pub home_club: String,
    pub away_club: String,
    /// Fixture Difficulty Rating of the home and of the away side, 1 (easiest) to 5
    pub home_fdr: u8,
    pub away_fdr: u8,
}

/// Availability: `i` injured, `s` suspended, `d` doubtful, `u` unavailable, `n` not in the squad list.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FplPlayer {
    pub name: String,
    pub web_name: String,
    pub team: String,
    pub club: String,
    pub status: String,
    /// chance of playing next round, percent, when FPL gives one
    pub chance: Option<u8>,
    pub news: String,
    /// WhoScored player id through the entity map (the id of the scouting index), when known
    pub whoscored: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FplData {
    pub fixtures: Vec<FplFixture>,
    /// players who are not simply available
    pub players: Vec<FplPlayer>,
}

fn st(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// Team id -> (name, club key) and the players who are not available.
pub fn parse_bootstrap(v: &Value) -> (std::collections::HashMap<u64, (String, String)>, Vec<FplPlayer>) {
    let ent = entities();
    let teams: std::collections::HashMap<u64, (String, String)> = v["teams"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|t| {
            let (id, name) = (t["id"].as_u64()?, st(&t["name"]));
            // the team `code` is the Opta numeric id; the name is the fallback
            let club = t["code"].as_u64().and_then(|c| ent.club_by_opta_num(c as u32)).map(|c| c.reep_id.clone()).unwrap_or_else(|| ent.club_key(&name, Some("England")));
            Some((id, (name, club)))
        })
        .collect();
    let mut players = vec![];
    for e in v["elements"].as_array().cloned().unwrap_or_default() {
        let status = st(&e["status"]);
        if status.is_empty() || status == "a" {
            continue;
        }
        let team = e["team"].as_u64().and_then(|t| teams.get(&t)).cloned().unwrap_or_default();
        let whoscored = e["code"].as_u64().and_then(|c| ent.player_by_opta_num(c)).and_then(|p| p.whoscored.first().copied());
        players.push(FplPlayer { name: format!("{} {}", st(&e["first_name"]), st(&e["second_name"])).trim().to_string(), web_name: st(&e["web_name"]), team: team.0, club: team.1, status, chance: e["chance_of_playing_next_round"].as_u64().map(|c| c.min(100) as u8), news: st(&e["news"]), whoscored });
    }
    players.sort_by(|a, b| a.team.cmp(&b.team).then(a.web_name.cmp(&b.web_name)));
    (teams, players)
}

/// Unplayed fixtures with both difficulty ratings.
pub fn parse_fixtures(v: &Value, teams: &std::collections::HashMap<u64, (String, String)>) -> Vec<FplFixture> {
    let mut out = vec![];
    for f in v.as_array().cloned().unwrap_or_default() {
        if f["finished"].as_bool().unwrap_or(false) || f["team_h_score"].as_u64().is_some() {
            continue;
        }
        let (Some(h), Some(a)) = (f["team_h"].as_u64().and_then(|t| teams.get(&t)), f["team_a"].as_u64().and_then(|t| teams.get(&t))) else { continue };
        let (Some(hd), Some(ad)) = (f["team_h_difficulty"].as_u64(), f["team_a_difficulty"].as_u64()) else { continue };
        let kickoff = st(&f["kickoff_time"]);
        if kickoff.is_empty() || !crate::catalog::on_or_after_floor(kickoff.get(..10).unwrap_or("")) {
            continue;
        }
        out.push(FplFixture { gameweek: f["event"].as_u64().map(|e| e as u32), kickoff, home: h.0.clone(), away: a.0.clone(), home_club: h.1.clone(), away_club: a.1.clone(), home_fdr: hd.clamp(1, 5) as u8, away_fdr: ad.clamp(1, 5) as u8 });
    }
    out.sort_by(|x, y| x.kickoff.cmp(&y.kickoff));
    out
}

/// Short label of an availability status.
pub fn status_label(status: &str, chance: Option<u8>) -> String {
    match status {
        "i" => "Injured".into(),
        "s" => "Suspended".into(),
        "d" => chance.map(|c| format!("Doubtful {c}%")).unwrap_or_else(|| "Doubtful".into()),
        "u" => "Unavailable".into(),
        "n" => "Not in squad".into(),
        _ => String::new(),
    }
}
