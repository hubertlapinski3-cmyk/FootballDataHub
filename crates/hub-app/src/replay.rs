//! Goal replays: turns the event chain of a goal (or a big chance) into a short scene that `stage3d` can draw
//! in 3D and the hub can draw from above.
//!
//! What is known and what is not: the ball follows the recorded events (every pass, carry and shot with its
//! start and end, the goal-mouth height of the shot), and a player stands where their event was recorded when
//! it was recorded. Everybody else is placed by an estimate: their average position in this match, shifted
//! with the ball. Dead balls have a line-up of their own (`dead_ball`). How fast everything moves, and what the
//! goalkeeper does, is made up as well. The screen says so.

use matchhub::model::{Body, Event, Kind, Match, Player, Restart, Role, ShotInfo, ShotOutcome, Side};

/// Samples per second of a baked play.
pub const FPS: f32 = 30.0;
const LEAD_IN: f32 = 0.9;
const AFTER: f32 = 2.8;
/// Height of the ball's centre when it lies on the grass (the ball is drawn larger than life).
pub const BALL_R: f32 = 0.17;

/// One caption of the replay: when it starts, what happens, who does it.
#[derive(Clone, Debug)]
pub struct Step {
    pub t: f32,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub id: u64,
    pub full: String,
    pub side: usize,
    pub shirt: u32,
    pub name: String,
    pub keeper: bool,
    /// touches the ball in this play
    pub involved: bool,
    /// metres, one per sample; home attacks towards x = 105, y = 68 is their left
    pub pos: Vec<[f32; 2]>,
    /// when this player strikes the ball
    pub kicks: Vec<f32>,
    /// goalkeeper: when the dive starts, how far across the goal and how high
    pub dive: Option<(f32, f32, f32)>,
}

/// How the players line up: by the shape of their team, or as the laws and habit have it at a dead ball.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SetPiece {
    Open,
    Penalty,
    /// a corner that led to the shot within a few touches
    Corner,
    /// a direct free kick: a wall between the ball and the goal
    FreeKick,
}

#[derive(Clone, Debug)]
pub struct Play {
    pub side: usize,
    pub goal: bool,
    pub outcome: ShotOutcome,
    pub minute: String,
    pub scorer: String,
    /// "BUILD-UP FROM THE BACK" and the like; empty for a chance
    pub label: String,
    pub xg: f64,
    /// the feed says where in the goal the shot went; otherwise that is an estimate too
    pub placed: bool,
    pub set: SetPiece,
    pub head: bool,
    pub passes: usize,
    pub steps: Vec<Step>,
    pub ball: Vec<[f32; 3]>,
    pub actors: Vec<Actor>,
    pub dur: f32,
    /// when the shot is struck and when it reaches the goal, the glove or the boards
    pub shot_t: f32,
    pub hit_t: f32,
    /// where it ended up in the goal mouth
    pub hit: [f32; 3],
}

impl Play {
    fn at<const N: usize>(v: &[[f32; N]], t: f32) -> [f32; N] {
        let f = (t * FPS).clamp(0.0, (v.len() - 1) as f32);
        let (i, k) = (f as usize, f.fract());
        let (a, b) = (v[i], v[(i + 1).min(v.len() - 1)]);
        std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
    }
    pub fn ball_at(&self, t: f32) -> [f32; 3] {
        Self::at(&self.ball, t)
    }
    /// How fast the replay clock runs at `t`: the shot itself is shown slowed down.
    pub fn rate(&self, t: f32) -> f32 {
        if t > self.shot_t - 0.25 && t < self.hit_t + 0.35 { 0.38 } else { 1.0 }
    }
    pub fn step_at(&self, t: f32) -> usize {
        self.steps.iter().rposition(|s| s.t <= t).unwrap_or(0)
    }
}

impl Actor {
    pub fn at(&self, t: f32) -> [f32; 2] {
        Play::at(&self.pos, t)
    }
}

