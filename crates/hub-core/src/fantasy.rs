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
    ShotOffTarget, "Shot off target", ShotsChances, [10, 8, 6, 5], true;
    ShotBlocked, "Shot blocked by an opponent", ShotsChances, [8, 8, 6, 5], true;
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

/// Counts of the events outside the matrix: goalkeeper saves, claimed crosses and penalty saves, cards, own goals, penalties
/// conceded, fouls won and conceded. Offside, throw-outs and punched or parried balls score too, but the match data does
/// not hold them; the calibration to the official averages covers what they add on average.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extras {
    /// every save but penalties; `saves_outside` of them from shots outside the penalty area
    pub saves: u32,
    #[serde(default)]
    pub saves_outside: u32,
    /// crosses the goalkeeper claimed
    #[serde(default)]
    pub crosses_caught: u32,
    pub penalty_saves: u32,
    pub yellows: u32,
    pub second_yellows: u32,
    pub reds: u32,
    pub own_goals: u32,
    pub penalties_conceded: u32,
    pub fouls_won: u32,
    pub fouls_conceded: u32,
}

/// Points of the extra events for GK, DEF, MID and FOR. `fantasy.json` may override any of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtraPoints {
    /// a save from inside the penalty area
    pub save: [i32; 4],
    pub save_outside: [i32; 4],
    pub cross_caught: [i32; 4],
    pub penalty_save: [i32; 4],
    pub yellow: [i32; 4],
    pub second_yellow: [i32; 4],
    pub red: [i32; 4],
    pub own_goal: [i32; 4],
    pub penalty_conceded: [i32; 4],
    pub foul_won: [i32; 4],
    pub foul_conceded: [i32; 4],
}

/// The official 2026/27 values (`data/fantasy/fantasy-scoring-2026-27.csv`, read from Rules & Help in the app). A foul won
/// scores nothing there.
pub const EXTRA_POINTS: ExtraPoints = ExtraPoints { save: [15, 0, 0, 0], save_outside: [12, 0, 0, 0], cross_caught: [8, 0, 0, 0], penalty_save: [120, 0, 0, 0], yellow: [-15; 4], second_yellow: [-60; 4], red: [-100; 4], own_goal: [-80; 4], penalty_conceded: [-45; 4], foul_won: [0; 4], foul_conceded: [-2; 4] };

/// The values up to version 0.3.0, older reference figures. `fantasy.json` holds them on every device that ran one.
const OLD_EXTRA_POINTS: ExtraPoints = ExtraPoints { save: [30, 0, 0, 0], yellow: [-10; 4], second_yellow: [-25; 4], red: [-30; 4], own_goal: [-25; 4], penalty_conceded: [-20; 4], foul_won: [2; 4], ..EXTRA_POINTS };

impl Default for ExtraPoints {
    fn default() -> Self {
        EXTRA_POINTS
    }
}

