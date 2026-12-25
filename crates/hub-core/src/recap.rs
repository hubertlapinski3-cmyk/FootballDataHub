//! Match recap video data: the per-action export (`actions.json`, phase 1 of the recap workflow) and the
//! deterministic selection the video reads (`recap_input.json`, phase 2): best players, the player of the
//! match with a season-role outlier, key actions with their event chains, and template copy.
//!
//! No model decides who played well: everything is a rule on VAEP, xG and the scouting index. The JSON
//! matches `RecapInput` in `video/src/recap/types.ts`; the Remotion project in `video/` renders it.
//! Coordinates stay in the model's convention (each row in its acting team's attacking direction), which
//! the video calls `coords: "attacking"`.

use crate::catalog::{LeagueFilter, ScoutIndex, ScoutRole};
use crate::derive::metrics::Analysis;
use crate::model::*;
use crate::theme::MatchTheme;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;

/// Most key actions a vertical short carries (about 60 s with reactions).
pub const MAX_KEY_ACTIONS: usize = 4;
/// Longest event chain replayed on the board.
const MAX_CHAIN: usize = 6;

#[derive(Debug, Clone, Serialize)]
pub struct ActionRow {
    pub id: String,
    pub period: u8,
    /// seconds from the start of the period
    pub t: f64,
    /// display minute (1-based, as on the match clock)
    pub minute: u32,
    pub side: &'static str,
    pub player: Option<String>,
    pub kind: &'static str,
    pub success: bool,
    pub x: f64,
    pub y: f64,
    pub end_x: Option<f64>,
    pub end_y: Option<f64>,
    pub possession: u32,
    pub sequence: u32,
    pub vaep_off: f64,
    pub vaep_def: f64,
    pub xt_added: f64,
    pub xg: Option<f64>,
    pub psxg: Option<f64>,
    pub goal: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own_goal: bool,
    /// Shots only: what the 3D finish needs to be staged as it happened.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub shot: Option<ShotDetail>,
    /// a headed pass
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub head: bool,
    /// corner, free_kick, penalty, throw_in, goal_kick or kick_off
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restart: Option<&'static str>,
}

/// How a shot was struck and where it went, as the provider recorded it.
#[derive(Debug, Clone, Serialize)]
pub struct ShotDetail {
    /// goal, saved, off_target, woodwork or blocked
    pub outcome: &'static str,
    /// right, left, head or other
    pub body: &'static str,
    /// -1 right post .. +1 left post, seen by the shooter
    pub goal_u: Option<f64>,
    /// 0 ground .. 1 crossbar
    pub goal_z: Option<f64>,
    pub penalty: bool,
    pub first_time: bool,
}

fn shot_detail(s: &ShotInfo) -> ShotDetail {
    ShotDetail {
        outcome: match s.outcome {
            ShotOutcome::Goal => "goal",
            ShotOutcome::Saved => "saved",
            ShotOutcome::OffTarget => "off_target",
            ShotOutcome::Woodwork => "woodwork",
            ShotOutcome::Blocked => "blocked",
        },
        body: match s.body {
            Body::Right => "right",
            Body::Left => "left",
            Body::Head => "head",
            Body::Other => "other",
        },
        goal_u: s.goal_u.map(r3),
        goal_z: s.goal_z.map(r3),
        penalty: s.penalty,
        first_time: s.first_time,
    }
}

fn restart_str(r: Restart) -> &'static str {
    match r {
        Restart::Corner => "corner",
        Restart::FreeKick => "free_kick",
        Restart::ThrowIn => "throw_in",
        Restart::GoalKick => "goal_kick",
        Restart::KickOff => "kick_off",
        Restart::Penalty => "penalty",
    }
}

fn side_str(s: Side) -> &'static str {
    match s {
        Side::Home => "home",
        Side::Away => "away",
    }
}

fn kind_str(k: Kind) -> &'static str {
    match k {
        Kind::Pass => "pass",
        Kind::Carry => "carry",
        Kind::TakeOn => "take_on",
        Kind::Shot => "shot",
        Kind::Tackle => "tackle",
        Kind::Interception => "interception",
        Kind::Recovery => "recovery",
        Kind::Clearance => "clearance",
        Kind::Block => "block",
        Kind::Foul => "foul",
        Kind::Aerial => "aerial",
        Kind::Save => "save",
        Kind::Claim => "claim",
        Kind::Sweeper => "sweeper",
        Kind::Dispossessed => "dispossessed",
        Kind::BadTouch => "bad_touch",
        Kind::Error => "error",
        Kind::Challenge => "challenge",
        Kind::BallTouch => "ball_touch",
        Kind::Card => "card",
        Kind::SubOff => "sub_off",
        Kind::SubOn => "sub_on",
        Kind::Other => "other",
    }
}

