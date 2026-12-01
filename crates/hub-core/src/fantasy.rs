//! Fantasy scouting for the 2026/27 Official Bundesliga Fantasy Manager: the position-scaled point matrix, a scorer
//! that turns one parsed match into per-player counts and points, season aggregation with floor and ceiling per 90, the
//! buy score (form, rolling five matches, the next three opponents), the Star player multiplier, squad rules and the
//! automatic top eleven.
//!
//! Counts are taken from the ingested events (WhoScored/Opta). Where an event does not carry what a rule needs, the
//! nearest event is used and the choice is written next to the rule in `score_match`.

use crate::derive::metrics::player_minutes;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pos {
    GK,
    DEF,
    MID,
    FOR,
}

impl Pos {
    pub const ALL: [Pos; 4] = [Pos::GK, Pos::DEF, Pos::MID, Pos::FOR];
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn label(self) -> &'static str {
        ["GK", "DEF", "MID", "FOR"][self.idx()]
    }
    pub fn from_role(r: Role) -> Pos {
        match r {
            Role::Goalkeeper => Pos::GK,
            Role::Defender => Pos::DEF,
            Role::Midfielder => Pos::MID,
            Role::Forward => Pos::FOR,
        }
    }
}

/// Where a rule's points show in the point-source panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    GoalsAssists,
    ShotsChances,
    PassingDuels,
    DefenseCs,
    Deductions,
}

impl Panel {
    pub const ALL: [Panel; 5] = [Panel::GoalsAssists, Panel::ShotsChances, Panel::PassingDuels, Panel::DefenseCs, Panel::Deductions];
    pub fn label(self) -> &'static str {
        match self {
            Panel::GoalsAssists => "Goals / Assists",
            Panel::ShotsChances => "Shots / Chances",
            Panel::PassingDuels => "Passing / Duels",
            Panel::DefenseCs => "Defense / CS",
            Panel::Deductions => "Deductions",
        }
    }
}

/// One scoring rule: points for GK, DEF, MID and FOR.
pub struct Rule {
    pub label: &'static str,
    pub panel: Panel,
    pub pts: [i32; 4],
    /// counts toward the ceiling (upside) rather than the floor
    pub ceiling: bool,
}

macro_rules! rules {
    ($( $id:ident, $label:expr, $panel:ident, [$g:expr, $d:expr, $m:expr, $f:expr], $ceil:expr; )*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Src { $( $id ),* }
        impl Src {
            pub const ALL: &'static [Src] = &[ $( Src::$id ),* ];
            pub const COUNT: usize = Src::ALL.len();
            pub fn rule(self) -> &'static Rule { &MATRIX[self as usize] }
        }
        pub static MATRIX: &[Rule] = &[ $( Rule { label: $label, panel: Panel::$panel, pts: [$g, $d, $m, $f], ceiling: $ceil } ),* ];
    };
}

