//! Multi-league catalog and scouting index.
//!
//! A nightly job (`matchhub ingest`) turns every completed match of the Top 5 covered leagues into a
//! compact match packet (the parsed `Match`, gzip JSON) and a small file of per-player match rows. From
//! those it publishes two light files the app downloads over plain HTTPS:
//!
//! * `catalog.json`: leagues, teams, scores, dates and the relative URL of every packet;
//! * `scout_index.json`: season-to-date per-90 figures and role percentiles for every player.
//!
//! The app never scrapes and never bundles raw matches: it reads the catalog, downloads one packet when
//! a match is opened and builds the boards from it locally.

use crate::derive::metrics::{Analysis, PlayerStats, ACTION_FAMILIES};
use crate::model::{Match, Role, Side};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const CATALOG_VERSION: u32 = 1;

// ---------------------------------------------------------------- leagues

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum League {
    PremierLeague,
    LaLiga,
    Bundesliga,
    SerieA,
    Ligue1,
    ProLeague,
    Ekstraklasa,
    /// UEFA Champions League: a competition of its own, never part of the Top 5 domestic leagues or their
    /// season percentiles. In the app it surfaces only through the BVB tab (Dortmund's matches).
    ChampionsLeague,
    /// UEFA Europa League and Conference League: European competitions like the Champions League, each kept apart.
    EuropaLeague,
    ConferenceLeague,
}

impl League {
    /// The Top 5 domestic leagues: the app-facing league scope ("All 5").
    pub const TOP5: [League; 5] = [League::PremierLeague, League::LaLiga, League::Bundesliga, League::SerieA, League::Ligue1];
    /// Alias of TOP5: every league the app offers in pills, filters and tables.
    pub const ALL: [League; 5] = League::TOP5;
    /// Every competition the code knows how to parse, including dormant ones (Belgian Pro League,
    /// Ekstraklasa, Europa/Conference League): kept so cached catalogs and history files still read,
    /// but never offered in the app. The Champions League is ingested for the BVB tab.
    pub const COMPETITIONS: [League; 10] = [League::PremierLeague, League::LaLiga, League::Bundesliga, League::SerieA, League::Ligue1, League::ProLeague, League::Ekstraklasa, League::ChampionsLeague, League::EuropaLeague, League::ConferenceLeague];
    /// The three UEFA club competitions (only the Champions League is used, via the BVB tab).
    pub const EUROPEAN: [League; 3] = [League::ChampionsLeague, League::EuropaLeague, League::ConferenceLeague];
    /// True for leagues the app offers (the Top 5).
    pub fn in_app(self) -> bool {
        League::TOP5.contains(&self)
    }
    pub fn domestic(self) -> bool {
        !matches!(self, League::ChampionsLeague | League::EuropaLeague | League::ConferenceLeague)
    }
    pub fn slug(self) -> &'static str {
        match self {
            League::PremierLeague => "premier-league",
            League::LaLiga => "la-liga",
            League::Bundesliga => "bundesliga",
            League::SerieA => "serie-a",
            League::Ligue1 => "ligue-1",
            League::ProLeague => "pro-league",
            League::Ekstraklasa => "ekstraklasa",
            League::ChampionsLeague => "champions-league",
            League::EuropaLeague => "europa-league",
            League::ConferenceLeague => "conference-league",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            League::PremierLeague => "Premier League",
            League::LaLiga => "La Liga",
            League::Bundesliga => "Bundesliga",
            League::SerieA => "Serie A",
            League::Ligue1 => "Ligue 1",
            League::ProLeague => "Belgian Pro League",
            League::Ekstraklasa => "Ekstraklasa",
            League::ChampionsLeague => "Champions League",
            League::EuropaLeague => "Europa League",
            League::ConferenceLeague => "Conference League",
        }
    }
    /// Short label for filter pills.
    pub fn pill(self) -> &'static str {
        match self {
            League::ProLeague => "Pro League",
            l => l.name(),
        }
    }
    pub fn top5(self) -> bool {
        self.domestic() && !matches!(self, League::ProLeague | League::Ekstraklasa)
    }
    pub fn from_slug(s: &str) -> Option<League> {
        League::COMPETITIONS.iter().copied().find(|l| l.slug() == s)
    }
    /// Reads a competition name as the sources write it ("Premier League", "LaLiga", "Jupiler Pro League", ...).
    pub fn from_competition(name: &str) -> Option<League> {
        let n: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        let other_confed = n.contains("afc") || n.contains("caf") || n.contains("concacaf") || n.contains("women") || n.contains("conmebol");
        if n.contains("conferenceleague") && !other_confed {
            Some(League::ConferenceLeague)
        } else if n.contains("europaleague") && !other_confed {
            Some(League::EuropaLeague)
        } else if n.contains("championsleague") && !other_confed {
            Some(League::ChampionsLeague)
        } else if n.contains("premierleague") && !n.contains("belgian") && !n.contains("jupiler") && !n.contains("russia") && !n.contains("ukrain") {
            Some(League::PremierLeague)
        } else if n.contains("laliga") && !n.contains("laliga2") {
            Some(League::LaLiga)
        } else if n.contains("bundesliga") && !n.contains("austria") && !n.contains("2bundesliga") {
            Some(League::Bundesliga)
        } else if n.contains("seriea") {
            Some(League::SerieA)
        } else if n.contains("ligue1") {
            Some(League::Ligue1)
        } else if n.contains("jupiler") || n.contains("belgianprolague") || n.contains("belgianprofessional") || n.contains("proleague") || n.contains("belgium") {
            Some(League::ProLeague)
        } else if n.contains("ekstraklasa") {
            Some(League::Ekstraklasa)
        } else {
            None
        }
    }
}

/// Filter used by the app: one competition, or the Top 5 domestic leagues (never a UEFA competition,
/// never a dormant league). `All` and `Top5` are the same scope now; both names stay for callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeagueFilter {
    All,
    Top5,
    One(League),
}

impl LeagueFilter {
    pub fn matches(self, slug: &str) -> bool {
        match (self, League::from_slug(slug)) {
            (LeagueFilter::All, Some(l)) => l.top5(),
            (LeagueFilter::Top5, Some(l)) => l.top5(),
            (LeagueFilter::One(o), Some(l)) => o == l,
            _ => false,
        }
    }
}

// ---------------------------------------------------------------- scouting roles

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ScoutRole {
    GK,
    CB,
    FB,
    CM,
    AM,
    W,
    FW,
}