/// An event position on the shared pitch: the feed stores every event in its own team's attacking direction.
pub fn world(side: Side, x: f64, y: f64) -> [f32; 2] {
    if side == Side::Home { [x as f32, y as f32] } else { [(105.0 - x) as f32, (68.0 - y) as f32] }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
fn lerp2(a: [f32; 2], b: [f32; 2], k: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}
fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A stretch of the ball's way: along the ground or through the air (`arc` = extra height in the middle).
struct Leg {
    t0: f32,
    t1: f32,
    a: [f32; 3],
    b: [f32; 3],
    arc: f32,
    /// at the feet of a running player
    dribble: bool,
}

/// Every goal of the match in order, then the best chances that did not go in.
pub fn plays(m: &Match, analysis: Option<&serde_json::Value>) -> Vec<Play> {
    let mut chains: Vec<(usize, Vec<usize>, String)> = analysis
        .and_then(|a| a.get("goals"))
        .and_then(|g| g.as_array())
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let shot = g.get("shot")?.as_u64()? as usize;
            let chain = g.get("chain")?.as_array()?.iter().filter_map(|v| v.as_u64().map(|v| v as usize)).collect();
            Some((shot, chain, g.get("label").and_then(|l| l.as_str()).unwrap_or_default().to_string()))
        })
        .collect();
    let mut chances: Vec<(usize, f64)> = m
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == Kind::Shot && e.period <= 4)
        .filter_map(|(i, e)| e.shot.as_ref().filter(|s| s.outcome != ShotOutcome::Goal && !s.own_goal).map(|s| (i, s.xg_headline())))
        .filter(|(_, xg)| *xg >= 0.15)
        .collect();
    chances.sort_by(|a, b| b.1.total_cmp(&a.1));
    chances.truncate(4);
    chances.sort_by_key(|c| c.0);
    for (i, _) in chances {
        chains.push((i, possession_chain(m, i), String::new()));
    }
    chains.into_iter().filter_map(|(shot, chain, label)| bake(m, shot, &chain, label)).collect()
}

fn possession_chain(m: &Match, shot: usize) -> Vec<usize> {
    let p = m.events[shot].possession;
    let mut v: Vec<usize> = (shot.saturating_sub(80)..=shot)
        .filter(|&i| {
            let e = &m.events[i];
            e.possession == p && e.period == m.events[shot].period && matches!(e.kind, Kind::Pass | Kind::Carry | Kind::TakeOn | Kind::Recovery | Kind::Interception | Kind::Shot)
        })
        .collect();
    if v.len() > 8 {
        v.drain(..v.len() - 8);
    }
    v
}