pub fn pid(id: u64) -> String {
    format!("p{id}")
}

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn period_start(m: &Match, period: u8) -> f64 {
    m.periods.iter().find(|p| p.period == period).map(|p| p.start_t).unwrap_or(0.0)
}

/// One row per on-ball event with its own value: VAEP (offensive, defensive), xT added, xG and PSxG.
pub fn actions(m: &Match, a: &Analysis) -> Vec<ActionRow> {
    let v = &a.values;
    let at = |xs: &Vec<f64>, i: usize| xs.get(i).copied().unwrap_or(0.0);
    m.events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind.is_on_ball() && e.period <= 4)
        .map(|(i, e)| ActionRow {
            id: e.id.to_string(),
            period: e.period,
            t: r3(e.t - period_start(m, e.period)),
            minute: e.minute + 1,
            side: side_str(e.side),
            player: e.player.map(pid),
            kind: kind_str(e.kind),
            success: e.success,
            x: r3(e.x),
            y: r3(e.y),
            end_x: e.end_x.map(r3),
            end_y: e.end_y.map(r3),
            possession: e.possession,
            sequence: e.sequence,
            vaep_off: r3(at(&v.vaep_off, i)),
            vaep_def: r3(at(&v.vaep_def, i)),
            xt_added: r3(at(&v.xt_added, i)),
            xg: e.shot.as_ref().map(|s| r3(s.xg_headline())),
            psxg: e.shot.as_ref().and_then(|s| s.psxg).map(r3),
            goal: e.shot.as_ref().map(|s| s.outcome == ShotOutcome::Goal && !s.own_goal).unwrap_or(false),
            own_goal: e.shot.as_ref().is_some_and(|s| s.own_goal),
            shot: e.shot.as_ref().map(shot_detail),
            head: e.pass.as_ref().map(|p| p.head).unwrap_or(false),
            restart: e.restart.map(restart_str),
        })
        .collect()
}

// ---------------------------------------------------------------- kits
fn hex(c: &str) -> (f64, f64, f64) {
    let c = c.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(c.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128) as f64;
    (p(0), p(2), p(4))
}
fn cdist(a: &str, b: &str) -> f64 {
    let (x, y) = (hex(a), hex(b));
    ((x.0 - y.0).powi(2) + (x.1 - y.1).powi(2) + (x.2 - y.2).powi(2)).sqrt()
}
fn darker(c: &str, k: f64) -> String {
    let (r, g, b) = hex(c);
    format!("#{:02x}{:02x}{:02x}", (r * k) as u8, (g * k) as u8, (b * k) as u8)
}
const KEEPER: [&str; 5] = ["#2f8a4a", "#f29a1e", "#e8d23a", "#7a3fb0", "#1fb0c0"];
/// National teams have no crest or override colour in the theme: their usual home colours (shirt, number and trim,
/// shorts, socks), so a recap does not dress them in the default palette.
const NATIONS: [(&str, [&str; 4]); 24] = [
    ("Spain", ["#c8102e", "#ffc72c", "#14234b", "#c8102e"]),
    ("England", ["#f4f5f7", "#14234b", "#14234b", "#f4f5f7"]),
    ("Germany", ["#f4f5f7", "#111318", "#111318", "#f4f5f7"]),
    ("France", ["#1f3a8a", "#f4f5f7", "#f4f5f7", "#c8102e"]),
    ("Italy", ["#1e63c4", "#f4f5f7", "#f4f5f7", "#1e63c4"]),
    ("Portugal", ["#b5121b", "#f4f5f7", "#0f6b3a", "#b5121b"]),
    ("Netherlands", ["#f36c21", "#111318", "#f36c21", "#f36c21"]),
    ("Belgium", ["#b5121b", "#ffcf33", "#111318", "#b5121b"]),
    ("Croatia", ["#d3202f", "#f4f5f7", "#f4f5f7", "#1e4fa3"]),
    ("Denmark", ["#c8102e", "#f4f5f7", "#f4f5f7", "#c8102e"]),
    ("Switzerland", ["#d3202f", "#f4f5f7", "#f4f5f7", "#d3202f"]),
    ("Austria", ["#d3202f", "#f4f5f7", "#f4f5f7", "#d3202f"]),
    ("Poland", ["#f4f5f7", "#d3202f", "#d3202f", "#f4f5f7"]),
    ("Scotland", ["#16264f", "#f4f5f7", "#f4f5f7", "#16264f"]),
    ("Wales", ["#c8102e", "#f4f5f7", "#c8102e", "#c8102e"]),
    ("Turkey", ["#c8102e", "#f4f5f7", "#c8102e", "#c8102e"]),
    ("Ukraine", ["#ffd33a", "#1e63c4", "#ffd33a", "#ffd33a"]),
    ("Sweden", ["#ffd33a", "#1b4f9c", "#1b4f9c", "#ffd33a"]),
    ("Norway", ["#c8102e", "#f4f5f7", "#16264f", "#16264f"]),
    ("Brazil", ["#ffdc3a", "#0f7a45", "#1e4fa3", "#f4f5f7"]),
    ("Argentina", ["#8ec5ee", "#111318", "#111318", "#f4f5f7"]),
    ("Morocco", ["#b5121b", "#f4f5f7", "#0f6b3a", "#b5121b"]),
    ("Japan", ["#1f3f9e", "#f4f5f7", "#f4f5f7", "#1f3f9e"]),
    ("USA", ["#f4f5f7", "#16264f", "#16264f", "#f4f5f7"]),
];