impl ScoutRole {
    pub const ALL: [ScoutRole; 7] = [ScoutRole::FW, ScoutRole::W, ScoutRole::AM, ScoutRole::CM, ScoutRole::FB, ScoutRole::CB, ScoutRole::GK];
    pub fn label(self) -> &'static str {
        match self {
            ScoutRole::GK => "GK",
            ScoutRole::CB => "CB",
            ScoutRole::FB => "FB",
            ScoutRole::CM => "CM",
            ScoutRole::AM => "AM",
            ScoutRole::W => "W",
            ScoutRole::FW => "FW",
        }
    }
    pub fn broad(self) -> Role {
        match self {
            ScoutRole::GK => Role::Goalkeeper,
            ScoutRole::CB | ScoutRole::FB => Role::Defender,
            ScoutRole::CM | ScoutRole::AM => Role::Midfielder,
            ScoutRole::W | ScoutRole::FW => Role::Forward,
        }
    }
    /// From a WhoScored / StatsBomb position code or name, falling back to the broad role.
    pub fn from_position(pos: &str, role: Role) -> ScoutRole {
        let p = pos.trim().to_uppercase();
        match p.as_str() {
            "GK" => return ScoutRole::GK,
            "DC" | "CB" | "RCB" | "LCB" => return ScoutRole::CB,
            "DL" | "DR" | "DML" | "DMR" | "LB" | "RB" | "LWB" | "RWB" | "WB" => return ScoutRole::FB,
            "DMC" | "MC" | "CM" | "DM" | "CDM" => return ScoutRole::CM,
            "AMC" | "CAM" | "SS" => return ScoutRole::AM,
            "AML" | "AMR" | "ML" | "MR" | "LW" | "RW" | "LM" | "RM" => return ScoutRole::W,
            "FW" | "FWL" | "FWR" | "ST" | "CF" => return ScoutRole::FW,
            _ => {}
        }
        if p.contains("GOALKEEPER") {
            ScoutRole::GK
        } else if p.contains("CENTRE BACK") || p.contains("CENTER BACK") {
            ScoutRole::CB
        } else if p.contains("BACK") {
            ScoutRole::FB
        } else if p.contains("ATTACKING MIDFIELD") {
            ScoutRole::AM
        } else if p.contains("WING") && !p.contains("BACK") {
            ScoutRole::W
        } else if p.contains("MIDFIELD") {
            ScoutRole::CM
        } else if p.contains("FORWARD") || p.contains("STRIKER") {
            ScoutRole::FW
        } else {
            match role {
                Role::Goalkeeper => ScoutRole::GK,
                Role::Defender => ScoutRole::CB,
                Role::Midfielder => ScoutRole::CM,
                Role::Forward => ScoutRole::FW,
            }
        }
    }
}

// ---------------------------------------------------------------- metrics

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    /// a count: season value is per 90 minutes
    Per90,
    /// a rate or level: season value is the minutes-weighted mean
    Mean,
}

/// Every figure the scouting index keeps, in a fixed order; rows store values aligned with this list.
/// The labels match the percentile-ring wedges of the player card.
pub const METRICS: &[(&str, MetricKind)] = &[
    ("Goals", MetricKind::Per90),
    ("Shots", MetricKind::Per90),
    ("xG", MetricKind::Per90),
    ("Inferred xA", MetricKind::Per90),
    ("xGChain", MetricKind::Per90),
    ("Box entries", MetricKind::Per90),
    ("Final-third receptions", MetricKind::Per90),
    ("Touches", MetricKind::Per90),
    ("Passes", MetricKind::Per90),
    ("Completion", MetricKind::Mean),
    ("Progressive pass share", MetricKind::Mean),
    ("Progressive actions", MetricKind::Per90),
    ("Progression metres", MetricKind::Per90),
    ("Line-breaking passes", MetricKind::Per90),
    ("xA per 100 passes", MetricKind::Mean),
    ("Positive xT", MetricKind::Per90),
    ("Take-ons won", MetricKind::Per90),
    ("Recoveries", MetricKind::Per90),
    ("Aerials won", MetricKind::Per90),
    ("PAdj defensive actions", MetricKind::Mean),
    ("Defensive height", MetricKind::Mean),
    ("Saves", MetricKind::Per90),
    ("Claims", MetricKind::Per90),
    ("Sweeps", MetricKind::Per90),
    ("VAEP", MetricKind::Per90),
    ("Defensive actions", MetricKind::Per90),
];

pub fn metric_index(label: &str) -> Option<usize> {
    METRICS.iter().position(|(l, _)| *l == label)
}

/// One player's figures for one match, aligned with `METRICS` (match totals and match rates).
pub fn metric_vector(p: &PlayerStats) -> Vec<f64> {
    let completion = if p.passes > 0 { p.passes_completed as f64 / p.passes as f64 } else { 0.0 };
    METRICS
        .iter()
        .map(|(l, _)| match *l {
            "Goals" => p.goals as f64,
            "Shots" => p.shots as f64,
            "xG" => p.xg,
            "Inferred xA" => p.inferred_xa,
            "xGChain" => p.xgchain,
            "Box entries" => p.box_entries as f64,
            "Final-third receptions" => p.ft_receptions as f64,
            "Touches" => p.touches as f64,
            "Passes" => p.passes as f64,
            "Completion" => completion,
            "Progressive pass share" => p.prog_pass_share,
            "Progressive actions" => (p.progressive_passes + p.progressive_carries) as f64,
            "Progression metres" => p.progression_m,
            "Line-breaking passes" => p.line_breaks as f64,
            "xA per 100 passes" => p.xa_per100,
            "Positive xT" => p.positive_xt,
            "Take-ons won" => p.take_ons.0 as f64,
            "Recoveries" => p.recoveries as f64,
            "Aerials won" => p.aerials.0 as f64,
            "PAdj defensive actions" => p.padj_def,
            "Defensive height" => p.def_height,
            "Saves" => p.saves as f64,
            "Claims" => p.claims as f64,
            "Sweeps" => p.sweeps as f64,
            "VAEP" => p.vaep_off + p.vaep_def,
            "Defensive actions" => p.def_actions as f64,
            _ => 0.0,
        })
        .collect()
}

/// Turns a single-match value into the unit the season index uses (per 90 for counts).
pub fn season_unit(idx: usize, value: f64, minutes: f64) -> f64 {
    match METRICS[idx].1 {
        MetricKind::Per90 if minutes > 0.0 => value * 90.0 / minutes,
        _ => value,
    }
}