impl Extras {
    pub fn points(&self, pos: Pos, ep: &ExtraPoints) -> i32 {
        let i = pos.idx();
        (self.saves - self.saves_outside.min(self.saves)) as i32 * ep.save[i] + self.saves_outside as i32 * ep.save_outside[i] + self.crosses_caught as i32 * ep.cross_caught[i] + self.penalty_saves as i32 * ep.penalty_save[i] + self.yellows as i32 * ep.yellow[i] + self.second_yellows as i32 * ep.second_yellow[i] + self.reds as i32 * ep.red[i] + self.own_goals as i32 * ep.own_goal[i] + self.penalties_conceded as i32 * ep.penalty_conceded[i] + self.fouls_won as i32 * ep.foul_won[i] + self.fouls_conceded as i32 * ep.foul_conceded[i]
    }
    pub fn add(&mut self, o: &Extras) {
        self.saves += o.saves;
        self.saves_outside += o.saves_outside;
        self.crosses_caught += o.crosses_caught;
        self.penalty_saves += o.penalty_saves;
        self.yellows += o.yellows;
        self.second_yellows += o.second_yellows;
        self.reds += o.reds;
        self.own_goals += o.own_goals;
        self.penalties_conceded += o.penalties_conceded;
        self.fouls_won += o.fouls_won;
        self.fouls_conceded += o.fouls_conceded;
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
    /// expected goals without penalties, and expected goals of the shots this player set up
    pub xg: f64,
    pub xa: f64,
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
            out.push(MatchLine { id: p.id, name: p.name.clone(), short: p.short.clone(), team: m.team(s).name.clone(), side: s, pos: Pos::from_role(p.role), minutes, date: m.date.clone(), opponent: m.team(s.other()).name.clone(), tally: [0; Src::COUNT], extras: Extras::default(), xg: 0.0, xa: 0.0, points: 0 });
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

    // penalty saves: the goalkeeper's save in the three events after a saved penalty is a penalty save, not a plain save
    let mut penalty_saves: std::collections::HashSet<usize> = Default::default();
    for (i, e) in ev.iter().enumerate() {
        if matches!(&e.shot, Some(s) if (s.penalty || e.restart == Some(Restart::Penalty)) && s.outcome == ShotOutcome::Saved) {
            if let Some(j) = (i + 1..ev.len().min(i + 4)).find(|&j| ev[j].kind == Kind::Save && ev[j].side != e.side) {
                penalty_saves.insert(j);
                add_extra(&mut out, &idx, ev[j].side, ev[j].player, |x| x.penalty_saves += 1);
            }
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
                if let Some(&k) = e.player.and_then(|i| idx.get(&(side.idx(), i))) {
                    out[k].xg += s.xg_ext.unwrap_or(s.xg);
                }
                match s.outcome {
                    ShotOutcome::Goal | ShotOutcome::Saved | ShotOutcome::Woodwork => add(&mut out, side, e.player, Src::ShotOnTarget, 1),
                    ShotOutcome::OffTarget => add(&mut out, side, e.player, Src::ShotOffTarget, 1),
                    ShotOutcome::Blocked => add(&mut out, side, e.player, Src::ShotBlocked, 1),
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
                    let set_up = next_shot(ev, i).and_then(|j| ev[j].shot.as_ref());
                    if let (Some(s), Some(&k)) = (set_up.filter(|s| !s.penalty && !s.own_goal), e.player.and_then(|p| idx.get(&(side.idx(), p)))) {
                        out[k].xa += s.xg_ext.unwrap_or(s.xg);
                    }
                    let big = set_up.map(|s| s.big_chance).unwrap_or(false);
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
            Kind::Save if !penalty_saves.contains(&i) => {
                // where the shot came from: the saved shot next to the save
                let from = (i.saturating_sub(3)..ev.len().min(i + 3)).filter(|&j| ev[j].side != side && (ev[j].t - e.t).abs() <= 3.0 && matches!(&ev[j].shot, Some(s) if s.outcome == ShotOutcome::Saved)).min_by_key(|&j| j.abs_diff(i));
                let outside = from.is_some_and(|j| !attacking_box(ev[j].x, ev[j].y));
                add_extra(&mut out, &idx, side, e.player, |x| {
                    x.saves += 1;
                    x.saves_outside += outside as u32;
                });
            }
            // a claim right after an opponent's cross; the feed kept here does not tell a catch from a punch
            Kind::Claim if e.success && (i.saturating_sub(3)..i).any(|j| ev[j].side != side && e.t - ev[j].t <= 4.0 && ev[j].pass.as_ref().is_some_and(|p| p.cross)) => add_extra(&mut out, &idx, side, e.player, |x| x.crosses_caught += 1),
            Kind::Card => add_extra(&mut out, &idx, side, e.player, |x| match e.card.unwrap_or(CardKind::Yellow) {
                CardKind::Yellow => x.yellows += 1,
                CardKind::SecondYellow => x.second_yellows += 1,
                CardKind::Red => x.reds += 1,
            }),
            Kind::Foul => {
                add_extra(&mut out, &idx, side, e.player, |x| x.fouls_conceded += 1);
                // the fouled player, when the source names one
                add_extra(&mut out, &idx, side.other(), e.related_player, |x| x.fouls_won += 1);
            }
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
        l.points = points_of(&l.tally, l.pos) + l.extras.points(l.pos, &EXTRA_POINTS);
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
    pub extras: Extras,
    pub xg: f64,
    pub xa: f64,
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
    /// price, points and availability of the official snapshot
    pub official: Option<Official>,
    pub evidence: Evidence,
    /// our forecast for one match (`fantasy_model::fit`)
    pub model: Option<crate::fantasy_model::Model>,
}

/// What a player did in a match, as the official app marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appeared {
    Started,
    Sub,
    Out,
}

impl Appeared {
    pub fn parse(s: &str) -> Option<Appeared> {
        Some(match s {
            "started" => Appeared::Started,
            "sub" => Appeared::Sub,
            "out" => Appeared::Out,
            _ => return None,
        })
    }
}

/// What the official app showed for a player when the snapshot was taken.
#[derive(Debug, Clone, PartialEq)]
pub struct Official {
    pub price_m: f32,
    pub overall: i32,
    pub avg: Option<i32>,
    pub unavailable: bool,
    /// matches the two point figures agree on; `None` when they contradict each other
    pub appearances: Option<u32>,
    /// the last five matches, oldest first
    pub last5: Vec<Appeared>,
    pub details: Option<Details>,
    /// the matchdays the official app lists, oldest first
    pub days: Vec<Day>,
}

/// What the player's own page in the official app adds to the market list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Details {
    /// share of all managers who own the player, in percent
    pub owned_pct: f32,
    /// minutes per match played
    pub avg_minutes: u32,
    pub starts: u32,
    pub last_season: i32,
}

/// One matchday of a player in the official app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Day {
    pub matchday: u32,
    pub points: i32,
    pub minutes: u32,
    /// `None` where the app was not read for it
    pub status: Option<Appeared>,
}

/// What stands behind a player's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Evidence {
    /// events of stored matches
    #[default]
    Events,
    /// the official snapshot alone
    OfficialOnly,
    /// a name of the squad and no figure at all
    Nothing,
}

impl PlayerSeason {
    /// Passes the minimum-minutes filter. Without match data a counted match stands for 90 minutes.
    pub fn plays(&self, min_minutes: f64) -> bool {
        let m = if self.evidence == Evidence::Events { self.minutes } else { self.matches as f64 * 90.0 };
        m >= min_minutes
    }
    pub fn unavailable(&self) -> bool {
        self.official.as_ref().is_some_and(|o| o.unavailable)
    }
    pub fn star_pts(&self) -> Option<f64> {
        self.proj_next.map(|p| p * STAR_MULTIPLIER)
    }
}

pub const STAR_MULTIPLIER: f64 = 1.5;

/// Points as the official app shows them: whole, a Star's times 1.5 with a half point rounded up (89 is 134).
pub fn with_star(points: f64, star: bool) -> i32 {
    (points * if star { STAR_MULTIPLIER } else { 1.0 } + 0.5).floor() as i32
}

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
                (PlayerSeason { id: l.id, name: l.name.clone(), short: l.short.clone(), team: l.team.clone(), club: crate::entities::entities().club_key(&l.team, Some("Germany")), pos: l.pos, matches: 0, minutes: 0.0, tally: [0; Src::COUNT], extras: Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: 0.0, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: 0.0, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: Evidence::Events, model: None }, vec![])
            });
            e.0.matches += 1;
            e.0.minutes += l.minutes;
            e.0.team = l.team.clone();
            e.0.club = crate::entities::entities().club_key(&l.team, Some("Germany"));
            for k in 0..Src::COUNT {
                e.0.tally[k] += l.tally[k];
            }
            e.0.extras.add(&l.extras);
            e.0.xg += l.xg;
            e.0.xa += l.xa;
            e.0.log.push((l.date.clone(), l.points));
            e.1.push(l.pos);
        }
    }
    let mut out: Vec<PlayerSeason> = by.into_values().map(|(mut p, poss)| {
        p.pos = most_common_pos(&poss);
        finish(&mut p, &EXTRA_POINTS);
        p
    }).collect();
    out.sort_by(|a, b| b.pts_90.partial_cmp(&a.pts_90).unwrap().then(a.id.cmp(&b.id)));
    out
}