/// Plain kit colours from the match theme (never crests or kit designs); keepers get the palette colour
/// furthest from both shirts.
fn kits(th: &MatchTheme, names: [&str; 2]) -> [Value; 2] {
    // only where the theme had nothing to go on, and only when the two shirts stay easy to tell apart
    let nation = |s: Side| (["default", "fallback-set"].contains(&th.team(s).source.as_str())).then(|| NATIONS.iter().find(|n| n.0.eq_ignore_ascii_case(names[s.idx()]))).flatten().map(|n| n.1);
    let mut nat = [nation(Side::Home), nation(Side::Away)];
    let shirt = |s: Side, n: &[Option<[&str; 4]>; 2]| n[s.idx()].map_or(th.team(s).primary.clone(), |k| k[0].to_string());
    if cdist(&shirt(Side::Home, &nat), &shirt(Side::Away, &nat)) < 110.0 {
        nat[1] = None;
        if cdist(&shirt(Side::Home, &nat), &shirt(Side::Away, &nat)) < 110.0 {
            nat[0] = None;
        }
    }
    let shirts = [shirt(Side::Home, &nat), shirt(Side::Away, &nat)];
    let mut used: Vec<String> = shirts.to_vec();
    [Side::Home, Side::Away].map(|s| {
        let t = th.team(s);
        let gk = KEEPER.iter().max_by(|a, b| used.iter().map(|u| cdist(a, u)).fold(f64::MAX, f64::min).total_cmp(&used.iter().map(|u| cdist(b, u)).fold(f64::MAX, f64::min))).unwrap().to_string();
        used.push(gk.clone());
        let kit = match nat[s.idx()] {
            Some([shirt, trim, shorts, socks]) => json!({ "shirt": shirt, "trim": trim, "shorts": shorts, "socks": socks, "pattern": "plain" }),
            None => json!({ "shirt": t.primary, "trim": t.on_primary, "shorts": darker(&t.primary, 0.55), "socks": t.primary, "pattern": "plain" }),
        };
        json!({
            "kit": kit,
            "keeper": { "shirt": gk, "trim": "#101418", "shorts": "#101418", "socks": gk },
        })
    })
}

/// Hair and face for a puppet, chosen from the player id so it never changes between runs. These are house
/// caricatures, not likenesses.
pub(crate) fn look(id: u64) -> Value {
    // short hair most often; bald and long are the exceptions, as in any squad
    const HAIR: [&str; 12] = ["short", "side", "curly", "short", "side", "curly", "short", "side", "short", "bun", "long", "none"];
    const COL: [&str; 7] = ["#1e1612", "#3a2a1c", "#6a4a2a", "#b07040", "#d8c08a", "#140e0c", "#8a5a2a"];
    let h = id.wrapping_mul(2654435761) >> 7;
    let mut v = json!({ "hair": HAIR[(h % 12) as usize], "hairColor": COL[((h / 12) % 7) as usize] });
    if (h / 84) % 6 == 0 {
        v["facial"] = json!("moustache");
    }
    v
}

fn pos(r: Role) -> &'static str {
    match r {
        Role::Goalkeeper => "GK",
        Role::Defender => "DF",
        Role::Midfielder => "MF",
        Role::Forward => "FW",
    }
}

// ---------------------------------------------------------------- key actions
#[derive(Debug, Clone, Serialize)]
pub struct KeyAction {
    pub id: String,
    pub kind: &'static str,
    pub minute: u32,
    pub side: &'static str,
    pub player: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assist: Option<String>,
    pub chain: Vec<String>,
    pub vaep: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xg: Option<f64>,
    /// scored by a player of the other team; `side` is the team it counts for
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own_goal: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_after: Option<[u32; 2]>,
    #[serde(skip)]
    pub(crate) idx: usize,
    #[serde(skip)]
    pub(crate) poss: u32,
}

fn val(a: &Analysis, i: usize) -> f64 {
    a.values.vaep_off.get(i).copied().unwrap_or(0.0) + a.values.vaep_def.get(i).copied().unwrap_or(0.0)
}