rules! {
    PlayingTime, "Playing time", DefenseCs, [25, 25, 25, 25], false;
    TeamGoal, "Team goal", DefenseCs, [5, 5, 5, 5], false;
    CleanSheet, "Clean sheet", DefenseCs, [80, 40, 20, 10], false;
    GoalConceded, "Goal conceded", Deductions, [-15, -8, -5, -2], false;
    BigChanceCreated, "Big chance created", ShotsChances, [30, 25, 20, 15], true;
    ShotOnTarget, "Shot on target or woodwork", ShotsChances, [25, 20, 16, 14], true;
    ShotOffTarget, "Shot off target or blocked", ShotsChances, [10, 8, 6, 5], true;
    ShotAssist, "Shot assist", ShotsChances, [8, 7, 6, 5], true;
    BigChanceMissed, "Big chance missed", Deductions, [-8, -10, -12, -14], false;
    BlockSixYd, "Opponent shot blocked inside 6 yards", DefenseCs, [18, 18, 15, 12], false;
    BlockBox, "Opponent shot blocked inside box", DefenseCs, [15, 15, 10, 8], false;
    BlockOutside, "Opponent shot blocked outside box", DefenseCs, [8, 8, 6, 5], false;
    InterceptBox, "Pass intercepted inside box", DefenseCs, [5, 10, 8, 6], false;
    InterceptOutside, "Pass intercepted outside box", DefenseCs, [7, 7, 4, 3], false;
    Recovery, "Ball recovery", DefenseCs, [5, 6, 4, 3], false;
    GoalLineClearance, "Goal-line clearance", DefenseCs, [0, 22, 18, 15], false;
    GroundDuel, "Ground duel won", PassingDuels, [5, 5, 5, 5], false;
    FinalThirdPass, "Final-third pass", PassingDuels, [1, 1, 1, 1], false;
    MiddleThirdPass, "Middle-third pass", PassingDuels, [1, 1, 1, 1], false;
    Cross, "Successful cross", PassingDuels, [5, 5, 5, 5], false;
    Dribble, "Successful dribble", PassingDuels, [5, 6, 6, 7], false;
    LongPass, "Long pass", PassingDuels, [5, 3, 2, 1], false;
    AerialWon, "Aerial duel won", PassingDuels, [3, 5, 6, 10], false;
    MisplacedPass, "Misplaced pass", Deductions, [-1, -3, -1, -1], false;
    AerialLost, "Aerial duel lost", Deductions, [-2, -2, -1, -1], false;
    DribbledPast, "Dribbled past", Deductions, [-4, -3, -2, -2], false;
    Goal, "Non-penalty goal", GoalsAssists, [200, 120, 100, 90], true;
    DirectAssist, "Direct assist", GoalsAssists, [60, 50, 40, 35], true;
    GoalCreated, "Goal created", GoalsAssists, [35, 30, 25, 20], true;
    IndirectAssist, "Indirect assist", GoalsAssists, [40, 35, 30, 25], true;
    LongRangeBonus, "Long-range goal bonus", GoalsAssists, [20, 20, 15, 15], true;
    PenaltyWon, "Penalty won", GoalsAssists, [30, 30, 30, 30], true;
    HatTrick, "Hat-trick", GoalsAssists, [60, 60, 60, 60], true;
    PenaltyScored, "Penalty converted", GoalsAssists, [80, 80, 80, 80], true;
    PenaltyMissed, "Penalty missed", Deductions, [-60, -60, -60, -60], false;
}

/// Counts of the events with no value in the 2026/27 matrix: saves, cards, fouls, own goals, penalties conceded. They are
/// kept so a value can be set later in `EXTRA_POINTS` without changing the scorer; every value is 0 until then.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extras {
    pub saves: u32,
    pub cards: u32,
    pub fouls: u32,
    pub own_goals: u32,
    pub penalties_conceded: u32,
}

/// Points per extra event for GK, DEF, MID, FOR: saves, cards, fouls, own goals, penalties conceded.
pub const EXTRA_POINTS: [[i32; 4]; 5] = [[0; 4]; 5];

impl Extras {
    pub fn points(&self, pos: Pos) -> i32 {
        let c = [self.saves, self.cards, self.fouls, self.own_goals, self.penalties_conceded];
        (0..5).map(|i| c[i] as i32 * EXTRA_POINTS[i][pos.idx()]).sum()
    }
}

pub type Tally = [u32; Src::COUNT];

pub fn points_of(t: &Tally, pos: Pos) -> i32 {
    Src::ALL.iter().map(|s| t[*s as usize] as i32 * s.rule().pts[pos.idx()]).sum()
}

/// (floor, ceiling) of a tally: ceiling is the positive upside of goals, assists, shots and chances; everything else,
/// every deduction included, is floor.
pub fn floor_ceiling(t: &Tally, pos: Pos) -> (i32, i32) {
    let (mut f, mut c) = (0, 0);
    for s in Src::ALL {
        let v = t[*s as usize] as i32 * s.rule().pts[pos.idx()];
        if s.rule().ceiling && v > 0 {
            c += v;
        } else {
            f += v;
        }
    }
    (f, c)
}

/// Points by panel of the point-source breakdown. A negative contribution is a deduction whatever the rule's panel.
pub fn breakdown(t: &Tally, pos: Pos) -> [(Panel, i32); 5] {
    let mut out = Panel::ALL.map(|p| (p, 0));
    for s in Src::ALL {
        let v = t[*s as usize] as i32 * s.rule().pts[pos.idx()];
        let p = if v < 0 { Panel::Deductions } else { s.rule().panel };
        out.iter_mut().find(|(q, _)| *q == p).unwrap().1 += v;
    }
    out
}

// ------------------------------------------------------------------ scoring one match

#[derive(Debug, Clone)]
pub struct MatchLine {
    pub id: u64,
    pub name: String,
    pub short: String,
    pub team: String,
    pub side: Side,
    pub pos: Pos,
    pub minutes: f64,
    pub date: String,
    pub opponent: String,
    pub tally: Tally,
    pub extras: Extras,
    pub points: i32,
}

