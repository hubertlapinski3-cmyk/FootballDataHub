//! What the stats board shows: every board of a match report as one list of views, worked out once on the hub's
//! worker from the packet (events) and `analysis.json`. The drawing is in `stats_board.rs`.

use super::hub::Clock;
use matchhub::model::{Body as Foot, Event, Kind, Match, Role, ShotOutcome, Side};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub type P2 = [f32; 2];

/// The pages of the panel on the right.
pub const SECTIONS: [&str; 4] = ["Chances", "Passing", "Defence", "Match"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dot {
    None,
    Disc,
    Ring,
    Star,
    Cross,
    Square,
    Diamond,
    Triangle,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line {
    None,
    Plain,
    Arrow,
    Thick,
    Dash,
}
/// The team's colour, chalk for what stands out, or a faint team colour for what came to nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink {
    Team,
    Chalk,
    Faint,
}
/// A kind of mark: one line of the key, which switches it on and off.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub name: &'static str,
    pub dot: Dot,
    pub line: Line,
    pub ink: Ink,
}
const fn layer(name: &'static str, dot: Dot, line: Line, ink: Ink) -> Layer {
    Layer { name, dot, line, ink }
}

/// One event on the board. Places are board metres: the home side plays to the right, the away side to the left.
#[derive(Clone, Debug)]
pub struct Mark {
    pub side: usize,
    /// minutes on the time line, added time included
    pub min: f32,
    pub part: usize,
    pub layer: usize,
    pub from: P2,
    pub to: Option<P2>,
    /// radius of the dot in metres
    pub r: f32,
    pub who: Option<u64>,
    /// a number written into the dot
    pub label: String,
    pub tip: [String; 2],
}