// ---------------------------------------------------------------- published files

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CatalogMatch {
    pub id: String,
    pub date: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub home: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub away: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub home_short: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub away_short: String,
    pub score: [u32; 2],
    /// packet path relative to the catalog base, e.g. `matches/premier-league/1234567.json.gz`
    pub url: String,
    #[serde(default)]
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LeagueCatalog {
    pub slug: String,
    pub name: String,
    #[serde(deserialize_with = "crate::entities::de_names")]
    pub teams: Vec<String>,
    pub matches: Vec<CatalogMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Catalog {
    pub version: u32,
    pub season: String,
    pub generated_at: String,
    pub leagues: Vec<LeagueCatalog>,
}

impl Catalog {
    pub fn league(&self, slug: &str) -> Option<&LeagueCatalog> {
        self.leagues.iter().find(|l| l.slug == slug)
    }
    pub fn total_matches(&self) -> usize {
        self.leagues.iter().map(|l| l.matches.len()).sum()
    }
    /// Matches of the filter, newest first, optionally narrowed by a team search (case-insensitive substring).
    pub fn matches<'a>(&'a self, f: LeagueFilter, query: &str) -> Vec<(&'a LeagueCatalog, &'a CatalogMatch)> {
        let q = query.trim().to_lowercase();
        let mut v: Vec<(&LeagueCatalog, &CatalogMatch)> = self
            .leagues
            .iter()
            .filter(|l| f.matches(&l.slug))
            .flat_map(|l| l.matches.iter().map(move |m| (l, m)))
            .filter(|(_, m)| q.is_empty() || m.home.to_lowercase().contains(&q) || m.away.to_lowercase().contains(&q) || m.home_short.to_lowercase() == q || m.away_short.to_lowercase() == q)
            .collect();
        v.sort_by(|a, b| b.1.date.cmp(&a.1.date).then(a.1.id.cmp(&b.1.id)));
        v
    }
}

/// One player's season-to-date line in the scouting index.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScoutPlayerRow {
    pub id: u64,
    pub name: String,
    pub short: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub team: String,
    pub league: String,
    pub role: Option<ScoutRole>,
    pub matches: u32,
    pub minutes: f32,
    /// aligned with `METRICS`: per 90 for counts, minutes-weighted mean for rates
    pub m: Vec<f32>,
    /// minutes-weighted average position in the team's own attacking frame (metres)
    #[serde(default)]
    pub avg_x: f32,
    #[serde(default)]
    pub avg_y: f32,
    /// role percentile (0..100) of every metric among players of the same role with at least
    /// `ScoutIndex::pool_minutes` minutes, all leagues together; aligned with `METRICS`
    #[serde(default)]
    pub pct: Vec<u8>,
    /// aligned with `METRICS`: `m` pulled towards the role average by how little the player has played
    /// (`ScoutIndex::prior_minutes`). This is what `pct` ranks; `m` stays the plain season figure.
    #[serde(default)]
    pub est: Vec<f32>,
    /// aligned with `ACTION_FAMILIES`: [actions per 90, VAEP per 90]; empty while any of the player's
    /// match rows predates the split
    #[serde(default)]
    pub actions: Vec<[f32; 2]>,
    /// the player's matches, oldest first; only for players past the pool floor
    #[serde(default)]
    pub form: Vec<FormPoint>,
}

/// Metrics the form history keeps, in the order of `FormPoint::v`.
pub const FORM_METRICS: [&str; 4] = ["xG", "Inferred xA", "Progressive actions", "VAEP"];

/// One match in a player's form history (match totals, not per 90).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FormPoint {
    pub d: String,
    pub min: f32,
    pub v: [f32; 4],
}

impl ScoutPlayerRow {
    pub fn value(&self, label: &str) -> f64 {
        metric_index(label).and_then(|i| self.m.get(i)).copied().unwrap_or(0.0) as f64
    }
    pub fn percentile_of(&self, label: &str) -> f64 {
        metric_index(label).and_then(|i| self.pct.get(i)).copied().unwrap_or(50) as f64
    }
    /// Per-90 figures of `FORM_METRICS` over the last `n` matches; None until there are more than `n`.
    pub fn recent(&self, n: usize) -> Option<[f64; 4]> {
        if self.form.len() <= n {
            return None;
        }
        let last = &self.form[self.form.len() - n..];
        let min: f64 = last.iter().map(|p| p.min as f64).sum();
        (min > 0.0).then(|| std::array::from_fn(|i| last.iter().map(|p| p.v[i] as f64).sum::<f64>() * 90.0 / min))
    }
    pub fn xg90(&self) -> f64 {
        self.value("xG")
    }
    pub fn xa90(&self) -> f64 {
        self.value("Inferred xA")
    }
    pub fn prog90(&self) -> f64 {
        self.value("Progressive actions")
    }
    pub fn vaep90(&self) -> f64 {
        self.value("VAEP")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScoutIndex {
    pub version: u32,
    pub season: String,
    pub generated_at: String,
    /// minimum minutes a player needs to enter the percentile pools stored in `pct`
    pub pool_minutes: f32,
    pub metrics: Vec<String>,
    pub players: Vec<ScoutPlayerRow>,
    /// role -> per metric, the minutes at which a player's own figure and the role average weigh the
    /// same. Measured from the season's own match-to-match spread; 0 where it cannot be measured.
    #[serde(default)]
    pub prior_minutes: BTreeMap<ScoutRole, Vec<f32>>,
    /// the models scored on this season's own matches (`matchhub evaluate`)
    #[serde(default)]
    pub evaluation: Option<crate::ml::eval::Evaluation>,
}

impl ScoutIndex {
    pub fn find(&self, id: u64) -> Option<&ScoutPlayerRow> {
        self.players.iter().find(|p| p.id == id)
    }
    /// Players of a role over a league filter and minutes floor.
    pub fn pool(&self, role: Option<ScoutRole>, f: LeagueFilter, min_minutes: f32) -> Vec<&ScoutPlayerRow> {
        self.players.iter().filter(|p| role.map(|r| p.role == Some(r)).unwrap_or(true) && f.matches(&p.league) && p.minutes >= min_minutes).collect()
    }
    /// Percentile of `value` for a metric among a pool (the same rule the match player card uses).
    pub fn percentile(&self, label: &str, value: f64, pool: &[&ScoutPlayerRow]) -> f64 {
        let vals: Vec<f64> = pool.iter().map(|p| p.value(label)).collect();
        percentile(value, &vals)
    }
    /// Values of one metric over the role pool: what the match player card ranks a player against.
    pub fn role_values(&self, role: ScoutRole, label: &str, min_minutes: f32, fallback_to_broad: usize) -> Vec<f64> {
        let exact = self.pool(Some(role), LeagueFilter::All, min_minutes);
        if exact.len() >= fallback_to_broad {
            return exact.iter().map(|p| p.value(label)).collect();
        }
        let broad = role.broad();
        self.players.iter().filter(|p| p.minutes >= min_minutes && p.role.map(|r| r.broad()) == Some(broad)).map(|p| p.value(label)).collect()
    }
}

/// Three decimals keep the published index small without changing any ranking that matters.
fn round3(v: f64) -> f32 {
    ((v * 1000.0).round() / 1000.0) as f32
}

/// Share of the pool strictly below the value plus half the ties, 0..100.
pub fn percentile(v: f64, pool: &[f64]) -> f64 {
    if pool.is_empty() {
        return 50.0;
    }
    let below = pool.iter().filter(|x| **x < v).count() as f64;
    let eq = pool.iter().filter(|x| **x == v).count() as f64;
    ((below + 0.5 * eq) / pool.len() as f64 * 100.0).clamp(0.0, 100.0)
}

// ---------------------------------------------------------------- per-match rows and the index builder

/// One player in one match: what the nightly job keeps so the season index can be rebuilt without
/// re-analysing any match.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerMatchRow {
    pub match_id: String,
    pub league: String,
    pub date: String,
    pub player_id: u64,
    pub name: String,
    pub short: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub team: String,
    pub position: String,
    pub role: Option<ScoutRole>,
    pub minutes: f64,
    /// aligned with `METRICS`, match totals and rates
    pub m: Vec<f64>,
    /// aligned with `ACTION_FAMILIES`: [count, VAEP]; empty in rows written before the split
    #[serde(default)]
    pub actions: Vec<[f64; 2]>,
    /// average position in the team's own attacking frame (metres: x 0 own goal .. 105, y 0..68)
    #[serde(default)]
    pub avg_x: f64,
    #[serde(default)]
    pub avg_y: f64,
    /// aligned with `player_table::EXTRAS`; empty in rows written before revision 2
    #[serde(default)]
    pub x: Vec<f64>,
}

/// The earliest date any match or season may carry. Everything older is rejected at every entry point.
pub const DATA_FLOOR: &str = "2000-01-01";

/// True for a `YYYY-MM-DD` date on or after `DATA_FLOOR`.
pub fn on_or_after_floor(date: &str) -> bool {
    date.len() == 10 && date.as_bytes()[4] == b'-' && date.as_bytes()[7] == b'-' && date >= DATA_FLOOR
}

/// What a row carries: the full event data (xG, PPDA, field tilt), or only the box score of the match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Capability {
    #[default]
    Events,
    /// Result and counts only (shots, corners, fouls, cards): xG, PPDA and field tilt are absent, not zero.
    BoxScoreOnly,
}

