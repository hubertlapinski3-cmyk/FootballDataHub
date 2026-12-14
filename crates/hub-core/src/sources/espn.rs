//! ESPN's public soccer JSON (`site.api.espn.com`): upcoming fixtures from `scoreboard` and the notes and point
//! adjustments of `standings`. Requested only when the person pulls matches, never in the background.
//! Shapes follow the football-docs ESPN pages: events are matched by `homeAway`, state `pre` is not yet played,
//! kick-off times are UTC, statistics are read by name.

use crate::entities::entities;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// (ESPN league code, competition slug as `League::slug`, name). The Eredivisie is not one of the app's competitions: its
/// fixtures are listed, but no club of it has rows to compare.
pub const LEAGUES: [(&str, &str, &str); 11] = [
    ("eng.1", "premier-league", "Premier League"),
    ("esp.1", "la-liga", "La Liga"),
    ("ger.1", "bundesliga", "Bundesliga"),
    ("ita.1", "serie-a", "Serie A"),
    ("fra.1", "ligue-1", "Ligue 1"),
    ("ned.1", "eredivisie", "Eredivisie"),
    ("bel.1", "pro-league", "Pro League"),
    ("pol.1", "ekstraklasa", "Ekstraklasa"),
    ("uefa.champions", "champions-league", "Champions League"),
    ("uefa.europa", "europa-league", "Europa League"),
    ("uefa.europa.conf", "conference-league", "Conference League"),
];

/// Pages the fixtures list looks ahead.
pub const LOOKAHEAD_DAYS: i64 = 21;

pub fn scoreboard_url(code: &str, from: chrono::NaiveDate) -> String {
    let to = from + chrono::Duration::days(LOOKAHEAD_DAYS);
    format!("https://site.api.espn.com/apis/site/v2/sports/soccer/{code}/scoreboard?dates={}-{}", from.format("%Y%m%d"), to.format("%Y%m%d"))
}

/// Note the `apis/v2` prefix: standings do not share the scoreboard's `apis/site/v2`.
pub fn standings_url(code: &str) -> String {
    format!("https://site.api.espn.com/apis/v2/sports/soccer/{code}/standings")
}

pub fn league_of(code: &str) -> Option<(&'static str, &'static str)> {
    LEAGUES.iter().find(|(c, _, _)| *c == code).map(|(_, s, n)| (*s, *n))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Fixture {
    pub id: String,
    /// competition slug
    pub league: String,
    pub competition: String,
    /// UTC, as ESPN sends it (`2026-12-05T15:00Z`)
    pub kickoff: String,
    pub home: String,
    pub away: String,
    /// ESPN team ids (strings: ESPN's own)
    pub home_id: String,
    pub away_id: String,
    /// canonical club keys through the entity map
    pub home_club: String,
    pub away_club: String,
}

/// A standings row that carries something official beyond the points: a note ("Champions League", "Relegation") or a
/// point adjustment.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct StandingNote {
    pub league: String,
    pub team: String,
    pub club: String,
    pub rank: Option<u32>,
    pub points: Option<f64>,
    /// points taken off (a positive number) when ESPN reports an adjustment
    pub deduction: Option<f64>,
    pub note: String,
}

fn s(v: &Value) -> String {
    v.as_str().map(|x| x.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())).unwrap_or_default()
}

/// Upcoming fixtures: events whose state is `pre`.
pub fn parse_scoreboard(v: &Value, code: &str) -> Vec<Fixture> {
    let Some((slug, name)) = league_of(code) else { return vec![] };
    let country = crate::crests::country_of_slug(slug);
    let ent = entities();
    let mut out = vec![];
    for e in v["events"].as_array().cloned().unwrap_or_default() {
        if e["status"]["type"]["state"].as_str() != Some("pre") {
            continue;
        }
        let kickoff = s(&e["date"]);
        if !crate::catalog::on_or_after_floor(kickoff.get(..10).unwrap_or("")) {
            continue;
        }
        let comp = &e["competitions"][0];
        let side = |ha: &str| comp["competitors"].as_array().and_then(|a| a.iter().find(|c| c["homeAway"].as_str() == Some(ha))).cloned();
        let (Some(h), Some(a)) = (side("home"), side("away")) else { continue };
        let (hn, an) = (s(&h["team"]["displayName"]), s(&a["team"]["displayName"]));
        if hn.is_empty() || an.is_empty() {
            continue;
        }
        out.push(Fixture { id: s(&e["id"]), league: slug.into(), competition: name.into(), kickoff, home_id: s(&h["team"]["id"]), away_id: s(&a["team"]["id"]), home_club: ent.club_key(&hn, country), away_club: ent.club_key(&an, country), home: hn, away: an });
    }
    out.sort_by(|x, y| x.kickoff.cmp(&y.kickoff).then(x.id.cmp(&y.id)));
    out
}

fn stat(stats: &[Value], names: &[&str]) -> Option<f64> {
    stats.iter().find(|x| names.iter().any(|n| x["name"].as_str().map(|k| k.eq_ignore_ascii_case(n)).unwrap_or(false))).and_then(|x| x["value"].as_f64())
}

/// Standings rows with a note or a point adjustment, each group kept apart. Statistics are read by name, never by position.
pub fn parse_standings(v: &Value, code: &str) -> Vec<StandingNote> {
    let Some((slug, _)) = league_of(code) else { return vec![] };
    let country = crate::crests::country_of_slug(slug);
    let ent = entities();
    let mut out = vec![];
    for g in v["children"].as_array().cloned().unwrap_or_default() {
        for e in g["standings"]["entries"].as_array().cloned().unwrap_or_default() {
            let stats = e["stats"].as_array().cloned().unwrap_or_default();
            let deduction = stat(&stats, &["pointDeductions", "deductions", "pointsDeducted"]).filter(|d| *d != 0.0).map(f64::abs);
            let note = s(&e["note"]["description"]);
            if deduction.is_none() && note.is_empty() {
                continue;
            }
            let team = s(&e["team"]["displayName"]);
            out.push(StandingNote { league: slug.into(), club: ent.club_key(&team, country), team, rank: stat(&stats, &["rank"]).map(|r| r as u32).or_else(|| e["note"]["rank"].as_u64().map(|r| r as u32)), points: stat(&stats, &["points"]), deduction, note });
        }
    }
    out
}
