//! Season figures of every player, split per league: totals and per 90 (`player_seasons.json`).
//!
//! The scouting index keeps one row per player with per-90 figures and percentiles. This table keeps the sums, and a
//! player who appeared in two competitions has one row in each.

use crate::catalog::*;
use crate::derive::metrics::player_minutes;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const FILE: &str = "player_seasons.json";

/// Counts kept besides `METRICS`, in the order of `PlayerMatchRow::x`.
pub const EXTRAS: [&str; 14] = [
    "Assists", "Chances created", "Shots on target", "Passes completed", "Tackles won", "Interceptions", "Clearances", "Blocks", "Dribbled past", "Take-ons tried", "Aerials contested",
    "Dispossessed", "Yellow cards", "Red cards",
];

/// The `EXTRAS` of every player of a match, straight from its events. The same event rules as `PlayerStats`.
pub fn extras_of(m: &Match) -> BTreeMap<u64, [f64; EXTRAS.len()]> {
    let mut out: BTreeMap<u64, [f64; EXTRAS.len()]> = BTreeMap::new();
    for s in Side::both() {
        for p in m.team(s).players.iter().filter(|p| player_minutes(m, p) > 0.0) {
            out.insert(p.id, Default::default());
        }
    }
    for e in &m.events {
        let Some(x) = e.player.and_then(|id| out.get_mut(&id)) else { continue };
        let mut add = |k: usize| x[k] += 1.0;
        match e.kind {
            Kind::Pass => {
                if e.success {
                    add(3);
                }
                if let Some(p) = &e.pass {
                    if p.assist {
                        add(0);
                    }
                    if p.assist || p.key_pass {
                        add(1);
                    }
                }
            }
            Kind::Shot if e.shot.as_ref().is_some_and(|s| !s.own_goal && matches!(s.outcome, ShotOutcome::Goal | ShotOutcome::Saved)) => add(2),
            Kind::Tackle if e.success => add(4),
            Kind::Interception => add(5),
            Kind::Clearance => add(6),
            Kind::Block => add(7),
            Kind::Challenge => add(8),
            Kind::TakeOn => add(9),
            Kind::Aerial => add(10),
            Kind::Dispossessed => add(11),
            // a second yellow is a sending-off
            Kind::Card => add(if matches!(e.card, None | Some(CardKind::Yellow)) { 12 } else { 13 }),
            _ => {}
        }
    }
    out
}

/// One player's season in one competition.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerSeasonRow {
    pub id: u64,
    pub name: String,
    pub short: String,
    /// the club of the latest match in this competition
    #[serde(deserialize_with = "crate::entities::de_name")]
    pub team: String,
    pub league: String,
    pub role: Option<ScoutRole>,
    pub matches: u32,
    pub minutes: f32,
    /// aligned with `METRICS`: sums for counts, minutes-weighted means for rates
    pub sum: Vec<f32>,
    /// sums aligned with `EXTRAS`; empty while any match of the player was stored without them, because a total
    /// with matches missing would be wrong
    #[serde(default)]
    pub extra: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerTable {
    pub version: u32,
    pub season: String,
    pub generated_at: String,
    pub players: Vec<PlayerSeasonRow>,
}