fn bake(m: &Match, shot: usize, chain: &[usize], label: String) -> Option<Play> {
    let se = m.events.get(shot)?;
    let info = se.shot.as_ref()?;
    let direct = info.penalty || se.restart == Some(Restart::FreeKick);
    // a dead ball starts at the dead ball, not with the foul or the pass before it
    let mut chain: Vec<usize> = chain.iter().copied().filter(|&i| i < shot && !direct).collect();
    chain.push(shot);
    let corner = chain.iter().rposition(|&i| m.events[i].restart == Some(Restart::Corner)).filter(|k| chain.len() - k <= 5);
    if let Some(k) = corner {
        chain.drain(..k);
    }
    let set = if info.penalty {
        SetPiece::Penalty
    } else if direct {
        SetPiece::FreeKick
    } else if corner.is_some() {
        SetPiece::Corner
    } else {
        SetPiece::Open
    };
    let name = |e: &Event| m.player_name(e.side, e.player);
    let mut legs: Vec<Leg> = vec![];
    let mut steps: Vec<Step> = vec![];
    // where each player has to be, and when
    let mut keys: std::collections::HashMap<(usize, u64), Vec<(f32, [f32; 2])>> = Default::default();
    let mut kicks: std::collections::HashMap<(usize, u64), Vec<f32>> = Default::default();
    let mut t = if direct { 2.0 } else { LEAD_IN };
    let (mut shot_t, mut hit_t, mut hit) = (0.0, 0.0, [0.0; 3]);
    let mut passes = 0;
    for (k, &i) in chain.iter().enumerate() {
        let e = &m.events[i];
        let p = world(e.side, e.x, e.y);
        let who = e.player.map(|id| (e.side.idx(), id));
        let heads = i == shot && info.body == Body::Head;
        let z0 = if heads { 2.05 } else { BALL_R };
        // the feed leaves small gaps between where one touch ended and the next began: roll over them
        if let Some(last) = legs.last().map(|l| l.b) {
            let gap = dist([last[0], last[1]], p);
            if gap > 0.4 {
                let d = (gap / 11.0).clamp(0.12, 1.3);
                legs.push(Leg { t0: t, t1: t + d, a: last, b: [p[0], p[1], z0], arc: 0.0, dribble: false });
                t += d;
            }
        }
        let start = [p[0], p[1], z0];
        if let Some(w) = who {
            keys.entry(w).or_default().push((t, p));
        }
        let (ex, ey) = e.end();
        let q = world(e.side, ex, ey);
        let d = dist(p, q);
        let next_heads = chain.get(k + 1).is_some_and(|&n| n == shot && info.body == Body::Head);
        match e.kind {
            Kind::Shot => {
                let goal_x = if e.side == Side::Home { 105.0 } else { 0.0 };
                let out = if e.side == Side::Home { 1.0 } else { -1.0 };
                let sign = out; // the shooter's left is +y for the home side, -y for the away side
                let u = info.goal_u.unwrap_or(((e.x * 7.0 + e.y * 13.0).sin() * 0.7).clamp(-1.0, 1.0)) as f32;
                let z = info.goal_z.unwrap_or(0.35).clamp(0.0, 2.2) as f32 * 2.44;
                let (y, z) = match info.outcome {
                    ShotOutcome::Goal => (u.clamp(-0.94, 0.94) * 3.5, z.clamp(BALL_R, 2.25)),
                    ShotOutcome::Saved => (u.clamp(-0.92, 0.92) * 3.4, z.clamp(0.3, 2.1)),
                    ShotOutcome::Woodwork => (if u.abs() > 0.6 { 3.66 * u.signum() } else { u * 3.66 }, if u.abs() > 0.6 { z.min(2.2) } else { 2.44 }),
                    ShotOutcome::OffTarget => (if u.abs() < 1.0 && z < 2.6 { 4.6 * if u < 0.0 { -1.0 } else { 1.0 } } else { u.clamp(-2.6, 2.6) * 3.66 }, z.clamp(BALL_R, 4.6)),
                    ShotOutcome::Blocked => (u * 3.0, 0.5),
                };
                hit = match info.outcome {
                    ShotOutcome::Blocked => {
                        let g = [goal_x, 34.0 + sign * y];
                        let b = lerp2(p, g, (3.0 / dist(p, g).max(3.0)).min(0.6));
                        [b[0], b[1], 0.5]
                    }
                    ShotOutcome::Saved => [goal_x - out * 0.7, 34.0 + sign * y, z],
                    _ => [goal_x, 34.0 + sign * y, z],
                };
                let d = dist(p, [hit[0], hit[1]]);
                let dur = (d / 23.0).clamp(0.16, 1.3);
                shot_t = t;
                hit_t = t + dur;
                if let (true, Some(w)) = (direct, who) {
                    // the run-up
                    let g = [goal_x, 34.0];
                    let d = dist(p, g).max(1.0);
                    let back = lerp2(p, g, -3.6 / d);
                    let v = keys.entry(w).or_default();
                    v.insert(0, (t - 0.95, back));
                    v.insert(0, (0.0, back));
                }
                if let Some(w) = who {
                    kicks.entry(w).or_default().push(t);
                }
                steps.push(Step { t: t - 0.15, text: format!("{} {}", name(e), if heads { "heads it" } else if info.penalty { "takes the penalty" } else { "shoots" }) });
                legs.push(Leg { t0: t, t1: hit_t, a: start, b: hit, arc: (d * 0.012).min(0.5), dribble: false });
                let end = match info.outcome {
                    ShotOutcome::Goal => {
                        legs.push(Leg { t0: hit_t, t1: hit_t + 0.1, a: hit, b: [hit[0] + out * 1.75, hit[1], hit[2] * 0.93], arc: 0.0, dribble: false });
                        legs.push(Leg { t0: hit_t + 0.1, t1: hit_t + 0.7, a: [hit[0] + out * 1.75, hit[1], hit[2] * 0.93], b: [hit[0] + out * 1.3, hit[1], BALL_R], arc: 0.0, dribble: false });
                        format!("Goal, {}", e.label_minute())
                    }
                    ShotOutcome::OffTarget => {
                        legs.push(Leg { t0: hit_t, t1: hit_t + 0.5, a: hit, b: [hit[0] + out * 9.0, hit[1] + sign * y.signum() * 1.2, hit[2] + 0.4], arc: 0.0, dribble: false });
                        "Off target".to_string()
                    }
                    o => {
                        let back = [hit[0] - out * 6.0, hit[1] + if hit[1] > 34.0 { 5.0 } else { -5.0 }, BALL_R];
                        legs.push(Leg { t0: hit_t, t1: hit_t + 1.1, a: hit, b: back, arc: 0.6, dribble: false });
                        match o {
                            ShotOutcome::Saved => "Saved",
                            ShotOutcome::Woodwork => "Off the woodwork",
                            _ => "Blocked",
                        }
                        .to_string()
                    }
                };
                steps.push(Step { t: hit_t, text: end });
            }
            Kind::Pass => {
                passes += 1;
                let dur = (d / 16.0).clamp(0.4, 2.1);
                let cross = e.pass.as_ref().is_some_and(|p| p.long) || next_heads || d > 32.0;
                let arc = if cross { (d * 0.13).clamp(1.2, 6.0) } else if d > 20.0 { 0.5 } else { 0.0 };
                if let Some(w) = who {
                    kicks.entry(w).or_default().push(t);
                }
                let to = chain.get(k + 1).map(|&n| &m.events[n]).filter(|n| n.side == e.side && n.player != e.player).map(|n| format!(" to {}", name(n))).unwrap_or_default();
                steps.push(Step { t, text: format!("{}{to}", name(e)) });
                legs.push(Leg { t0: t, t1: t + dur, a: start, b: [q[0], q[1], if next_heads { 2.05 } else { BALL_R }], arc, dribble: false });
                t += dur + if next_heads { 0.0 } else { 0.12 };
            }
            Kind::Carry => {
                let dur = (d / 6.8).clamp(0.3, 4.0);
                if d > 4.0 {
                    steps.push(Step { t, text: format!("{} carries it {:.0} m", name(e), d) });
                }
                legs.push(Leg { t0: t, t1: t + dur, a: start, b: [q[0], q[1], BALL_R], arc: 0.0, dribble: true });
                t += dur;
                if let Some(w) = who {
                    keys.entry(w).or_default().push((t, q));
                }
            }
            _ => {
                let verb = match e.kind {
                    Kind::TakeOn => "takes on a defender",
                    Kind::Claim => "claims the ball",
                    Kind::Tackle => "wins the tackle",
                    Kind::Interception => "intercepts",
                    _ => "wins the ball",
                };
                steps.push(Step { t, text: format!("{} {verb}", name(e)) });
                legs.push(Leg { t0: t, t1: t + 0.35, a: start, b: start, arc: 0.0, dribble: false });
                t += 0.35;
            }
        }
    }
    let dur = hit_t + AFTER;
    let n = (dur * FPS).ceil() as usize + 1;
    let first = legs.first()?.a;
    let ball: Vec<[f32; 3]> = (0..n)
        .map(|i| {
            let t = i as f32 / FPS;
            let Some(l) = legs.iter().rev().find(|l| l.t0 <= t) else { return first };
            let k = ((t - l.t0) / (l.t1 - l.t0).max(1e-3)).clamp(0.0, 1.0);
            // a pass leaves the foot fast and slows on the grass
            let g = if l.dribble || l.arc > 0.0 { k } else { 1.0 - (1.0 - k).powf(1.35) };
            let mut p: [f32; 3] = std::array::from_fn(|c| l.a[c] + (l.b[c] - l.a[c]) * g);
            p[2] += l.arc * 4.0 * k * (1.0 - k);
            if l.dribble {
                let (dx, dy) = (l.b[0] - l.a[0], l.b[1] - l.a[1]);
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let ahead = (0.55 + 0.25 * (t * 7.0).sin()) * smooth((k * 6.0).min((1.0 - k) * 6.0));
                p[0] += dx / len * ahead;
                p[1] += dy / len * ahead;
            }
            p
        })
        .collect();
    let mut actors = cast(m, se, &ball, &keys, &kicks, set, shot_t);
    keepers(&mut actors, se.side.idx(), info, &ball, shot_t, hit_t, hit);
    settle(&mut actors, n);
    Some(Play {
        side: se.side.idx(),
        goal: info.outcome == ShotOutcome::Goal,
        outcome: info.outcome,
        minute: se.label_minute(),
        scorer: name(se),
        label,
        xg: info.xg_headline(),
        placed: info.goal_u.is_some() && info.goal_z.is_some(),
        set,
        head: info.body == Body::Head,
        passes,
        steps,
        ball,
        actors,
        dur,
        shot_t,
        hit_t,
        hit,
    })
}