/// Counts of a match from one side's point of view, as a box score gives them.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
pub struct BoxScore {
    pub shots: Option<u32>,
    pub shots_on_target: Option<u32>,
    pub corners: Option<u32>,
    pub fouls: Option<u32>,
    pub yellows: Option<u32>,
    pub reds: Option<u32>,
    /// half-time goals for and against
    pub ht_gf: Option<u32>,
    pub ht_ga: Option<u32>,
}

/// One team in one match: what the nightly job keeps so league tables, team seasons and season comparisons can be
/// built without re-analysing any match (`team_matches.json`). History from box scores carries `BoxScoreOnly`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeamMatchRow {
    pub match_id: String,
    /// competition slug (`League::slug`)
    pub league: String,
    pub date: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub team: String,
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub opp: String,
    pub home: bool,
    /// goals for and against, own goals credited to the side they favour
    pub gf: u32,
    pub ga: u32,
    /// event-only figures: meaningless (and shown as a dash) when `capability` is `BoxScoreOnly`
    pub xg: f64,
    pub xga: f64,
    /// PPDA by definition, `PpdaVariant::idx` order (Standard, Hudl)
    #[serde(default)]
    pub ppda: [Option<f64>; 2],
    /// field tilt: the team's share (0..1) of both teams' final-third passes
    #[serde(default)]
    pub tilt: f64,
    /// season label such as `2026-27`; empty in a file written before seasons were stored: the file's own season
    #[serde(default)]
    pub season: String,
    #[serde(default)]
    pub capability: Capability,
    /// canonical club keys (`entities::Entities::club_key`): one club is one key whatever a feed calls it
    #[serde(default)]
    pub club: String,
    #[serde(default)]
    pub opp_club: String,
    #[serde(default)]
    pub box_score: Option<BoxScore>,
}

impl TeamMatchRow {
    pub fn has_events(&self) -> bool {
        self.capability == Capability::Events
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeamMatches {
    pub version: u32,
    /// the current season; rows of other seasons carry their own label
    pub season: String,
    pub generated_at: String,
    pub rows: Vec<TeamMatchRow>,
}

/// What a merge did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MergeReport {
    pub added: usize,
    /// an event row replaced a box-score row of the same match
    pub upgraded: usize,
    pub duplicates: usize,
    pub rejected_before_floor: usize,
}

impl TeamMatches {
    /// Season label of a row.
    pub fn season_of<'a>(&'a self, r: &'a TeamMatchRow) -> &'a str {
        if r.season.is_empty() { &self.season } else { &r.season }
    }

    /// Fills the season label of rows written before it existed, sets the club keys, and drops any row before the floor.
    pub fn normalise(&mut self) {
        let cur = self.season.clone();
        let ent = crate::entities::entities();
        self.rows.retain(|r| on_or_after_floor(&r.date));
        for r in &mut self.rows {
            if r.season.is_empty() {
                r.season = cur.clone();
            }
            let country = crate::crests::country_of_slug(&r.league);
            // always from the name: a stored key may come from an older alias table
            r.club = ent.club_key(&r.team, country);
            r.opp_club = ent.club_key(&r.opp, country);
        }
    }

    /// Seasons that have rows, newest first.
    pub fn seasons(&self) -> Vec<String> {
        let mut v: Vec<String> = self.rows.iter().map(|r| self.season_of(r).to_string()).collect();
        v.sort();
        v.dedup();
        v.reverse();
        v
    }