pub fn build(rows: &[PlayerMatchRow], season: &str, now: &str) -> PlayerTable {
    struct Acc {
        row: PlayerSeasonRow,
        sum: Vec<f64>,
        extra: Option<Vec<f64>>,
        minutes: f64,
        last: String,
    }
    let mut acc: BTreeMap<(String, u64), Acc> = BTreeMap::new();
    let mut seen: HashSet<(&str, u64)> = HashSet::new();
    for r in rows {
        // a match listed twice (re-ingest) counts once
        if !seen.insert((&r.match_id, r.player_id)) || r.minutes <= 0.0 || r.m.len() != METRICS.len() {
            continue;
        }
        let a = acc.entry((r.league.clone(), r.player_id)).or_insert_with(|| Acc { row: Default::default(), sum: vec![0.0; METRICS.len()], extra: Some(vec![0.0; EXTRAS.len()]), minutes: 0.0, last: String::new() });
        a.row.matches += 1;
        a.minutes += r.minutes;
        for (i, (_, kind)) in METRICS.iter().enumerate() {
            a.sum[i] += if *kind == MetricKind::Per90 { r.m[i] } else { r.m[i] * r.minutes };
        }
        match &mut a.extra {
            Some(x) if r.x.len() == EXTRAS.len() => x.iter_mut().zip(&r.x).for_each(|(t, v)| *t += v),
            x => *x = None,
        }
        if r.date >= a.last {
            a.last = r.date.clone();
            (a.row.id, a.row.name, a.row.short, a.row.team, a.row.league, a.row.role) = (r.player_id, r.name.clone(), r.short.clone(), r.team.clone(), r.league.clone(), r.role);
        }
    }
    let round = |v: f64| ((v * 1000.0).round() / 1000.0) as f32;
    let players = acc
        .into_values()
        .map(|a| PlayerSeasonRow {
            minutes: a.minutes as f32,
            sum: METRICS.iter().zip(&a.sum).map(|((_, k), v)| round(if *k == MetricKind::Per90 { *v } else { v / a.minutes })).collect(),
            extra: a.extra.unwrap_or_default().into_iter().map(round).collect(),
            ..a.row
        })
        .collect();
    PlayerTable { version: 1, season: season.into(), generated_at: now.into(), players }
}

/// The table worked out from scouting indexes, for a data folder that has no `player_seasons.json` yet: the sums are
/// per-90 figures times the minutes, and a player who changed league stands in the latest one only.
pub fn from_indexes<'a>(parts: impl IntoIterator<Item = &'a ScoutIndex>) -> PlayerTable {
    let mut t = PlayerTable { version: 1, ..Default::default() };
    for ix in parts {
        t.season = ix.season.clone();
        t.generated_at = ix.generated_at.clone();
        for p in ix.players.iter().filter(|p| p.m.len() == METRICS.len()) {
            let sum = METRICS
                .iter()
                .zip(&p.m)
                .map(|((label, k), v)| match k {
                    MetricKind::Per90 if Stat::of(label).is_some_and(|s| s.decimals == 0) => (v * p.minutes / 90.0).round(),
                    MetricKind::Per90 => v * p.minutes / 90.0,
                    MetricKind::Mean => *v,
                })
                .collect();
            t.players.push(PlayerSeasonRow { id: p.id, name: p.name.clone(), short: p.short.clone(), team: p.team.clone(), league: p.league.clone(), role: p.role, matches: p.matches, minutes: p.minutes, sum, extra: vec![] });
        }
    }
    t
}