/// Squares over the pitch: x0, x1, y0, y1, strength -1 to 1 (home positive), figure, side it belongs to.
#[derive(Clone, Debug)]
pub struct Cell {
    pub at: [f32; 4],
    pub v: f32,
    pub text: String,
    pub side: Option<usize>,
}
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub marks: Vec<Mark>,
    pub layers: Vec<Layer>,
    pub cells: Vec<Cell>,
    /// shaded areas with a name, per side
    pub zones: Vec<(usize, [f32; 4], &'static str)>,
    /// dashed lines across the pitch: side, x, label
    pub cuts: Vec<(usize, f32, String)>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Curve {
    Line,
    Step,
    /// filled from the middle, the home side up and the away side down
    Wave,
    Dashed,
}
#[derive(Clone, Debug)]
pub struct Series {
    pub side: Option<usize>,
    pub name: String,
    pub part: usize,
    pub curve: Curve,
    pub pts: Vec<(f32, Option<f32>)>,
}
#[derive(Clone, Debug)]
pub struct Bar {
    pub label: String,
    pub part: usize,
    pub v: [f32; 2],
    /// the solid part of a bar, where a bar has two
    pub solid: Option<[f32; 2]>,
    pub text: [String; 2],
}
#[derive(Clone, Debug)]
pub struct Point {
    pub side: Option<usize>,
    pub at: P2,
    pub name: String,
    pub tip: [String; 2],
    pub big: bool,
}
#[derive(Clone, Debug)]
pub struct Man {
    pub id: u64,
    pub side: usize,
    pub at: P2,
    /// 0 to 1
    pub size: f32,
    pub text: String,
    pub tip: [String; 2],
}
#[derive(Clone, Debug)]
pub enum Body {
    Pitch(Field),
    Network { touches: Vec<(usize, f32, u64, P2)>, passes: Vec<(usize, f32, u64, u64)> },
    Men(Vec<Man>),
    Lines { series: Vec<Series>, unit: &'static str, down: bool, decimals: usize },
    /// `shared`: all rows on one scale, otherwise each row fills its own
    Bars { rows: Vec<Bar>, shared: bool },
    Scatter { pts: Vec<Point>, x: &'static str, y: &'static str },
    /// a goal per keeper; `from` is where the ball crossed the line (-1.8 to 1.8, 0 to 1.9), `side` who shot
    Mouth { marks: Vec<Mark>, layers: Vec<Layer>, keepers: [String; 2] },
}

#[derive(Clone, Debug)]
pub struct View {
    pub key: &'static str,
    pub name: &'static str,
    pub section: usize,
    pub about: String,
    /// boards of the report behind this view: start of the id, name
    pub boards: &'static [(&'static str, &'static str)],
    pub parts: Vec<String>,
    /// one side at a time: both together could not be read
    pub single: bool,
    /// figures of the whole match, home and away
    pub figures: Vec<(String, [String; 2])>,
    pub body: Body,
}
impl View {
    /// The time line works on it.
    pub fn timed(&self) -> bool {
        match &self.body {
            Body::Pitch(f) => f.cells.is_empty(),
            Body::Network { .. } | Body::Lines { .. } | Body::Mouth { .. } => true,
            _ => false,
        }
    }
    /// The choice of a side changes something.
    pub fn sided(&self) -> bool {
        match &self.body {
            Body::Bars { .. } => false,
            Body::Pitch(f) => f.cells.iter().all(|c| c.side.is_some()),
            _ => self.key != "goals",
        }
    }
    pub fn layers(&self) -> &[Layer] {
        match &self.body {
            Body::Pitch(f) => &f.layers,
            Body::Mouth { layers, .. } => layers,
            _ => &[],
        }
    }
    pub fn marks(&self) -> &[Mark] {
        match &self.body {
            Body::Pitch(f) => &f.marks,
            Body::Mouth { marks, .. } => marks,
            _ => &[],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Person {
    pub name: String,
    pub shirt: u32,
    pub side: usize,
}
#[derive(Default)]
pub struct StatsData {
    pub views: Vec<View>,
    pub people: HashMap<u64, Person>,
    /// start of the second half and the end, in minutes of the time line
    pub half: f32,
    pub end: f32,
    pub clock: Clock,
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn count(v: &Value, k: &str) -> usize {
    match v.get(k) {
        Some(Value::Array(a)) => a.len(),
        Some(x) => x.as_u64().unwrap_or(0) as usize,
        None => 0,
    }
}
fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map_or(&[], |a| a.as_slice())
}
fn ids(v: &Value, k: &str) -> Vec<usize> {
    list(v, k).iter().filter_map(Value::as_u64).map(|i| i as usize).collect()
}
/// A pair written as [won, all].
fn pair(v: &Value, k: &str) -> (usize, usize) {
    let a = ids(v, k);
    (a.first().copied().unwrap_or(0), a.get(1).copied().unwrap_or(0))
}
fn share(n: usize, all: usize) -> f64 {
    if all == 0 { 0.0 } else { n as f64 / all as f64 * 100.0 }
}
/// A place in a side's own attacking direction on the board.
pub fn place(side: usize, x: f64, y: f64) -> P2 {
    if side == 0 { [x as f32, y as f32] } else { [(105.0 - x) as f32, (68.0 - y) as f32] }
}
fn area(side: usize, x0: f32, x1: f32, y0: f32, y1: f32) -> [f32; 4] {
    if side == 0 { [x0, x1, y0, y1] } else { [105.0 - x1, 105.0 - x0, 68.0 - y1, 68.0 - y0] }
}
fn figure(label: &str, f: impl Fn(usize) -> String) -> (String, [String; 2]) {
    (label.to_string(), [f(0), f(1)])
}
fn word(k: Kind) -> &'static str {
    match k {
        Kind::Tackle => "Tackle",
        Kind::Interception => "Interception",
        Kind::Recovery => "Ball recovered",
        Kind::Clearance => "Clearance",
        Kind::Block => "Block",
        Kind::Foul => "Foul",
        Kind::Carry => "Carry",
        Kind::TakeOn => "Take-on",
        Kind::Pass => "Pass",
        Kind::Shot => "Shot",
        Kind::Aerial => "Header won",
        _ => "Touch",
    }
}

struct Maker<'a> {
    m: &'a Match,
    a: &'a Value,
    t: [&'a Value; 2],
}

impl Maker<'_> {
    fn ev(&self, i: usize) -> Option<&Event> {
        self.m.events.get(i)
    }
    fn head(&self, e: &Event) -> String {
        format!("{} {}", self.m.player_name(e.side, e.player), e.label_minute())
    }
    fn mark(&self, e: &Event, layer: usize, line: String) -> Mark {
        let s = e.side.idx();
        Mark { side: s, min: (e.t / 60.0) as f32, part: 0, layer, from: place(s, e.x, e.y), to: None, r: 0.8, who: e.player, label: String::new(), tip: [self.head(e), line] }
    }
    /// A pass or a carry with its end.
    fn way(&self, e: &Event, layer: usize, line: String) -> Mark {
        let (x, y) = e.end();
        Mark { to: Some(place(e.side.idx(), x, y)), ..self.mark(e, layer, line) }
    }
    fn xg(&self, k: usize) -> f64 {
        self.t[k].get("xg_src").and_then(Value::as_f64).unwrap_or_else(|| num(self.t[k], "xg"))
    }

    fn shot_line(e: &Event) -> String {
        let Some(s) = &e.shot else { return String::new() };
        let what = match s.outcome {
            ShotOutcome::Goal => "Goal",
            ShotOutcome::Saved => "Saved",
            ShotOutcome::OffTarget => "Off target",
            ShotOutcome::Woodwork => "Woodwork",
            ShotOutcome::Blocked => "Blocked",
        };
        let foot = match s.body {
            Foot::Right => ", right foot",
            Foot::Left => ", left foot",
            Foot::Head => ", header",
            Foot::Other => "",
        };
        format!("{what}{foot}{} · xG {:.2}", if s.penalty { ", penalty" } else { "" }, s.xg_headline())
    }
    fn shot_layer(e: &Event) -> usize {
        match e.shot.as_ref().map(|s| s.outcome) {
            Some(ShotOutcome::Goal) => 0,
            Some(ShotOutcome::Saved) => 1,
            Some(ShotOutcome::Woodwork) => 2,
            Some(ShotOutcome::Blocked) => 3,
            _ => 4,
        }
    }
    const SHOTS: [Layer; 5] = [
        layer("Goal", Dot::Star, Line::None, Ink::Chalk),
        layer("Saved", Dot::Disc, Line::None, Ink::Team),
        layer("Woodwork", Dot::Diamond, Line::None, Ink::Team),
        layer("Blocked", Dot::Square, Line::None, Ink::Team),
        layer("Off target", Dot::Cross, Line::None, Ink::Team),
    ];

    fn shots(&self) -> View {
        let mut marks = vec![];
        for t in self.t {
            for e in ids(t, "shots").into_iter().filter_map(|i| self.ev(i)) {
                let xg = e.shot.as_ref().map_or(0.0, |s| s.xg_headline()).max(0.0);
                marks.push(Mark { r: 0.8 + 2.4 * xg.sqrt() as f32, ..self.mark(e, Self::shot_layer(e), Self::shot_line(e)) });
            }
        }
        let bucket = |k: usize, b: &str| {
            let v = &self.t[k][b];
            format!("{} ({:.2})", count(v, "n"), num(v, "xg"))
        };
        View {
            key: "shots",
            name: "Shots",
            section: 0,
            about: "Every shot from where it was taken. The bigger the mark, the better the chance.".into(),
            boards: &[("07_shot_map", "Shot map"), ("06_shot_anatomy", "Shot anatomy")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("Shots", |k| count(self.t[k], "shots").to_string()),
                figure("xG", |k| format!("{:.2}", self.xg(k))),
                figure("On target", |k| count(self.t[k], "on_target").to_string()),
                figure("Big chances", |k| count(self.t[k], "clear_chances").to_string()),
                figure("Six-yard box (xG)", |k| bucket(k, "six")),
                figure("Whole box (xG)", |k| bucket(k, "in_box")),
                figure("Outside the box (xG)", |k| bucket(k, "outside")),
                figure("Headers (xG)", |k| bucket(k, "headed")),
                figure("First touch (xG)", |k| bucket(k, "first_touch")),
            ],
            body: Body::Pitch(Field { marks, layers: Self::SHOTS.to_vec(), ..Default::default() }),
        }
    }

    fn goals(&self) -> View {
        let layers = vec![
            layer("Pass", Dot::Disc, Line::Arrow, Ink::Team),
            layer("Carry", Dot::Disc, Line::Dash, Ink::Team),
            layer("Shot", Dot::Star, Line::Thick, Ink::Chalk),
            layer("Other touch", Dot::Disc, Line::None, Ink::Team),
        ];
        let (mut marks, mut parts) = (vec![], vec![]);
        for g in list(self.a, "goals") {
            let Some(shot) = g.get("shot").and_then(Value::as_u64).and_then(|i| self.ev(i as usize)) else { continue };
            let part = parts.len();
            parts.push(format!("{} {}", self.m.player_name(shot.side, shot.player), shot.label_minute()));
            let mut n = 0;
            for e in ids(g, "chain").into_iter().filter_map(|i| self.ev(i)) {
                let mut k = match e.kind {
                    Kind::Shot => {
                        let u = e.shot.as_ref().and_then(|s| s.goal_u).unwrap_or(0.0);
                        Mark { to: Some(place(e.side.idx(), 105.0, 34.0 + u * 3.66)), r: 1.9, ..self.mark(e, 2, Self::shot_line(e)) }
                    }
                    Kind::Carry => self.way(e, 1, "Carry".into()),
                    Kind::Pass => self.way(e, 0, "Pass".into()),
                    _ => self.mark(e, 3, word(e.kind).into()),
                };
                if !matches!(e.kind, Kind::Shot | Kind::Carry) {
                    n += 1;
                    k.label = n.to_string();
                    k.r = 1.5;
                }
                k.part = part;
                marks.push(k);
            }
        }
        let about = if parts.is_empty() { "No goals in this match." } else { "How each goal came about, from the first touch of the move to the shot. The numbers follow the touches." };
        View {
            key: "goals",
            name: "Goals",
            section: 0,
            about: about.into(),
            boards: &[("02_goal_origins", "Goal origins")],
            parts,
            single: false,
            figures: vec![figure("Goals", |k| self.m.teams[k].score.to_string()), figure("xG", |k| format!("{:.2}", self.xg(k)))],
            body: Body::Pitch(Field { marks, layers, ..Default::default() }),
        }
    }

    fn keepers(&self) -> View {
        let mut marks = vec![];
        let gk = |k: usize| &self.t[k]["gk"];
        for k in 0..2 {
            for e in ids(gk(k), "shots_faced").into_iter().filter_map(|i| self.ev(i)) {
                let Some(s) = &e.shot else { continue };
                if s.outcome == ShotOutcome::Blocked {
                    continue;
                }
                let (u, z) = match (s.goal_u, s.goal_z) {
                    (Some(u), Some(z)) => (u, z),
                    (Some(u), None) => (u, 0.3),
                    _ => (if e.y > 34.0 { 1.35 } else { -1.35 }, 0.6),
                };
                let mut line = Self::shot_line(e);
                if let Some(p) = s.xgot_ext.or(s.psxg) {
                    line += &format!(", {p:.2} once struck");
                }
                marks.push(Mark { side: 1 - k, from: [u.clamp(-1.7, 1.7) as f32, z.clamp(0.03, 1.75) as f32], r: 0.8 + 2.0 * s.xg.max(0.0).sqrt() as f32, ..self.mark(e, Self::shot_layer(e), line) });
            }
        }
        let layers = Self::SHOTS.iter().filter(|l| l.name != "Blocked").copied().collect::<Vec<_>>();
        for x in &mut marks {
            if x.layer == 4 {
                x.layer = 3;
            }
        }
        View {
            key: "keepers",
            name: "Goalkeepers",
            section: 0,
            about: "Where the shots at each goalkeeper crossed the line, seen from behind the shooter. Blocked shots never got there.".into(),
            boards: &[("22_goalkeeper_frames", "Goalkeeper frames")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("Shots on target faced", |k| count(gk(k), "on_target").to_string()),
                figure("Saves", |k| count(gk(k), "saves").to_string()),
                figure("Conceded", |k| count(gk(k), "conceded").to_string()),
                figure("Goals prevented", |k| format!("{:+.2}", num(gk(k), "prevented"))),
                figure("Claims", |k| count(gk(k), "claims").to_string()),
                figure("Sweeps", |k| count(gk(k), "sweeps").to_string()),
                figure("Passes completed", |k| format!("{:.0}%", num(gk(k), "completed_pct") * 100.0)),
                figure("Passes launched", |k| format!("{:.0}%", num(gk(k), "launched_pct") * 100.0)),
            ],
            body: Body::Mouth { marks, layers, keepers: [0, 1].map(|k| gk(k)["keeper_name"].as_str().unwrap_or("").to_string()) },
        }
    }

    fn xg_flow(&self) -> View {
        let end = num(self.a, "duration_min").max(90.0) as f32;
        let series = (0..2)
            .map(|k| {
                let mut sum = 0.0;
                let mut pts = vec![(0.0, Some(0.0))];
                for e in ids(self.t[k], "shots").into_iter().filter_map(|i| self.ev(i)) {
                    sum += e.shot.as_ref().map_or(0.0, |s| s.xg_headline()) as f32;
                    pts.push(((e.t / 60.0) as f32, Some(sum)));
                }
                pts.push((end, Some(sum)));
                Series { side: Some(k), name: self.m.teams[k].short_name.clone(), part: 0, curve: Curve::Step, pts }
            })
            .collect();
        View {
            key: "xg",
            name: "xG by minute",
            section: 0,
            about: "The chances added up. Each step is a shot, and a tall step is a good chance.".into(),
            boards: &[("01_xg_flow", "xG flow")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("xG", |k| format!("{:.2}", self.xg(k))),
                figure("Shots", |k| count(self.t[k], "shots").to_string()),
                figure("xG per shot", |k| format!("{:.2}", self.xg(k) / count(self.t[k], "shots").max(1) as f64)),
                figure("Goals", |k| self.m.teams[k].score.to_string()),
            ],
            body: Body::Lines { series, unit: "xG", down: false, decimals: 2 },
        }
    }

    fn finishing(&self) -> View {
        let np = |k: usize| self.t[k].get("npxg_src").and_then(Value::as_f64).unwrap_or_else(|| num(self.t[k], "npxg"));
        let row = |label: &str, f: &dyn Fn(usize) -> f64, d: usize| Bar { label: label.into(), part: 0, v: [f(0) as f32, f(1) as f32], solid: None, text: [format!("{:.d$}", f(0)), format!("{:.d$}", f(1))] };
        // goals from penalties are left out on both sides of the comparison
        let goals = |k: usize| (count(self.t[k], "goals") as f64 - count(&self.t[k]["sp_pen"], "goals") as f64).max(0.0);
        View {
            key: "finishing",
            name: "Finishing",
            section: 0,
            about: "From the chance to the goal: what the shots were worth, what reached the frame, what it was worth once struck, and what went in. No penalties.".into(),
            boards: &[("24_chance_vs_finishing", "Chance quality and finishing")],
            parts: vec![],
            single: false,
            figures: vec![],
            body: Body::Bars { rows: vec![row("Chances created, xG", &np, 2), row("Reached the frame, xG", &|k| num(self.t[k], "xg_on_target"), 2), row("Value once struck, xGOT", &|k| num(self.t[k], "xgot"), 2), row("Goals", &goals, 0)], shared: true },
        }
    }

    fn set_pieces(&self) -> View {
        let rows = [("Open play", "sp_open"), ("Corners", "sp_corner"), ("Free kicks", "sp_fk"), ("Penalties", "sp_pen")]
            .into_iter()
            .map(|(label, key)| {
                let b = |k: usize| &self.t[k][key];
                Bar { label: label.into(), part: 0, v: [0, 1].map(|k| count(b(k), "n") as f32), solid: None, text: [0, 1].map(|k| format!("{} · {:.2} xG", count(b(k), "n"), num(b(k), "xg"))) }
            })
            .collect();
        View {
            key: "set_pieces",
            name: "Set pieces",
            section: 0,
            about: "Shots by what started the spell on the ball. After a corner won in a running attack, the shot counts as open play here; the panel counts every shot within 10 seconds of a corner.".into(),
            boards: &[("04_set_pieces", "Set pieces")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("Corners", |k| count(self.t[k], "corners").to_string()),
                figure("Corners with a shot in 10 s", |k| count(self.t[k], "corners_shot10").to_string()),
                figure("Goals from corners", |k| count(&self.t[k]["sp_corner"], "goals").to_string()),
                figure("Goals from free kicks", |k| count(&self.t[k]["sp_fk"], "goals").to_string()),
            ],
            body: Body::Bars { rows, shared: true },
        }
    }

    fn entries(&self) -> View {
        let layers = vec![
            layer("Pass, then a shot", Dot::Disc, Line::Arrow, Ink::Chalk),
            layer("Carry, then a shot", Dot::Diamond, Line::Arrow, Ink::Chalk),
            layer("Pass, no shot", Dot::Disc, Line::Plain, Ink::Team),
            layer("Carry, no shot", Dot::Diamond, Line::Plain, Ink::Team),
        ];
        let mut marks = vec![];
        for t in self.t {
            for x in list(t, "entries") {
                let Some(e) = x["idx"].as_u64().and_then(|i| self.ev(i as usize)) else { continue };
                let (carry, shot) = (x["carry"].as_bool().unwrap_or(false), x["shot_followed"].as_bool().unwrap_or(false));
                marks.push(self.way(e, carry as usize + if shot { 0 } else { 2 }, format!("{} into the box, {}", if carry { "Carry" } else { "Pass" }, if shot { "a shot followed" } else { "no shot" })));
            }
        }
        let n = |k: usize, f: &dyn Fn(&Value) -> bool| list(self.t[k], "entries").iter().filter(|x| f(x)).count();
        let lane = |k: usize, l: &str| n(k, &|x| x["lane"].as_str() == Some(l)).to_string();
        View {
            key: "entries",
            name: "Box entries",
            section: 1,
            about: "Every pass and carry into the penalty area. White means a shot followed in the same move.".into(),
            boards: &[("08_box_entries", "Box entries"), ("28_entry_routes", "Entry routes")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("Entries", |k| count(self.t[k], "entries").to_string()),
                figure("Followed by a shot", |k| n(k, &|x| x["shot_followed"].as_bool() == Some(true)).to_string()),
                figure("From the left", |k| lane(k, "Left")),
                figure("Through the centre", |k| lane(k, "Centre")),
                figure("From the right", |k| lane(k, "Right")),
                figure("Crosses completed", |k| { let c = pair(self.t[k], "crosses"); format!("{} of {}", c.0, c.1) }),
            ],
            body: Body::Pitch(Field { marks, layers, ..Default::default() }),
        }
    }

    fn corridors(&self) -> View {
        let layers = vec![
            layer("Into zone 14", Dot::Disc, Line::Plain, Ink::Chalk),
            layer("Left half-space", Dot::Disc, Line::Plain, Ink::Team),
            layer("Right half-space", Dot::Square, Line::Plain, Ink::Team),
            layer("Cutback", Dot::Disc, Line::Thick, Ink::Team),
            layer("Through ball", Dot::Ring, Line::Dash, Ink::Chalk),
        ];
        let (mut marks, mut zones) = (vec![], vec![]);
        for (k, t) in self.t.iter().enumerate() {
            for (l, key) in ["z14", "hs_left", "hs_right", "cutbacks", "through_balls"].into_iter().enumerate() {
                for e in ids(t, key).into_iter().filter_map(|i| self.ev(i)) {
                    marks.push(self.way(e, l, format!("{}, {}", layers[l].name, if e.success { "completed" } else { "not completed" })));
                }
            }
            zones.push((k, area(k, 70.0, 88.5, 24.85, 43.15), "Zone 14"));
            zones.push((k, area(k, 60.0, 88.5, 43.15, 54.16), "Left half-space"));
            zones.push((k, area(k, 60.0, 88.5, 13.84, 24.85), "Right half-space"));
        }
        let f = |label: &str, key: &'static str| figure(label, |k| count(self.t[k], key).to_string());
        View {
            key: "corridors",
            name: "Creation corridors",
            section: 1,
            about: "Completed passes into the areas in front of the box, with cutbacks and through balls.".into(),
            boards: &[("05_creation_corridors", "Creation corridors")],
            parts: vec![],
            single: false,
            figures: vec![f("Into zone 14", "z14"), f("Left half-space", "hs_left"), f("Right half-space", "hs_right"), f("Cutbacks", "cutbacks"), f("Through balls", "through_balls"), f("Key passes", "key_passes")],
            body: Body::Pitch(Field { marks, layers, zones, ..Default::default() }),
        }
    }

    fn thirds(&self) -> View {
        let layers = vec![
            layer("Key pass", Dot::Disc, Line::Arrow, Ink::Chalk),
            layer("Completed", Dot::Disc, Line::Plain, Ink::Team),
            layer("Not completed", Dot::None, Line::Plain, Ink::Faint),
        ];
        let mut marks = vec![];
        for t in self.t {
            for (part, b) in list(t, "by_third").iter().enumerate() {
                for e in ids(b, "passes").into_iter().filter_map(|i| self.ev(i)) {
                    let key = e.pass.as_ref().is_some_and(|p| p.key_pass);
                    let l = if key { 0 } else if e.success { 1 } else { 2 };
                    marks.push(Mark { part, r: if key { 0.7 } else { 0.4 }, ..self.way(e, l, layers[l].name.into()) });
                }
            }
        }
        marks.sort_by_key(|x| std::cmp::Reverse(x.layer));
        let third = |k: usize, i: usize| list(self.t[k], "by_third").get(i).cloned().unwrap_or_default();
        let mut figures = vec![];
        for (i, name) in ["Own third", "Middle third", "Final third"].iter().enumerate() {
            figures.push(figure(&format!("{name}, passes"), |k| count(&third(k, i), "passes").to_string()));
            figures.push(figure(&format!("{name}, completed"), |k| { let b = third(k, i); format!("{:.0}%", share(count(&b, "completed"), count(&b, "passes"))) }));
        }
        View {
            key: "thirds",
            name: "Passing by third",
            section: 1,
            about: "Every pass, by the third of the pitch it was played from.".into(),
            boards: &[("09_passing_by_third", "Passing by third")],
            parts: ["Own third", "Middle third", "Final third"].map(String::from).to_vec(),
            single: true,
            figures,
            body: Body::Pitch(Field { marks, layers, ..Default::default() }),
        }
    }

    fn network(&self) -> View {
        let ev = &self.m.events;
        let (mut touches, mut passes) = (vec![], vec![]);
        for (i, e) in ev.iter().enumerate().filter(|(_, e)| e.period <= 4) {
            let (Some(p), side) = (e.player, e.side.idx()) else { continue };
            let min = (e.t / 60.0) as f32;
            if e.kind.is_on_ball() && e.kind != Kind::Foul {
                touches.push((side, min, p, place(side, e.x, e.y)));
            }
            if e.kind == Kind::Pass && e.success {
                // the receiver as the report finds him: the next team-mate on the ball within six seconds
                let to = match e.related_player.filter(|_| self.m.source == "statsbomb") {
                    Some(r) => Some(r),
                    None => ev[i + 1..(i + 6).min(ev.len())].iter().take_while(|n| n.t - e.t <= 6.0).find(|n| n.side == e.side && n.kind.is_on_ball() && n.player != e.player).and_then(|n| n.player),
                };
                if let Some(q) = to.filter(|q| *q != p) {
                    passes.push((side, min, p, q));
                }
            }
        }
        View {
            key: "network",
            name: "Pass network",
            section: 1,
            about: "Each player stands where they touched the ball on average. The thicker the line, the more passes between the two.".into(),
            boards: &[("10_pass_network", "Pass network")],
            parts: vec![],
            single: true,
            figures: vec![
                figure("Passes", |k| count(self.t[k], "passes").to_string()),
                figure("Completed", |k| format!("{:.0}%", share(count(self.t[k], "passes_completed"), count(self.t[k], "passes")))),
                figure("Progressive passes", |k| count(self.t[k], "progressive_passes").to_string()),
                figure("Line-breaking passes", |k| { let c = pair(self.t[k], "line_breaking"); format!("{} of {}", c.0, c.1) }),
            ],
            body: Body::Network { touches, passes },
        }
    }

    fn threat(&self) -> View {
        let layers = vec![layer("Most dangerous passes", Dot::Disc, Line::Arrow, Ink::Chalk)];
        let mut all: Vec<f64> = self.t.iter().flat_map(|t| list(t, "xt_grid")).filter_map(Value::as_f64).filter(|v| *v > 0.0).collect();
        all.sort_by(f64::total_cmp);
        let top = all.get((all.len() as f64 * 0.95) as usize).copied().unwrap_or(0.05).max(0.01);
        let (mut cells, mut marks) = (vec![], vec![]);
        for (k, t) in self.t.iter().enumerate() {
            for (i, v) in list(t, "xt_grid").iter().filter_map(Value::as_f64).enumerate().filter(|x| x.1 > 0.0) {
                let (x, y) = ((i / 8) as f32 * 8.75, (i % 8) as f32 * 8.5);
                cells.push(Cell { at: area(k, x, x + 8.75, y, y + 8.5), v: (v / top).min(1.0) as f32, text: if v >= 0.04 { format!("{v:.2}") } else { String::new() }, side: Some(k) });
            }
            for x in list(t, "top_xt").iter().take(5) {
                let (Some(e), Some(v)) = (x[0].as_u64().and_then(|i| self.ev(i as usize)), x[1].as_f64()) else { continue };
                marks.push(self.way(e, 0, format!("{} · xT {v:.3}", word(e.kind))));
            }
        }
        View {
            key: "threat",
            name: "Threat map",
            section: 1,
            about: "Where successful passes and carries that brought a goal closer began (xT). Both teams share one scale.".into(),
            boards: &[("21_xt_heatmap", "xT heatmap")],
            parts: vec![],
            single: true,
            figures: vec![
                figure("Threat from passes, xT", |k| format!("{:.2}", num(self.t[k], "positive_xt"))),
                figure("Touches in the final third", |k| count(self.t[k], "touches_ft").to_string()),
                figure("Field tilt", |k| format!("{:.0}%", num(self.t[k], "field_tilt") * 100.0)),
            ],
            body: Body::Pitch(Field { marks, layers, cells, ..Default::default() }),
        }
    }

    fn progression(&self) -> View {
        let pts = list(self.a, "players")
            .iter()
            .filter(|p| num(p, "minutes") >= 30.0 && p["role"] != serde_json::json!(Role::Goalkeeper))
            .map(|p| {
                let (x, y) = (count(p, "progressive_passes") + count(p, "progressive_carries"), num(p, "inferred_xa"));
                Point { side: side_of(p), at: [x as f32, y as f32], name: p["short"].as_str().unwrap_or("").into(), tip: [p["name"].as_str().unwrap_or("").into(), format!("{x} progressive · {y:.2} xA · {:.0} min", num(p, "minutes"))], big: true }
            })
            .collect();
        View {
            key: "progression",
            name: "Progression",
            section: 1,
            about: "Who carried the ball forward and who made chances. Players with 30 minutes or more; dashed lines are the middle of all.".into(),
            boards: &[("26_progression_scatter", "Progression and chances")],
            parts: vec![],
            single: false,
            figures: vec![figure("Progressive passes", |k| count(self.t[k], "progressive_passes").to_string()), figure("Key passes", |k| count(self.t[k], "key_passes").to_string())],
            body: Body::Scatter { pts, x: "Progressive passes and carries", y: "Expected assists (xA)" },
        }
    }

    fn funnel(&self) -> View {
        let rows = ["Possessions", "Reached the final third", "Entered the box", "Took a shot", "On target"]
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let f = [0, 1].map(|k| ids(self.t[k], "funnel"));
                let n = |k: usize, i: usize| f[k].get(i).copied().unwrap_or(0);
                Bar { label: l.to_string(), part: 0, v: [n(0, i) as f32, n(1, i) as f32], solid: None, text: [0, 1].map(|k| if i == 0 { n(k, 0).to_string() } else { format!("{} · {:.0}%", n(k, i), share(n(k, i), n(k, i - 1))) }) }
            })
            .collect();
        View {
            key: "funnel",
            name: "Possession to shot",
            section: 1,
            about: "How many possessions reached each stage. The percentage is the share of the stage before.".into(),
            boards: &[("27_possession_funnel", "Possession funnel")],
            parts: vec![],
            single: false,
            figures: vec![figure("Possession", |k| format!("{:.0}%", num(self.t[k], "possession_pct") * if num(self.t[k], "possession_pct") <= 1.0 { 100.0 } else { 1.0 }))],
            body: Body::Bars { rows, shared: true },
        }
    }

    fn defending(&self) -> View {
        let layers = vec![
            layer("Ball recovered", Dot::Disc, Line::None, Ink::Team),
            layer("Tackle", Dot::Triangle, Line::None, Ink::Team),
            layer("Interception", Dot::Diamond, Line::None, Ink::Team),
            layer("Clearance", Dot::Cross, Line::None, Ink::Team),
            layer("Block", Dot::Square, Line::None, Ink::Team),
            layer("Foul", Dot::Ring, Line::None, Ink::Team),
        ];
        let (mut marks, mut cuts) = (vec![], vec![]);
        for (k, t) in self.t.iter().enumerate() {
            for e in ids(t, "won").into_iter().chain(ids(t, "stopped")).filter_map(|i| self.ev(i)) {
                let l = match e.kind {
                    Kind::Tackle => 1,
                    Kind::Interception => 2,
                    Kind::Clearance => 3,
                    Kind::Block => 4,
                    Kind::Foul => 5,
                    _ => 0,
                };
                marks.push(Mark { r: 0.95, ..self.mark(e, l, format!("{}, {:.0} m from own goal", word(e.kind), e.x)) });
            }
            let h = num(t, "def_height");
            cuts.push((k, place(k, h, 0.0)[0], format!("Ball won at {h:.0} m on average")));
        }
        let f = |label: &str, key: &'static str| figure(label, |k| count(self.t[k], key).to_string());
        View {
            key: "defending",
            name: "Defensive actions",
            section: 2,
            about: "Where each team won the ball or stopped an attack. The dashed line is the average height of the balls won.".into(),
            boards: &[("11_defensive_activity", "Defensive activity")],
            parts: vec![],
            single: false,
            figures: vec![
                f("Ball won", "won"),
                f("Attack stopped", "stopped"),
                f("Tackles", "tackles"),
                f("Interceptions", "interceptions"),
                f("Clearances", "clearances"),
                f("Blocks", "blocks"),
                figure("Headers won", |k| { let c = pair(self.t[k], "aerials"); format!("{} of {}", c.0, c.1) }),
            ],
            body: Body::Pitch(Field { marks, layers, cuts, ..Default::default() }),
        }
    }

    fn regains(&self) -> View {
        let layers = vec![layer("Led to a shot", Dot::Diamond, Line::None, Ink::Chalk), layer("Reached the box", Dot::Square, Line::None, Ink::Team), layer("Nothing followed", Dot::Disc, Line::None, Ink::Faint)];
        let (mut marks, mut cuts) = (vec![], vec![]);
        for (k, t) in self.t.iter().enumerate() {
            for x in list(t, "high_regains") {
                let Some(e) = x["idx"].as_u64().and_then(|i| self.ev(i as usize)) else { continue };
                let l = match x["outcome"].as_str() { Some("Shot") => 0, Some("Box") => 1, _ => 2 };
                let xg = num(x, "xg");
                marks.push(Mark { r: if l == 0 { 1.8 } else { 1.1 }, ..self.mark(e, l, format!("{}, {}{}", word(e.kind), layers[l].name.to_lowercase(), if xg > 0.0 { format!(" · xG {xg:.2}") } else { String::new() })) });
            }
            cuts.push((k, place(k, 63.0, 0.0)[0], "High from here".into()));
        }
        let n = |k: usize, o: &str| list(self.t[k], "high_regains").iter().filter(|x| x["outcome"].as_str() == Some(o)).count().to_string();
        View {
            key: "regains",
            name: "High regains",
            section: 2,
            about: "Balls won in open play in the attacking 40% of the pitch, by what came of them.".into(),
            boards: &[("12_high_regains", "High regains")],
            parts: vec![],
            single: false,
            figures: vec![figure("High regains", |k| count(self.t[k], "high_regains").to_string()), figure("Led to a shot", |k| n(k, "Shot")), figure("Reached the box only", |k| n(k, "Box")), figure("xG that followed", |k| format!("{:.2}", list(self.t[k], "high_regains").iter().map(|x| num(x, "xg")).sum::<f64>()))],
            body: Body::Pitch(Field { marks, layers, cuts, ..Default::default() }),
        }
    }

    fn turnovers(&self) -> View {
        let layers = vec![layer("Led to a shot", Dot::Disc, Line::Dash, Ink::Chalk), layer("No shot", Dot::Disc, Line::None, Ink::Team), layer("Opponent's error", Dot::Cross, Line::None, Ink::Team)];
        let (mut marks, mut cuts) = (vec![], vec![]);
        for (k, t) in self.t.iter().enumerate() {
            for x in list(t, "high_turnovers") {
                let Some(e) = x["idx"].as_u64().and_then(|i| self.ev(i as usize)) else { continue };
                match x["shot"].as_u64().and_then(|i| self.ev(i as usize)) {
                    Some(s) => marks.push(Mark { r: 1.1, to: Some(place(k, s.x, s.y)), ..self.mark(e, 0, format!("Won the ball, then {}: {}", self.m.player_name(s.side, s.player), Self::shot_line(s))) }),
                    None => marks.push(Mark { r: 1.0, ..self.mark(e, 1, "Won the ball, no shot".into()) }),
                }
            }
            for e in ids(t, "opp_errors_forced").into_iter().filter_map(|i| self.ev(i)) {
                marks.push(Mark { side: k, r: 1.1, ..self.mark(e, 2, "Error under pressure".into()) });
            }
            cuts.push((k, place(k, 70.0, 0.0)[0], "Final third".into()));
        }
        let shots = |k: usize| list(self.t[k], "high_turnovers").iter().filter(|x| !x["shot"].is_null()).count();
        View {
            key: "turnovers",
            name: "High turnovers",
            section: 2,
            about: "Balls won in the final third, joined to the shot when one came within 12 seconds.".into(),
            boards: &[("13_high_turnovers", "High turnovers")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("High turnovers", |k| count(self.t[k], "high_turnovers").to_string()),
                figure("With a shot", |k| shots(k).to_string()),
                figure("Own errors", |k| count(self.t[k], "own_errors").to_string()),
                figure("Own errors, shot against", |k| count(self.t[k], "own_errors_shot").to_string()),
                figure("Average age", |k| self.t[k]["avg_age"].as_f64().map_or("–".into(), |v| format!("{v:.1}"))),
            ],
            body: Body::Pitch(Field { marks, layers, cuts, ..Default::default() }),
        }
    }

    fn transitions(&self) -> View {
        let layers = vec![layer("Led to a goal", Dot::Star, Line::Thick, Ink::Chalk), layer("Led to a shot", Dot::Disc, Line::Arrow, Ink::Team), layer("No shot", Dot::None, Line::Arrow, Ink::Faint)];
        // the analysis names a transition by its possession; the clock is that of its first event
        let mut began: HashMap<(u64, usize), &Event> = HashMap::new();
        for e in &self.m.events {
            began.entry((e.possession as u64, e.side.idx())).or_insert(e);
        }
        let mut marks = vec![];
        for (k, t) in self.t.iter().enumerate() {
            for x in list(t, "transitions") {
                let xy = |key: &str| Some((x[key][0].as_f64()?, x[key][1].as_f64()?));
                let (Some(a), Some(b)) = (xy("start"), xy("adv")) else { continue };
                let (shot, goal) = (x["shot"].as_bool().unwrap_or(false), x["goal"].as_bool().unwrap_or(false));
                let l = if goal { 0 } else if shot { 1 } else { 2 };
                let e = x["poss"].as_u64().and_then(|p| began.get(&(p, k)));
                marks.push(Mark {
                    side: k,
                    min: e.map_or(0.0, |e| (e.t / 60.0) as f32),
                    part: 0,
                    layer: l,
                    from: place(k, a.0, a.1),
                    to: Some(place(k, b.0, b.1)),
                    r: if goal { 1.6 } else { 0.8 },
                    who: e.and_then(|e| e.player),
                    label: String::new(),
                    tip: [e.map_or_else(|| self.m.teams[k].short_name.clone(), |e| self.head(e)), format!("Break of {:.0} m, {}{}", b.0 - a.0, layers[l].name.to_lowercase(), if shot { format!(" · xG {:.2}", num(x, "xg")) } else { String::new() })],
                });
            }
        }
        marks.sort_by_key(|x| std::cmp::Reverse(x.layer));
        let n = |k: usize, f: &str| list(self.t[k], "transitions").iter().filter(|x| x[f].as_bool() == Some(true)).count().to_string();
        View {
            key: "transitions",
            name: "Transitions",
            section: 2,
            about: "Fast breaks after winning the ball, from there to the furthest point reached in 12 seconds.".into(),
            boards: &[("19_transitions", "Transition map")],
            parts: vec![],
            single: false,
            figures: vec![figure("Transitions", |k| count(self.t[k], "transitions").to_string()), figure("Reached the box", |k| n(k, "box_entry")), figure("Led to a shot", |k| n(k, "shot")), figure("Goals", |k| n(k, "goal")), figure("xG", |k| format!("{:.2}", list(self.t[k], "transitions").iter().map(|x| num(x, "xg")).sum::<f64>()))],
            body: Body::Pitch(Field { marks, layers, ..Default::default() }),
        }
    }

    fn territory(&self) -> View {
        let rows = list(self.a, "zones");
        let mut cells = vec![];
        for (r, row) in rows.iter().enumerate() {
            let row = row.as_array().map_or(&[][..], |a| a.as_slice());
            for (c, v) in row.iter().filter_map(Value::as_f64).enumerate() {
                let (dx, dy) = (105.0 / rows.len() as f32, 68.0 / row.len() as f32);
                let (x, y) = (r as f32 * dx, 68.0 - (c + 1) as f32 * dy);
                cells.push(Cell { at: [x, x + dx, y, y + dy], v: (v / 60.0).clamp(-1.0, 1.0) as f32, text: format!("{:.0}%", 50.0 + v.abs() / 2.0), side: None });
            }
        }
        let touches = ids(self.a, "zone_touches");
        let n = |k: usize| touches.get(k).copied().unwrap_or(0);
        View {
            key: "territory",
            name: "Territory",
            section: 2,
            about: "Who had more of the ball in each zone. The colour is the stronger side, the figure its share of the touches there.".into(),
            boards: &[("18_dominating_zones", "Dominating zones")],
            parts: vec![],
            single: false,
            figures: vec![figure("Touches", |k| n(k).to_string()), figure("Share of touches", |k| format!("{:.0}%", share(n(k), n(0) + n(1)))), figure("Field tilt", |k| format!("{:.0}%", num(self.t[k], "field_tilt") * 100.0))],
            body: Body::Pitch(Field { cells, ..Default::default() }),
        }
    }

    fn pressing(&self) -> View {
        let series = (0..2)
            .map(|k| Series {
                side: Some(k),
                name: self.m.teams[k].short_name.clone(),
                part: 0,
                curve: Curve::Line,
                pts: list(self.t[k], "ppda_bins").iter().enumerate().map(|(i, b)| (i as f32 * 15.0 + 7.5, b[1].as_f64().map(|v| v as f32))).collect(),
            })
            .collect();
        let f = |k: usize, key: &str| self.t[k][key].as_f64().map_or("–".into(), |v| format!("{v:.1}"));
        View {
            key: "pressing",
            name: "Pressing (PPDA)",
            section: 2,
            about: "Passes the opponent was allowed per defensive action, every 15 minutes. Higher on the board is harder pressing; 30 stands for 30 or more.".into(),
            boards: &[("14_ppda_timeline", "PPDA timeline")],
            parts: vec![],
            single: false,
            figures: vec![figure("PPDA", |k| f(k, "ppda")), figure("First half", |k| f(k, "ppda_h1")), figure("Second half", |k| f(k, "ppda_h2"))],
            body: Body::Lines { series, unit: "PPDA", down: true, decimals: 0 },
        }
    }

    fn triggers(&self) -> View {
        let mut names: Vec<String> = vec![];
        for x in self.t.iter().flat_map(|t| list(t, "press_triggers")) {
            let n = x[0].as_str().unwrap_or("").to_string();
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let rows = names
            .into_iter()
            .map(|label| {
                let v = [0, 1].map(|k| list(self.t[k], "press_triggers").iter().find(|x| x[0].as_str() == Some(&label)).and_then(|x| x[1].as_u64()).unwrap_or(0));
                let mut c = label.chars();
                let label = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                Bar { label, part: 0, v: v.map(|n| n as f32), solid: None, text: v.map(|n| n.to_string()) }
            })
            .collect();
        View {
            key: "triggers",
            name: "Press triggers",
            section: 2,
            about: "What the opponent did just before the ball was won high up the pitch.".into(),
            boards: &[("25_press_triggers", "Press triggers")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("Losses in open play", |k| count(self.t[k], "open_play_losses").to_string()),
                figure("Shot against within 12 s", |k| count(self.t[k], "losses_to_shot").to_string()),
                figure("Second balls won", |k| { let c = pair(self.t[k], "second_balls"); format!("{} of {}", c.0, c.1) }),
            ],
            body: Body::Bars { rows, shared: true },
        }
    }

    fn height(&self) -> View {
        let h = &self.a["height"];
        let at: Vec<f32> = list(h, "windows").iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
        let mut series = vec![];
        for (part, key) in ["height", "length"].into_iter().enumerate() {
            for k in 0..2 {
                let raw: Vec<Option<f64>> = h[key][k].as_array().map(|a| a.iter().map(Value::as_f64).collect()).unwrap_or_default();
                // the middle one of three windows, as on the report's board
                let pts = (0..raw.len().min(at.len()))
                    .map(|i| {
                        let mut w: Vec<f64> = raw[i.saturating_sub(1)..(i + 2).min(raw.len())].iter().flatten().copied().collect();
                        w.sort_by(f64::total_cmp);
                        (at[i], w.get(w.len() / 2).map(|v| *v as f32))
                    })
                    .collect();
                series.push(Series { side: Some(k), name: self.m.teams[k].short_name.clone(), part, curve: Curve::Line, pts });
            }
        }
        View {
            key: "height",
            name: "Height and length",
            section: 2,
            about: "How far up the pitch each team defended, and how far apart its touches were from back to front, in metres.".into(),
            boards: &[("23_height_length", "Height and length")],
            parts: vec!["Defensive height".into(), "Team length".into()],
            single: false,
            figures: vec![figure("Ball won, height", |k| format!("{:.0} m", num(self.t[k], "def_height"))), figure("Attack stopped, height", |k| format!("{:.0} m", num(self.t[k], "stopped_height")))],
            body: Body::Lines { series, unit: "m", down: false, decimals: 0 },
        }
    }

    fn statistics(&self) -> View {
        let mut rows = vec![];
        let mut add = |part: usize, label: &str, f: &dyn Fn(&Value) -> (f64, String)| {
            let (a, b) = (f(self.t[0]), f(self.t[1]));
            rows.push(Bar { label: label.into(), part, v: [a.0 as f32, b.0 as f32], solid: None, text: [a.1, b.1] });
        };
        let n = |key: &'static str| move |t: &Value| (count(t, key) as f64, count(t, key).to_string());
        let d = |key: &'static str| move |t: &Value| (num(t, key), format!("{:.2}", num(t, key)));
        let of = |key: &'static str| move |t: &Value| { let c = pair(t, key); (c.0 as f64, format!("{}/{}", c.0, c.1)) };
        add(0, "Goals", &n("goals"));
        add(0, "xG", &|t| { let v = t["xg_src"].as_f64().unwrap_or_else(|| num(t, "xg")); (v, format!("{v:.2}")) });
        add(0, "xGOT", &d("xgot"));
        add(0, "Shots", &n("shots"));
        add(0, "Big chances", &n("clear_chances"));
        add(0, "Box entries", &n("entries"));
        add(0, "Key passes", &n("key_passes"));
        add(0, "Passes", &n("passes"));
        add(0, "Progressive passes", &n("progressive_passes"));
        add(0, "Line-breaking passes", &of("line_breaking"));
        add(0, "Threat from passes, xT", &d("positive_xt"));
        add(0, "Field tilt", &|t| (num(t, "field_tilt"), format!("{:.0}%", num(t, "field_tilt") * 100.0)));
        for (l, k) in [("Tackles", "tackles"), ("Interceptions", "interceptions"), ("Blocks", "blocks"), ("Clearances", "clearances"), ("Ball recoveries", "recoveries"), ("Possession regains", "regains_all"), ("High regains", "high_regains"), ("Fouls", "fouls")] {
            add(1, l, &n(k));
        }
        add(1, "Headers won", &of("aerials"));
        add(1, "Take-ons won", &of("take_ons"));
        View { key: "statistics", name: "Statistics", section: 3, about: "The figures of the match side by side.".into(), boards: &[("20_match_statistics", "Match statistics")], parts: vec!["Attack and passing".into(), "Defending".into()], single: false, figures: vec![], body: Body::Bars { rows, shared: false } }
    }

    fn momentum(&self) -> View {
        let mo = &self.a["momentum"];
        let at: Vec<f32> = list(mo, "minutes").iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
        let series = ["home", "away"].into_iter().enumerate().map(|(k, key)| Series { side: Some(k), name: self.m.teams[k].short_name.clone(), part: 0, curve: Curve::Wave, pts: at.iter().copied().zip(list(mo, key).iter().map(|v| v.as_f64().map(|v| v as f32))).collect() }).collect();
        View {
            key: "momentum",
            name: "Momentum",
            section: 3,
            about: "The threat each team built over the last eight minutes: home side up, away side down.".into(),
            boards: &[("15_momentum", "Match momentum")],
            parts: vec![],
            single: false,
            figures: vec![figure("Possession", |k| format!("{:.0}%", num(self.t[k], "possession_pct") * if num(self.t[k], "possession_pct") <= 1.0 { 100.0 } else { 1.0 })), figure("Field tilt", |k| format!("{:.0}%", num(self.t[k], "field_tilt") * 100.0))],
            body: Body::Lines { series, unit: "threat", down: false, decimals: 2 },
        }
    }

    fn chances_of_winning(&self) -> View {
        let l = &self.a["live"];
        let at: Vec<f32> = list(l, "minutes").iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
        let row = |key: &str, side: Option<usize>, name: String, curve| Series { side, name, part: 0, curve, pts: at.iter().copied().zip(list(l, key).iter().map(|v| v.as_f64().map(|v| v as f32 * 100.0))).collect() };
        let w = &self.a["win"];
        View {
            key: "win",
            name: "Win probability",
            section: 3,
            about: "The chance of each result as the match went on, in percent, from score, time and xG.".into(),
            boards: &[("03_win_probability", "Win probability")],
            parts: vec![],
            single: false,
            figures: vec![
                figure("Expected points", |k| format!("{:.2}", num(w, ["xpts_home", "xpts_away"][k]))),
                figure("Would win on the chances", |k| format!("{:.0}%", num(w, ["p_home", "p_away"][k]) * 100.0)),
                figure("Likelier winner for", |k| format!("{:.0}%", num(l, ["likelier_home", "likelier_away"][k]) * 100.0)),
            ],
            body: Body::Lines { series: vec![row("draw", None, "Draw".into(), Curve::Dashed), row("home", Some(0), self.m.teams[0].short_name.clone(), Curve::Line), row("away", Some(1), self.m.teams[1].short_name.clone(), Curve::Line)], unit: "%", down: false, decimals: 0 },
        }
    }

    fn values(&self) -> View {
        let all = list(self.a, "players");
        let total = |p: &Value| num(p, "vaep_off") + num(p, "vaep_def");
        let top = all.iter().map(|p| total(p).abs()).fold(0.05, f64::max);
        let men = all
            .iter()
            .filter(|p| num(p, "minutes") >= 1.0)
            .filter_map(|p| {
                let (side, v) = (side_of(p)?, total(p));
                Some(Man { id: p["id"].as_u64()?, side, at: place(side, num(p, "avg_x"), num(p, "avg_y")), size: (v.max(0.0) / top).sqrt() as f32, text: format!("{v:+.2}"), tip: [p["name"].as_str().unwrap_or("").into(), format!("{v:+.2}: attack {:+.2}, defence {:+.2} · {:.0} min", num(p, "vaep_off"), num(p, "vaep_def"), num(p, "minutes"))] })
            })
            .collect();
        View {
            key: "value",
            name: "Action value",
            section: 3,
            about: "How much each player's actions raised the chance of scoring and lowered that of conceding (VAEP). Bigger is better.".into(),
            boards: &[("17_vaep", "VAEP action value")],
            parts: vec![],
            single: false,
            figures: vec![figure("Team total", |k| format!("{:+.2}", num(self.t[k], "vaep")))],
            body: Body::Men(men),
        }
    }

    fn states(&self) -> View {
        let (mut rows, mut parts) = (vec![], vec![]);
        for s in list(self.a, "states").iter().filter(|s| num(s, "minutes") > 0.5) {
            let part = parts.len();
            let label = s["label"].as_str().unwrap_or("").to_lowercase();
            let label = self.m.teams.iter().fold(label, |l, t| l.replace(&t.name.to_lowercase(), &t.short_name).replace(&t.short_name.to_lowercase(), &t.short_name));
            let mut c = label.chars();
            let label = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
            parts.push(format!("{label}, {:.0} min", num(s, "minutes")));
            for (l, key) in [("Shots", "shots"), ("xG", "xg"), ("Transitions", "transitions"), ("Box entries", "entries")] {
                let v = [0, 1].map(|k| s[key][k].as_f64().unwrap_or(0.0));
                rows.push(Bar { label: l.into(), part, v: v.map(|x| x as f32), solid: None, text: v.map(|x| if key == "xg" { format!("{x:.2}") } else { format!("{x:.0}") }) });
            }
            let v = [0, 1].map(|k| s["xg"][k].as_f64().unwrap_or(0.0) / num(s, "minutes") * 30.0);
            rows.push(Bar { label: "xG per 30 minutes".into(), part, v: v.map(|x| x as f32), solid: None, text: v.map(|x| format!("{x:.2}")) });
        }
        View { key: "states", name: "By score", section: 3, about: "What each team did while the match was level and while one side led.".into(), boards: &[("16_game_state", "Game state")], parts, single: false, figures: vec![], body: Body::Bars { rows, shared: false } }
    }

    fn season(&self, store: &Path) -> Vec<View> {
        let rows: Vec<_> = matchhub::store::load(store).into_iter().filter(|r| r.competition == self.m.competition && r.metric_version == matchhub::METRIC_VERSION).collect();
        let make = |key, name, about: &str, boards, x, y, f: &dyn Fn(&matchhub::store::TeamMatchRow) -> Option<P2>| {
            let mut pts: Vec<Point> = rows
                .iter()
                .filter_map(|r| {
                    let side = self.m.teams.iter().position(|t| t.name == r.team);
                    let big = side.is_some() && r.match_id == self.m.id;
                    let at = f(r)?;
                    Some(Point { side, at, name: if big { "This match".into() } else { String::new() }, tip: [format!("{} v {}", r.team, r.opponent), format!("{} · {:.1} and {:.1}", r.date, at[0], at[1])], big })
                })
                .collect();
            pts.sort_by_key(|p| (p.side.is_some(), p.big));
            (pts.len() >= 3).then(|| View { key, name, section: 3, about: about.into(), boards, parts: vec![], single: false, figures: vec![], body: Body::Scatter { pts, x, y } })
        };
        [
            make("season_territory", "Season: territory", "This match among all stored matches of the competition. One point is one team in one match.", &[("29_context_territory", "Territory and chances")], "Field tilt, %", "xG", &|r| Some([r.field_tilt as f32 * 100.0, r.xg as f32])),
            make("season_pressing", "Season: pressing", "This match among all stored matches of the competition. Further left is harder pressing, higher up is more open to breaks.", &[("30_context_pressing", "Pressing and danger")], "PPDA", "Balls lost up the pitch that led to a shot against, %", &|r| Some([r.ppda?.min(32.0) as f32, r.dangerous_counter_pct as f32])),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

fn side_of(p: &Value) -> Option<usize> {
    serde_json::from_value::<Side>(p.get("side")?.clone()).ok().map(Side::idx)
}

impl StatsData {
    /// `store`: the file with a line for every team and match, for the season views.
    pub fn read(m: &Match, a: Option<&Value>, store: &Path) -> StatsData {
        let clock = Clock::of(m);
        let end = (m.duration() / 60.0).max(90.0).ceil() as f32;
        let half = m.periods.iter().find(|p| p.period == 2).map_or(45.0, |p| (p.start_t / 60.0) as f32);
        let mut out = StatsData { half, end, clock, ..Default::default() };
        for (side, t) in m.teams.iter().enumerate() {
            for p in &t.players {
                out.people.insert(p.id, Person { name: p.short.clone(), shirt: p.shirt, side });
            }
        }
        let Some(a) = a else { return out };
        let team = list(a, "team");
        if team.len() < 2 || m.events.is_empty() {
            return out;
        }
        let k = Maker { m, a, t: [&team[0], &team[1]] };
        out.views = vec![
            k.shots(), k.goals(), k.keepers(), k.xg_flow(), k.finishing(), k.set_pieces(),
            k.entries(), k.corridors(), k.thirds(), k.network(), k.threat(), k.progression(), k.funnel(),
            k.defending(), k.regains(), k.turnovers(), k.transitions(), k.territory(), k.pressing(), k.triggers(), k.height(),
            k.statistics(), k.momentum(), k.chances_of_winning(), k.values(), k.states(),
        ];
        out.views.extend(k.season(store));
        // a feed without passes or duels leaves views with nothing on them: they are not offered
        out.views.retain(|v| match &v.body {
            Body::Pitch(f) => !f.marks.is_empty() || !f.cells.is_empty(),
            Body::Network { passes, .. } => !passes.is_empty(),
            Body::Men(x) => x.iter().any(|m| m.size > 0.0),
            Body::Lines { series, .. } => series.iter().any(|s| s.pts.iter().any(|p| p.1.is_some_and(|v| v != 0.0))),
            Body::Bars { rows, .. } => rows.iter().any(|r| r.v != [0.0, 0.0]),
            Body::Scatter { pts, .. } => !pts.is_empty(),
            Body::Mouth { marks, .. } => !marks.is_empty(),
        });
        out
    }
}