type Keys = std::collections::HashMap<(usize, u64), Vec<(f32, [f32; 2])>>;

/// Everybody on the pitch at the time of the shot, with a position for every sample.
fn cast(m: &Match, se: &Event, ball: &[[f32; 3]], keys: &Keys, kicks: &std::collections::HashMap<(usize, u64), Vec<f32>>, set: SetPiece, shot_t: f32) -> Vec<Actor> {
    // the play as the shape of a team feels it: the ball, lagging by most of a second
    let mut lag = Vec::with_capacity(ball.len());
    let mut s = [ball[0][0], ball[0][1]];
    for b in ball {
        s = lerp2(s, [b[0].clamp(0.0, 105.0), b[1].clamp(0.0, 68.0)], 1.0 / (0.7 * FPS));
        lag.push(s);
    }
    let mut out = vec![];
    for side in Side::both() {
        let team = m.team(side);
        let attacking = side == se.side;
        let on = |p: &&Player| p.on_t.is_finite() && p.on_t <= se.t && p.off_t.is_none_or(|o| o > se.t);
        let mut squad: Vec<&Player> = team.players.iter().filter(on).collect();
        squad.truncate(11);
        let mut free = 0;
        for (slot, p) in squad.iter().enumerate() {
            // where this player spent the match, in their own attacking direction
            let mut sum = (0.0, 0.0, 0.0);
            for e in m.events.iter().filter(|e| e.side == side && e.player == Some(p.id) && e.kind.is_on_ball()) {
                sum = (sum.0 + e.x, sum.1 + e.y, sum.2 + 1.0);
            }
            let spread = 10.0 + (slot as f64 * 17.0) % 48.0;
            let base = match p.role {
                Role::Goalkeeper => (6.0, 34.0),
                _ if sum.2 >= 3.0 => (sum.0 / sum.2, sum.1 / sum.2),
                Role::Defender => (32.0, spread),
                Role::Midfielder => (50.0, spread),
                Role::Forward => (66.0, spread),
            };
            let keeper = p.role == Role::Goalkeeper;
            let push = match (p.role, attacking) {
                (Role::Defender, true) => 0.42,
                (Role::Midfielder, true) => 0.62,
                (_, true) => 0.72,
                (Role::Defender, false) => 0.62,
                (_, false) => 0.68,
            };
            let id = (side.idx(), p.id);
            let mine = keys.get(&id);
            let seed = (p.id % 97) as f32;
            // a place in the line-up of a dead ball, in the attack's own direction
            let post = if keeper || mine.is_some_and(|_| attacking) {
                None
            } else {
                free += 1;
                dead_ball(set, attacking, free - 1, [se.x as f32, se.y as f32]).map(|q| world(se.side, q[0] as f64, q[1] as f64))
            };
            let pos = lag
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let t = i as f32 / FPS;
                    // the ball in this side's own direction
                    let b = if side == Side::Home { *l } else { [105.0 - l[0], 68.0 - l[1]] };
                    let mut x = base.0 as f32 + (b[0] - 52.5) * push;
                    let mut y = base.1 as f32 + (b[1] - base.1 as f32) * if attacking { 0.18 } else { 0.36 };
                    if keeper {
                        x = 5.0 + (b[0] - 30.0).max(0.0) * 0.16;
                        y = 34.0 + (b[1] - 34.0) * 0.1;
                    } else {
                        x = x.clamp(if attacking { 8.0 } else { 3.5 }, if attacking { 98.0_f32.min(b[0].max(60.0) + 8.0) } else { 92.0 });
                        x += (t * 0.5 + seed).sin() * 0.7;
                        y += (t * 0.4 + seed * 1.7).cos() * 0.7;
                    }
                    let mut shape = world(side, x as f64, y.clamp(1.5, 66.5) as f64);
                    if let Some(q) = post {
                        // hold the line until the ball is struck, then go for it
                        let after = smooth((t - shot_t) / 1.6) * if set == SetPiece::Corner { 0.0 } else { 0.35 };
                        let b = [ball[i][0].clamp(0.0, 105.0), ball[i][1].clamp(0.0, 68.0)];
                        shape = lerp2([q[0] + (t * 0.9 + seed).sin() * 0.25, q[1] + (t * 0.7 + seed * 1.7).cos() * 0.25], b, after);
                    }
                    let Some(ks) = mine else { return shape };
                    // between two touches the way runs from one to the other; before the first and after the
                    // last it blends back into the shape at a running pace
                    let next = ks.iter().find(|k| k.0 >= t);
                    let prev = ks.iter().rev().find(|k| k.0 <= t);
                    let away = |k: &(f32, [f32; 2])| {
                        let reach = (dist(k.1, shape) / 6.0).clamp(0.8, 5.0);
                        lerp2(k.1, shape, smooth((t - k.0).abs() / reach))
                    };
                    match (prev, next) {
                        (Some(a), Some(b)) if b.0 - a.0 > 1e-3 => {
                            let k = (t - a.0) / (b.0 - a.0);
                            let direct = lerp2(a.1, b.1, k);
                            // a long wait between touches is spent in the shape, not standing on the line
                            let loose = ((b.0 - a.0 - 3.0) / 4.0).clamp(0.0, 1.0) * smooth((k * 4.0).min((1.0 - k) * 4.0));
                            lerp2(direct, shape, loose * 0.6)
                        }
                        (Some(a), _) => away(a),
                        (None, Some(b)) => away(b),
                        _ => shape,
                    }
                })
                .collect();
            out.push(Actor { id: p.id, full: p.name.clone(), side: side.idx(), shirt: p.shirt, name: p.short.clone(), keeper, involved: mine.is_some(), pos, kicks: kicks.get(&id).cloned().unwrap_or_default(), dive: None });
        }
    }
    out
}