/// How a figure is made from the stored ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum From {
    Metric(&'static str),
    Extra(usize),
    /// first minus second of `METRICS`
    Minus(&'static str, &'static str),
    /// extra over metric: a share of two sums
    Share(usize, &'static str),
    /// metric over extra: a share of two sums
    ShareOf(&'static str, usize),
}

/// A column of the player table and an axis of its charts.
#[derive(Debug, Clone, Copy)]
pub struct Stat {
    pub label: &'static str,
    /// column heading
    pub short: &'static str,
    pub from: From,
    /// decimals of the season total
    pub decimals: usize,
}

const fn st(label: &'static str, short: &'static str, from: From, decimals: usize) -> Stat {
    Stat { label, short, from, decimals }
}

pub const GROUPS: [(&str, &[Stat]); 5] = [
    ("Attack", &[
        st("Goals", "Goals", From::Metric("Goals"), 0),
        st("Assists", "Assists", From::Extra(0), 0),
        st("xG", "xG", From::Metric("xG"), 1),
        st("xA (inferred)", "xA", From::Metric("Inferred xA"), 1),
        st("Goals minus xG", "G-xG", From::Minus("Goals", "xG"), 1),
        st("Shots", "Shots", From::Metric("Shots"), 0),
        st("Shots on target", "On target", From::Extra(2), 0),
        st("Chances created", "Chances", From::Extra(1), 0),
        st("Box entries", "Box entries", From::Metric("Box entries"), 0),
        st("Take-ons won", "Take-ons", From::Metric("Take-ons won"), 0),
        st("Take-on success", "Take-on %", From::ShareOf("Take-ons won", 9), 0),
        st("VAEP", "VAEP", From::Metric("VAEP"), 1),
    ]),
    ("Passing", &[
        st("Passes", "Passes", From::Metric("Passes"), 0),
        st("Pass completion", "Pass %", From::Share(3, "Passes"), 0),
        st("Progressive actions", "Progr.", From::Metric("Progressive actions"), 0),
        st("Progression metres", "Metres", From::Metric("Progression metres"), 0),
        st("Line-breaking passes", "Line br.", From::Metric("Line-breaking passes"), 0),
        st("Touches", "Touches", From::Metric("Touches"), 0),
        st("Final-third receptions", "Rec. F3", From::Metric("Final-third receptions"), 0),
        st("xGChain", "xGChain", From::Metric("xGChain"), 1),
        st("Positive xT", "xT", From::Metric("Positive xT"), 1),
        st("Dispossessed", "Disposs.", From::Extra(11), 0),
    ]),
    ("Defending", &[
        st("Defensive actions", "Def. act.", From::Metric("Defensive actions"), 0),
        st("Tackles won", "Tackles", From::Extra(4), 0),
        st("Interceptions", "Interc.", From::Extra(5), 0),
        st("Recoveries", "Recov.", From::Metric("Recoveries"), 0),
        st("Clearances", "Clear.", From::Extra(6), 0),
        st("Blocks", "Blocks", From::Extra(7), 0),
        st("Aerials won", "Aerials", From::Metric("Aerials won"), 0),
        st("Aerial success", "Aerial %", From::ShareOf("Aerials won", 10), 0),
        st("Dribbled past", "Past", From::Extra(8), 0),
    ]),
    ("Goalkeeping", &[
        st("Saves", "Saves", From::Metric("Saves"), 0),
        st("Claims", "Claims", From::Metric("Claims"), 0),
        st("Sweeps", "Sweeps", From::Metric("Sweeps"), 0),
    ]),
    ("Cards", &[st("Yellow cards", "Yellow", From::Extra(12), 0), st("Red cards", "Red", From::Extra(13), 0)]),
];

/// Every stat, in the order of `GROUPS`.
pub fn stats() -> impl Iterator<Item = &'static Stat> {
    GROUPS.iter().flat_map(|g| g.1)
}

impl Stat {
    pub fn of(label: &str) -> Option<&'static Stat> {
        stats().find(|s| s.label == label)
    }
    /// A share or rate: the same figure as a total and per 90.
    pub fn is_share(&self) -> bool {
        matches!(self.from, From::Share(..) | From::ShareOf(..))
    }
    /// True when a total needs the counts that older row files do not have.
    pub fn needs_extras(&self) -> bool {
        matches!(self.from, From::Extra(_) | From::ShareOf(..))
    }
    /// Fewer is better: such an axis runs the other way round.
    pub fn fewer_is_better(&self) -> bool {
        matches!(self.label, "Dispossessed" | "Dribbled past" | "Yellow cards" | "Red cards")
    }
    /// The figure of a player, `None` where it is not known or has nothing to be a share of.
    pub fn value(&self, p: &PlayerSeasonRow, per90: bool) -> Option<f64> {
        let m = |l: &str| metric_index(l).and_then(|i| p.sum.get(i)).map(|v| *v as f64);
        let x = |k: usize| p.extra.get(k).map(|v| *v as f64);
        let share = |a: f64, b: f64| (b > 0.0).then(|| a / b);
        let total = match self.from {
            From::Metric(l) => m(l)?,
            From::Extra(k) => x(k)?,
            From::Minus(a, b) => m(a)? - m(b)?,
            // without the counts the stored match mean stands in
            From::Share(k, l) => return match x(k) {
                Some(a) => share(a, m(l)?),
                None => m("Completion").filter(|v| *v > 0.0),
            },
            From::ShareOf(l, k) => return share(m(l)?, x(k)?),
        };
        if per90 { (p.minutes > 0.0).then(|| total * 90.0 / p.minutes as f64) } else { Some(total) }
    }
    pub fn text(&self, v: f64, per90: bool) -> String {
        let sign = matches!(self.from, From::Minus(..));
        let d = if self.is_share() { return format!("{:.0}%", v * 100.0) } else if per90 { if v.abs() >= 20.0 { 0 } else if v.abs() >= 10.0 { 1 } else { 2 } } else { self.decimals };
        let s = if sign { format!("{v:+.d$}") } else { format!("{v:.d$}") };
        // never a minus before a figure that rounds to nothing
        if s.trim_start_matches(['-', '+']).chars().all(|c| c == '0' || c == '.') { s.trim_start_matches(['-', '+']).to_string() } else { s }
    }
}

