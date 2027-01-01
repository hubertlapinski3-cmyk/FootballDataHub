//! Match clips: the moments of a match worth cutting out of a full recording, chosen from the event data, placed in
//! the file by the match clock on the picture (`clock`) and cut with ffmpeg (`cut`).
//!
//! The rules come from the manual "Contenu court" (`docs/CLIPS.md`): five to eight moments with an honest mark out of
//! ten and what was left out, 8 to 15 seconds each, a short title with full names that is there from the first picture, everything to read inside the safe zone, sound at -14 LUFS.

pub mod clock;
pub mod cut;
pub mod overlay;

use crate::derive::metrics::Analysis;
use crate::model::*;
use crate::recap;
use serde::Serialize;
use std::collections::HashSet;

/// Most moments ticked from the start; goals are always all ticked.
pub const PICKS: usize = 8;
/// Shortest and longest clip, in seconds.
pub const LENGTH: [f64; 2] = [8.0, 15.0];

#[derive(Debug, Clone, Serialize)]
pub struct Moment {
    /// goal, chance, save, tackle, interception, penalty, red_card or run_of_play
    pub kind: &'static str,
    pub period: u8,
    /// the match clock of the moment, in seconds
    pub clock: f64,
    /// "45+2'"
    pub minute: String,
    pub side: Side,
    pub player: String,
    /// what happened, then the minute and the match, with every name in full
    pub title: [String; 2],
    /// the short line under the title on the picture, which already has both clubs in the score
    pub strap: String,
    /// the score when the clip starts and when it ends
    pub score: [[u32; 2]; 2],
    /// out of ten; seven and more is strong
    pub mark: f64,
    /// what the mark rests on
    pub why: String,
    /// seconds of the clip before and after the moment
    pub lead: f64,
    pub tail: f64,
    /// ticked from the start
    pub pick: bool,
}