/// The run of own-team on-ball events that led to shot `qi`, oldest first, at most `MAX_CHAIN`.
fn lead_up(m: &Match, a: &Analysis, qi: usize) -> Vec<usize> {
    let ev = &m.events;
    let mut out: Vec<usize> = match a.possessions.iter().find(|p| p.shots.contains(&qi)) {
        Some(p) => p.idx.iter().copied().filter(|&q| q <= qi && matches!(ev[q].kind, Kind::Pass | Kind::Carry | Kind::TakeOn | Kind::Shot | Kind::Recovery | Kind::Interception | Kind::Tackle)).collect(),
        None => vec![qi],
    };
    if !out.contains(&qi) {
        out.push(qi);
    }
    if out.len() > MAX_CHAIN {
        out = out[out.len() - MAX_CHAIN..].to_vec();
    }
    out
}

/// What the attacking team did in the 12 seconds before an opponent put the ball into his own net, then that touch.
fn pressure(m: &Match, qi: usize, side: Side) -> Vec<usize> {
    let ev = &m.events;
    let mut out: Vec<usize> = (0..qi)
        .rev()
        .take(12)
        .take_while(|&q| ev[q].period == ev[qi].period && ev[qi].t - ev[q].t <= 12.0)
        .filter(|&q| ev[q].side == side && matches!(ev[q].kind, Kind::Pass | Kind::Carry | Kind::TakeOn))
        .take(MAX_CHAIN - 1)
        .collect();
    out.reverse();
    out.push(qi);
    out
}

/// Every goal in order, own goals too, for the team they count for.
pub(crate) fn goal_actions(m: &Match, a: &Analysis) -> Vec<KeyAction> {
    let ev = &m.events;
    let mut score = [0u32; 2];
    let mut out: Vec<KeyAction> = vec![];
    for (side, e) in m.goals_timeline() {
        score[side.idx()] += 1;
        let sh = e.shot.as_ref().unwrap();
        let Some(qi) = ev.iter().position(|x| x.id == e.id) else { continue };
        let origin = a.goals.iter().find(|g| g.shot == qi).filter(|_| !sh.own_goal);
        let mut chain: Vec<usize> = match origin {
            Some(g) => g.chain.clone(),
            None if sh.own_goal => pressure(m, qi, side),
            None => lead_up(m, a, qi),
        };
        if !chain.contains(&qi) {
            chain.push(qi);
        }
        if chain.len() > MAX_CHAIN {
            chain = chain[chain.len() - MAX_CHAIN..].to_vec();
        }
        let Some(p) = e.player else { continue };
        out.push(KeyAction {
            id: format!("g{}", out.len() + 1),
            kind: "goal",
            minute: e.minute + 1,
            side: side_str(side),
            player: pid(p),
            assist: origin.and_then(|g| g.assist).map(pid),
            chain: chain.iter().map(|&q| ev[q].id.to_string()).collect(),
            vaep: r3(val(a, qi)),
            xg: (!sh.own_goal).then(|| r3(sh.xg_headline())),
            own_goal: sh.own_goal,
            score_after: Some(score),
            idx: qi,
            poss: e.possession,
        });
    }
    out
}

/// Big chances, saves and defensive actions worth showing, best first, each with its weight.
pub(crate) fn candidates(m: &Match, a: &Analysis) -> Vec<(f64, KeyAction)> {
    let ev = &m.events;
    let mut cand: Vec<(f64, KeyAction)> = vec![];
    for (qi, e) in ev.iter().enumerate() {
        if e.period > 4 {
            continue;
        }
        let Some(p) = e.player else { continue };
        if let Some(sh) = &e.shot {
            if sh.outcome == ShotOutcome::Goal || sh.own_goal || sh.penalty {
                continue;
            }
            let xg = sh.xg_headline();
            // a save: the keeper's event right after an on-target shot with a high PSxG
            let save = ev.iter().enumerate().skip(qi + 1).take(4).find(|(_, x)| x.side != e.side && x.kind == Kind::Save);
            if let (ShotOutcome::Saved, Some((si, s)), Some(ps)) = (sh.outcome, save, sh.psxg) {
                if ps >= 0.3 {
                    if let Some(k) = s.player {
                        let mut chain = lead_up(m, a, qi);
                        chain.push(si);
                        if chain.len() > MAX_CHAIN {
                            chain = chain[chain.len() - MAX_CHAIN..].to_vec();
                        }
                        cand.push((ps + 0.05, KeyAction { id: String::new(), kind: "save", minute: e.minute + 1, side: side_str(s.side), player: pid(k), assist: None, chain: chain.iter().map(|&q| ev[q].id.to_string()).collect(), vaep: r3(val(a, si)), xg: Some(r3(xg)), own_goal: false, score_after: None, idx: qi, poss: e.possession }));
                        continue;
                    }
                }
            }
            if xg >= 0.3 {
                let assist = e.related.and_then(|r| ev.iter().find(|x| x.id == r)).and_then(|x| x.player).map(pid);
                cand.push((xg, KeyAction { id: String::new(), kind: "chance", minute: e.minute + 1, side: side_str(e.side), player: pid(p), assist, chain: lead_up(m, a, qi).iter().map(|&q| ev[q].id.to_string()).collect(), vaep: r3(val(a, qi)), xg: Some(r3(xg)), own_goal: false, score_after: None, idx: qi, poss: e.possession }));
            }
        } else if matches!(e.kind, Kind::Tackle | Kind::Interception | Kind::Block) && e.success {
            let v = a.values.vaep_def.get(qi).copied().unwrap_or(0.0);
            if v >= 0.08 {
                // the other team's last touches before the ball was won, then the win itself
                let mut chain: Vec<usize> = (qi.saturating_sub(4)..qi).filter(|&q| ev[q].side != e.side && matches!(ev[q].kind, Kind::Pass | Kind::Carry | Kind::TakeOn)).collect();
                chain.push(qi);
                let kind = if e.kind == Kind::Interception { "interception" } else { "tackle" };
                cand.push((v * 2.5, KeyAction { id: String::new(), kind, minute: e.minute + 1, side: side_str(e.side), player: pid(p), assist: None, chain: chain.iter().map(|&q| ev[q].id.to_string()).collect(), vaep: r3(v), xg: None, own_goal: false, score_after: None, idx: qi, poss: e.possession }));
            }
        }
    }
    cand.sort_by(|a, b| b.0.total_cmp(&a.0));
    cand
}