fn in_box(x: f64, y: f64) -> bool {
    x <= 16.5 && (13.84..=54.16).contains(&y)
}
fn in_six(x: f64, y: f64) -> bool {
    x <= 5.5 && (24.84..=43.16).contains(&y)
}
/// Attacking-frame penalty area (the goal at x = 105).
fn attacking_box(x: f64, y: f64) -> bool {
    x >= 88.5 && (13.84..=54.16).contains(&y)
}

/// Index of the next shot of the same side in the same possession within the next six events.
fn next_shot(ev: &[Event], i: usize) -> Option<usize> {
    (i + 1..ev.len().min(i + 7)).find(|&j| ev[j].side == ev[i].side && ev[j].kind == Kind::Shot && ev[j].possession == ev[i].possession)
}

pub fn score_match(m: &Match) -> Vec<MatchLine> {
    let ev = &m.events;
    let end = m.duration();
    let mut out: Vec<MatchLine> = vec![];
    let mut idx: BTreeMap<(usize, u64), usize> = BTreeMap::new();
    for s in Side::both() {
        for p in &m.team(s).players {
            let minutes = player_minutes(m, p);
            if minutes <= 0.0 {
                continue;
            }
            idx.insert((s.idx(), p.id), out.len());
            out.push(MatchLine { id: p.id, name: p.name.clone(), short: p.short.clone(), team: m.team(s).name.clone(), side: s, pos: Pos::from_role(p.role), minutes, date: m.date.clone(), opponent: m.team(s.other()).name.clone(), tally: [0; Src::COUNT], extras: Extras::default(), points: 0 });
        }
    }
    let mut add = |out: &mut Vec<MatchLine>, side: Side, id: Option<u64>, s: Src, n: u32| {
        if let Some(&k) = id.and_then(|i| idx.get(&(side.idx(), i))) {
            out[k].tally[s as usize] += n;
        }
    };

    // team goals and goals conceded, by the minute the player was on the pitch; the own goal counts for the other team
    let mut goals: Vec<(f64, Side)> = vec![];
    for e in ev {
        if let Some(s) = &e.shot {
            if s.outcome == ShotOutcome::Goal {
                goals.push((e.t, if s.own_goal { e.side.other() } else { e.side }));
            }
        }
    }
    let conceded_by: [u32; 2] = [goals.iter().filter(|g| g.1 == Side::Away).count() as u32, goals.iter().filter(|g| g.1 == Side::Home).count() as u32];
    for p in m.teams.iter().enumerate().flat_map(|(si, t)| t.players.iter().map(move |p| (si, p))) {
        let (si, p) = p;
        let Some(&k) = idx.get(&(si, p.id)) else { continue };
        let from = p.on_t;
        let to = p.off_t.unwrap_or(end);
        let side = if si == 0 { Side::Home } else { Side::Away };
        let on = |t: f64| t >= from && t <= to;
        out[k].tally[Src::PlayingTime as usize] = 1;
        out[k].tally[Src::TeamGoal as usize] = goals.iter().filter(|g| g.1 == side && on(g.0)).count() as u32;
        out[k].tally[Src::GoalConceded as usize] = goals.iter().filter(|g| g.1 != side && on(g.0)).count() as u32;
        // a clean sheet needs a clean match and at least an hour on the pitch
        if conceded_by[si] == 0 && out[k].minutes >= 60.0 {
            out[k].tally[Src::CleanSheet as usize] = 1;
        }
    }

    let mut goals_by: BTreeMap<(usize, u64), u32> = BTreeMap::new();
    for (i, e) in ev.iter().enumerate() {
        let side = e.side;
        match e.kind {
            Kind::Shot => {
                let s = e.shot.as_ref().unwrap();
                if s.own_goal {
                    add_extra(&mut out, &idx, side, e.player, |x| x.own_goals += 1);
                    continue;
                }
                if s.penalty || e.restart == Some(Restart::Penalty) {
                    if s.outcome == ShotOutcome::Goal {
                        add(&mut out, side, e.player, Src::PenaltyScored, 1);
                        *goals_by.entry((side.idx(), e.player.unwrap_or(0))).or_default() += 1;
                    } else {
                        add(&mut out, side, e.player, Src::PenaltyMissed, 1);
                    }
                    // the player who won it: the shot's related player, else the fouled player of the foul just before
                    let won = e.related_player.or_else(|| (0..i).rev().take(6).find(|&j| ev[j].kind == Kind::Foul && ev[j].side != side).and_then(|j| ev[j].related_player));
                    add(&mut out, side, won, Src::PenaltyWon, 1);
                    if let Some(j) = (0..i).rev().take(6).find(|&j| ev[j].kind == Kind::Foul && ev[j].side != side) {
                        add_extra(&mut out, &idx, ev[j].side, ev[j].player, |x| x.penalties_conceded += 1);
                    }
                    continue;
                }
                match s.outcome {
                    ShotOutcome::Goal | ShotOutcome::Saved | ShotOutcome::Woodwork => add(&mut out, side, e.player, Src::ShotOnTarget, 1),
                    ShotOutcome::OffTarget | ShotOutcome::Blocked => add(&mut out, side, e.player, Src::ShotOffTarget, 1),
                }
                if s.big_chance && s.outcome != ShotOutcome::Goal {
                    add(&mut out, side, e.player, Src::BigChanceMissed, 1);
                }
                if s.outcome == ShotOutcome::Goal {
                    add(&mut out, side, e.player, Src::Goal, 1);
                    *goals_by.entry((side.idx(), e.player.unwrap_or(0))).or_default() += 1;
                    // a goal from outside the penalty area
                    if !attacking_box(e.x, e.y) {
                        add(&mut out, side, e.player, Src::LongRangeBonus, 1);
                    }
                    credit_goal_chain(&mut out, &mut add, ev, i);
                }
            }
            Kind::Pass => {
                let pi = e.pass.clone().unwrap_or_default();
                if e.success {
                    if e.x >= 70.0 {
                        add(&mut out, side, e.player, Src::FinalThirdPass, 1);
                    } else if e.x >= 35.0 {
                        add(&mut out, side, e.player, Src::MiddleThirdPass, 1);
                    }
                    if pi.cross {
                        add(&mut out, side, e.player, Src::Cross, 1);
                    }
                    if pi.long {
                        add(&mut out, side, e.player, Src::LongPass, 1);
                    }
                } else {
                    add(&mut out, side, e.player, Src::MisplacedPass, 1);
                }
                // chances created: an assist or key pass that ends in a shot; a big chance when that shot was one
                if pi.key_pass || pi.assist {
                    let big = next_shot(ev, i).map(|j| ev[j].shot.as_ref().map(|s| s.big_chance).unwrap_or(false)).unwrap_or(false);
                    if big {
                        add(&mut out, side, e.player, Src::BigChanceCreated, 1);
                    }
                    if !pi.assist {
                        add(&mut out, side, e.player, Src::ShotAssist, 1);
                    }
                }
            }
            Kind::TakeOn if e.success => add(&mut out, side, e.player, Src::Dribble, 1),
            Kind::Challenge => add(&mut out, side, e.player, Src::DribbledPast, 1),
            Kind::Tackle if e.success => add(&mut out, side, e.player, Src::GroundDuel, 1),
            Kind::Aerial => add(&mut out, side, e.player, if e.success { Src::AerialWon } else { Src::AerialLost }, 1),
            Kind::Recovery => add(&mut out, side, e.player, Src::Recovery, 1),
            Kind::Interception => add(&mut out, side, e.player, if in_box(e.x, e.y) { Src::InterceptBox } else { Src::InterceptOutside }, 1),
            Kind::Block => {
                // a shot block: an opponent shot, blocked, in the three events and three seconds before
                let shot_before = (i.saturating_sub(3)..i).any(|j| ev[j].side != side && ev[j].kind == Kind::Shot && matches!(&ev[j].shot, Some(s) if s.outcome == ShotOutcome::Blocked) && e.t - ev[j].t <= 3.0);
                if shot_before {
                    let s = if in_six(e.x, e.y) { Src::BlockSixYd } else if in_box(e.x, e.y) { Src::BlockBox } else { Src::BlockOutside };
                    add(&mut out, side, e.player, s, 1);
                }
            }
            Kind::Clearance => {
                // off the line: next to the goal line, in the goal mouth, right after an opponent shot
                let after_shot = (i.saturating_sub(3)..i).any(|j| ev[j].side != side && ev[j].kind == Kind::Shot && e.t - ev[j].t <= 3.0);
                if e.x <= 2.0 && (30.34..=37.66).contains(&e.y) && after_shot {
                    add(&mut out, side, e.player, Src::GoalLineClearance, 1);
                }
            }
            Kind::Save => add_extra(&mut out, &idx, side, e.player, |x| x.saves += 1),
            Kind::Card => add_extra(&mut out, &idx, side, e.player, |x| x.cards += 1),
            Kind::Foul => add_extra(&mut out, &idx, side, e.player, |x| x.fouls += 1),
            _ => {}
        }
    }
    // a hat-trick: three goals, penalties included
    for ((si, id), n) in goals_by {
        if n >= 3 {
            if let Some(&k) = idx.get(&(si, id)) {
                out[k].tally[Src::HatTrick as usize] += 1;
            }
        }
    }
    for l in &mut out {
        l.points = points_of(&l.tally, l.pos) + l.extras.points(l.pos);
    }
    out
}