impl Moment {
    pub fn length(&self) -> f64 {
        self.lead + self.tail
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Moments {
    /// in match order
    pub list: Vec<Moment>,
    /// what is not in the list, and why
    pub left_out: Vec<String>,
}

/// Both clubs with their full names.
pub fn clubs(m: &Match) -> [String; 2] {
    [0, 1].map(|i| crate::entities::full_name(&m.teams[i].name, m.teams[i].source_id.parse().ok()))
}

/// Seconds on the match clock: the event's own minute and second, which is what the broadcast shows.
fn clock_of(e: &Event) -> f64 {
    e.minute as f64 * 60.0 + e.second as f64 + 0.5
}

pub fn moments(m: &Match, a: &Analysis) -> Moments {
    let ev = &m.events;
    let mut out: Vec<(usize, u32, Moment)> = vec![];
    let mut left_out = vec![];
    let fixture = clubs(m).join(" v ");
    let name = |side: Side, id: Option<u64>| id.and_then(|i| m.team(side).player(i)).map(|p| if p.name.trim().is_empty() { p.short.clone() } else { p.name.clone() }).unwrap_or_else(|| "Unknown".into());
    let goals: Vec<(usize, [u32; 2])> = recap::goal_actions(m, a).iter().filter_map(|k| Some((k.idx, k.score_after?))).collect();
    // the clip opens on the move that led to it, `most` seconds at the longest
    let lead = |chain: &[String], qi: usize, most: f64| -> f64 {
        let t0 = chain.iter().filter_map(|c| ev.iter().find(|e| e.id.to_string() == *c)).filter(|e| e.period == ev[qi].period).map(|e| e.t).fold(ev[qi].t, f64::min);
        (ev[qi].t - t0 + 1.5).clamp(5.0, most)
    };
    let mut add = |qi: usize, poss: u32, kind, side: Side, player: String, title: [String; 2], mark: f64, why: String, lead: f64, tail: f64| {
        let e = &ev[qi];
        let mark = (mark.clamp(1.0, 10.0) * 10.0).round() / 10.0;
        let until = |i: usize| goals.iter().rev().find(|g| g.0 < i).map_or([0, 0], |g| g.1);
        let score = [until(qi), if kind == "goal" { until(qi + 1) } else { until(qi) }];
        out.push((qi, poss, Moment { kind, period: e.period, clock: clock_of(e), minute: e.label_minute(), side, player, title, strap: format!("{} {}", e.label_minute(), m.competition).trim().to_string(), score, mark, why, lead: lead.max(LENGTH[0] - tail), tail, pick: false }));
    };

    let mut before = [0i32; 2];
    for k in recap::goal_actions(m, a) {
        let e = &ev[k.idx];
        let side = if k.own_goal { e.side.other() } else { e.side };
        let score = k.score_after.unwrap_or_default();
        let who = name(e.side, e.player);
        let line = if k.own_goal { format!("{who} own goal: {}-{}", score[0], score[1]) } else { format!("{who} makes it {}-{}", score[0], score[1]) };
        let gap = (before[side.idx()] - before[side.other().idx()]).abs();
        let turns = before[side.idx()] <= before[side.other().idx()] && gap <= 1;
        let late = e.minute >= 79;
        let mark = 8.5 + if turns { 0.5 } else { 0.0 } + if turns && late { 1.0 } else { 0.0 } - if gap >= 2 { 0.5 } else { 0.0 };
        let mut why = match k.xg {
            Some(x) => format!("goal, xG {x:.2}"),
            None => "own goal".into(),
        };
        if turns {
            why += if before[0] == before[1] { ", takes the lead" } else { ", equaliser" };
        }
        if late {
            why += ", late";
        }
        before = [score[0] as i32, score[1] as i32];
        let l = lead(&k.chain, k.idx, 9.0);
        add(k.idx, k.poss, "goal", side, who, [line, format!("{} {fixture}", e.label_minute())], mark, why, l, 6.0);
    }
    for (_, k) in recap::candidates(m, a) {
        let e = &ev[k.idx];
        let who = name(e.side, e.player);
        let xg = k.xg.unwrap_or(0.0);
        let (title, mark, why, most) = match k.kind {
            "save" => {
                let keeper = k.player.trim_start_matches('p').parse().ok();
                let ps = e.shot.as_ref().and_then(|s| s.psxg).unwrap_or(xg);
                let gk = name(e.side.other(), keeper);
                (format!("{gk} denies {who}"), 6.0 + 2.5 * ps, format!("save, the shot goes in {:.0}% of the time", ps * 100.0), 7.0)
            }
            "chance" => (format!("{who} misses a big chance"), 5.0 + 4.0 * xg, format!("chance, xG {xg:.2}"), 7.0),
            "interception" => (format!("{who} reads the pass"), 5.0 + (10.0 * k.vaep).min(2.5), format!("interception, VAEP {:.2}", k.vaep), 5.0),
            _ => (format!("{who} stops the attack"), 5.0 + (10.0 * k.vaep).min(2.5), format!("ball win, VAEP {:.2}", k.vaep), 5.0),
        };
        let l = lead(&k.chain, k.idx, most);
        let (side, player) = if k.kind == "save" { (e.side.other(), title.split(" denies ").next().unwrap_or("").to_string()) } else { (e.side, who) };
        add(k.idx, k.poss, k.kind, side, player, [title, format!("{} {fixture}", e.label_minute())], mark, why, l, 3.5);
    }
    for (i, e) in ev.iter().enumerate().filter(|(_, e)| e.period <= 4) {
        let who = name(e.side, e.player);
        let second = format!("{} {fixture}", e.label_minute());
        if e.shot.as_ref().is_some_and(|s| s.penalty && s.outcome != ShotOutcome::Goal) {
            add(i, e.possession, "penalty", e.side, who.clone(), [format!("{who} misses the penalty"), second], 8.5, "missed penalty".into(), 6.0, 5.0);
        } else if matches!(e.card, Some(CardKind::Red | CardKind::SecondYellow)) {
            // the card is written down when it is shown: the foul before it is what people want to see
            let foul = ev[..i].iter().enumerate().rev().take(40).find(|(_, f)| f.kind == Kind::Foul && f.player == e.player && !f.success && f.period == e.period && e.t - f.t < 150.0).map_or(i, |x| x.0);
            add(foul, u32::MAX - i as u32, "red_card", e.side, who.clone(), [format!("Red card: {who}"), second], 8.0, "sending-off".into(), 5.0, 9.0);
        }
    }
    // the best piece of play that led to none of these
    let mut play: Vec<(usize, f64)> = ev.iter().enumerate().filter(|(_, e)| e.period <= 4 && e.success && e.restart.is_none() && matches!(e.kind, Kind::Pass | Kind::Carry | Kind::TakeOn)).map(|(i, _)| (i, a.values.vaep_off.get(i).copied().unwrap_or(0.0))).filter(|x| x.1 >= 0.06).collect();
    play.sort_by(|a, b| b.1.total_cmp(&a.1));
    for &(i, v) in play.iter().take(6) {
        let e = &ev[i];
        let who = name(e.side, e.player);
        let what = match e.kind {
            Kind::TakeOn => "beats his man",
            Kind::Carry => "carries it forward",
            _ => "opens the defence",
        };
        add(i, e.possession, "run_of_play", e.side, who.clone(), [format!("{who} {what}"), format!("{} {fixture}", e.label_minute())], 4.5 + (15.0 * v).min(2.5), format!("{}, VAEP {v:.2}", if e.kind == Kind::Pass { "pass" } else { "dribble" }), 5.0, 5.0);
    }

    // one clip per move: the strongest stays
    out.sort_by(|a, b| b.2.mark.total_cmp(&a.2.mark).then(a.0.cmp(&b.0)));
    let mut kept: Vec<(usize, u32, Moment)> = vec![];
    let mut used = HashSet::new();
    let mut same = 0;
    for x in out {
        let clash = kept.iter().any(|k| k.2.period == x.2.period && (k.2.clock - x.2.clock).abs() < 12.0);
        if x.2.kind != "goal" && (used.contains(&x.1) || clash) {
            same += 1;
            continue;
        }
        used.insert(x.1);
        kept.push(x);
    }
    if same > 0 {
        left_out.push(format!("{same} more from moves that are already in the list"));
    }
    let shots = ev.iter().filter(|e| e.period <= 4 && e.shot.as_ref().is_some_and(|s| s.outcome != ShotOutcome::Goal && !s.penalty && s.xg_headline() < 0.3)).count();
    if shots > 0 {
        left_out.push(format!("{shots} shots with an xG under 0.30"));
    }
    let goals = kept.iter().filter(|k| k.2.kind == "goal").count();
    let mut room = PICKS.saturating_sub(goals);
    for k in kept.iter_mut() {
        k.2.pick = k.2.kind == "goal" || (k.2.mark >= 6.0 && room > 0);
        if k.2.pick && k.2.kind != "goal" {
            room -= 1;
        }
    }
    kept.sort_by_key(|k| k.0);
    Moments { list: kept.into_iter().map(|k| k.2).collect(), left_out }
}

/// The moments of a match packet, worked out offline.
pub fn from_packet(p: &std::path::Path) -> anyhow::Result<(Match, Moments)> {
    let mut m = crate::catalog::read_packet(p)?;
    let v = crate::embedded_models().apply(&mut m);
    let a = crate::derive::metrics::analyse(&m, v, crate::sim::simulate(&m, 200), crate::sim::live_curve(&m, 5.0));
    let x = moments(&m, &a);
    Ok((m, x))
}

/// One caption per network: a hook, a question, the hashtags the manual counts out for each.
pub fn captions(m: &Match, x: &Moment) -> String {
    let tag = |s: &str| format!("#{}", s.chars().filter(|c| c.is_alphanumeric()).collect::<String>());
    let ask = match x.kind {
        "goal" => "Where does this one rank?",
        "chance" | "penalty" => "Should this have gone in?",
        "save" => "Save of the match?",
        "red_card" => "Red card or not?",
        _ => "Who else saw this one?",
    };
    let tags = [tag(&x.player), tag(&m.teams[0].name), tag(&m.teams[1].name), "#football".into(), tag(if m.competition.is_empty() { "matchday" } else { &m.competition })];
    let hook = format!("{}, {}", x.title[0], x.minute);
    // 25 to 40 characters for a title on YouTube
    let long = format!("{}, {}", x.title[0], x.title[1]);
    let short = if long.chars().count() <= 40 { &long } else { &hook };
    format!(
        "TikTok\n{hook}\n{ask}\n{}\n\nInstagram\n{hook}\n{ask}\n{}\n\nYouTube Shorts\nTitle: {}\n{ask}\n{}\n\nSnapchat\n{hook} {}\n",
        tags.join(" "),
        tags.join(" "),
        short,
        tags[..4].join(" "),
        tags[..2].join(" ")
    )
}