/// Fills the total, the per-90 figures and the rolling form of a player whose tally, extras, minutes and log are set. Extra
/// events (saves, cards, fouls and the like) count with `ep`; all of them are floor.
pub fn finish(p: &mut PlayerSeason, ep: &ExtraPoints) {
    let (f, c) = floor_ceiling(&p.tally, p.pos);
    let x = p.extras.points(p.pos, ep);
    p.total = points_of(&p.tally, p.pos) + x;
    let per90 = |v: f64| if p.minutes > 0.0 { v * 90.0 / p.minutes } else { 0.0 };
    p.pts_90 = per90(p.total as f64);
    p.floor_pts_90 = per90((f + x) as f64);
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

/// Brings the official points of a club's players into its strength: a club whose players collect more than the league mean
/// is taken to create that much more and to concede that much less. That estimate counts as `PRIOR_MATCHES` matches, so it
/// is all there is for a club without match data and one freak result does not make a club strong.
pub fn fill_strengths(st: &mut BTreeMap<String, Strength>, players: &[PlayerSeason]) {
    let mut sum: BTreeMap<&str, f64> = BTreeMap::new();
    for p in players.iter().filter(|p| !p.club.is_empty()) {
        if let Some(o) = &p.official {
            *sum.entry(&p.club).or_default() += o.overall as f64;
        }
    }
    let mean = sum.values().sum::<f64>() / sum.len().max(1) as f64;
    if mean <= 0.0 {
        return;
    }
    let played: f64 = st.values().map(|s| s.matches as f64).sum();
    let of = |f: fn(&Strength) -> f64| if played == 0.0 { 1.0 } else { st.values().map(|s| f(s) * s.matches as f64).sum::<f64>() / played };
    let (xg, xga) = (of(|s| s.xg_90), of(|s| s.xga_90));
    for (club, v) in sum {
        let r = (v / mean).clamp(0.5, 2.0);
        let s = st.entry(club.to_string()).or_default();
        let own = s.matches as f64 / (s.matches as f64 + crate::fantasy_model::PRIOR_MATCHES);
        *s = Strength { matches: s.matches.max(1), xg_90: s.xg_90 * own + xg * r * (1.0 - own), xga_90: s.xga_90 * own + xga / r * (1.0 - own) };
    }
}

/// An upcoming fixture of a club: its opponent and whether it is at home.
#[derive(Debug, Clone, PartialEq)]
pub struct Next {
    pub opponent_club: String,
    pub opponent: String,
    pub home: bool,
    /// kickoff date `YYYY-MM-DD` (empty for an estimated fixture)
    pub date: String,
    /// true when the fixture comes from the schedule fallback, not from a pulled feed
    pub estimated: bool,
}

/// How kind the next opponents are to a player of this position, as a ratio around 1. Attackers want an opponent that
/// concedes more than the league mean; defenders and goalkeepers want one that creates less; midfielders take both. An
/// estimated fixture has no say: its opponent is a guess.
pub fn ease(pos: Pos, next: &[Next], st: &BTreeMap<String, Strength>) -> Option<f64> {
    let known: Vec<&Strength> = next.iter().filter(|n| !n.estimated).filter_map(|n| st.get(&n.opponent_club)).filter(|s| s.matches > 0).collect();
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

/// Sets `buy_score` (0 to 99) of every player. The score is 45% season points per 90, 25% the mean of the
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
        }
    }
}

/// The best player by projected points of each outfield position among those with a fixture: the Star player picks.
pub fn star_picks(players: &[PlayerSeason], min_minutes: f64) -> Vec<&PlayerSeason> {
    [Pos::DEF, Pos::MID, Pos::FOR].iter().filter_map(|pos| players.iter().filter(|p| p.pos == *pos && p.plays(min_minutes) && !p.unavailable() && p.proj_next.is_some()).max_by(|a, b| a.proj_next.partial_cmp(&b.proj_next).unwrap().then(b.id.cmp(&a.id)))).collect()
}

// ------------------------------------------------------------------ squad rules and the automatic top eleven

pub const SQUAD_SIZE: usize = 15;
pub const MAX_PER_CLUB: usize = 3;
/// Squad limits by position: goalkeepers exactly 2; defenders, midfielders and forwards at most 6, 6 and 4.
pub const SQUAD_MAX: [usize; 4] = [2, 6, 6, 4];
/// And at least 4 defenders, 4 midfielders and 2 forwards in a full squad (bundesliga.com, 2026/27 season rules).
pub const SQUAD_MIN: [usize; 4] = [2, 4, 4, 2];
/// Whether these eleven positions make a formation the game allows.
pub fn legal_eleven(pos: &[Pos]) -> bool {
    let n = |p: Pos| pos.iter().filter(|x| **x == p).count();
    n(Pos::GK) == 1 && formations().contains(&(n(Pos::DEF), n(Pos::MID), n(Pos::FOR)))
}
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
    // a squad player whose club is not known cannot count against one
    for s in squad.iter().filter(|s| !s.1.is_empty()) {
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
        for pos in [Pos::DEF, Pos::MID, Pos::FOR] {
            let n = squad.iter().filter(|s| s.0 == pos).count();
            if n < SQUAD_MIN[pos.idx()] {
                v.push(format!("{n} {}: at least {}", pos.label(), SQUAD_MIN[pos.idx()]));
            }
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

fn default_budget() -> f32 {
    150.0
}

/// Prices (millions), start chances, shortlist, squad and Star picks: what the person sets, saved by the app.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Keep {
    pub prices: BTreeMap<u64, f32>,
    /// chance to start in percent (100 fit, 75 doubtful, 25 bench or late test, 0 out); absent means 100
    pub start: BTreeMap<u64, u8>,
    pub shortlist: Vec<u64>,
    pub squad: Vec<u64>,
    pub stars: Vec<u64>,
    /// squad budget cap in millions
    pub budget_m: f32,
    pub extra_points: ExtraPoints,
    /// the eleven as the person set it; the rest of the squad is the bench
    pub xi: Vec<u64>,
    /// the squad with transfers that are not confirmed yet
    pub draft: Option<Vec<u64>>,
    /// capture date of the official team last put in, so it is put in once per snapshot
    pub team_of: String,
    /// names of everybody above: when a player's id is gone (the match data was removed), the name finds the player again
    pub names: BTreeMap<u64, String>,
}

impl Default for Keep {
    fn default() -> Self {
        Keep { prices: BTreeMap::new(), start: BTreeMap::new(), shortlist: vec![], squad: vec![], stars: vec![], budget_m: default_budget(), extra_points: ExtraPoints::default(), xi: vec![], draft: None, team_of: String::new(), names: BTreeMap::new() }
    }
}

impl Keep {
    pub fn load(path: &std::path::Path) -> Keep {
        let mut k: Keep = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).map_err(|_| {
            // the next save would overwrite a file that cannot be read: a copy stays beside it
            let _ = std::fs::copy(path, path.with_extension("broken.json"));
        }).ok()).unwrap_or_default();
        // untouched old defaults give way to the official values; anything the person set stays
        if k.extra_points == OLD_EXTRA_POINTS {
            k.extra_points = EXTRA_POINTS;
        }
        k
    }
    pub fn save(&self, path: &std::path::Path) -> anyhow::Result<()> {
        crate::ingest::write_whole(path, &serde_json::to_vec(self)?)
    }
    pub fn start_prob(&self, id: u64) -> f64 {
        self.start.get(&id).copied().unwrap_or(100).min(100) as f64 / 100.0
    }
}

