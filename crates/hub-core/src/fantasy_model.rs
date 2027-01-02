//! Our own points forecast for one match, from the action rates of a player's season priced with the official 2026/27
//! scoring values. Steps, each visible in the breakdown of a player:
//!
//! 1. Rates per 90 of seven parts. Goals and direct assists count half as scored and half as expected (xG, xA).
//! 2. Small samples are pulled to the mean of the position: `PRIOR_MINUTES` of an average player are mixed in.
//! 3. The three attacking parts follow recent form (last five matches against the season, 0.7 to 1.3).
//! 4. The usual minutes per appearance turn the rate per 90 into points per match.
//! 5. One factor per position brings the sum to the official points per match of the snapshot.
//!
//! The opponent and the chance to start come after that, in `fantasy::project`. A player without match data falls back to
//! the official average alone, pulled to his position's mean; without either there is no forecast.

use crate::fantasy::{Evidence, ExtraPoints, Panel, PlayerSeason, Pos, Src};

pub const PARTS: [&str; 7] = ["Goals, half xG", "Assists, half xA", "Shots and chances", "Passing and duels", "Defence and team", "Saves, cards, fouls", "Deductions"];
/// Minutes of an average player of the position mixed into every rate: five full matches.
pub const PRIOR_MINUTES: f64 = 450.0;
/// The same five matches, for the official average of a player without match data.
pub const PRIOR_MATCHES: f64 = 5.0;
/// Share of the expected figure in goals and assists.
pub const X_SHARE: f64 = 0.5;
/// Players a position needs before its factor is used.
pub const MIN_CALIBRATION: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// points per match by part, after every step but the opponent and the start chance; they add up to `per_match`
    pub parts: [f64; 7],
    pub per_match: f64,
    /// share of the rate that is the player's own and not the position mean
    pub own: f64,
    pub form: f64,
    pub minutes: f64,
    pub factor: f64,
    /// true when only the official average stands behind the number
    pub fallback: bool,
}

/// How one position was brought to the official scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    pub factor: f64,
    pub players: usize,
    /// mean absolute difference to the official points per match, before and after the factor
    pub before: f64,
    pub after: f64,
}

impl Default for Calibration {
    fn default() -> Self {
        Calibration { factor: 1.0, players: 0, before: 0.0, after: 0.0 }
    }
}

/// Points per 90 of the seven parts as they happened, goals and assists blended with their expected figures.
fn rates(p: &PlayerSeason, ep: &ExtraPoints) -> [f64; 7] {
    let mut v = [0.0; 7];
    if p.minutes <= 0.0 {
        return v;
    }
    for s in Src::ALL {
        let pts = s.rule().pts[p.pos.idx()] as f64;
        let n = p.tally[*s as usize] as f64;
        let n = match s {
            Src::Goal => n * (1.0 - X_SHARE) + p.xg * X_SHARE,
            Src::DirectAssist => n * (1.0 - X_SHARE) + p.xa * X_SHARE,
            _ => n,
        };
        let k = match s {
            _ if pts < 0.0 => 6,
            Src::DirectAssist | Src::IndirectAssist | Src::GoalCreated | Src::PenaltyWon => 1,
            _ => match s.rule().panel {
                Panel::GoalsAssists => 0,
                Panel::ShotsChances => 2,
                Panel::PassingDuels => 3,
                Panel::DefenseCs => 4,
                Panel::Deductions => 6,
            },
        };
        v[k] += n * pts;
    }
    v[5] = p.extras.points(p.pos, ep) as f64;
    v.map(|x| x * 90.0 / p.minutes)
}

/// Sets `model` of every player and returns the calibration of the four positions.
pub fn fit(players: &mut [PlayerSeason], ep: &ExtraPoints) -> [Calibration; 4] {
    let mut out = [Calibration::default(); 4];
    for pos in Pos::ALL {
        let with: Vec<usize> = (0..players.len()).filter(|&i| players[i].pos == pos && players[i].evidence == Evidence::Events && players[i].minutes > 0.0).collect();
        let raw: Vec<[f64; 7]> = with.iter().map(|&i| rates(&players[i], ep)).collect();
        let all: f64 = with.iter().map(|&i| players[i].minutes).sum();
        let mut mean = [0.0; 7];
        for (r, &i) in raw.iter().zip(&with) {
            for k in 0..7 {
                mean[k] += r[k] * players[i].minutes / all.max(1.0);
            }
        }
        // the forecast before form and factor: what is compared with the official average
        let base: Vec<([f64; 7], f64, f64)> = with.iter().zip(&raw).map(|(&i, r)| {
            let p = &players[i];
            let own = p.minutes / (p.minutes + PRIOR_MINUTES);
            let share = (p.minutes / p.matches.max(1) as f64 / 90.0).min(1.0);
            (std::array::from_fn(|k| (r[k] * own + mean[k] * (1.0 - own)) * share), own, share)
        }).collect();
        let pairs: Vec<(f64, f64, f64)> = with.iter().zip(&base).filter_map(|(&i, b)| {
            let o = players[i].official.as_ref()?;
            let n = o.appearances.filter(|n| *n >= 3)? as f64;
            Some((o.avg? as f64, b.0.iter().sum::<f64>(), n))
        }).collect();
        let sum = |f: &dyn Fn(&(f64, f64, f64)) -> f64| pairs.iter().map(f).sum::<f64>();
        let ours = sum(&|x| x.1 * x.2);
        let cal = &mut out[pos.idx()];
        cal.players = pairs.len();
        if pairs.len() >= MIN_CALIBRATION && ours > 0.0 {
            cal.factor = (sum(&|x| x.0 * x.2) / ours).clamp(0.5, 2.0);
        }
        if !pairs.is_empty() {
            let n = pairs.len() as f64;
            cal.before = sum(&|x| (x.0 - x.1).abs()) / n;
            cal.after = sum(&|x| (x.0 - x.1 * cal.factor).abs()) / n;
        }
        for (&i, (b, own, share)) in with.iter().zip(&base) {
            let p = &mut players[i];
            let per_app = p.total as f64 / p.matches.max(1) as f64;
            let form = if per_app > 0.0 { (p.recent5 / per_app).clamp(0.7, 1.3) } else { 1.0 };
            let parts: [f64; 7] = std::array::from_fn(|k| b[k] * cal.factor * if k < 3 { form } else { 1.0 });
            p.model = Some(Model { per_match: parts.iter().sum(), parts, own: *own, form, minutes: share * 90.0, factor: cal.factor, fallback: false });
        }
        // no match data: the official average, pulled to the mean of the position
        let known: Vec<(f64, f64)> = players.iter().filter(|p| p.pos == pos).filter_map(|p| p.official.as_ref()).filter_map(|o| Some((o.avg? as f64, o.appearances.filter(|n| *n > 0)? as f64))).collect();
        let weight: f64 = known.iter().map(|k| k.1).sum();
        let mean = known.iter().map(|k| k.0 * k.1).sum::<f64>() / weight.max(1.0);
        for p in players.iter_mut().filter(|p| p.pos == pos && p.evidence != Evidence::Events) {
            p.model = p.official.as_ref().and_then(|o| Some((o.avg? as f64, o.appearances.filter(|n| *n > 0)? as f64))).map(|(avg, n)| {
                let own = n / (n + PRIOR_MATCHES);
                Model { parts: [0.0; 7], per_match: avg * own + mean * (1.0 - own), own, form: 1.0, minutes: 0.0, factor: 1.0, fallback: true }
            });
        }
    }
    out
}