fn add_extra(out: &mut [MatchLine], idx: &BTreeMap<(usize, u64), usize>, side: Side, id: Option<u64>, f: impl FnOnce(&mut Extras)) {
    if let Some(&k) = id.and_then(|i| idx.get(&(side.idx(), i))) {
        f(&mut out[k].extras);
    }
}

/// The direct assist, the indirect assist and the goal created of one goal, from its possession. The direct assist is the
/// last pass flagged as a goal assist before the shot; the indirect assist is the completed pass of another player just
/// before it; the goal created is a successful dribble or carry by a third player in the last three events before the
/// assist. Each is credited once per goal.
fn credit_goal_chain(out: &mut Vec<MatchLine>, add: &mut impl FnMut(&mut Vec<MatchLine>, Side, Option<u64>, Src, u32), ev: &[Event], i: usize) {
    let goal = &ev[i];
    let side = goal.side;
    let Some(a) = (0..i).rev().take(6).find(|&j| ev[j].side == side && ev[j].possession == goal.possession && ev[j].pass.as_ref().map(|p| p.assist).unwrap_or(false)) else { return };
    let assister = ev[a].player;
    add(out, side, assister, Src::DirectAssist, 1);
    let before = |range: std::ops::Range<usize>| -> Vec<usize> { range.rev().filter(|&j| ev[j].side == side && ev[j].possession == goal.possession).collect() };
    let chain = before(a.saturating_sub(6)..a);
    let scorer = goal.player;
    if let Some(&p) = chain.iter().find(|&&j| ev[j].kind == Kind::Pass && ev[j].success && ev[j].player != assister && ev[j].player != scorer) {
        add(out, side, ev[p].player, Src::IndirectAssist, 1);
    }
    let indirect = chain.iter().find(|&&j| ev[j].kind == Kind::Pass && ev[j].success && ev[j].player != assister && ev[j].player != scorer).map(|&j| ev[j].player);
    if let Some(&c) = chain.iter().take(3).find(|&&j| matches!(ev[j].kind, Kind::TakeOn | Kind::Carry) && ev[j].success && ev[j].player != assister && ev[j].player != scorer && Some(ev[j].player) != indirect) {
        add(out, side, ev[c].player, Src::GoalCreated, 1);
    }
}