/// Every goal, then the highest-value big chances, saves and defensive actions, one per possession,
/// both halves kept where possible.
pub fn key_actions(m: &Match, a: &Analysis) -> Vec<KeyAction> {
    let ev = &m.events;
    let mut out = goal_actions(m, a);
    let goals = out.len();
    let cand = candidates(m, a);
    let mut used: HashSet<u32> = out.iter().map(|k| k.poss).collect();
    let room = MAX_KEY_ACTIONS.saturating_sub(goals);
    let mut picked: Vec<KeyAction> = vec![];
    // first pass: one per half where both halves have a candidate
    for half in [1u8, 2] {
        if picked.len() < room && !out.iter().chain(picked.iter()).any(|k| ev[k.idx].period == half) {
            if let Some((_, k)) = cand.iter().find(|(_, k)| ev[k.idx].period == half && !used.contains(&k.poss)) {
                used.insert(k.poss);
                picked.push(k.clone());
            }
        }
    }
    for (_, k) in &cand {
        if picked.len() >= room {
            break;
        }
        if used.insert(k.poss) {
            picked.push(k.clone());
        }
    }
    out.extend(picked);
    out.sort_by_key(|k| k.idx);
    let mut n = 0;
    for k in out.iter_mut() {
        if k.id.is_empty() {
            n += 1;
            k.id = format!("k{n}");
        }
    }
    out
}

// ---------------------------------------------------------------- player of the match
struct Rated {
    id: u64,
    side: Side,
    vaep: f64,
    goals: usize,
    minutes: f64,
}