/// The defending goalkeeper stays between the ball and the goal and goes for the shot.
fn keepers(actors: &mut [Actor], att: usize, shot: &ShotInfo, ball: &[[f32; 3]], shot_t: f32, hit_t: f32, hit: [f32; 3]) {
    let outcome = shot.outcome;
    let Some(gk) = actors.iter_mut().find(|a| a.keeper && a.side != att) else { return };
    let goal = if att == 0 { [105.0, 34.0] } else { [0.0, 34.0] };
    let mut at = [goal[0] + if att == 0 { -2.0 } else { 2.0 }, 34.0];
    let mut stood = None;
    for (i, p) in gk.pos.iter_mut().enumerate() {
        let t = i as f32 / FPS;
        if t <= shot_t {
            let b = ball[i];
            let d = dist([b[0], b[1]], goal).max(0.5);
            let off = (d * 0.085).clamp(1.0, 5.5).min(d * 0.6);
            // on the line for a penalty
            let want = lerp2(goal, [b[0], b[1]], if shot.penalty { 0.25 } else { off } / d);
            at = lerp2(at, want, 0.12);
        } else if matches!(outcome, ShotOutcome::Goal | ShotOutcome::Saved | ShotOutcome::Woodwork) {
            // beaten by a stride on a goal, there on a save
            let reach = if outcome == ShotOutcome::Goal { 0.62 } else { 0.9 };
            let span = (hit_t - shot_t).max(0.35);
            let k = smooth((t - shot_t - 0.05) / span);
            let from = *stood.get_or_insert(at);
            at = [from[0], from[1] + ((hit[1] - from[1]).clamp(-3.0, 3.0)) * reach * k];
        }
        *p = at;
    }
    if matches!(outcome, ShotOutcome::Goal | ShotOutcome::Saved | ShotOutcome::Woodwork) {
        // measured from where the keeper stands: one who is already at the near post only leans
        gk.dive = Some((shot_t + 0.05, hit[1] - stood.unwrap_or(goal)[1], hit[2]));
    }
}

