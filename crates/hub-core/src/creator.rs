//! The action creator: a football move the user draws on a tactics board, its timing, and the input the recap's 3D
//! engine plays it from.
//!
//! A `Creation` holds the players where they start and the steps of the move. `simulate` turns it into one track per
//! player and one for the ball, 30 positions a second: the board preview draws these and the 3D scene plays the same
//! ones, so what is previewed is what is rendered. `props` writes a normal `RecapInput` (one key action with its rows, as
//! a real match has) plus the field `created` with the tracks, for the `Created` composition in `video/src/creator`.
//!
//! Frame: metres, the home side attacks toward x = 105, y grows to its left (`coords: "home"`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const L: f32 = 105.0;
pub const W: f32 = 68.0;
pub const FPS: f32 = 30.0;
/// Players of one side on the board at most.
pub const MAX_SIDE: usize = 11;
const GOAL_HALF: f32 = 3.66;
const BAR: f32 = 2.44;
/// The fastest a player is ever made to run to reach a pass.
const TOP_SPEED: f32 = 8.0;
pub type P2 = [f32; 2];

/// Shirt, number and trim, shorts, socks: the plain kits offered in the creator.
pub const KITS: [(&str, [&str; 4]); 12] = [
    ("Lime", ["#b8f400", "#101418", "#101418", "#b8f400"]),
    ("Red", ["#c8102e", "#f4f5f7", "#f4f5f7", "#c8102e"]),
    ("Blue", ["#1e4fa3", "#f4f5f7", "#f4f5f7", "#1e4fa3"]),
    ("Sky", ["#7cc4ff", "#14234b", "#f4f5f7", "#7cc4ff"]),
    ("White", ["#f4f5f7", "#14234b", "#14234b", "#f4f5f7"]),
    ("Black", ["#1c2024", "#f4f5f7", "#1c2024", "#1c2024"]),
    ("Yellow", ["#fde100", "#111318", "#111318", "#fde100"]),
    ("Orange", ["#f36c21", "#111318", "#f36c21", "#f36c21"]),
    ("Green", ["#0f7a45", "#f4f5f7", "#f4f5f7", "#0f7a45"]),
    ("Navy", ["#16264f", "#f4f5f7", "#16264f", "#16264f"]),
    ("Purple", ["#6a2fa0", "#f4f5f7", "#f4f5f7", "#6a2fa0"]),
    ("Claret", ["#7a1f3d", "#8ec5ee", "#f4f5f7", "#7a1f3d"]),
];
const KEEPER: [&str; 2] = ["#f29a1e", "#1fb0c0"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Pass,
    Dribble,
    Run,
    Shot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    #[default]
    Goal,
    Saved,
    OffTarget,
    Woodwork,
    Blocked,
}
impl Outcome {
    pub const ALL: [(Outcome, &'static str); 5] = [(Outcome::Goal, "Goal"), (Outcome::Saved, "Saved"), (Outcome::Woodwork, "Post"), (Outcome::OffTarget, "Wide"), (Outcome::Blocked, "Blocked")];
    fn key(self) -> &'static str {
        match self {
            Outcome::Goal => "goal",
            Outcome::Saved => "saved",
            Outcome::OffTarget => "off_target",
            Outcome::Woodwork => "woodwork",
            Outcome::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Body {
    #[default]
    Right,
    Left,
    Head,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub outcome: Outcome,
    pub body: Body,
    /// -1 right post .. +1 left post, seen by the shooter
    pub u: f32,
    /// 0 ground .. 1 crossbar
    pub z: f32,
}
impl Default for Shot {
    fn default() -> Self {
        Shot { outcome: Outcome::Goal, body: Body::Right, u: 0.7, z: 0.35 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub kind: StepKind,
    pub player: String,
    /// The way from where the player is: the last point is the destination. Empty on a pass played to a player's feet.
    #[serde(default)]
    pub path: Vec<P2>,
    #[serde(default)]
    pub receiver: Option<String>,
    /// Seconds: for a run, when it starts; for the ball, the pause before this touch.
    #[serde(default)]
    pub start: f32,
    /// 0 slow to 3 as fast as it goes
    #[serde(default = "one")]
    pub pace: u8,
    #[serde(default)]
    pub lofted: bool,
    /// The user's own words for this step, shown in the video. `read_note` also takes what it understands from them.
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub shot: Option<Shot>,
}
fn one() -> u8 {
    1
}
impl Step {
    pub fn new(kind: StepKind, player: &str) -> Step {
        Step { kind, player: player.into(), path: vec![], receiver: None, start: 0.0, pace: if kind == StepKind::Run { 2 } else { 1 }, lofted: false, note: String::new(), shot: (kind == StepKind::Shot).then(Shot::default) }
    }
    pub fn on_ball(&self) -> bool {
        self.kind != StepKind::Run
    }
    pub fn paces(kind: StepKind) -> [&'static str; 4] {
        match kind {
            StepKind::Pass => ["Soft", "Normal", "Firm", "Hard"],
            _ => ["Walk", "Jog", "Run", "Sprint"],
        }
    }
    fn speed(&self) -> f32 {
        let i = self.pace.min(3) as usize;
        if self.kind == StepKind::Dribble { [1.8, 3.2, 4.8, 6.2][i] } else { [2.0, 4.0, 6.0, 7.6][i] }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Actor {
    pub id: String,
    /// 0 home, 1 away
    pub side: usize,
    pub number: u32,
    pub name: String,
    #[serde(default)]
    pub keeper: bool,
    pub at: P2,
    /// a character of the character designer (`characters.json`), by id
    #[serde(default)]
    pub character: Option<String>,
    /// the look of a real player, taken over with a match
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Side {
    pub name: String,
    pub kit: [String; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Creation {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub teams: [Side; 2],
    pub players: Vec<Actor>,
    /// who has the ball at the start
    pub owner: String,
    pub steps: Vec<Step>,
    /// players without a step of their own move with the ball, as a team does
    #[serde(default = "yes")]
    pub shape: bool,
    /// the video shows the move on the tactics board before it is played
    #[serde(default = "yes")]
    pub board_first: bool,
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    Full,
    Attack,
    Example,
}
impl Template {
    pub const ALL: [(Template, &'static str); 3] = [(Template::Full, "Two full teams"), (Template::Attack, "Attack, 5 against 4"), (Template::Example, "Example move")];
}

fn kit(name: &str) -> [String; 4] {
    KITS.iter().find(|k| k.0 == name).unwrap_or(&KITS[0]).1.map(String::from)
}
pub fn dist(a: P2, b: P2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn mix(a: P2, b: P2, k: f32) -> P2 {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}
fn flip(p: P2) -> P2 {
    [L - p[0], W - p[1]]
}
fn r3(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}
fn r2(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

impl Creation {
    pub fn new(id: &str, t: Template) -> Creation {
        // (number, x, y) in the side's own attacking frame
        let home: &[(u32, f32, f32)] = match t {
            Template::Full => &[(1, 8.0, 34.0), (2, 46.0, 9.0), (4, 36.0, 26.0), (5, 36.0, 43.0), (3, 46.0, 59.0), (6, 50.0, 34.0), (8, 60.0, 47.0), (10, 62.0, 22.0), (7, 75.0, 9.0), (9, 80.0, 35.0), (11, 75.0, 59.0)],
            _ => &[(6, 58.0, 34.0), (10, 68.0, 24.0), (7, 74.0, 8.0), (9, 82.0, 36.0), (11, 74.0, 58.0)],
        };
        let away: &[(u32, f32, f32)] = match t {
            Template::Full => &[(1, 4.0, 34.0), (2, 19.0, 13.0), (4, 16.0, 27.5), (5, 16.0, 41.0), (3, 19.0, 55.0), (6, 28.0, 34.0), (8, 32.0, 21.0), (10, 32.0, 47.0), (7, 45.0, 13.0), (9, 52.0, 30.0), (11, 45.0, 56.0)],
            _ => &[(1, 4.0, 34.0), (2, 19.0, 14.0), (4, 16.0, 28.0), (5, 16.0, 40.0), (3, 19.0, 54.0)],
        };
        let mut players = vec![];
        for (side, list) in [home, away].into_iter().enumerate() {
            for &(n, x, y) in list {
                let at = if side == 0 { [x, y] } else { flip([x, y]) };
                players.push(Actor { id: format!("{}{n}", ["h", "a"][side]), side, number: n, name: format!("Player {n}"), keeper: n == 1, at, character: None, look: None });
            }
        }
        let mut c = Creation {
            version: 1,
            id: id.into(),
            name: if t == Template::Example { "One-two and finish".into() } else { "My action".into() },
            teams: [Side { name: "Red".into(), kit: kit("Red") }, Side { name: "Blue".into(), kit: kit("Blue") }],
            players,
            owner: if t == Template::Full { "h6".into() } else { "h10".into() },
            steps: vec![],
            shape: true,
            board_first: true,
        };
        if t == Template::Example {
            let mut s = Step::new(StepKind::Dribble, "h10");
            s.path = vec![[74.0, 25.0]];
            s.pace = 2;
            s.note = "Number 10 drives at the defence".into();
            c.steps.push(s);
            let mut s = Step::new(StepKind::Pass, "h10");
            s.receiver = Some("h9".into());
            s.pace = 2;
            c.steps.push(s);
            let mut s = Step::new(StepKind::Run, "h10");
            s.path = vec![[82.0, 24.0], [90.0, 27.5]];
            s.start = 1.55;
            s.pace = 3;
            c.steps.push(s);
            let mut s = Step::new(StepKind::Pass, "h9");
            s.receiver = Some("h10".into());
            s.path = vec![[90.0, 27.5]];
            s.start = 0.15;
            s.note = "First-time return into the box".into();
            c.steps.push(s);
            let mut s = Step::new(StepKind::Shot, "h10");
            s.note = "Low into the far corner".into();
            s.shot = Some(Shot { outcome: Outcome::Goal, body: Body::Right, u: 0.8, z: 0.15 });
            c.steps.push(s);
            let mut s = Step::new(StepKind::Run, "h11");
            s.path = vec![[84.0, 54.0], [95.0, 43.0]];
            s.start = 0.6;
            c.steps.push(s);
        }
        c
    }

    pub fn actor(&self, id: &str) -> Option<&Actor> {
        self.players.iter().find(|p| p.id == id)
    }
    pub fn index(&self, id: &str) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    /// A new player of `side` with the lowest free number; None when the side is complete.
    pub fn add_player(&mut self, side: usize, at: P2) -> Option<String> {
        if self.players.iter().filter(|p| p.side == side).count() >= MAX_SIDE {
            return None;
        }
        let no_keeper = !self.players.iter().any(|p| p.side == side && p.keeper);
        let near_goal = if side == 0 { at[0] < 6.0 } else { at[0] > L - 6.0 };
        let keeper = no_keeper && near_goal && (at[1] - W / 2.0).abs() < 8.0;
        let n = (if keeper { 1 } else { 2 }..100).find(|n| !self.players.iter().any(|p| p.side == side && p.number == *n))?;
        let id = (1..).map(|i| format!("{}{}", ["h", "a"][side], if i == 1 { n } else { 100 + i })).find(|i| self.actor(i).is_none())?;
        self.players.push(Actor { id: id.clone(), side, number: n, name: format!("Player {n}"), keeper, at, character: None, look: None });
        if self.owner.is_empty() {
            self.owner = id.clone();
        }
        Some(id)
    }

    pub fn remove_player(&mut self, id: &str) {
        self.players.retain(|p| p.id != id);
        self.steps.retain(|s| s.player != id && s.receiver.as_deref() != Some(id));
        if self.owner == id {
            self.owner = self.players.iter().find(|p| !p.keeper).or(self.players.first()).map(|p| p.id.clone()).unwrap_or_default();
        }
        self.normalise();
    }

    /// Who has the ball after every step.
    pub fn owner_at_end(&self) -> Option<String> {
        if self.has_shot() {
            return None;
        }
        Some(self.steps.iter().rev().find(|s| s.kind == StepKind::Pass).and_then(|s| s.receiver.clone()).unwrap_or(self.owner.clone())).filter(|o| self.actor(o).is_some())
    }
    pub fn has_shot(&self) -> bool {
        self.steps.iter().any(|s| s.kind == StepKind::Shot)
    }

    /// Keeps the steps a chain that can happen: every touch belongs to whoever has the ball by then, nobody passes to
    /// himself, nothing follows a shot, and every point lies on or just off the pitch.
    pub fn normalise(&mut self) {
        let ids: Vec<String> = self.players.iter().map(|p| p.id.clone()).collect();
        if !ids.contains(&self.owner) {
            self.owner = ids.first().cloned().unwrap_or_default();
        }
        for p in &mut self.players {
            p.at = on_pitch(p.at);
        }
        let mut owner = self.owner.clone();
        let mut shot = false;
        self.steps.retain_mut(|s| {
            s.path.iter_mut().for_each(|p| *p = on_pitch(*p));
            s.start = if s.start.is_finite() { s.start.clamp(0.0, 60.0) } else { 0.0 };
            if s.kind == StepKind::Run {
                return ids.contains(&s.player) && !s.path.is_empty();
            }
            if shot || ids.is_empty() {
                return false;
            }
            s.player = owner.clone();
            match s.kind {
                StepKind::Pass => match &s.receiver {
                    Some(r) if ids.contains(r) && *r != owner => owner = r.clone(),
                    _ => return false,
                },
                StepKind::Dribble => return !s.path.is_empty(),
                StepKind::Shot => {
                    shot = true;
                    let k = s.shot.get_or_insert_default();
                    k.u = k.u.clamp(-1.6, 1.6);
                    k.z = k.z.clamp(0.0, 1.6);
                }
                StepKind::Run => {}
            }
            true
        });
    }

    /// Puts the names, numbers, kits and looks of a built match (`recap_input.json`) on the players that are on the
    /// board. Where everybody stands and what was drawn stays; each takes the starter whose place in the team is nearest.
    pub fn take_match(&mut self, input: &Value) -> usize {
        let input = if input["input"].is_object() { &input["input"] } else { input };
        let mut n = 0;
        for (side, key) in ["home", "away"].into_iter().enumerate() {
            let t = &input["match"][key];
            if let Some(name) = t["name"].as_str() {
                self.teams[side].name = name.into();
            }
            for (i, k) in ["shirt", "trim", "shorts", "socks"].iter().enumerate() {
                if let Some(c) = t["kit"][k].as_str().filter(|c| is_hex(c)) {
                    self.teams[side].kit[i] = c.into();
                }
            }
            let mut squad: Vec<(&Value, bool, P2)> = input["players"].as_array().into_iter().flatten().filter(|p| p["side"] == key && p["on"][0].as_f64().unwrap_or(0.0) <= 0.01).map(|p| (p, p["pos"] == "GK", [p["slot"][0].as_f64().unwrap_or(50.0) as f32, p["slot"][1].as_f64().unwrap_or(34.0) as f32])).collect();
            let mut mine: Vec<usize> = (0..self.players.len()).filter(|&i| self.players[i].side == side).collect();
            while !mine.is_empty() && !squad.is_empty() {
                let mut best = (f32::MAX, 0, 0);
                for (a, &i) in mine.iter().enumerate() {
                    let p = &self.players[i];
                    let at = if side == 0 { p.at } else { flip(p.at) };
                    for (b, q) in squad.iter().enumerate() {
                        let d = dist(at, q.2) + if p.keeper != q.1 { 1000.0 } else { 0.0 };
                        if d < best.0 {
                            best = (d, a, b);
                        }
                    }
                }
                let (i, q) = (mine.swap_remove(best.1), squad.swap_remove(best.2).0);
                let p = &mut self.players[i];
                p.name = q["name"].as_str().unwrap_or("Player").into();
                p.number = q["number"].as_u64().unwrap_or(p.number as u64) as u32;
                p.look = q["look"].is_object().then(|| q["look"].clone());
                n += 1;
            }
        }
        n
    }
}

fn is_hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn on_pitch(p: P2) -> P2 {
    let f = |v: f32, max: f32| if v.is_finite() { v.clamp(-1.0, max + 1.0) } else { max / 2.0 };
    [f(p[0], L), f(p[1], W)]
}

/// Takes what it understands of the user's words into the step. Returns true when something changed.
pub fn read_note(s: &mut Step, side: usize, from: P2) -> bool {
    let before = s.clone();
    let t = format!(" {} ", s.note.to_lowercase().replace(['-', ',', '.', '!', ';', ':'], " ").split_whitespace().collect::<Vec<_>>().join(" "));
    let has = |xs: &[&str]| xs.iter().any(|x| t.contains(&format!(" {x} ")));
    if s.kind == StepKind::Pass {
        if has(&["chip", "chips", "chipped", "lob", "lobs", "lofted", "cross", "crosses", "over the top", "long ball", "in the air", "high"]) {
            s.lofted = true;
        }
        if has(&["on the ground", "along the ground", "on the floor", "low"]) {
            s.lofted = false;
        }
        if has(&["hard", "drilled", "driven"]) {
            s.pace = 3;
        } else if has(&["firm", "fast", "quick"]) {
            s.pace = 2;
        } else if has(&["soft", "softly", "slow", "gentle"]) {
            s.pace = 0;
        }
    }
    if matches!(s.kind, StepKind::Run | StepKind::Dribble) {
        if has(&["sprint", "sprints", "full speed", "as fast as he can"]) {
            s.pace = 3;
        } else if has(&["walk", "walks", "slowly"]) {
            s.pace = 0;
        } else if has(&["jog", "jogs"]) {
            s.pace = 1;
        }
    }
    if let (StepKind::Shot, Some(k)) = (s.kind, s.shot.as_mut()) {
        if has(&["header", "head", "heads", "headed"]) {
            k.body = Body::Head;
        } else if has(&["left foot", "left footed"]) {
            k.body = Body::Left;
        } else if has(&["right foot", "right footed"]) {
            k.body = Body::Right;
        }
        // the near post is on the side he shoots from; the attacker's left is +1
        let y = if side == 0 { from[1] } else { W - from[1] };
        let near = if y >= W / 2.0 { 1.0 } else { -1.0 };
        let left = has(&["left corner", "top left", "bottom left", "left post"]);
        let right = has(&["right corner", "top right", "bottom right", "right post"]);
        if has(&["far post", "far corner"]) {
            k.u = -near * 0.82;
        } else if has(&["near post", "near corner"]) {
            k.u = near * 0.82;
        } else if left {
            k.u = 0.82;
        } else if right {
            k.u = -0.82;
        } else if has(&["down the middle", "straight at the keeper", "straight at the goalkeeper"]) {
            k.u = 0.05;
        }
        if has(&["top corner", "top left", "top right", "roof of the net", "high"]) {
            k.z = 0.86;
        } else if has(&["bottom corner", "bottom left", "bottom right", "low", "along the ground"]) {
            k.z = 0.12;
        }
        if has(&["save", "saves", "saved"]) {
            k.outcome = Outcome::Saved;
        } else if has(&["off the post", "hits the post", "off the bar", "hits the bar", "crossbar", "woodwork"]) {
            k.outcome = Outcome::Woodwork;
        } else if has(&["blocked", "blocks"]) {
            k.outcome = Outcome::Blocked;
        } else if has(&["wide", "over the bar", "misses", "miss"]) {
            k.outcome = Outcome::OffTarget;
        } else if has(&["goal", "scores", "score"]) {
            k.outcome = Outcome::Goal;
        }
    }
    if s.on_ball() {
        if has(&["first time", "one touch"]) {
            s.start = 0.0;
        }
        // "wait 2 seconds", "after 1.5 s"
        let raw = s.note.to_lowercase();
        let w: Vec<&str> = raw.split_whitespace().collect();
        for x in w.windows(2) {
            if let (true, Ok(v)) = (["wait", "waits", "after"].contains(&x[0]), x[1].trim_end_matches(['s', ',']).parse::<f32>()) {
                s.start = v.clamp(0.0, 10.0);
            }
        }
    }
    *s != before
}

// ---------------------------------------------------------------- the simulation
#[derive(Debug, Clone)]
struct Move {
    t0: f32,
    t1: f32,
    pts: Vec<P2>,
    /// summed length up to each point
    at: Vec<f32>,
    /// speeds up from standing, slows down to it
    ramp: [bool; 2],
}
impl Move {
    fn new(t0: f32, t1: f32, pts: Vec<P2>, rolling: bool) -> Move {
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at.last().unwrap() + dist(w[0], w[1]));
        }
        Move { t0, t1, pts, at, ramp: [!rolling, true] }
    }
    fn end(&self) -> P2 {
        *self.pts.last().unwrap()
    }
    fn done(&self, t: f32) -> f32 {
        let d = (self.t1 - self.t0).max(1e-3);
        let x = ((t - self.t0) / d).clamp(0.0, 1.0);
        let r = |on: bool| if on { (0.45 / d).min(0.45) } else { 0.0 };
        let (a, b) = (r(self.ramp[0]), r(self.ramp[1]));
        let v = 1.0 / (1.0 - (a + b) / 2.0);
        if x < a {
            v * x * x / (2.0 * a)
        } else if x > 1.0 - b {
            1.0 - v * (1.0 - x) * (1.0 - x) / (2.0 * b)
        } else {
            v * (x - a / 2.0)
        }
    }
    fn along(&self, s: f32) -> P2 {
        let s = s * self.at.last().unwrap();
        let i = self.at.partition_point(|a| *a < s).clamp(1, self.pts.len() - 1);
        let (a, b) = (self.at[i - 1], self.at[i]);
        mix(self.pts[i - 1], self.pts[i], if b > a { ((s - a) / (b - a)).clamp(0.0, 1.0) } else { 1.0 })
    }
    fn pos(&self, t: f32) -> P2 {
        self.along(self.done(t))
    }
    /// Ends the move at `t`, wherever it has got to.
    fn cut(&mut self, t: f32) {
        let k = self.done(t);
        let (end, total) = (self.along(k), *self.at.last().unwrap());
        let mut pts: Vec<P2> = self.pts.iter().zip(&self.at).filter(|(_, a)| **a < k * total - 1e-3).map(|(p, _)| *p).collect();
        if pts.is_empty() {
            pts.push(self.pts[0]);
        }
        pts.push(end);
        let ramp = self.ramp[0];
        *self = Move::new(self.t0, t.max(self.t0 + 0.01), pts, !ramp);
        self.ramp[1] = false;
    }
}

/// Corners rounded off, so a drawn path is one a player can run.
pub fn rounded(pts: &[P2]) -> Vec<P2> {
    let mut v = pts.to_vec();
    for _ in 0..3 {
        if v.len() < 3 {
            break;
        }
        let mut o = vec![v[0]];
        for i in 0..v.len() - 1 {
            if i > 0 {
                o.push(mix(v[i], v[i + 1], 0.25));
            }
            if i + 2 < v.len() {
                o.push(mix(v[i], v[i + 1], 0.75));
            }
        }
        o.push(*v.last().unwrap());
        v = o;
    }
    v
}

/// A freehand line reduced to the points that carry its shape.
pub fn simplify(pts: &[P2], tol: f32) -> Vec<P2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let l = dist(a, b);
    let off = |p: P2| if l < 1e-3 { dist(a, p) } else { ((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])).abs() / l };
    let (i, d) = pts.iter().enumerate().skip(1).take(pts.len() - 2).map(|(i, p)| (i, off(*p))).max_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
    if d <= tol {
        return vec![a, b];
    }
    let mut v = simplify(&pts[..=i], tol);
    v.pop();
    v.extend(simplify(&pts[i..], tol));
    v
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Touch {
    pub kind: StepKind,
    pub player: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub t0: f32,
    pub t1: f32,
    pub lofted: bool,
}

/// A creation worked out in time.
#[derive(Debug, Clone, Default)]
pub struct Sim {
    pub dur: f32,
    /// x, y and height, one row per frame
    pub ball: Vec<[f32; 3]>,
    /// one track per player, in the order of `Creation::players`
    pub tracks: Vec<Vec<P2>>,
    /// when each step begins and ends, in the order of `Creation::steps`
    pub spans: Vec<(f32, f32)>,
    /// the way each step takes across the pitch
    pub lines: Vec<Vec<P2>>,
    pub touches: Vec<Touch>,
    /// when the ball is free for the next touch
    pub free: f32,
    pub shot: Option<(f32, f32)>,
    /// steps that could not happen as drawn, in plain words
    pub warnings: Vec<(usize, String)>,
}
impl Sim {
    fn at<const N: usize>(v: &[[f32; N]], t: f32) -> [f32; N] {
        if v.is_empty() {
            return [0.0; N];
        }
        let x = (t * FPS).clamp(0.0, (v.len() - 1) as f32);
        let (i, k) = (x as usize, x.fract());
        let (a, b) = (v[i], v[(i + 1).min(v.len() - 1)]);
        std::array::from_fn(|j| a[j] + (b[j] - a[j]) * k)
    }
    pub fn pos(&self, player: usize, t: f32) -> P2 {
        self.tracks.get(player).map(|v| Self::at(v, t)).unwrap_or([L / 2.0, W / 2.0])
    }
    pub fn ball_at(&self, t: f32) -> [f32; 3] {
        Self::at(&self.ball, t)
    }
}

/// Everyone's moves so far, plus the runs that were drawn but not needed yet.
struct Field {
    start: Vec<P2>,
    moves: Vec<Vec<Move>>,
    runs: Vec<Vec<(usize, Step)>>,
    spans: Vec<(f32, f32)>,
    lines: Vec<Vec<P2>>,
}
impl Field {
    fn rest(&self, p: usize) -> (f32, P2) {
        self.moves[p].last().map(|m| (m.t1, m.end())).unwrap_or((0.0, self.start[p]))
    }
    fn go(&mut self, p: usize, t0: f32, t1: f32, pts: Vec<P2>) {
        let rolling = match self.moves[p].last_mut() {
            Some(m) if t0 - m.t1 < 0.2 => {
                m.ramp[1] = false;
                true
            }
            _ => false,
        };
        self.moves[p].push(Move::new(t0, t1, pts, rolling));
    }
    /// Starts the drawn runs of `p` that begin by `t`.
    fn until(&mut self, p: usize, t: f32) {
        while self.runs[p].first().is_some_and(|(_, s)| s.start.max(self.rest(p).0) <= t) {
            let (i, s) = self.runs[p].remove(0);
            let (free, from) = self.rest(p);
            let t0 = s.start.max(free);
            let mut pts = vec![from];
            pts.extend(&s.path);
            let pts = rounded(&pts);
            let len: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
            let t1 = t0 + (len / s.speed()).max(0.3);
            self.spans[i] = (t0, t1);
            self.lines[i] = pts.clone();
            self.go(p, t0, t1, pts);
        }
    }
    fn pos(&mut self, p: usize, t: f32) -> P2 {
        self.until(p, t);
        self.sample(p, t)
    }
    fn sample(&self, p: usize, t: f32) -> P2 {
        match self.moves[p].iter().rev().find(|m| m.t0 <= t) {
            Some(m) => m.pos(t),
            None => self.start[p],
        }
    }
    /// Breaks off what `p` is doing at `t`.
    fn stop(&mut self, p: usize, t: f32) {
        self.until(p, t);
        if let Some(m) = self.moves[p].last_mut().filter(|m| m.t1 > t + 0.02) {
            m.cut(t);
        }
    }
}

/// Seconds a pass of `d` metres is on its way.
fn pass_time(d: f32, s: &Step) -> f32 {
    let k = [0.72, 1.0, 1.25, 1.5][s.pace.min(3) as usize];
    let v = if s.lofted { (9.0 + d * 0.22).clamp(10.0, 20.0) } else { (11.0 + d * 0.33).clamp(12.0, 22.0) };
    (d / (v * k)).max(0.25)
}

/// Works the creation out: who is where at any moment, and the ball.
pub fn simulate(c: &Creation) -> Sim {
    let n = c.players.len();
    if n == 0 {
        return Sim { dur: 1.0, spans: vec![(0.0, 0.0); c.steps.len()], lines: vec![vec![]; c.steps.len()], ..Default::default() };
    }
    let ix: HashMap<&str, usize> = c.players.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
    let mut f = Field { start: c.players.iter().map(|p| p.at).collect(), moves: vec![vec![]; n], runs: vec![vec![]; n], spans: vec![(0.0, 0.0); c.steps.len()], lines: vec![vec![]; c.steps.len()] };
    for (i, s) in c.steps.iter().enumerate() {
        if let (StepKind::Run, Some(&p)) = (s.kind, ix.get(s.player.as_str())) {
            f.runs[p].push((i, s.clone()));
        }
    }
    f.runs.iter_mut().for_each(|r| r.sort_by(|a, b| a.1.start.total_cmp(&b.1.start)));

    // the ball: held by somebody, or on its way
    enum Leg {
        Held { p: usize, t0: f32 },
        Fly { t0: f32, t1: f32, a: P2, b: P2, h: f32, z1: f32 },
        Lies { t0: f32, at: P2 },
    }
    let mut legs: Vec<Leg> = vec![];
    let mut touches = vec![];
    let mut warnings = vec![];
    let mut owner = ix.get(c.owner.as_str()).copied().unwrap_or(0);
    let mut busy = vec![false; n];
    busy[owner] = true;
    legs.push(Leg::Held { p: owner, t0: 0.0 });
    let (mut free, mut shot) = (0.0f32, None);
    for (i, s) in c.steps.iter().enumerate().filter(|(_, s)| s.on_ball()) {
        let mut t0 = free + s.start;
        let mut a = f.pos(owner, t0);
        let id = c.players[owner].id.clone();
        match s.kind {
            StepKind::Dribble => {
                f.stop(owner, t0);
                let mut pts = vec![a];
                pts.extend(&s.path);
                let pts = rounded(&pts);
                let len: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
                let t1 = t0 + (len / s.speed()).max(0.3);
                f.lines[i] = pts.clone();
                f.go(owner, t0, t1, pts);
                touches.push(Touch { kind: s.kind, player: id, to: None, t0, t1, lofted: false });
                free = t1;
            }
            StepKind::Pass => {
                let Some(&r) = s.receiver.as_deref().and_then(|r| ix.get(r)) else { continue };
                if r == owner {
                    continue;
                }
                busy[r] = true;
                let (b, mut t1);
                if let Some(&to) = s.path.last() {
                    // into space: he has to be there when the ball is
                    b = to;
                    let fly = pass_time(dist(a, b), s);
                    t1 = t0 + fly;
                    f.until(r, t1);
                    // he is on a drawn run to this very spot: the ball is weighted, then held back, to meet him there
                    let (end, at) = f.rest(r);
                    if end > t1 && dist(at, b) < 1.5 {
                        t0 = (end - fly * 1.45).max(t0);
                        a = f.pos(owner, t0);
                        t1 = end;
                    }
                    let there = f.pos(r, t1);
                    if dist(there, b) > 1.2 {
                        f.stop(r, t0);
                        let (last, from) = f.rest(r);
                        let d = dist(from, b);
                        let from_t = last.max(t1 - (d / 5.5).max(0.4));
                        let arrive = t1.max(from_t + d / TOP_SPEED + 0.25);
                        f.go(r, from_t, arrive, vec![from, b]);
                        if arrive > t1 + 0.35 {
                            warnings.push((i, format!("{} gets to this pass {:.1} s after the ball", c.players[r].name, arrive - t1)));
                        }
                        legs.push(Leg::Fly { t0, t1, a, b, h: loft(s, dist(a, b)), z1: 0.0 });
                        legs.push(Leg::Lies { t0: t1, at: b });
                        f.spans[i] = (t0, t1);
                        f.lines[i] = vec![a, b];
                        touches.push(Touch { kind: s.kind, player: id, to: Some(c.players[r].id.clone()), t0, t1, lofted: s.lofted });
                        t1 = arrive;
                        legs.push(Leg::Held { p: r, t0: t1 });
                        (free, owner) = (t1, r);
                        continue;
                    }
                } else {
                    // to his feet, wherever he is by then
                    let mut to = f.pos(r, t0);
                    t1 = t0;
                    for _ in 0..8 {
                        t1 = t0 + pass_time(dist(a, to), s);
                        to = f.pos(r, t1);
                    }
                    b = to;
                }
                legs.push(Leg::Fly { t0, t1, a, b, h: loft(s, dist(a, b)), z1: 0.0 });
                legs.push(Leg::Held { p: r, t0: t1 });
                f.lines[i] = vec![a, b];
                touches.push(Touch { kind: s.kind, player: id, to: Some(c.players[r].id.clone()), t0, t1, lofted: s.lofted });
                (free, owner) = (t1, r);
            }
            StepKind::Shot => {
                let k = s.shot.clone().unwrap_or_default();
                let side = c.players[owner].side;
                let (u, z) = placed(&k);
                let y = W / 2.0 + u * GOAL_HALF * if side == 0 { 1.0 } else { -1.0 };
                let b = [if side == 0 { L } else { 0.0 }, y];
                let d = dist(a, b);
                // the same figures as the finish in video/src/recap/plan.mjs
                let share = match k.outcome {
                    Outcome::Blocked => (d * 0.35).min(3.2) / d.max(0.1),
                    Outcome::Saved => 1.0 - (d * 0.2).min(1.3) / d.max(0.1),
                    _ => 1.0,
                };
                let flight = (d / if k.body == Body::Head { 14.0 } else { 21.0 }).clamp(0.42, 1.15) * if k.outcome == Outcome::Blocked { share.max(0.3) } else { share };
                let (e, t1) = (mix(a, b, share), t0 + flight);
                if d > 45.0 {
                    warnings.push((i, format!("This shot is {d:.0} metres out")));
                }
                legs.push(Leg::Fly { t0, t1, a, b: e, h: 0.3, z1: z * BAR * share });
                legs.push(Leg::Lies { t0: t1, at: if k.outcome == Outcome::Goal { [b[0] + (b[0] - a[0]).signum() * 1.4, y] } else { e } });
                f.lines[i] = vec![a, e];
                touches.push(Touch { kind: s.kind, player: id, to: None, t0, t1, lofted: false });
                shot = Some((t0, t1));
                free = t1;
            }
            StepKind::Run => unreachable!(),
        }
        f.spans[i] = (t0, free);
    }
    for p in 0..n {
        f.until(p, f32::MAX);
    }
    let last = f.moves.iter().flatten().map(|m| m.t1).fold(free, f32::max);
    let dur = (last + 0.5).max(shot.map_or(0.0, |s| s.1 + 1.2)).clamp(1.0, 120.0);
    let frames = (dur * FPS).ceil() as usize + 1;
    let time = |i: usize| i as f32 / FPS;
    let ball: Vec<[f32; 3]> = (0..frames)
        .map(|i| {
            let t = time(i);
            let leg = legs.iter().rev().find(|l| match l {
                Leg::Held { t0, .. } | Leg::Fly { t0, .. } | Leg::Lies { t0, .. } => *t0 <= t,
            });
            match leg {
                Some(Leg::Held { p, .. }) => {
                    let q = f.sample(*p, t);
                    [q[0], q[1], 0.0]
                }
                Some(Leg::Fly { t0, t1, a, b, h, z1 }) => {
                    let k = ((t - t0) / (t1 - t0).max(1e-3)).clamp(0.0, 1.0);
                    let e = 1.0 - (1.0 - k).powf(1.25);
                    let q = mix(*a, *b, e);
                    [q[0], q[1], h * 4.0 * k * (1.0 - k) + z1 * k]
                }
                Some(Leg::Lies { at, .. }) => [at[0], at[1], 0.0],
                None => [L / 2.0, W / 2.0, 0.0],
            }
        })
        .collect();

    let moves = |p: usize| !f.moves[p].is_empty();
    let mut tracks: Vec<Vec<P2>> = (0..n).map(|p| (0..frames).map(|i| f.sample(p, time(i))).collect()).collect();
    if c.shape {
        // the rest of both teams shift with the ball, a second behind it, never far from where they were put
        let half = (FPS * 1.1) as usize;
        let mut sum = vec![[0.0f64; 2]];
        for b in &ball {
            let l = *sum.last().unwrap();
            sum.push([l[0] + b[0] as f64, l[1] + b[1] as f64]);
        }
        // before the first frame the ball lay where it starts
        let soft = |i: usize| -> P2 {
            let from = i.saturating_sub(2 * half);
            let pad = (2 * half + 1 - (i - from + 1)) as f64;
            std::array::from_fn(|k| ((sum[i + 1][k] - sum[from][k] + pad * ball[0][k] as f64) / (2 * half + 1) as f64) as f32)
        };
        let shift: Vec<P2> = (0..frames).map(|i| { let s = soft(i); [s[0] - ball[0][0], s[1] - ball[0][1]] }).collect();
        for p in (0..n).filter(|&p| !busy[p] && !moves(p)) {
            let a = &c.players[p];
            let (kx, ky) = if a.keeper { (0.04, 0.1) } else { (0.26, 0.2) };
            let mut v: Vec<P2> = shift.iter().map(|s| [(a.at[0] + (s[0] * kx).clamp(-9.0, 9.0)).clamp(0.6, L - 0.6), (a.at[1] + (s[1] * ky).clamp(-7.0, 7.0)).clamp(0.6, W - 0.6)]).collect();
            // out of the way of those who take part
            for q in (0..n).filter(|&q| q != p && (busy[q] || moves(q))) {
                for (x, o) in v.iter_mut().zip(&tracks[q]) {
                    let d = dist(*x, *o);
                    if d < 1.6 {
                        let u = if d > 0.05 { [(x[0] - o[0]) / d, (x[1] - o[1]) / d] } else { [0.0, 1.0] };
                        *x = [o[0] + u[0] * 1.6, o[1] + u[1] * 1.6];
                    }
                }
            }
            let v2: Vec<P2> = (0..frames)
                .map(|i| {
                    let (lo, hi) = (i.saturating_sub(9), (i + 9).min(frames - 1));
                    let m = (hi - lo + 1) as f32;
                    std::array::from_fn(|k| v[lo..=hi].iter().map(|q| q[k]).sum::<f32>() / m)
                })
                .collect();
            tracks[p] = v2;
        }
    }
    Sim { dur, ball, tracks, spans: f.spans, lines: f.lines, touches, free, shot, warnings }
}
fn loft(s: &Step, d: f32) -> f32 {
    if s.lofted { (d * 0.13).clamp(1.6, 4.4) } else { 0.12 }
}
/// Where the ball crosses the line for this outcome: a goal goes in, a miss does not (as `finishOf` in plan.mjs).
fn placed(k: &Shot) -> (f32, f32) {
    let (mut u, mut z) = (k.u, k.z);
    let sg = if u < 0.0 { -1.0 } else { 1.0 };
    match k.outcome {
        Outcome::Goal | Outcome::Saved => (u, z) = (u.clamp(-0.93, 0.93), z.clamp(0.05, 0.9)),
        Outcome::OffTarget if u.abs() <= 1.12 && z <= 1.08 => {
            if z > 0.75 { z = 1.3 } else { u = sg * 1.32 }
        }
        Outcome::Woodwork => {
            if z > 0.8 { z = 1.03 } else { u = sg * 1.02 }
        }
        _ => {}
    }
    (u, z)
}

// ---------------------------------------------------------------- the video's input
fn short(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).take(3).collect::<String>().to_uppercase()
}

/// The props of the `Created` composition. `characters` is the content of `characters.json`, when there is one.
pub fn props(c: &Creation, characters: Option<&Value>) -> Value {
    let sim = simulate(c);
    let sides = ["home", "away"];
    let design = |id: &str| characters.and_then(|v| v["characters"].as_array()).into_iter().flatten().find(|x| x["id"] == id);
    let players: Vec<Value> = c
        .players
        .iter()
        .map(|p| {
            let own = if p.side == 0 { p.at } else { flip(p.at) };
            let pos = if p.keeper { "GK" } else if own[0] < 38.0 { "DF" } else if own[0] < 66.0 { "MF" } else { "FW" };
            let look = p.character.as_deref().and_then(design).map(|d| d["look"].clone()).filter(|l| l.is_object()).or(p.look.clone()).unwrap_or_else(|| default_look(p));
            let name = if p.name.trim().is_empty() { format!("Player {}", p.number) } else { p.name.trim().to_string() };
            // "Player 9" stays whole: the last word alone would be a number
            let short = if name.starts_with("Player ") { name.clone() } else { name.split_whitespace().last().unwrap_or("").to_string() };
            json!({ "id": p.id, "name": name, "short": short, "number": p.number, "side": sides[p.side], "pos": pos, "slot": [r2(own[0]), r2(own[1])], "on": [0, 999], "look": look })
        })
        .collect();
    let mut rows = vec![];
    let mut notes = vec![];
    let balls: Vec<(usize, &Step)> = c.steps.iter().enumerate().filter(|(_, s)| s.on_ball()).collect();
    for ((i, s), t) in balls.iter().zip(&sim.touches) {
        let line = &sim.lines[*i];
        let (Some(a), Some(b)) = (line.first(), line.last()) else { continue };
        let side = c.actor(&t.player).map_or(0, |p| p.side);
        let mut r = json!({ "id": format!("s{i}"), "period": 1, "t": r3(t.t0), "minute": 1, "side": sides[side], "player": t.player, "success": true, "x": r2(a[0]), "y": r2(a[1]) });
        match s.kind {
            StepKind::Shot => {
                let k = s.shot.clone().unwrap_or_default();
                r["kind"] = json!("shot");
                r["goal"] = json!(k.outcome == Outcome::Goal);
                r["outcome"] = json!(k.outcome.key());
                r["body"] = json!(match k.body { Body::Right => "right", Body::Left => "left", Body::Head => "head" });
                r["goal_u"] = json!(r2(k.u));
                r["goal_z"] = json!(r2(k.z));
            }
            _ => {
                r["kind"] = json!(if s.kind == StepKind::Pass { "pass" } else { "carry" });
                r["end_x"] = json!(r2(b[0]));
                r["end_y"] = json!(r2(b[1]));
            }
        }
        rows.push(r);
    }
    for (i, s) in c.steps.iter().enumerate() {
        if !s.note.trim().is_empty() {
            notes.push(json!({ "t0": r2(sim.spans[i].0), "t1": r2(sim.spans[i].1), "text": s.note.trim(), "player": s.player }));
        }
    }
    let shooter = sim.touches.iter().find(|t| t.kind == StepKind::Shot).map(|t| t.player.clone());
    let lead = shooter.clone().unwrap_or(c.owner.clone());
    let att = c.actor(&lead).map_or(0, |p| p.side);
    let outcome = c.steps.iter().find_map(|s| s.shot.as_ref().filter(|_| s.kind == StepKind::Shot)).map(|s| s.outcome);
    let keeper = c.players.iter().find(|p| p.keeper && p.side != att).map(|p| p.id.clone());
    let (kind, who, side) = match (outcome, keeper) {
        (Some(Outcome::Goal), _) => ("goal", lead.clone(), att),
        (Some(Outcome::Saved), Some(k)) => ("save", k, 1 - att),
        (Some(_), _) => ("chance", lead.clone(), att),
        (None, _) => ("other", lead.clone(), att),
    };
    let score = if kind == "goal" { if att == 0 { [1, 0] } else { [0, 1] } } else { [0, 0] };
    let assist = shooter.as_ref().and_then(|s| sim.touches.iter().rev().find(|t| t.kind == StepKind::Pass && t.to.as_ref() == Some(s))).map(|t| t.player.clone());
    let mut ka = json!({ "id": "k1", "kind": kind, "minute": 1, "side": sides[side], "player": who, "chain": rows.iter().map(|r| r["id"].clone()).collect::<Vec<_>>(), "vaep": 0 });
    if let Some(a) = assist {
        ka["assist"] = json!(a);
    }
    if kind == "goal" {
        ka["score_after"] = json!(score);
    }
    let team = |i: usize| {
        let t = &c.teams[i];
        let k = &t.kit;
        json!({
            "name": t.name, "short": short(&t.name),
            "kit": { "shirt": k[0], "trim": k[1], "shorts": k[2], "socks": k[3], "pattern": "plain" },
            "keeper": { "shirt": KEEPER[i], "trim": "#101418", "shorts": "#101418", "socks": KEEPER[i] },
        })
    };
    // the tracks go out in the attacking frame: the attack of the scene always runs toward x = 105
    let fr = |p: P2| if att == 0 { p } else { flip(p) };
    let tracks: serde_json::Map<String, Value> = c.players.iter().zip(&sim.tracks).map(|(p, v)| (p.id.clone(), json!(v.iter().map(|q| { let q = fr(*q); [r3(q[0]), r3(q[1])] }).collect::<Vec<_>>()))).collect();
    let ball: Vec<[f64; 3]> = sim.ball.iter().map(|b| { let q = fr([b[0], b[1]]); [r3(q[0]), r3(q[1]), r3(b[2])] }).collect();
    // the recap's own board can hold drawn positions too: one per player every half second, in the match frame
    let positions: Vec<Value> = c.players.iter().enumerate().flat_map(|(i, p)| {
        let sim = &sim;
        (0..=(sim.dur * 2.0) as usize).map(move |k| { let t = k as f32 / 2.0; let q = sim.pos(i, t); json!({ "player": p.id, "side": sides[p.side], "period": 1, "t": t, "x": r2(q[0]), "y": r2(q[1]) }) })
    }).collect();
    json!({ "input": {
        "match": { "id": c.id, "competition": "My action", "season": "", "matchday": 0, "date": "2026-01-01", "home": team(0), "away": team(1), "score": score, "coords": "home" },
        "players": players,
        "actions": rows,
        "positions": positions,
        "recap": { "player_of_match": { "player": lead, "vaep": 0 }, "best": [], "key_actions": [ka], "score_before": [0, 0] },
        "copy": { "headline": c.name, "actions": [{ "id": "k1", "caption": c.name }] },
        "credit": "Made with Data Hub",
        "created": { "name": c.name, "att": sides[att], "fps": FPS, "dur": r2(sim.dur), "board": c.board_first, "touches": sim.touches, "notes": notes, "ball": ball, "players": tracks },
    } })
}

/// A haircut and colour that stay with the shirt number, so a team is not eleven copies of one man.
fn default_look(p: &Actor) -> Value {
    const HAIR: [&str; 10] = ["short", "side", "curly", "fade", "quiff", "taper", "buzz", "afro", "bun", "curltop"];
    const COL: [&str; 6] = ["#1e1612", "#3a2a1c", "#6a4a2a", "#b07040", "#d8c08a", "#140e0c"];
    let h = p.number as usize * 7 + p.side * 3;
    json!({ "hair": HAIR[h % 10], "hairColor": COL[(h / 3) % 6] })
}

// ---------------------------------------------------------------- on disk
pub fn dir(root: &Path) -> PathBuf {
    root.join("creations")
}
/// Letters, digits, - and _: an id is also a file name.
fn safe(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
pub fn save(root: &Path, c: &Creation) -> anyhow::Result<()> {
    anyhow::ensure!(safe(&c.id), "not a usable id: {}", c.id);
    std::fs::create_dir_all(dir(root))?;
    // written beside it first, so a crash never leaves half a file
    let (to, tmp) = (dir(root).join(format!("{}.json", c.id)), dir(root).join(format!("{}.tmp", c.id)));
    std::fs::write(&tmp, serde_json::to_string_pretty(c)?)?;
    std::fs::rename(&tmp, &to)?;
    Ok(())
}
pub fn load(root: &Path, id: &str) -> Option<Creation> {
    let mut c: Creation = serde_json::from_slice(&std::fs::read(dir(root).join(format!("{id}.json"))).ok()?).ok()?;
    if !safe(&c.id) || c.players.iter().any(|p| p.side > 1) {
        return None;
    }
    c.normalise();
    Some(c)
}
/// The saved creations, newest first: id and name.
pub fn list(root: &Path) -> Vec<(String, String)> {
    let mut v: Vec<_> = std::fs::read_dir(dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let id = e.path().file_stem()?.to_str()?.to_string();
            let c = load(root, &id)?;
            Some((e.metadata().ok()?.modified().ok()?, id, c.name))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, id, name)| (id, name)).collect()
}
pub fn delete(root: &Path, id: &str) {
    if safe(id) {
        let _ = std::fs::remove_file(dir(root).join(format!("{id}.json")));
    }
}
/// `characters.json` of the character designer, when there is one.
pub fn characters(root: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(root.join("characters.json")).ok()?).ok()
}