/// Season-role percentile outliers for one match: the metric where the match per-90 value ranks highest
/// in the player's role pool (at least 90th percentile), or none.
fn outlier(p: &crate::derive::metrics::PlayerStats, player: &Player, ix: &ScoutIndex, league: LeagueFilter) -> Option<Value> {
    if p.minutes < 45.0 {
        return None;
    }
    let role = ScoutRole::from_position(&player.position, player.role);
    let pool = ix.pool(Some(role), league, ix.pool_minutes);
    if pool.len() < 20 {
        return None;
    }
    let per90 = |x: f64| x * 90.0 / p.minutes.max(1.0);
    let cands = [
        ("VAEP", per90(p.vaep_off + p.vaep_def), "VAEP"),
        ("xG", per90(p.xg), "xG"),
        ("Inferred xA", per90(p.inferred_xa), "xA"),
        ("Positive xT", per90(p.positive_xt), "xT"),
        ("Progressive actions", per90((p.progressive_passes + p.progressive_carries) as f64), "progressive actions"),
        ("Defensive actions", per90(p.def_actions as f64), "defensive actions"),
        ("Take-ons won", per90(p.take_ons.0 as f64), "take-ons won"),
        ("Saves", per90(p.saves as f64), "saves"),
    ];
    let best = cands.iter().map(|(l, v, name)| (ix.percentile(l, *v, &pool), *v, *name)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    if best.0 < 90.0 {
        return None;
    }
    let role_name = match role {
        ScoutRole::GK => "goalkeepers",
        ScoutRole::CB => "centre-backs",
        ScoutRole::FB => "full-backs",
        ScoutRole::CM => "central midfielders",
        ScoutRole::AM => "attacking midfielders",
        ScoutRole::W => "wingers",
        ScoutRole::FW => "strikers",
    };
    Some(json!({ "metric": format!("{} per 90", best.2), "value": format!("{:.2}", best.1), "pct": best.0.round().min(99.0) as u32, "baseline": role_name }))
}

// ---------------------------------------------------------------- the whole input
/// The video's input: match, players with formation slots (their average position), the actions the key
/// action chains use, the recap selection and template copy. `scout` adds the season-role outlier.
pub fn input(m: &Match, a: &Analysis, th: &MatchTheme, scout: Option<&ScoutIndex>) -> Value {
    let kas = key_actions(m, a);
    let want: HashSet<&String> = kas.iter().flat_map(|k| k.chain.iter()).collect();
    let rows: Vec<ActionRow> = actions(m, a).into_iter().filter(|r| want.contains(&r.id)).collect();
    let k = kits(th, [&m.team(Side::Home).name, &m.team(Side::Away).name]);
    let teams = [Side::Home, Side::Away].map(|s| {
        let t = m.team(s);
        let short: String = if t.short_name.chars().count() <= 4 { t.short_name.to_uppercase() } else { t.name.chars().filter(|c| c.is_alphabetic()).take(3).collect::<String>().to_uppercase() };
        let mut v = k[s.idx()].clone();
        v["name"] = json!(t.name);
        v["short"] = json!(short);
        v
    });
    let mut players = vec![];
    for s in Side::both() {
        for p in &m.team(s).players {
            if p.on_t.is_nan() {
                continue;
            }
            let st = a.player(p.id);
            let slot = st.map(|x| [r3(x.avg_x.clamp(3.0, 102.0)), r3(x.avg_y.clamp(3.0, 65.0))]).unwrap_or([52.5, 34.0]);
            let on = [p.on_t / 60.0, p.off_t.map(|t| t / 60.0).unwrap_or(999.0)];
            players.push(json!({ "id": pid(p.id), "name": p.name, "short": p.short, "number": p.shirt, "side": side_str(s), "pos": pos(p.role), "slot": slot, "on": [r3(on[0]), r3(on[1])], "look": known_look(p.id, &p.name).unwrap_or_else(|| look(p.id)) }));
        }
    }
    // ratings: total VAEP, at least 30 minutes; a brace within 0.15 of the top takes player of the match
    let mut rated: Vec<Rated> = a.players.iter().filter_map(|p| Some(Rated { id: p.id, side: p.side?, vaep: p.vaep_off + p.vaep_def, goals: p.goals, minutes: p.minutes })).filter(|r| r.minutes >= 30.0).collect();
    rated.sort_by(|x, y| y.vaep.total_cmp(&x.vaep));
    let top = rated.first().map(|r| r.vaep).unwrap_or(0.0);
    let potm = rated.iter().find(|r| r.goals >= 2 && top - r.vaep <= 0.15).or(rated.first());
    let league = crate::catalog::League::from_competition(&m.competition).map(LeagueFilter::One).unwrap_or(LeagueFilter::Top5);
    let potm_v = potm.map(|r| {
        let st = a.player(r.id).unwrap();
        let (_, pl) = m.find_player(r.id).unwrap();
        let stats: Vec<[String; 2]> = if st.goals > 0 {
            vec![["Goals".into(), st.goals.to_string()], ["xG".into(), format!("{:.2}", st.xg)], ["Value in goals".into(), format!("{:+.2}", r.vaep)]]
        } else if pl.role == Role::Goalkeeper {
            vec![["Saves".into(), st.saves.to_string()], ["Claims".into(), st.claims.to_string()], ["Value in goals".into(), format!("{:+.2}", r.vaep)]]
        } else {
            vec![["Key passes".into(), st.key_passes.to_string()], ["xT".into(), format!("{:.2}", st.positive_xt)], ["Value in goals".into(), format!("{:+.2}", r.vaep)]]
        };
        let mut v = json!({ "player": pid(r.id), "vaep": r3(r.vaep), "stats": stats });
        if let Some(o) = scout.and_then(|ix| outlier(st, pl, ix, league)) {
            v["outlier"] = o;
        }
        v
    });
    let best: Vec<Value> = rated.iter().take(3).map(|r| json!({ "player": pid(r.id), "vaep": r3(r.vaep) })).collect();
    let mut quiet: Vec<&Rated> = rated.iter().filter(|r| r.minutes >= 45.0).collect();
    quiet.reverse();
    let quiet: Vec<Value> = quiet.iter().take(2).map(|r| json!({ "player": pid(r.id), "vaep": r3(r.vaep) })).collect();
    let score = [m.team(Side::Home).score, m.team(Side::Away).score];
    let copy = copy(m, &kas, potm.map(|r| r.id), &rated);
    let _ = potm.map(|r| r.side);
    json!({
        "input": {
            "match": {
                "id": m.id,
                "competition": if m.competition.is_empty() { "Match".to_string() } else { m.competition.clone() },
                "season": m.season,
                "matchday": 0,
                "date": m.date,
                "home": teams[0],
                "away": teams[1],
                "score": score,
                "coords": "attacking",
            },
            "players": players,
            "actions": rows,
            "recap": { "player_of_match": potm_v, "best": best, "quiet": quiet, "key_actions": kas, "score_before": [0, 0] },
            "copy": copy,
            "credit": format!("Data: {} / Opta. Positions reconstructed from event data.", if m.source.eq_ignore_ascii_case("statsbomb") { "StatsBomb" } else { "WhoScored" }),
        }
    })
}

/// Template copy, every number taken from the data (the writer agent can replace it later).
fn copy(m: &Match, kas: &[KeyAction], potm: Option<u64>, rated: &[Rated]) -> Value {
    let name = |id: &str| -> String {
        id.strip_prefix('p').and_then(|x| x.parse::<u64>().ok()).and_then(|i| m.find_player(i)).map(|(_, p)| p.short.clone()).unwrap_or_else(|| "Unknown".into())
    };
    let (h, aw) = (m.team(Side::Home), m.team(Side::Away));
    let mut scorers: Vec<(u64, usize)> = vec![];
    for (_, e) in m.goals_timeline() {
        if let (Some(p), false) = (e.player, e.shot.as_ref().unwrap().own_goal) {
            match scorers.iter_mut().find(|x| x.0 == p) {
                Some(x) => x.1 += 1,
                None => scorers.push((p, 1)),
            }
        }
    }
    let multi = scorers.iter().max_by_key(|x| x.1).filter(|x| x.1 >= 2);
    let (winner, loser) = if h.score > aw.score { (h, aw) } else { (aw, h) };
    let headline = match multi {
        Some((p, n)) => format!("{} {} for {}", m.find_player(*p).map(|x| x.1.short.clone()).unwrap_or_default(), if *n >= 3 { "hat-trick" } else { "double" }, m.find_player(*p).map(|x| m.team(x.0).name.clone()).unwrap_or_default()),
        None if h.score == aw.score => format!("{} and {} draw {}-{}", h.name, aw.name, h.score, aw.score),
        // the last goal decided it, late on: that is the story
        None if winner.score == loser.score + 1 && kas.iter().rev().find(|k| k.kind == "goal").is_some_and(|k| !k.own_goal && k.minute >= 80 && k.score_after == Some([h.score, aw.score].map(|x| x as _)) && (k.side == "home") == (h.score > aw.score)) => {
            let k = kas.iter().rev().find(|k| k.kind == "goal").unwrap();
            format!("{} wins it in minute {}", name(&k.player), k.minute)
        }
        None => format!("{} beat {} {}-{}", winner.name, loser.name, winner.score, loser.score),
    };
    let actions: Vec<Value> = kas
        .iter()
        .map(|k| {
            let who = name(&k.player);
            let (cap, vo) = match k.kind {
                "goal" if k.own_goal => {
                    let s = k.score_after.unwrap_or([0, 0]);
                    (format!("{who} into his own net"), format!("{} minutes. An own goal by {} makes it {}-{}.", k.minute, who, s[0], s[1]))
                }
                "goal" => {
                    let s = k.score_after.unwrap_or([0, 0]);
                    let cap = match &k.assist {
                        Some(a) => format!("{} sets up {}", name(a), who),
                        None => format!("{who} scores"),
                    };
                    (cap, format!("{} minutes. {} makes it {}-{}.", k.minute, who, s[0], s[1]))
                }
                "chance" => (format!("{who} misses a big chance"), format!("{} minutes. A big chance for {}, but it stays out.", k.minute, who)),
                "save" => (format!("{who} with the save"), format!("{} minutes. {} gets down to save it.", k.minute, who)),
                _ => (format!("{who} wins it back"), format!("{} minutes. {} wins the ball back.", k.minute, who)),
            };
            json!({ "id": k.id, "caption": cap, "voiceover": vo })
        })
        .collect();
    let _ = rated;
    json!({
        "headline": headline,
        "hook_vo": format!("{} {}, {} {}.", h.name, h.score, aw.name, aw.score),
        "actions": actions,
        "potm_line": potm.map(|p| format!("Player of the match: {}.", m.find_player(p).map(|x| x.1.short.clone()).unwrap_or_default())),
    })
}

/// Writes `actions.json` (every on-ball event with its values) and `recap_input.json` (the video props).
pub fn write(m: &Match, a: &Analysis, th: &MatchTheme, scout: Option<&ScoutIndex>, dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("actions.json"), serde_json::to_string(&actions(m, a))?)?;
    std::fs::write(dir.join("recap_input.json"), serde_json::to_string_pretty(&input(m, a, th, scout))?)?;
    Ok(())
}