// ------------------------------------------------------------------ the matchday projection table

/// Start chances a person can lock in: percent and label.
pub const START_CHOICES: [(u8, &str); 4] = [(100, "Fit"), (75, "Doubtful"), (25, "Bench"), (0, "Out")];

/// The next start choice in the cycle 100, 75, 25, 0, 100 (a click on the row's selector).
pub fn next_start(p: u8) -> u8 {
    let i = START_CHOICES.iter().position(|c| c.0 == p).unwrap_or(0);
    START_CHOICES[(i + 1) % START_CHOICES.len()].0
}

/// One player in one coming matchday. Every view reads these rows: `expected_pts = start_prob * projected_pts_90 *
/// fixture_multiplier` (the opponent's strength, 0.8 to 1.25, times the venue), where the per-90 figure assumes a full match for a starter.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchdayProjection {
    pub player: u64,
    /// 1 to 3: MD+1 is the next matchday
    pub md: u8,
    pub opponent_club: String,
    pub opponent: String,
    pub home: bool,
    pub date: String,
    pub estimated: bool,
    pub start_prob: f64,
    pub projected_pts_90: f64,
    pub fixture_multiplier: f64,
    pub expected_pts: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Projections {
    pub rows: Vec<MatchdayProjection>,
    index: std::collections::HashMap<(u64, u8), usize>,
}

impl Projections {
    pub fn get(&self, player: u64, md: u8) -> Option<&MatchdayProjection> {
        self.index.get(&(player, md)).map(|&i| &self.rows[i])
    }
    /// Expected points of a player in a matchday; 0 without a fixture.
    pub fn expected(&self, player: u64, md: u8) -> f64 {
        self.get(player, md).map(|r| r.expected_pts).unwrap_or(0.0)
    }
    /// Expected points over the first `horizon` matchdays.
    pub fn sum(&self, player: u64, horizon: u8) -> f64 {
        (1..=horizon).map(|m| self.expected(player, m)).sum()
    }
    pub fn total(&self, player: u64) -> f64 {
        self.sum(player, 3)
    }
}

/// The per-90 baseline of a player: his floor plus his ceiling scaled by recent form (the last five appearances against his
/// season mean, kept between 0.7 and 1.3).
pub fn projected_pts_90(p: &PlayerSeason) -> f64 {
    let per_app = if p.matches > 0 { p.total as f64 / p.matches as f64 } else { 0.0 };
    let form = if per_app > 0.0 { (p.recent5 / per_app).clamp(0.7, 1.3) } else { 1.0 };
    p.floor_pts_90 + p.ceiling_pts_90 * form
}

/// What the venue adds at home and takes away: our own assumption, the same for every position.
pub const HOME_EDGE: f64 = 0.05;

/// The projection table of the next three matchdays for every player with a fixture. `start` holds the chosen start chances
/// in percent (absent means 100).
pub fn project(players: &[PlayerSeason], st: &BTreeMap<String, Strength>, next: &BTreeMap<String, Vec<Next>>, start: &BTreeMap<u64, u8>) -> Projections {
    let mut out = Projections::default();
    // every club plays each matchday: a player whose club could not be read is forecast without an opponent
    let open: Vec<Next> = (0..3).map(|_| Next { opponent_club: String::new(), opponent: "opponent unknown".into(), home: true, date: String::new(), estimated: true }).collect();
    for p in players {
        let Some(fixtures) = (if p.club.is_empty() { Some(&open) } else { next.get(&p.club) }) else { continue };
        let base = match (&p.model, p.evidence) {
            (Some(m), _) => m.per_match,
            (None, Evidence::Events) => projected_pts_90(p),
            (None, _) => continue,
        };
        let sp = start.get(&p.id).copied().unwrap_or(100).min(100) as f64 / 100.0;
        for (i, n) in fixtures.iter().take(3).enumerate() {
            let mult = ease(p.pos, std::slice::from_ref(n), st).map(|e| e.clamp(0.8, 1.25) * if n.home { 1.0 + HOME_EDGE } else { 1.0 - HOME_EDGE }).unwrap_or(1.0);
            out.index.insert((p.id, i as u8 + 1), out.rows.len());
            out.rows.push(MatchdayProjection { player: p.id, md: i as u8 + 1, opponent_club: n.opponent_club.clone(), opponent: n.opponent.clone(), home: n.home, date: n.date.clone(), estimated: n.estimated, start_prob: sp, projected_pts_90: base, fixture_multiplier: mult, expected_pts: sp * base * mult });
        }
    }
    out
}