    /// Merges rows of another feed. One match is one (competition, date, club, opponent): a row that is already there is a
    /// duplicate, except that a row with event data replaces a box-score row (and keeps its box score), and a box score
    /// fills a row that has none. Rows before `DATA_FLOOR` are rejected.
    pub fn merge(&mut self, incoming: Vec<TeamMatchRow>) -> MergeReport {
        let mut rep = MergeReport::default();
        let mut at: std::collections::HashMap<(String, String, String, String), usize> = self.rows.iter().enumerate().map(|(i, r)| ((r.league.clone(), r.date.clone(), r.club.clone(), r.opp_club.clone()), i)).collect();
        for mut r in incoming {
            if !on_or_after_floor(&r.date) {
                rep.rejected_before_floor += 1;
                continue;
            }
            if r.season.is_empty() {
                r.season = self.season.clone();
            }
            let k = (r.league.clone(), r.date.clone(), r.club.clone(), r.opp_club.clone());
            match at.get(&k).copied() {
                None => {
                    at.insert(k, self.rows.len());
                    self.rows.push(r);
                    rep.added += 1;
                }
                Some(i) => {
                    let old = &mut self.rows[i];
                    if old.capability == Capability::BoxScoreOnly && r.capability == Capability::Events {
                        let keep = old.box_score;
                        *old = r;
                        if old.box_score.is_none() {
                            old.box_score = keep;
                        }
                        rep.upgraded += 1;
                    } else {
                        if old.box_score.is_none() && r.box_score.is_some() {
                            old.box_score = r.box_score;
                        }
                        rep.duplicates += 1;
                    }
                }
            }
        }
        rep
    }
}

/// The two team rows of an analysed match.
pub fn team_rows(m: &Match, a: &Analysis, league: League) -> Vec<TeamMatchRow> {
    Side::both()
        .iter()
        .map(|&s| {
            let (t, o) = (a.t(s), a.t(s.other()));
            TeamMatchRow {
                match_id: m.id.clone(),
                league: league.slug().to_string(),
                date: m.date.clone(),
                team: m.team(s).name.clone(),
                opp: m.team(s.other()).name.clone(),
                home: s == Side::Home,
                gf: (t.goals + t.own_goals_for) as u32,
                ga: (o.goals + o.own_goals_for) as u32,
                xg: t.xg,
                xga: o.xg,
                ppda: t.ppda_variants,
                tilt: t.field_tilt,
                ..Default::default()
            }
        })
        .collect()
}

/// Wedges of the season percentile ring, by role: a forward is measured on attacking output only.
pub fn ring_labels(role: ScoutRole) -> [&'static str; 8] {
    match role {
        ScoutRole::GK => ["Saves", "Claims", "Sweeps", "Progressive pass share", "Passes", "Completion", "Progression metres", "xGChain"],
        ScoutRole::CB | ScoutRole::FB => ["Progressive pass share", "PAdj defensive actions", "Aerials won", "Defensive height", "Progression metres", "Line-breaking passes", "xGChain", "Recoveries"],
        ScoutRole::CM | ScoutRole::AM => ["Progressive pass share", "PAdj defensive actions", "Progression metres", "Line-breaking passes", "xA per 100 passes", "xGChain", "Final-third receptions", "Box entries"],
        ScoutRole::W | ScoutRole::FW => ["xG", "Inferred xA", "xGChain", "Box entries", "Final-third receptions", "Progressive pass share", "Take-ons won", "Shots"],
    }
}

/// A figure as the app shows it: shares as percentages, everything else with sensible decimals.
pub fn format_metric(label: &str, v: f64) -> String {
    match label {
        "Completion" | "Progressive pass share" => format!("{:.0}%", v * 100.0),
        "Defensive height" | "Progression metres" | "Touches" | "Passes" | "Final-third receptions" => format!("{v:.0}"),
        "xG" | "Inferred xA" | "xGChain" | "Positive xT" | "VAEP" | "Goals" | "xA per 100 passes" | "PAdj defensive actions" => format!("{v:.2}"),
        _ => format!("{v:.1}"),
    }
}

pub fn match_rows(m: &Match, a: &Analysis, league: League) -> Vec<PlayerMatchRow> {
    let extras = crate::player_table::extras_of(m);
    a.players
        .iter()
        .filter(|p| p.minutes > 0.0)
        .filter_map(|p| {
            let side: Side = p.side?;
            let pl = m.team(side).player(p.id)?;
            Some(PlayerMatchRow {
                match_id: m.id.clone(),
                league: league.slug().to_string(),
                date: m.date.clone(),
                player_id: p.id,
                name: pl.name.clone(),
                short: pl.short.clone(),
                team: m.team(side).name.clone(),
                position: pl.position.clone(),
                role: Some(ScoutRole::from_position(&pl.position, pl.role)),
                minutes: p.minutes,
                m: metric_vector(p),
                actions: p.actions.iter().map(|(n, v)| [*n as f64, (v * 1e5).round() / 1e5]).collect(),
                avg_x: p.avg_x,
                avg_y: p.avg_y,
                x: extras.get(&p.id).copied().unwrap_or_default().to_vec(),
            })
        })
        .collect()
}

pub fn catalog_entry(m: &Match, url: &str, bytes: u64) -> CatalogMatch {
    CatalogMatch {
        id: m.id.clone(),
        date: m.date.clone(),
        home: m.teams[0].name.clone(),
        away: m.teams[1].name.clone(),
        home_short: m.teams[0].short_name.clone(),
        away_short: m.teams[1].short_name.clone(),
        score: [m.teams[0].score, m.teams[1].score],
        url: url.to_string(),
        bytes,
    }
}

/// Groups catalog entries by league (in the fixed league order), listing each league's teams.
pub fn build_catalog(season: &str, entries: &[(League, CatalogMatch)], generated_at: &str) -> Catalog {
    let mut leagues = vec![];
    for l in League::COMPETITIONS {
        let mut matches: Vec<CatalogMatch> = entries.iter().filter(|(x, _)| *x == l).map(|(_, m)| m.clone()).collect();
        matches.sort_by(|a, b| b.date.cmp(&a.date).then(a.id.cmp(&b.id)));
        matches.dedup_by(|a, b| a.id == b.id);
        let mut teams: Vec<String> = matches.iter().flat_map(|m| [m.home.clone(), m.away.clone()]).collect();
        teams.sort();
        teams.dedup();
        leagues.push(LeagueCatalog { slug: l.slug().into(), name: l.name().into(), teams, matches });
    }
    Catalog { version: CATALOG_VERSION, season: season.into(), generated_at: generated_at.into(), leagues }
}

/// Season-to-date index of the Top 5 domestic leagues: Champions League and dormant-league rows are
/// left out, so a player's league percentiles never mix competitions or out-of-scope leagues.
pub fn build_index(rows: &[PlayerMatchRow], season: &str, generated_at: &str, pool_minutes: f32) -> ScoutIndex {
    let domestic: Vec<PlayerMatchRow> = rows.iter().filter(|r| League::from_slug(&r.league).map(|l| l.top5()).unwrap_or(true)).cloned().collect();
    build_index_of(&domestic, season, generated_at, pool_minutes)
}

/// One UEFA competition on its own: same figures, pools made of that competition's players only.
pub fn build_competition_index(rows: &[PlayerMatchRow], league: League, season: &str, generated_at: &str, pool_minutes: f32) -> ScoutIndex {
    let own: Vec<PlayerMatchRow> = rows.iter().filter(|r| r.league == league.slug()).cloned().collect();
    build_index_of(&own, season, generated_at, pool_minutes)
}

/// The role average of one metric and the minutes it is worth against a player's own figure, from the
/// spread of the season itself (one-way random effects, method of moments): figures that jump around
/// from match to match but differ little between players need many minutes before they mean anything.
/// None when no player has two matches or fewer than ten players are there to compare.
fn prior_for(metric: usize, games: &[Vec<&PlayerMatchRow>]) -> Option<(f64, f64)> {
    let per90 = matches!(METRICS[metric].1, MetricKind::Per90);
    if games.len() < 10 {
        return None;
    }
    // (weight in 90s, mean) per player, and the pooled spread within players
    let mut players: Vec<(f64, f64)> = vec![];
    let (mut within, mut dof) = (0.0, 0.0);
    for g in games {
        let obs: Vec<(f64, f64)> = g.iter().map(|r| (r.minutes / 90.0, if per90 { r.m[metric] * 90.0 / r.minutes } else { r.m[metric] })).collect();
        let w: f64 = obs.iter().map(|o| o.0).sum();
        let mean = obs.iter().map(|o| o.0 * o.1).sum::<f64>() / w;
        within += obs.iter().map(|o| o.0 * (o.1 - mean).powi(2)).sum::<f64>();
        dof += obs.len() as f64 - 1.0;
        players.push((w, mean));
    }
    if dof < 1.0 {
        return None;
    }
    let s2 = within / dof;
    let w: f64 = players.iter().map(|p| p.0).sum();
    let mean = players.iter().map(|p| p.0 * p.1).sum::<f64>() / w;
    if s2 <= 1e-12 {
        return Some((mean, 0.0));
    }
    let q: f64 = players.iter().map(|p| p.0 * (p.1 - mean).powi(2)).sum();
    let c = w - players.iter().map(|p| p.0 * p.0).sum::<f64>() / w;
    let between = (q - (players.len() as f64 - 1.0) * s2) / c.max(1e-9);
    // no measurable difference between players: the cap leaves a full season's own figure about a third of the weight
    const MAX_MINUTES: f64 = 5400.0;
    Some((mean, if between > 0.0 { (90.0 * s2 / between).min(MAX_MINUTES) } else { MAX_MINUTES }))
}

fn build_index_of(rows: &[PlayerMatchRow], season: &str, generated_at: &str, pool_minutes: f32) -> ScoutIndex {
    #[derive(Default)]
    struct Acc {
        row: Option<PlayerMatchRow>,
        matches: u32,
        minutes: f64,
        sums: Vec<f64>,
        last_date: String,
        ax: f64,
        ay: f64,
        games: Vec<usize>,
    }
    let mut acc: BTreeMap<u64, Acc> = BTreeMap::new();
    let mut seen: std::collections::HashSet<(String, u64)> = Default::default();
    for (ri, r) in rows.iter().enumerate() {
        // a match listed twice (re-ingest) counts once
        if !seen.insert((r.match_id.clone(), r.player_id)) || r.minutes <= 0.0 || r.m.len() != METRICS.len() {
            continue;
        }
        let a = acc.entry(r.player_id).or_default();
        if a.sums.is_empty() {
            a.sums = vec![0.0; METRICS.len()];
        }
        a.matches += 1;
        a.games.push(ri);
        a.minutes += r.minutes;
        a.ax += r.avg_x * r.minutes;
        a.ay += r.avg_y * r.minutes;
        for (i, (_, kind)) in METRICS.iter().enumerate() {
            a.sums[i] += match kind {
                MetricKind::Per90 => r.m[i],
                MetricKind::Mean => r.m[i] * r.minutes,
            };
        }
        // the latest match names the club and the role
        if r.date >= a.last_date {
            a.last_date = r.date.clone();
            a.row = Some(r.clone());
        }
    }
    let mut games_of: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    let mut players: Vec<ScoutPlayerRow> = acc
        .into_values()
        .filter_map(|a| {
            let r = a.row?;
            games_of.insert(r.player_id, a.games);
            let m: Vec<f32> = METRICS
                .iter()
                .enumerate()
                .map(|(i, (_, kind))| match kind {
                    MetricKind::Per90 => round3(a.sums[i] * 90.0 / a.minutes),
                    MetricKind::Mean => round3(a.sums[i] / a.minutes),
                })
                .collect();
            Some(ScoutPlayerRow { id: r.player_id, name: r.name, short: r.short, team: r.team, league: r.league, role: r.role, matches: a.matches, minutes: a.minutes as f32, avg_x: (a.ax / a.minutes) as f32, avg_y: (a.ay / a.minutes) as f32, m, ..Default::default() })
        })
        .collect();
    players.sort_by(|a, b| b.minutes.partial_cmp(&a.minutes).unwrap().then(a.id.cmp(&b.id)));
    for p in players.iter_mut() {
        let mut g: Vec<&PlayerMatchRow> = games_of[&p.id].iter().map(|&i| &rows[i]).collect();
        g.sort_by(|a, b| a.date.cmp(&b.date).then(a.match_id.cmp(&b.match_id)));
        // a season total with matches missing would be wrong, so the split waits until every row has it
        if g.iter().all(|r| r.actions.len() == ACTION_FAMILIES.len()) {
            p.actions = (0..ACTION_FAMILIES.len()).map(|f| [0, 1].map(|c| (g.iter().map(|r| r.actions[f][c]).sum::<f64>() * 90.0 / p.minutes as f64 * 1e4).round() as f32 / 1e4)).collect();
        }
        if p.minutes >= pool_minutes {
            let k = FORM_METRICS.map(|l| metric_index(l).unwrap());
            p.form = g.iter().map(|r| FormPoint { d: r.date.clone(), min: r.minutes.round() as f32, v: k.map(|i| round3(r.m[i])) }).collect();
        }
    }
    // Small samples are pulled towards the role average before anyone is ranked, then every player gets a
    // percentile against the qualifying pool: below the floor too, but only the pool shapes the scale.
    let mut prior_minutes: BTreeMap<ScoutRole, Vec<f32>> = BTreeMap::new();
    for role in ScoutRole::ALL {
        let of_role: Vec<usize> = (0..players.len()).filter(|&i| players[i].role == Some(role)).collect();
        if of_role.is_empty() {
            continue;
        }
        let games: Vec<Vec<&PlayerMatchRow>> = of_role.iter().map(|&i| games_of[&players[i].id].iter().map(|&g| &rows[g]).collect()).collect();
        let mut priors = Vec::with_capacity(METRICS.len());
        for k in 0..METRICS.len() {
            let prior = prior_for(k, &games);
            for &i in &of_role {
                let p = &mut players[i];
                let own = p.m[k] as f64;
                p.est.push(match prior {
                    Some((mean, minutes)) => round3((own * p.minutes as f64 + mean * minutes) / (p.minutes as f64 + minutes)),
                    None => p.m[k],
                });
            }
            let pool: Vec<f64> = of_role.iter().filter(|&&i| players[i].minutes >= pool_minutes).map(|&i| players[i].est[k] as f64).collect();
            for &i in &of_role {
                let pc = percentile(players[i].est[k] as f64, &pool).round() as u8;
                players[i].pct.push(pc);
            }
            priors.push(prior.map(|p| p.1.round() as f32).unwrap_or(0.0));
        }
        prior_minutes.insert(role, priors);
    }
    for p in players.iter_mut() {
        if p.pct.is_empty() {
            p.pct = vec![50; METRICS.len()];
            p.est = p.m.clone();
        }
    }
    ScoutIndex { version: CATALOG_VERSION, season: season.into(), generated_at: generated_at.into(), pool_minutes, metrics: METRICS.iter().map(|(l, _)| l.to_string()).collect(), players, prior_minutes, evaluation: None }
}

// ---------------------------------------------------------------- packets

pub fn encode_packet(m: &Match) -> Result<Vec<u8>> {
    let json = serde_json::to_vec(m)?;
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&json)?;
    Ok(enc.finish()?)
}