// ---------------------------------------------------------------- looks and portraits
fn words(s: &str) -> Vec<String> {
    crate::reep::norm(s).split_whitespace().map(str::to_string).collect()
}
/// Same surname, so an id that another provider uses for somebody else never dresses the wrong player.
pub(crate) fn same_player(ours: &str, theirs: &str) -> bool {
    let theirs = words(theirs);
    words(ours).last().is_some_and(|w| w.chars().count() >= 3 && theirs.contains(w))
}
/// The hand-written haircut, beard and face shape of a known player (`looks.json`).
fn known_look(id: u64, name: &str) -> Option<Value> {
    static LOOKS: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| serde_json::from_str(include_str!("looks.json")).expect("looks.json"));
    let e = &LOOKS["players"][id.to_string()];
    same_player(name, e["name"].as_str()?).then(|| e["look"].clone())
}

/// Puts the hand-written looks on a recap input that was built before they existed. Returns how many players changed.
pub fn add_looks(v: &mut Value) -> usize {
    let Some(players) = v["input"]["players"].as_array_mut() else { return 0 };
    let mut n = 0;
    for p in players {
        let known = p["id"].as_str().and_then(|i| i.trim_start_matches('p').parse().ok()).and_then(|i| known_look(i, p["name"].as_str().unwrap_or("")));
        if let Some(k) = known.filter(|k| *k != p["look"]) {
            p["look"] = k;
            n += 1;
        }
    }
    n
}
/// Adds what the portrait cache knows (`<data>/portraits/index.json`, one photo per WhoScored player id) to a recap
/// input: hair, beard and skin tone for the cartoon figure, and the untouched photo for the flat name strips when its
/// licence is known.
/// Only a safe match with its file present counts, and the names must agree, because ids from another provider can
/// collide. Returns how many players got a photo.
pub fn add_portraits(v: &mut Value, dir: &Path) -> usize {
    let Some(index) = std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return 0 };
    let Some(players) = v["input"]["players"].as_array_mut() else { return 0 };
    let mut n = 0;
    for p in players {
        let id = p["id"].as_str().unwrap_or("").trim_start_matches('p').to_string();
        // StatsBomb players are stored apart from WhoScored ones, 10^12 higher
        let keys = [id.clone(), id.parse::<u64>().map(|i| (i + 1_000_000_000_000).to_string()).unwrap_or_default()];
        let ours = p["name"].as_str().unwrap_or("").to_string();
        let Some(e) = keys.iter().map(|k| &index["players"][k]).find(|e| e["name"].as_str().is_some_and(|n| same_player(&ours, n))) else { continue };
        let Some(file) = e["file"].as_str() else { continue };
        // a bare file name: the index never points outside its own folder
        if e["status"] != "ok" || file.contains(['/', '\\']) || !dir.join(file).is_file() {
            continue;
        }
        n += 1;
        // the photo itself is only shown when its licence is known, with the credit; otherwise it is a reference for the figure
        if let (Some(licence), Some(uri)) = (e["licence"].as_str(), crate::render::crest_data_uri(&dir.join(file))) {
            p["portrait"] = json!(uri);
            p["portraitCredit"] = json!([e["author"].as_str().unwrap_or(""), licence].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", "));
        }
        let l = &e["look"];
        if !l.is_object() {
            continue;
        }
        if !p["look"].is_object() {
            p["look"] = json!({});
        }
        // a hand-written look knows the haircut and beard better than a measurement of the photo; the skin tone is the photo's
        let known = id.parse().ok().and_then(|i| known_look(i, p["name"].as_str().unwrap_or("")));
        let by_hand = known.is_some();
        if let Some(k) = known {
            p["look"] = k;
        }
        let look = &mut p["look"];
        look.as_object_mut().unwrap().remove("facial");
        for (from, to) in [("skin", "skin"), ("hair", "hairColor")] {
            if let Some(c) = l[from].as_str().filter(|c| c.len() == 7 && c.starts_with('#')) {
                if to == "skin" || !by_hand {
                    look[to] = json!(c);
                }
            }
        }
        if by_hand {
            continue;
        }
        if let Some(cut) = l["cut"].as_str() {
            look["hair"] = json!(match (cut, l["long"] == true, l["volume"].as_f64().unwrap_or(0.35)) {
                ("bald", ..) => "none",
                (_, true, _) => "long",
                ("full", ..) => "curly",
                (_, _, v) if v < 0.25 => "fade",
                (_, _, v) if v > 0.38 => "quiff",
                _ => "short",
            });
        }
        look["beard"] = json!(l["beard"].as_f64().filter(|b| *b >= 0.25).unwrap_or(0.0).min(1.0));
    }
    n
}