// ------------------------------------------------------------------ season aggregation

#[derive(Debug, Clone)]
pub struct PlayerSeason {
    pub id: u64,
    pub name: String,
    pub short: String,
    pub team: String,
    /// canonical club key through `entities`
    pub club: String,
    pub pos: Pos,
    pub matches: u32,
    pub minutes: f64,
    pub tally: Tally,
    pub total: i32,
    pub pts_90: f64,
    pub floor_pts_90: f64,
    pub ceiling_pts_90: f64,
    /// mean points of the last five appearances
    pub recent5: f64,
    /// (date, points) of every appearance, oldest first
    pub log: Vec<(String, i32)>,
    pub price_m: Option<f32>,
    pub value_per_m: Option<f64>,
    pub buy_score: u8,
    /// projected points in the next matchday, before the Star multiplier
    pub proj_next: Option<f64>,
}

impl PlayerSeason {
    pub fn star_pts(&self) -> Option<f64> {
        self.proj_next.map(|p| p * STAR_MULTIPLIER)
    }
}

pub const STAR_MULTIPLIER: f64 = 1.5;

fn most_common_pos(v: &[Pos]) -> Pos {
    Pos::ALL.into_iter().max_by_key(|p| v.iter().filter(|q| *q == p).count()).unwrap_or(Pos::MID)
}