pub fn decode_packet(bytes: &[u8]) -> Result<Match> {
    let mut json = Vec::new();
    if bytes.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut json).context("gunzip packet")?;
    } else {
        json = bytes.to_vec();
    }
    serde_json::from_slice(&json).context("read match packet")
}

pub fn read_packet(path: &Path) -> Result<Match> {
    decode_packet(&std::fs::read(path).with_context(|| format!("read {}", path.display()))?)
}

// ---------------------------------------------------------------- local cache and refresh

#[derive(Debug, Default, Clone)]
pub struct PacketReport {
    pub downloaded: usize,
    pub cached: usize,
    pub failed: Vec<(String, String)>,
    pub cancelled: bool,
}

/// Local cache of the published files (and the packets downloaded on demand).
#[derive(Debug, Clone)]
pub struct CatalogStore {
    pub dir: PathBuf,
}

/// Where a published data branch is read from: `https://raw.githubusercontent.com/<repo>/<branch>/`.
#[derive(Debug, Clone)]
pub struct Remote {
    pub repo: String,
    pub branch: String,
    pub token: Option<String>,
}

impl Remote {
    pub fn base(&self) -> String {
        format!("https://raw.githubusercontent.com/{}/{}/", self.repo.trim().trim_matches('/'), self.branch)
    }
    fn headers(&self) -> Vec<(&str, String)> {
        match self.token.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => vec![("Authorization", format!("Bearer {t}"))],
            None => vec![],
        }
    }
    pub fn fetch(&self, relative: &str, timeout: u64) -> Result<Vec<u8>> {
        let url = format!("{}{}", self.base(), relative.trim_start_matches('/'));
        let h = self.headers();
        let hs: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (status, body) = crate::net::get(&url, &hs, timeout)?;
        match status {
            200 => Ok(body),
            404 => anyhow::bail!("{} has no file {relative} yet (the nightly job has not published, or the repository is private and the token is missing)", self.repo),
            401 | 403 => anyhow::bail!("GitHub refused {relative} (HTTP {status}): check the token in Settings"),
            s => anyhow::bail!("GitHub answered HTTP {s} for {relative}"),
        }
    }
}