/// Where the `n`th free player of a side stands at a dead ball, in the attack's direction (goal at x = 105).
fn dead_ball(set: SetPiece, attacking: bool, n: usize, ball: [f32; 2]) -> Option<[f32; 2]> {
    let side = if n % 2 == 0 { 1.0 } else { -1.0 };
    let k = (n / 2) as f32;
    match (set, attacking) {
        // outside the area and the arc, both sides mixed along the edge
        (SetPiece::Penalty, true) if n < 7 => Some([86.6 - (n % 3) as f32 * 0.9, 34.0 + side * (4.0 + k * 4.6)]),
        (SetPiece::Penalty, true) => Some([58.0, 34.0 + side * (k - 2.0) * 9.0]),
        (SetPiece::Penalty, false) if n < 9 => Some([87.4 - (n % 2) as f32 * 0.7, 34.0 + side * (6.2 + k * 4.4)]),
        (SetPiece::Penalty, false) => Some([70.0, 34.0]),
        (SetPiece::Corner, true) => [[99.5, 36.5], [98.0, 31.0], [96.0, 38.5], [95.0, 34.0], [99.0, 28.5], [87.5, 33.0], [86.0, 42.0], [60.0, 28.0], [57.0, 41.0], [97.0, 41.5]].get(n).copied(),
        (SetPiece::Corner, false) => [[104.0, 37.8], [100.3, 37.2], [99.0, 32.0], [97.0, 39.3], [96.2, 34.8], [99.8, 29.4], [100.8, 34.0], [88.5, 34.5], [95.0, 30.5], [66.0, 35.0]].get(n).copied(),
        (SetPiece::FreeKick, false) if n < 4 => {
            // the wall: ten paces off, shoulder to shoulder on the line to the goal
            let (dx, dy) = (105.0 - ball[0], 34.0 - ball[1]);
            let d = (dx * dx + dy * dy).sqrt().max(10.0);
            let (ux, uy) = (dx / d, dy / d);
            let off = (n as f32 - 1.5) * 1.35;
            Some([ball[0] + ux * 9.15 - uy * off, ball[1] + uy * 9.15 + ux * off])
        }
        _ => None,
    }
}