/// Season totals of every player over the given matches (any order), with the player's club resolved through the entity map.
pub fn season(matches: &[Match]) -> Vec<PlayerSeason> {
    let mut sorted: Vec<&Match> = matches.iter().collect();
    sorted.sort_by(|a, b| a.date.cmp(&b.date));
    let mut by: BTreeMap<u64, (PlayerSeason, Vec<Pos>)> = BTreeMap::new();
    for m in sorted {
        for l in score_match(m) {
            let e = by.entry(l.id).or_insert_with(|| {
                (PlayerSeason { id: l.id, name: l.name.clone(), short: l.short.clone(), team: l.team.clone(), club: crate::entities::entities().club_key(&l.team, Some("Germany")), pos: l.pos, matches: 0, minutes: 0.0, tally: [0; Src::COUNT], total: 0, pts_90: 0.0, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: 0.0, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None }, vec![])
            });
            e.0.matches += 1;
            e.0.minutes += l.minutes;
            e.0.team = l.team.clone();
            e.0.club = crate::entities::entities().club_key(&l.team, Some("Germany"));
            for k in 0..Src::COUNT {
                e.0.tally[k] += l.tally[k];
            }
            e.0.total += l.points;
            e.0.log.push((l.date.clone(), l.points));
            e.1.push(l.pos);
        }
    }
    let mut out: Vec<PlayerSeason> = by.into_values().map(|(mut p, poss)| {
        p.pos = most_common_pos(&poss);
        finish(&mut p);
        p
    }).collect();
    out.sort_by(|a, b| b.pts_90.partial_cmp(&a.pts_90).unwrap().then(a.id.cmp(&b.id)));
    out
}

/// Fills the per-90 figures and the rolling form of a player whose tally, minutes and log are set. Extras (cards, saves and
/// the like) carry no value today, so the tally alone gives the total.
pub fn finish(p: &mut PlayerSeason) {
    let (f, c) = floor_ceiling(&p.tally, p.pos);
    let per90 = |v: f64| if p.minutes > 0.0 { v * 90.0 / p.minutes } else { 0.0 };
    p.pts_90 = per90(points_of(&p.tally, p.pos) as f64);
    p.floor_pts_90 = per90(f as f64);
    p.ceiling_pts_90 = per90(c as f64);
    let last: Vec<i32> = p.log.iter().rev().take(5).map(|l| l.1).collect();
    p.recent5 = if last.is_empty() { 0.0 } else { last.iter().sum::<i32>() as f64 / last.len() as f64 };
    p.value_per_m = p.price_m.filter(|m| *m > 0.0).map(|m| p.pts_90 / m as f64);
}

// ------------------------------------------------------------------ club strength and the buy score

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Strength {
    pub matches: u32,
    pub xg_90: f64,
    pub xga_90: f64,
}

/// Expected goals for and against per 90 of every club (canonical key) over the matches. A shot counts at its source
/// model value when it has one, else at the in-house value.
pub fn strengths(matches: &[Match]) -> BTreeMap<String, Strength> {
    let mut acc: BTreeMap<String, (u32, f64, f64)> = BTreeMap::new();
    for m in matches {
        let xg = |s: Side| -> f64 { m.events.iter().filter(|e| e.side == s).filter_map(|e| e.shot.as_ref()).filter(|x| !x.own_goal).map(|x| x.xg_ext.unwrap_or(x.xg)).sum() };
        for s in Side::both() {
            let club = crate::entities::entities().club_key(&m.team(s).name, Some("Germany"));
            let e = acc.entry(club).or_default();
            e.0 += 1;
            e.1 += xg(s);
            e.2 += xg(s.other());
        }
    }
    acc.into_iter().map(|(k, (n, f, a))| (k, Strength { matches: n, xg_90: f / n as f64, xga_90: a / n as f64 })).collect()
}

/// An upcoming fixture of a club: its opponent and whether it is at home.
#[derive(Debug, Clone, PartialEq)]
pub struct Next {
    pub opponent_club: String,
    pub opponent: String,
    pub home: bool,
}