/// Sets `proj_next` of every player from MD+1 of the table, so the Star cards and the table read the same numbers.
pub fn apply_projections(players: &mut [PlayerSeason], pr: &Projections) {
    for p in players {
        p.proj_next = pr.get(p.id, 1).map(|r| r.expected_pts);
    }
}

/// Fixtures to show when no feed has been pulled: every home and away pairing of the clubs that has not been played yet this
/// season, `played` being (home club, away club) of the matches on the device. The order is by opponent, so it is an
/// estimate of the order, marked `estimated`.
pub fn fallback_next(played: &[(String, String)], clubs: &[(String, String)]) -> BTreeMap<String, Vec<Next>> {
    let done: std::collections::HashSet<(&str, &str)> = played.iter().map(|(h, a)| (h.as_str(), a.as_str())).collect();
    let mut out: BTreeMap<String, Vec<Next>> = BTreeMap::new();
    for (i, (c, _)) in clubs.iter().enumerate() {
        let mut v = vec![];
        // start the walk after the club itself so that neighbouring clubs do not all meet the same opponent first
        for k in 1..clubs.len() {
            let (o, oname) = &clubs[(i + k) % clubs.len()];
            if !done.contains(&(c.as_str(), o.as_str())) {
                v.push(Next { opponent_club: o.clone(), opponent: oname.clone(), home: true, date: String::new(), estimated: true });
            }
            if !done.contains(&(o.as_str(), c.as_str())) {
                v.push(Next { opponent_club: o.clone(), opponent: oname.clone(), home: false, date: String::new(), estimated: true });
            }
            if v.len() >= 3 {
                break;
            }
        }
        v.truncate(3);
        out.insert(c.clone(), v);
    }
    out
}

/// The pulled fixtures of a club first, filled up to three from the fallback.
pub fn merge_next(pulled: BTreeMap<String, Vec<Next>>, fallback: BTreeMap<String, Vec<Next>>) -> BTreeMap<String, Vec<Next>> {
    let mut out = fallback;
    for (c, v) in pulled {
        if v.is_empty() {
            continue;
        }
        // the pulled fixtures first; a feed that reaches less than three matchdays is filled up from the fallback
        let mut merged = v;
        for f in out.get(&c).cloned().unwrap_or_default() {
            if merged.len() >= 3 {
                break;
            }
            if !merged.iter().any(|m| m.opponent_club == f.opponent_club && m.home == f.home) {
                merged.push(f);
            }
        }
        merged.truncate(3);
        out.insert(c, merged);
    }
    out
}

// ------------------------------------------------------------------ the exact squad, eleven and Star solver

pub const BUDGET_M: f64 = 150.0;
/// The price assumed for a player without one (millions).
pub const DEFAULT_PRICE_M: f64 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: u64,
    pub pos: Pos,
    pub club: String,
    pub price: f64,
    /// expected points in the matchday or over the horizon being solved
    pub e: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    pub squad: Vec<u64>,
    pub xi: Vec<u64>,
    /// one defender, one midfielder and one forward of the eleven
    pub stars: [u64; 3],
    pub formation: (usize, usize, usize),
    /// the eleven's points with the three Stars at 1.5x
    pub total: f64,
    pub cost: f64,
}

/// Candidates of the players of a set: expected points over the first `horizon` matchdays, price from `keep` or the default.
pub fn candidates(players: &[PlayerSeason], pr: &Projections, prices: &BTreeMap<u64, f32>, horizon: u8) -> Vec<Candidate> {
    players.iter().map(|p| Candidate { id: p.id, pos: p.pos, club: p.club.clone(), price: prices.get(&p.id).map(|v| *v as f64).filter(|v| *v > 0.0).unwrap_or(DEFAULT_PRICE_M), e: pr.sum(p.id, horizon) }).collect()
}

fn dominates(j: &Candidate, i: &Candidate) -> bool {
    j.pos == i.pos && j.id != i.id && j.price <= i.price && (j.e > i.e || j.e == i.e && (j.price < i.price || j.id < i.id))
}

/// Drops the players that no optimal squad needs: player `i` goes when so many players of his position are better and no
/// dearer that, whatever 14 other squad places and four full clubs take, one of them can still replace him. This changes
/// no optimum: the replacement keeps the budget, the position counts and the club limit and cannot lower the points.
pub fn prune(c: &[Candidate]) -> Vec<Candidate> {
    c.iter().filter(|i| {
        let dom: Vec<&Candidate> = c.iter().filter(|j| dominates(j, i)).collect();
        if dom.len() <= 14 {
            return true;
        }
        let mut per: BTreeMap<&str, usize> = BTreeMap::new();
        for j in &dom {
            *per.entry(j.club.as_str()).or_default() += 1;
        }
        let mut counts: Vec<usize> = per.into_values().collect();
        counts.sort_by(|a, b| b.cmp(a));
        let blocked: usize = counts.iter().take(4).sum();
        dom.len() <= 14 + blocked
    }).cloned().collect()
}