/// Nobody runs through anybody: players closer than a metre step apart, then every way is smoothed.
fn settle(actors: &mut [Actor], n: usize) {
    for i in 0..n {
        for a in 0..actors.len() {
            for b in a + 1..actors.len() {
                let (p, q) = (actors[a].pos[i], actors[b].pos[i]);
                let d = dist(p, q);
                if d < 1.3 {
                    let u = if d < 0.05 { [1.0, 0.0] } else { [(q[0] - p[0]) / d, (q[1] - p[1]) / d] };
                    let gap = 1.3 - d;
                    // who has the ball keeps their line
                    let (wa, wb) = match (actors[a].involved || actors[a].keeper, actors[b].involved || actors[b].keeper) {
                        (true, false) => (0.0, 1.0),
                        (false, true) => (1.0, 0.0),
                        (true, true) => (0.0, 0.0),
                        _ => (0.5, 0.5),
                    };
                    actors[a].pos[i] = [p[0] - u[0] * gap * wa, p[1] - u[1] * gap * wa];
                    actors[b].pos[i] = [q[0] + u[0] * gap * wb, q[1] + u[1] * gap * wb];
                }
            }
        }
    }
    for a in actors.iter_mut() {
        let w = if a.involved || a.keeper { 2usize } else { 7 };
        let src = a.pos.clone();
        for (i, p) in a.pos.iter_mut().enumerate() {
            let (lo, hi) = (i.saturating_sub(w), (i + w).min(src.len() - 1));
            let c = (hi - lo + 1) as f32;
            *p = std::array::from_fn(|k| src[lo..=hi].iter().map(|s| s[k]).sum::<f32>() / c);
        }
        // nobody off the ball outruns a sprinter, however fast the ball changes sides
        if !a.involved && !a.keeper {
            let most = 8.0 / FPS;
            for i in 1..a.pos.len() {
                let (p, q) = (a.pos[i - 1], a.pos[i]);
                let d = dist(p, q);
                if d > most {
                    a.pos[i] = lerp2(p, q, most / d);
                }
            }
        }
    }
}