/// How kind the next opponents are to a player of this position, as a ratio around 1. Attackers want an opponent that
/// concedes more than the league mean; defenders and goalkeepers want one that creates less; midfielders take both.
pub fn ease(pos: Pos, next: &[Next], st: &BTreeMap<String, Strength>) -> Option<f64> {
    let known: Vec<&Strength> = next.iter().filter_map(|n| st.get(&n.opponent_club)).filter(|s| s.matches > 0).collect();
    if known.is_empty() || st.is_empty() {
        return None;
    }
    let mean_xg = st.values().map(|s| s.xg_90).sum::<f64>() / st.len() as f64;
    let mean_xga = st.values().map(|s| s.xga_90).sum::<f64>() / st.len() as f64;
    let v: Vec<f64> = known.iter().map(|s| {
        let att = s.xga_90 / mean_xga.max(1e-9);
        let def = mean_xg / s.xg_90.max(0.2);
        match pos {
            Pos::FOR => att,
            Pos::GK | Pos::DEF => def,
            Pos::MID => (att + def) / 2.0,
        }
    }).collect();
    Some(v.iter().sum::<f64>() / v.len() as f64)
}

fn percentile(sorted: &[f64], x: f64) -> f64 {
    if sorted.is_empty() {
        return 0.5;
    }
    let below = sorted.iter().filter(|v| **v < x).count() as f64;
    let equal = sorted.iter().filter(|v| **v == x).count() as f64;
    (below + equal / 2.0) / sorted.len() as f64
}

/// Sets `buy_score` (0 to 99) and `proj_next` of every player. The score is 45% season points per 90, 25% the mean of the
/// last five appearances and 30% the fixture ease of the next three opponents, each as a percentile among players of the
/// same position with at least `min_minutes`; a player without fixtures takes the neutral 50% for the fixture part.
pub fn rate(players: &mut [PlayerSeason], st: &BTreeMap<String, Strength>, next: &BTreeMap<String, Vec<Next>>, min_minutes: f64) {
    let empty: Vec<Next> = vec![];
    let eases: Vec<Option<f64>> = players.iter().map(|p| ease(p.pos, next.get(&p.club).unwrap_or(&empty), st)).collect();
    for pos in Pos::ALL {
        let pool: Vec<usize> = (0..players.len()).filter(|&i| players[i].pos == pos && players[i].minutes >= min_minutes).collect();
        let mut a: Vec<f64> = pool.iter().map(|&i| players[i].pts_90).collect();
        let mut b: Vec<f64> = pool.iter().map(|&i| players[i].recent5).collect();
        let mut c: Vec<f64> = pool.iter().filter_map(|&i| eases[i]).collect();
        for v in [&mut a, &mut b, &mut c] {
            v.sort_by(|x, y| x.partial_cmp(y).unwrap());
        }
        let of_pos: Vec<usize> = (0..players.len()).filter(|&i| players[i].pos == pos).collect();
        for i in of_pos {
            let p = &mut players[i];
            if p.minutes < min_minutes {
                p.buy_score = 0;
            } else {
                let fx = eases[i].map(|e| percentile(&c, e)).unwrap_or(0.5);
                let s = 0.45 * percentile(&a, p.pts_90) + 0.25 * percentile(&b, p.recent5) + 0.30 * fx;
                p.buy_score = (s * 99.0).round().clamp(0.0, 99.0) as u8;
            }
            // next matchday: season rate per appearance and recent form, scaled by the fixture (clamped to 0.8 to 1.25)
            let per_app = if p.matches > 0 { p.pts_90 * p.minutes / p.matches as f64 / 90.0 } else { 0.0 };
            p.proj_next = next.get(&p.club).filter(|n| !n.is_empty()).map(|_| (0.6 * per_app + 0.4 * p.recent5) * eases[i].unwrap_or(1.0).clamp(0.8, 1.25));
        }
    }
}

/// The best player by projected points of each outfield position among those with a fixture: the Star player picks.
pub fn star_picks(players: &[PlayerSeason], min_minutes: f64) -> Vec<&PlayerSeason> {
    [Pos::DEF, Pos::MID, Pos::FOR].iter().filter_map(|pos| players.iter().filter(|p| p.pos == *pos && p.minutes >= min_minutes && p.proj_next.is_some()).max_by(|a, b| a.proj_next.partial_cmp(&b.proj_next).unwrap().then(b.id.cmp(&a.id)))).collect()
}

// ------------------------------------------------------------------ squad rules and the automatic top eleven

pub const SQUAD_SIZE: usize = 15;
pub const MAX_PER_CLUB: usize = 3;
/// Squad limits by position: goalkeepers exactly 2; defenders, midfielders and forwards at most 6, 6 and 4.
pub const SQUAD_MAX: [usize; 4] = [2, 6, 6, 4];
/// Formations of the starting eleven as (defenders, midfielders, forwards).
pub fn formations() -> Vec<(usize, usize, usize)> {
    let mut v = vec![];
    for d in 3..=5 {
        for m in 2..=5 {
            for f in 1..=3 {
                if d + m + f == 10 {
                    v.push((d, m, f));
                }
            }
        }
    }
    v
}