/// Lower quartile, median and upper quartile.
pub fn quartiles(mut v: Vec<f64>) -> Option<[f64; 3]> {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let p = q * (v.len() - 1) as f64;
        let (i, f) = (p.floor() as usize, p.fract());
        v[i] + (v[(i + 1).min(v.len() - 1)] - v[i]) * f
    };
    (!v.is_empty()).then(|| [at(0.25), at(0.5), at(0.75)])
}

/// An axis of the scatter plot, cut to the players shown: the best figure stands at the far end (right or top), the
/// weakest at the near one. Where most players crowd at the low end, as with goals, a root scale gives them room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub lo: f64,
    pub hi: f64,
    pub root: bool,
    /// fewer is better
    pub reversed: bool,
    /// whole figures only, such as goals: no 1.5 on the scale
    pub whole: bool,
}

impl Axis {
    pub fn fit(v: &[f64], s: &Stat) -> Axis {
        let (mut lo, mut hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
        if !lo.is_finite() {
            (lo, hi) = (0.0, 1.0);
        }
        // a share has a few odd low figures that would push all others into one corner: they stand on the edge instead
        if let (true, Some([q1, _, q3])) = (s.is_share(), quartiles(v.to_vec())) {
            lo = lo.max(q1 - 2.0 * (q3 - q1));
        }
        if hi - lo < 1e-6 {
            (lo, hi) = (if lo >= 0.0 { (lo - 1.0).max(0.0) } else { lo - 1.0 }, hi + 1.0);
        }
        let mid = quartiles(v.to_vec()).map_or(0.5, |q| (q[1] - lo) / (hi - lo));
        Axis { lo, hi, root: lo >= 0.0 && !s.is_share() && mid < 0.3, reversed: s.fewer_is_better(), whole: v.iter().all(|x| x.fract().abs() < 1e-6) }
    }
    /// The place from 0 (near end) to 1 (far end).
    pub fn at(&self, v: f64) -> f64 {
        let f = |v: f64| if self.root { v.max(0.0).sqrt() } else { v };
        let t = (f(v.clamp(self.lo, self.hi)) - f(self.lo)) / (f(self.hi) - f(self.lo));
        if self.reversed { 1.0 - t } else { t }
    }
    /// Round figures at least `gap` of the axis apart, the widest step first.
    pub fn ticks(&self, gap: f64) -> Vec<f64> {
        let mut out: Vec<f64> = vec![];
        let top = (self.hi - self.lo).log10().ceil() as i32;
        for (e, m) in (top - 3..=top).rev().flat_map(|e| [5.0, 2.0, 1.0].map(|m| (e, m))) {
            let step = m * 10f64.powi(e);
            if self.whole && step < 1.0 {
                break;
            }
            let n = ((self.hi - self.lo) / step) as usize;
            // an even row: an even scale keeps the finest step that fits whole
            let row: Vec<f64> = (0..=n + 1).map(|i| ((self.lo / step - 1e-9).ceil() + i as f64) * step).filter(|v| *v <= self.hi + step * 1e-9).map(|v| (v * 1e6).round() / 1e6).collect();
            if !self.root {
                if row.windows(2).any(|w| (self.at(w[1]) - self.at(w[0])).abs() < gap) {
                    break;
                }
                out = row;
            } else {
                // a fine step serves the low end only, where the scale is wide
                for v in row.into_iter().filter(|v| *v <= step * 10.0) {
                    if out.iter().all(|o| (self.at(*o) - self.at(v)).abs() >= gap) {
                        out.push(v);
                    }
                }
            }
        }
        out.sort_by(f64::total_cmp);
        out
    }
}