impl CatalogStore {
    pub fn new(dir: &Path) -> CatalogStore {
        CatalogStore { dir: dir.to_path_buf() }
    }
    fn catalog_path(&self) -> PathBuf {
        self.dir.join("catalog.json")
    }
    fn scout_path(&self) -> PathBuf {
        self.dir.join("scout_index.json")
    }
    fn team_matches_path(&self) -> PathBuf {
        self.dir.join("team_matches.json")
    }
    fn feeds_path(&self) -> PathBuf {
        self.dir.join("feeds.json")
    }
    pub fn load_feeds(&self) -> Option<crate::feeds::Feeds> {
        let mut f: crate::feeds::Feeds = serde_json::from_slice(&std::fs::read(self.feeds_path()).ok()?).ok()?;
        f.refresh_club_keys();
        Some(f)
    }
    pub fn save_feeds(&self, f: &crate::feeds::Feeds) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.feeds_path(), serde_json::to_vec(f)?)?;
        Ok(())
    }
    fn history_path(&self) -> PathBuf {
        self.dir.join("team_matches_history.json.gz")
    }
    /// Box-score history from the football-data importer (gzip: a season of six leagues is a few hundred KB, 25 seasons
    /// would be tens of MB as plain JSON).
    pub fn load_history(&self) -> Option<TeamMatches> {
        use std::io::Read;
        let mut text = vec![];
        flate2::read::GzDecoder::new(std::fs::File::open(self.history_path()).ok()?).read_to_end(&mut text).ok()?;
        serde_json::from_slice(&text).ok()
    }
    pub fn save_history(&self, t: &TeamMatches) -> Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(&self.dir)?;
        let mut z = flate2::write::GzEncoder::new(std::fs::File::create(self.history_path())?, flate2::Compression::default());
        z.write_all(&serde_json::to_vec(t)?)?;
        z.finish()?;
        Ok(())
    }
    /// The season rows of the data branch and the imported history as one set, normalised and floor-checked.
    pub fn load_team_matches_all(&self) -> Option<TeamMatches> {
        let (cur, hist) = (self.load_team_matches(), self.load_history());
        let mut all = match (cur, hist) {
            (None, None) => return None,
            (Some(c), None) => c,
            (c, Some(h)) => {
                let mut base = c.unwrap_or_else(|| TeamMatches { version: h.version, season: h.seasons().first().cloned().unwrap_or_default(), generated_at: h.generated_at.clone(), rows: vec![] });
                base.normalise();
                let mut h = h;
                h.normalise();
                base.merge(h.rows);
                base
            }
        };
        all.normalise();
        Some(all)
    }
    pub fn load_team_matches(&self) -> Option<TeamMatches> {
        serde_json::from_slice(&std::fs::read(self.team_matches_path()).ok()?).ok()
    }
    pub fn save_team_matches(&self, t: &TeamMatches) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.team_matches_path(), serde_json::to_vec(t)?)?;
        Ok(())
    }
    fn competition_path(&self, l: League) -> PathBuf {
        self.dir.join(format!("scout_index_{}.json", l.slug()))
    }
    /// Season sums of every player, per league (`player_seasons.json`).
    pub fn load_player_table(&self) -> Option<crate::player_table::PlayerTable> {
        serde_json::from_slice(&std::fs::read(self.dir.join(crate::player_table::FILE)).ok()?).ok()
    }
    pub fn load_catalog(&self) -> Option<Catalog> {
        serde_json::from_slice(&std::fs::read(self.catalog_path()).ok()?).ok()
    }
    pub fn load_scout(&self) -> Option<ScoutIndex> {
        serde_json::from_slice(&std::fs::read(self.scout_path()).ok()?).ok()
    }
    /// The scouting index of one UEFA competition (`scout_index_<slug>.json`).
    pub fn load_scout_competition(&self, l: League) -> Option<ScoutIndex> {
        serde_json::from_slice(&std::fs::read(self.competition_path(l)).ok()?).ok()
    }
    pub fn save_catalog(&self, c: &Catalog) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.catalog_path(), serde_json::to_vec(c)?)?;
        Ok(())
    }
    pub fn save_scout(&self, s: &ScoutIndex) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.scout_path(), serde_json::to_vec(s)?)?;
        Ok(())
    }
    pub fn save_scout_competition(&self, l: League, s: &ScoutIndex) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.competition_path(l), serde_json::to_vec(s)?)?;
        Ok(())
    }
    /// Age of the cached catalog in seconds, `None` when there is none.
    pub fn age_secs(&self) -> Option<u64> {
        std::fs::metadata(self.catalog_path()).ok()?.modified().ok()?.elapsed().ok().map(|d| d.as_secs())
    }
    /// Downloads both published files and caches them. A failed scout index keeps the old one.
    pub fn refresh(&self, remote: &Remote) -> Result<(Catalog, Option<ScoutIndex>)> {
        let c: Catalog = serde_json::from_slice(&remote.fetch("catalog.json", 30)?).context("catalog.json is not valid")?;
        self.save_catalog(&c)?;
        let s = remote.fetch("scout_index.json", 60).ok().and_then(|b| serde_json::from_slice::<ScoutIndex>(&b).ok());
        if let Some(s) = &s {
            self.save_scout(s)?;
        }
        // team rows for league tables are optional too: an older data branch has none
        if let Some(t) = remote.fetch("team_matches.json", 60).ok().and_then(|b| serde_json::from_slice::<TeamMatches>(&b).ok()) {
            self.save_team_matches(&t)?;
        }
        if let Some(b) = remote.fetch(crate::player_table::FILE, 60).ok().filter(|b| serde_json::from_slice::<crate::player_table::PlayerTable>(b).is_ok()) {
            std::fs::write(self.dir.join(crate::player_table::FILE), b)?;
        }
        // the UEFA competition indexes are optional: a repository that has none yet is not an error
        // only the Champions League index is fetched apart now (it feeds the BVB tab)
        for l in [League::ChampionsLeague] {
            if let Some(u) = remote.fetch(&format!("scout_index_{}.json", l.slug()), 60).ok().and_then(|b| serde_json::from_slice::<ScoutIndex>(&b).ok()) {
                self.save_scout_competition(l, &u)?;
            }
        }
        Ok((c, s.or_else(|| self.load_scout())))
    }
    /// Where a packet already lives on this device: the data-branch layout of a local ingest
    /// (`matches/<league>/<id>.json.gz` under the store) or the download cache.
    pub fn cached_packet(&self, m: &CatalogMatch) -> Option<PathBuf> {
        self.packet_paths(m).into_iter().find(|p| p.exists() && read_packet(p).is_ok())
    }
    /// Where a packet would be, without opening it: cheap enough for the interface thread. The build that
    /// follows reads the file and fetches it again when it is damaged.
    pub fn packet_file(&self, m: &CatalogMatch) -> Option<PathBuf> {
        self.packet_paths(m).into_iter().find(|p| std::fs::metadata(p).map(|d| d.len() > 0).unwrap_or(false))
    }
    fn packet_paths(&self, m: &CatalogMatch) -> [PathBuf; 2] {
        let rel = m.url.trim_start_matches('/');
        [self.dir.join(rel), self.dir.join("packets").join(rel.replace('/', "_"))]
    }
    /// Local path of a packet, downloading it when it is not on the device yet.
    pub fn packet(&self, remote: &Remote, m: &CatalogMatch) -> Result<PathBuf> {
        self.packet_with(&mut |rel| remote.fetch(rel, 60), m)
    }
    /// `packet` with an injectable fetcher (tests, bulk download).
    pub fn packet_with(&self, fetch: &mut dyn FnMut(&str) -> Result<Vec<u8>>, m: &CatalogMatch) -> Result<PathBuf> {
        if let Some(p) = self.cached_packet(m) {
            return Ok(p);
        }
        let path = self.dir.join("packets").join(m.url.trim_start_matches('/').replace('/', "_"));
        let bytes = fetch(&m.url)?;
        decode_packet(&bytes).context("downloaded packet is not a match")?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, bytes)?;
        Ok(path)
    }
    /// Downloads every listed packet that is not on the device yet. `progress(done, total, label)` returns
    /// false to stop (Cancel); one failed match does not stop the rest.
    pub fn fetch_packets(&self, fetch: &mut dyn FnMut(&str) -> Result<Vec<u8>>, matches: &[&CatalogMatch], progress: &mut dyn FnMut(usize, usize, &str) -> bool) -> PacketReport {
        let mut rep = PacketReport::default();
        for (i, m) in matches.iter().enumerate() {
            if !progress(i, matches.len(), &format!("{} v {}", m.home, m.away)) {
                rep.cancelled = true;
                return rep;
            }
            if self.cached_packet(m).is_some() {
                rep.cached += 1;
                continue;
            }
            match self.packet_with(fetch, m) {
                Ok(_) => rep.downloaded += 1,
                Err(e) => rep.failed.push((m.id.clone(), format!("{e:#}"))),
            }
        }
        progress(matches.len(), matches.len(), "");
        rep
    }
}