#[derive(Debug, Clone, Copy)]
pub struct Member {
    pub id: u64,
    pub pos: Pos,
    pub club: u64,
    pub score: f64,
}

/// Problems that stop a squad from being legal. `complete` also demands the full 15 and two goalkeepers.
pub fn squad_problems(squad: &[(Pos, &str)], complete: bool) -> Vec<String> {
    let mut v = vec![];
    if squad.len() > SQUAD_SIZE {
        v.push(format!("{} players: the squad has {SQUAD_SIZE}", squad.len()));
    }
    for pos in Pos::ALL {
        let n = squad.iter().filter(|s| s.0 == pos).count();
        if n > SQUAD_MAX[pos.idx()] {
            v.push(format!("{n} {}: at most {}", pos.label(), SQUAD_MAX[pos.idx()]));
        }
    }
    let mut clubs: BTreeMap<&str, usize> = BTreeMap::new();
    for s in squad {
        *clubs.entry(s.1).or_default() += 1;
    }
    for (c, n) in clubs {
        if n > MAX_PER_CLUB {
            v.push(format!("{n} players from one club ({c}): at most {MAX_PER_CLUB}"));
        }
    }
    if complete {
        if squad.len() != SQUAD_SIZE {
            v.push(format!("{} of {SQUAD_SIZE} players", squad.len()));
        }
        if squad.iter().filter(|s| s.0 == Pos::GK).count() != 2 {
            v.push("2 goalkeepers needed".into());
        }
    }
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct Eleven {
    pub formation: (usize, usize, usize),
    /// ids in line-up order: goalkeeper, defenders, midfielders, forwards
    pub ids: Vec<u64>,
    pub total: f64,
}

/// The best legal eleven of a squad by score: for every formation the top players of each position, the formation with the
/// highest sum wins (ties go to the one with more defenders, then more midfielders).
pub fn auto_eleven(squad: &[Member]) -> Option<Eleven> {
    let top = |pos: Pos| -> Vec<&Member> {
        let mut v: Vec<&Member> = squad.iter().filter(|m| m.pos == pos).collect();
        v.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap().then(a.id.cmp(&b.id)));
        v
    };
    let (gk, def, mid, fwd) = (top(Pos::GK), top(Pos::DEF), top(Pos::MID), top(Pos::FOR));
    let g = gk.first()?;
    let mut best: Option<Eleven> = None;
    for (d, m, f) in formations() {
        if def.len() < d || mid.len() < m || fwd.len() < f {
            continue;
        }
        let pick: Vec<&Member> = std::iter::once(*g).chain(def.iter().take(d).copied()).chain(mid.iter().take(m).copied()).chain(fwd.iter().take(f).copied()).collect();
        let total: f64 = pick.iter().map(|x| x.score).sum();
        let better = match &best {
            None => true,
            Some(b) => total > b.total + 1e-9 || (total - b.total).abs() <= 1e-9 && (d, m) > (b.formation.0, b.formation.1),
        };
        if better {
            best = Some(Eleven { formation: (d, m, f), ids: pick.iter().map(|x| x.id).collect(), total });
        }
    }
    best
}

/// Total of an eleven with the Star multiplier on up to three of its players: a Star scores 1.5 times its points.
pub fn with_stars(eleven: &Eleven, squad: &[Member], stars: &[u64]) -> f64 {
    let mut stars: Vec<u64> = stars.iter().copied().filter(|s| eleven.ids.contains(s)).collect();
    stars.sort();
    stars.dedup();
    stars.truncate(3);
    eleven.total + stars.iter().filter_map(|s| squad.iter().find(|m| m.id == *s)).map(|m| m.score * (STAR_MULTIPLIER - 1.0)).sum::<f64>()
}

// ------------------------------------------------------------------ what the app keeps

/// Prices (millions), shortlist, squad and Star picks: what the person sets, saved by the app.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Keep {
    pub prices: BTreeMap<u64, f32>,
    pub shortlist: Vec<u64>,
    pub squad: Vec<u64>,
    pub stars: Vec<u64>,
}

impl Keep {
    pub fn load(path: &std::path::Path) -> Keep {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, path: &std::path::Path) -> anyhow::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, serde_json::to_vec(self)?)?;
        Ok(())
    }
}