/// The exact best 15-player squad within the budget, with its best eleven and Stars, by mixed-integer branch and bound:
/// 2 GK, at most 6 DEF, 6 MID and 4 FOR, at most 3 per club, an eleven of 1 GK, 3 to 5 DEF, 2 to 5 MID and 1 to 3 FOR (every
/// valid formation), and Stars on one DEF, one MID and one FOR of the eleven. Bench places carry a tiny weight so ties go to
/// the stronger bench. `None` when no squad fits the budget.
pub fn solve_squad(cands: &[Candidate], budget: f64) -> Option<Solution> {
    use microlp::{ComparisonOp, OptimizationDirection, Problem};
    let c = prune(cands);
    let mut p = Problem::new(OptimizationDirection::Maximize);
    let eps = 1e-4;
    let n = c.len();
    let s: Vec<_> = c.iter().map(|x| p.add_binary_var(eps * x.e)).collect();
    let xi: Vec<_> = c.iter().map(|x| p.add_binary_var(x.e)).collect();
    let st: Vec<_> = c.iter().map(|x| p.add_binary_var(if x.pos == Pos::GK { 0.0 } else { 0.5 * x.e })).collect();
    for i in 0..n {
        p.add_constraint(&[(xi[i], 1.0), (s[i], -1.0)], ComparisonOp::Le, 0.0);
        p.add_constraint(&[(st[i], 1.0), (xi[i], -1.0)], ComparisonOp::Le, 0.0);
        if c[i].pos == Pos::GK {
            p.add_constraint(&[(st[i], 1.0)], ComparisonOp::Le, 0.0);
        }
    }
    let of = |pos: Pos, v: &Vec<microlp::Variable>| -> Vec<(microlp::Variable, f64)> { (0..n).filter(|&i| c[i].pos == pos).map(|i| (v[i], 1.0)).collect() };
    let all = |v: &Vec<microlp::Variable>| -> Vec<(microlp::Variable, f64)> { (0..n).map(|i| (v[i], 1.0)).collect() };
    p.add_constraint(of(Pos::GK, &s), ComparisonOp::Eq, 2.0);
    for pos in [Pos::DEF, Pos::MID, Pos::FOR] {
        p.add_constraint(of(pos, &s), ComparisonOp::Le, SQUAD_MAX[pos.idx()] as f64);
        p.add_constraint(of(pos, &s), ComparisonOp::Ge, SQUAD_MIN[pos.idx()] as f64);
    }
    p.add_constraint(all(&s), ComparisonOp::Eq, SQUAD_SIZE as f64);
    p.add_constraint(of(Pos::GK, &xi), ComparisonOp::Eq, 1.0);
    for (pos, lo, hi) in [(Pos::DEF, 3.0, 5.0), (Pos::MID, 2.0, 5.0), (Pos::FOR, 1.0, 3.0)] {
        p.add_constraint(of(pos, &xi), ComparisonOp::Ge, lo);
        p.add_constraint(of(pos, &xi), ComparisonOp::Le, hi);
        p.add_constraint(of(pos, &st), ComparisonOp::Eq, 1.0);
    }
    p.add_constraint(all(&xi), ComparisonOp::Eq, 11.0);
    let mut clubs: BTreeMap<&str, Vec<(microlp::Variable, f64)>> = BTreeMap::new();
    for i in (0..n).filter(|&i| !c[i].club.is_empty()) {
        clubs.entry(c[i].club.as_str()).or_default().push((s[i], 1.0));
    }
    for (_, v) in clubs {
        if v.len() > MAX_PER_CLUB {
            p.add_constraint(v, ComparisonOp::Le, MAX_PER_CLUB as f64);
        }
    }
    p.add_constraint((0..n).map(|i| (s[i], c[i].price)), ComparisonOp::Le, budget);
    let sol = p.solve().ok()?.into_solution().ok()?;
    let on = |v: microlp::Variable| sol.var_value(v) > 0.5;
    let squad: Vec<u64> = (0..n).filter(|&i| on(s[i])).map(|i| c[i].id).collect();
    let xi_ids: Vec<u64> = (0..n).filter(|&i| on(xi[i])).map(|i| c[i].id).collect();
    let star_ids: Vec<u64> = (0..n).filter(|&i| on(st[i])).map(|i| c[i].id).collect();
    if squad.len() != SQUAD_SIZE || xi_ids.len() != 11 || star_ids.len() != 3 {
        return None;
    }
    let by = |id: u64| c.iter().find(|x| x.id == id).unwrap();
    let cnt = |pos: Pos| xi_ids.iter().filter(|i| by(**i).pos == pos).count();
    let mut stars = [0u64; 3];
    for id in &star_ids {
        stars[match by(*id).pos { Pos::DEF => 0, Pos::MID => 1, _ => 2 }] = *id;
    }
    let total = xi_ids.iter().map(|i| by(*i).e).sum::<f64>() + star_ids.iter().map(|i| by(*i).e * (STAR_MULTIPLIER - 1.0)).sum::<f64>();
    let cost = squad.iter().map(|i| by(*i).price).sum();
    let formation = (cnt(Pos::DEF), cnt(Pos::MID), cnt(Pos::FOR));
    Some(Solution { squad, xi: xi_ids, stars, formation, total, cost })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lineup {
    pub eleven: Eleven,
    pub stars: [u64; 3],
    /// the eleven's points with the three Stars at 1.5x
    pub total: f64,
}

/// The best eleven of a squad and the best three Stars of it: the highest-scoring defender, midfielder and forward of the
/// eleven. For a fixed eleven those are the best Stars, and the eleven of the best formation is the best eleven, so the pair
/// is optimal.
pub fn optimize_xi(squad: &[Member]) -> Option<Lineup> {
    let eleven = auto_eleven(squad)?;
    let best = |pos: Pos| squad.iter().filter(|m| m.pos == pos && eleven.ids.contains(&m.id)).max_by(|a, b| a.score.partial_cmp(&b.score).unwrap().then(b.id.cmp(&a.id))).map(|m| m.id);
    let stars = [best(Pos::DEF)?, best(Pos::MID)?, best(Pos::FOR)?];
    let total = with_stars(&eleven, squad, &stars);
    Some(Lineup { eleven, stars, total })
}

// ------------------------------------------------------------------ the three-matchday planner

#[derive(Debug, Clone, PartialEq)]
pub struct PlanRow {
    pub player: u64,
    pub md: [f64; 3],
    pub total: f64,
}

/// The rolling matrix of a squad: expected points in MD+1 to MD+3 and their sum.
pub fn plan_matrix(ids: &[u64], pr: &Projections) -> Vec<PlanRow> {
    ids.iter().map(|&id| {
        let md = [pr.expected(id, 1), pr.expected(id, 2), pr.expected(id, 3)];
        PlanRow { player: id, md, total: md.iter().sum() }
    }).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoolPlayer {
    pub id: u64,
    pub pos: Pos,
    pub club: String,
    pub price: f64,
}

/// The points of a squad's best eleven with Stars in each of the three matchdays.
pub fn squad_value(squad: &[PoolPlayer], pr: &Projections) -> [f64; 3] {
    let mut out = [0.0; 3];
    for md in 1..=3u8 {
        let m: Vec<Member> = squad.iter().map(|p| Member { id: p.id, pos: p.pos, club: 0, score: pr.expected(p.id, md) }).collect();
        out[md as usize - 1] = optimize_xi(&m).map(|l| l.total).unwrap_or(0.0);
    }
    out
}

/// Transfers per matchday in normal planning (the official limit); the Wildcard has no limit.
pub const NORMAL_TRANSFER_LIMIT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferMode {
    Normal,
    Unlimited,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransferResult {
    pub squad: Vec<u64>,
    pub before: [f64; 3],
    pub after: [f64; 3],
    /// the change of the three-matchday total of the eleven with Stars
    pub delta_xp: f64,
    pub value: f64,
    pub problems: Vec<String>,
}

/// Applies `(out, in)` transfers to a squad and reports the budget, the squad rules, the transfer limit and the three-
/// matchday gain. A transfer whose player is not where it should be is a problem and is skipped.
pub fn evaluate_transfers(squad: &[PoolPlayer], pool: &[PoolPlayer], transfers: &[(u64, u64)], mode: TransferMode, budget: f64, pr: &Projections) -> TransferResult {
    let mut problems = vec![];
    let mut next: Vec<PoolPlayer> = squad.to_vec();
    for (out, inn) in transfers {
        let Some(k) = next.iter().position(|p| p.id == *out) else {
            problems.push(format!("player {out} is not in the squad"));
            continue;
        };
        let Some(newp) = pool.iter().find(|p| p.id == *inn) else {
            problems.push(format!("player {inn} is not available"));
            continue;
        };
        if next.iter().any(|p| p.id == *inn) {
            problems.push(format!("player {inn} is already in the squad"));
            continue;
        }
        next[k] = newp.clone();
    }
    if mode == TransferMode::Normal && transfers.len() > NORMAL_TRANSFER_LIMIT {
        problems.push(format!("{} transfers: {NORMAL_TRANSFER_LIMIT} at most unless they are unlimited", transfers.len()));
    }
    let value: f64 = next.iter().map(|p| p.price).sum();
    if value > budget + 1e-9 {
        problems.push(format!("squad value {value:.1}M is over the {budget:.1}M budget"));
    }
    let pairs: Vec<(Pos, &str)> = next.iter().map(|p| (p.pos, p.club.as_str())).collect();
    problems.extend(squad_problems(&pairs, true));
    let before = squad_value(squad, pr);
    let after = squad_value(&next, pr);
    TransferResult { squad: next.iter().map(|p| p.id).collect(), before, after, delta_xp: after.iter().sum::<f64>() - before.iter().sum::<f64>(), value, problems }
}

/// One step of the way from a squad to a better one.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub out: u64,
    pub inn: u64,
    /// points of the best eleven with its Stars after this move, and what the move added
    pub after: f64,
    pub gain: f64,
    /// price of the one who comes minus the price of the one who goes
    pub cost: f64,
    /// what is left of the budget after this move
    pub left: f64,
    /// false when the squad breaks a rule until a later move is made as well
    pub legal: bool,
}

/// The transfers from `squad` to `target`, the move that adds most first. Every step is checked on its own: as long as one
/// exists, a move is taken that leaves a legal squad within the budget. The gains add up to the whole difference.
pub fn transfer_path(squad: &[PoolPlayer], target: &[PoolPlayer], points: &dyn Fn(u64) -> f64, budget: f64) -> Vec<Move> {
    let value = |s: &[PoolPlayer]| optimize_xi(&s.iter().map(|p| Member { id: p.id, pos: p.pos, club: 0, score: points(p.id) }).collect::<Vec<_>>()).map(|l| l.total).unwrap_or(0.0);
    let cost = |s: &[PoolPlayer]| s.iter().map(|p| p.price).sum::<f64>();
    let mut now = squad.to_vec();
    let mut moves = vec![];
    loop {
        let outs: Vec<usize> = (0..now.len()).filter(|&i| !target.iter().any(|t| t.id == now[i].id)).collect();
        let ins: Vec<&PoolPlayer> = target.iter().filter(|t| !now.iter().any(|p| p.id == t.id)).collect();
        if outs.is_empty() || ins.is_empty() {
            return moves;
        }
        let was = value(&now);
        let mut best: Option<(Move, usize, &PoolPlayer)> = None;
        for &o in &outs {
            for &t in &ins {
                let mut next = now.clone();
                next[o] = t.clone();
                let pairs: Vec<(Pos, &str)> = next.iter().map(|p| (p.pos, p.club.as_str())).collect();
                let after = value(&next);
                let left = budget - cost(&next);
                let m = Move { out: now[o].id, inn: t.id, after, gain: after - was, cost: t.price - now[o].price, left, legal: left > -1e-6 && squad_problems(&pairs, true).is_empty() };
                // a legal step first, then the gain, then the cheaper one
                let key = |m: &Move| (m.legal, (m.gain * 1e6).round() as i64, -(m.cost * 1e6).round() as i64);
                if best.as_ref().is_none_or(|b| key(&m) > key(&b.0)) {
                    best = Some((m, o, t));
                }
            }
        }
        let Some((m, o, t)) = best else { return moves };
        now[o] = t.clone();
        moves.push(m);
    }
}

// ------------------------------------------------------------------ the public model scorecard

/// ISO week of a date or timestamp (`YYYY-MM-DD...`): `2026-W49`. A Bundesliga matchday sits inside one ISO week.
pub fn week_key(date: &str) -> Option<String> {
    use chrono::Datelike;
    let d = chrono::NaiveDate::parse_from_str(date.get(..10)?, "%Y-%m-%d").ok()?;
    let w = d.iso_week();
    Some(format!("{}-W{:02}", w.year(), w.week()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pred {
    pub player: u64,
    pub pos: Pos,
    pub club: String,
    pub opponent_club: String,
    pub date: String,
    pub expected: f64,
    pub start_prob: f64,
}

/// The predictions of one matchday as they stood before kickoff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub key: String,
    pub taken_at: String,
    /// earliest fixture date of the matchday: the snapshot is frozen from then on
    pub first_kickoff: String,
    pub preds: Vec<Pred>,
    pub xi: Vec<u64>,
    pub stars: Vec<u64>,
    pub xi_predicted: f64,
}

/// The MD+1 snapshot of the players: one prediction for each player with a fixture in the matchday of the earliest MD+1
/// fixture. `solution` is the optimal squad of the same table, when one fits the budget.
pub fn snapshot(players: &[PlayerSeason], pr: &Projections, solution: Option<&Solution>, now: &str) -> Option<Snapshot> {
    let rows: Vec<&MatchdayProjection> = pr.rows.iter().filter(|r| r.md == 1 && !r.estimated && !r.date.is_empty()).collect();
    let first = rows.iter().map(|r| r.date.as_str()).min()?;
    let key = week_key(first)?;
    let by: BTreeMap<u64, &PlayerSeason> = players.iter().map(|p| (p.id, p)).collect();
    let preds: Vec<Pred> = rows.iter().filter(|r| week_key(&r.date).as_deref() == Some(key.as_str())).filter_map(|r| by.get(&r.player).map(|p| Pred { player: r.player, pos: p.pos, club: p.club.clone(), opponent_club: r.opponent_club.clone(), date: r.date.clone(), expected: r.expected_pts, start_prob: r.start_prob })).collect();
    let first_kickoff = preds.iter().map(|p| p.date.get(..10).unwrap_or("").to_string()).min()?;
    Some(Snapshot { key, taken_at: now.to_string(), first_kickoff, preds, xi: solution.map(|s| s.xi.clone()).unwrap_or_default(), stars: solution.map(|s| s.stars.to_vec()).unwrap_or_default(), xi_predicted: solution.map(|s| s.total).unwrap_or(0.0) })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Predictions {
    pub snapshots: BTreeMap<String, Snapshot>,
}

impl Predictions {
    pub fn load(path: &std::path::Path) -> Predictions {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, path: &std::path::Path) -> anyhow::Result<()> {
        crate::ingest::write_whole(path, &serde_json::to_vec(self)?)
    }
    /// Keeps the snapshot, replacing an earlier one of the same matchday until its first kickoff: from the kickoff day on a
    /// snapshot is frozen. `now` is an ISO date or timestamp. True when it was stored.
    pub fn record(&mut self, snap: Snapshot, now: &str) -> bool {
        let today = now.get(..10).unwrap_or(now);
        if let Some(old) = self.snapshots.get(&snap.key) {
            if old.first_kickoff.as_str() <= today {
                return false;
            }
            if *old == snap {
                return false;
            }
        }
        self.snapshots.insert(snap.key.clone(), snap);
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scorecard {
    pub key: String,
    pub players: usize,
    /// mean absolute error of expected against actual points
    pub mae: f64,
    pub pearson: Option<f64>,
    pub star_hits: usize,
    pub star_picks: usize,
    pub xi_predicted: f64,
    pub xi_actual: f64,
    /// (player, expected minus actual) of the three biggest over-predictions and the three biggest under-predictions (actual minus expected)
    pub over: Vec<(u64, f64)>,
    pub under: Vec<(u64, f64)>,
}

fn pearson(a: &[f64], b: &[f64]) -> Option<f64> {
    let n = a.len() as f64;
    if a.len() < 3 {
        return None;
    }
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    if saa <= 1e-12 || sbb <= 1e-12 {
        return None;
    }
    Some(sab / (saa.sqrt() * sbb.sqrt()))
}

/// Scores a snapshot against the played matches of its matchday (`actual`: every line of the season; those of the snapshot's
/// ISO week count). A player without a line did not play and scored 0. `None` while no match of the week has been played.
pub fn score_snapshot(snap: &Snapshot, actual: &[MatchLine]) -> Option<Scorecard> {
    let lines: BTreeMap<u64, &MatchLine> = actual.iter().filter(|l| week_key(&l.date).as_deref() == Some(snap.key.as_str())).map(|l| (l.id, l)).collect();
    if lines.is_empty() || snap.preds.is_empty() {
        return None;
    }
    let pts = |id: u64| lines.get(&id).map(|l| l.points as f64).unwrap_or(0.0);
    let e: Vec<f64> = snap.preds.iter().map(|p| p.expected).collect();
    let a: Vec<f64> = snap.preds.iter().map(|p| pts(p.player)).collect();
    let mae = e.iter().zip(&a).map(|(x, y)| (x - y).abs()).sum::<f64>() / e.len() as f64;
    // a Star pick hits when he is among the three best scorers of his position that matchday
    let mut hits = 0;
    for s in &snap.stars {
        let Some(sp) = snap.preds.iter().find(|p| p.player == *s) else { continue };
        let mut same: Vec<f64> = snap.preds.iter().filter(|p| p.pos == sp.pos).map(|p| pts(p.player)).collect();
        same.sort_by(|x, y| y.partial_cmp(x).unwrap());
        if same.len() > 0 && pts(*s) >= same[(same.len() - 1).min(2)] {
            hits += 1;
        }
    }
    let xi_actual = snap.xi.iter().map(|i| pts(*i)).sum::<f64>() + snap.stars.iter().map(|i| pts(*i) * (STAR_MULTIPLIER - 1.0)).sum::<f64>();
    let mut diffs: Vec<(u64, f64)> = snap.preds.iter().map(|p| (p.player, p.expected - pts(p.player))).collect();
    diffs.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap().then(x.0.cmp(&y.0)));
    let over: Vec<(u64, f64)> = diffs.iter().filter(|d| d.1 > 0.0).take(3).cloned().collect();
    let under: Vec<(u64, f64)> = diffs.iter().rev().filter(|d| d.1 < 0.0).take(3).map(|d| (d.0, -d.1)).collect();
    Some(Scorecard { key: snap.key.clone(), players: snap.preds.len(), mae, pearson: pearson(&e, &a), star_hits: hits, star_picks: snap.stars.len(), xi_predicted: snap.xi_predicted, xi_actual, over, under })
}