// ---------------------------------------------------------------- the Tuesday update

/// Weekend matches arrive in the catalog by Tuesday: the update is due once per week, from Tuesday on.
pub mod weekly {
    use super::*;
    use chrono::{Datelike, Duration, NaiveDate};

    /// The Tuesday on or before `today`.
    pub fn most_recent_tuesday(today: NaiveDate) -> NaiveDate {
        let back = (today.weekday().num_days_from_monday() as i64 + 6) % 7;
        today - Duration::days(back)
    }

    /// Due when no update has run since the most recent Tuesday began (so never on Monday after a Tuesday run).
    pub fn is_due(today: NaiveDate, last_update: Option<NaiveDate>) -> bool {
        last_update.map(|l| l < most_recent_tuesday(today)).unwrap_or(true)
    }

    /// "2026-11-14" or "2026-11-14 15:00:00" -> date.
    pub fn parse_day(s: &str) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
    }

    /// Matches the Tuesday update fetches: played since two days before the last update (late-published
    /// matches are caught), not on the device yet. Top 5 leagues in `league`, Champions League apart
    /// in `european` (for the BVB tab); dormant competitions are not fetched.
    pub struct Batch<'a> {
        pub league: Vec<&'a CatalogMatch>,
        /// Champions League, Europa League and Conference League matches, tagged with their competition
        pub european: Vec<(League, &'a CatalogMatch)>,
    }

    impl<'a> Batch<'a> {
        pub fn european_of(&self, l: League) -> Vec<&'a CatalogMatch> {
            self.european.iter().filter(|(x, _)| *x == l).map(|(_, m)| *m).collect()
        }
        pub fn all(&self) -> Vec<&'a CatalogMatch> {
            self.league.iter().copied().chain(self.european.iter().map(|(_, m)| *m)).collect()
        }
    }

    pub fn new_matches<'a>(cat: &'a Catalog, today: NaiveDate, last_update: Option<NaiveDate>, have: &dyn Fn(&CatalogMatch) -> bool) -> Batch<'a> {
        let since = last_update.map(|l| l - Duration::days(2)).unwrap_or(today - Duration::days(14));
        let mut b = Batch { league: vec![], european: vec![] };
        for l in &cat.leagues {
            let comp = League::from_slug(&l.slug);
            for m in &l.matches {
                if parse_day(&m.date).map(|d| d >= since).unwrap_or(false) && !have(m) {
                    match comp {
                        Some(League::ChampionsLeague) => b.european.push((League::ChampionsLeague, m)),
                        Some(c) if c.top5() => b.league.push(m),
                        _ => {}
                    }
                }
            }
        }
        b
    }
}
