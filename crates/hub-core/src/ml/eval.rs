//! Out-of-sample evaluation of the in-house models: predictions against what happened, by competition
//! and by player role. Nothing here may be run on a model's own training matches and called a holdout:
//! the caller names the matches, and `Models::holdout` stores the result with the names of the sets.

use super::*;
use crate::catalog::ScoutRole;
use crate::model::Side;
use std::collections::BTreeMap;

/// One prediction and its outcome.
#[derive(Debug, Clone, Copy)]
pub struct Pred {
    pub p: f64,
    pub y: f64,
    pub role: Option<ScoutRole>,
    /// match the prediction belongs to: folds and standard errors go by whole matches, because the
    /// predictions of one match are not independent
    pub game: u32,
}

/// How one group of predictions compares with what happened.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Score {
    pub group: String,
    pub n: usize,
    pub observed: f64,
    pub predicted: f64,
    pub log_loss: f64,
    /// log-loss of always predicting the group's own rate: a model has to beat this to be worth anything
    pub log_loss_base: f64,
    pub brier: f64,
    /// mean gap between predicted and observed rate over ten equal-sized bins
    pub ece: f64,
}

impl Score {
    /// observed / predicted: 1 is calibrated, above 1 the model is too low
    pub fn ratio(&self) -> f64 {
        if self.predicted > 0.0 { self.observed / self.predicted } else { 1.0 }
    }
    /// Standard error of `ratio` from the event count alone.
    pub fn ratio_se(&self) -> f64 {
        if self.predicted > 0.0 { self.observed.max(1.0).sqrt() / self.predicted } else { 0.0 }
    }
}

fn nll(p: f64, y: f64) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    -(y * p.ln() + (1.0 - y) * (1.0 - p).ln())
}

pub fn score(group: &str, v: &[Pred]) -> Score {
    if v.is_empty() {
        return Score { group: group.into(), ..Default::default() };
    }
    let n = v.len() as f64;
    let (obs, pred) = (v.iter().map(|x| x.y).sum::<f64>(), v.iter().map(|x| x.p).sum::<f64>());
    let mut s: Vec<(f64, f64)> = v.iter().map(|x| (x.p, x.y)).collect();
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bins = 10.min(s.len());
    let ece = (0..bins)
        .map(|b| {
            let c = &s[b * s.len() / bins..(b + 1) * s.len() / bins];
            (c.iter().map(|x| x.0).sum::<f64>() - c.iter().map(|x| x.1).sum::<f64>()).abs()
        })
        .sum::<f64>()
        / n;
    Score {
        group: group.into(),
        n: v.len(),
        observed: obs,
        predicted: pred,
        log_loss: v.iter().map(|x| nll(x.p, x.y)).sum::<f64>() / n,
        log_loss_base: v.iter().map(|x| nll(obs / n, x.y)).sum::<f64>() / n,
        brier: v.iter().map(|x| (x.p - x.y).powi(2)).sum::<f64>() / n,
        ece,
    }
}

/// Predictions of every model for a set of matches.
#[derive(Debug, Clone, Default)]
pub struct Preds {
    pub xg: Vec<Pred>,
    pub psxg: Vec<Pred>,
    pub vaep_score: Vec<Pred>,
    pub vaep_concede: Vec<Pred>,
}

impl Preds {
    pub fn extend(&mut self, o: Preds) {
        self.xg.extend(o.xg);
        self.psxg.extend(o.psxg);
        self.vaep_score.extend(o.vaep_score);
        self.vaep_concede.extend(o.vaep_concede);
    }
    pub fn by_model(&self) -> [(&'static str, &Vec<Pred>); 4] {
        [("xg", &self.xg), ("psxg", &self.psxg), ("vaep_score", &self.vaep_score), ("vaep_concede", &self.vaep_concede)]
    }
}

pub fn predict(models: &Models, m: &Match, game: u32) -> Preds {
    let role = |side: Side, id: Option<u64>| id.and_then(|i| m.team(side).player(i)).map(|p| ScoutRole::from_position(&p.position, p.role));
    let sp = set_piece_shots(m);
    let mut out = Preds::default();
    for (i, e) in m.events.iter().enumerate() {
        let Some(s) = &e.shot else { continue };
        if s.penalty || s.own_goal {
            continue;
        }
        let y = (s.outcome == ShotOutcome::Goal) as u8 as f64;
        let r = role(e.side, e.player);
        let xg = models.xg.predict(&xg_features(e, sp.contains(&i)));
        out.xg.push(Pred { p: xg, y, role: r, game });
        if let (true, Some(u), Some(z)) = (on_target(s.outcome), s.goal_u, s.goal_z) {
            out.psxg.push(Pred { p: models.psxg.predict(&psxg_features(xg, u, z)), y, role: r, game });
        }
    }
    let acts = vaep_actions(m);
    for k in 0..acts.len() {
        let (f, s, c) = vaep_row(m, &acts, k, true);
        let e = &m.events[acts[k]];
        let r = role(e.side, e.player);
        out.vaep_score.push(Pred { p: models.vaep_score.predict(&f), y: s, role: r, game });
        out.vaep_concede.push(Pred { p: models.vaep_concede.predict(&f), y: c, role: r, game });
    }
    out
}

/// Whether a correction fitted per group would have helped on matches it was not fitted on.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Recalibration {
    /// "all", "competition" or "role"
    pub by: String,
    pub log_loss_before: f64,
    pub log_loss_after: f64,
    /// gain divided by its standard error over matches
    pub z: f64,
}

impl Recalibration {
    /// Worth applying: a gain clearly larger than its own noise.
    pub fn helps(&self) -> bool {
        self.z >= 2.0
    }
}

fn logit(p: f64) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    (p / (1.0 - p)).ln()
}

/// Shift on the logit scale that makes the predictions add up to the outcomes, held towards zero by a
/// prior of `PRIOR_EVENTS` events so a handful of goals cannot move a group far.
fn fit_shift(v: &[&Pred]) -> f64 {
    const PRIOR_EVENTS: f64 = 20.0;
    let mut a = 0.0;
    for _ in 0..25 {
        let (mut g, mut h) = (-PRIOR_EVENTS * a, PRIOR_EVENTS);
        for x in v {
            let q = 1.0 / (1.0 + (-(logit(x.p) + a)).exp());
            g += x.y - q;
            h += q * (1.0 - q);
        }
        a += g / h;
    }
    a
}

/// Fits one logit shift per group on half of the matches and scores it on the other half, both ways round.
fn recalibration(by: &str, groups: &[Vec<Pred>]) -> Recalibration {
    let (mut before, mut after, mut n) = (0.0, 0.0, 0usize);
    let mut gain: BTreeMap<u32, f64> = BTreeMap::new();
    for g in groups {
        for fold in 0..2 {
            let a = fit_shift(&g.iter().filter(|x| x.game % 2 != fold).collect::<Vec<_>>());
            for x in g.iter().filter(|x| x.game % 2 == fold) {
                let (l0, l1) = (nll(x.p, x.y), nll(1.0 / (1.0 + (-(logit(x.p) + a)).exp()), x.y));
                before += l0;
                after += l1;
                n += 1;
                *gain.entry(x.game).or_default() += l0 - l1;
            }
        }
    }
    let k = gain.len().max(1) as f64;
    let mean = gain.values().sum::<f64>() / k;
    let se = (gain.values().map(|g| (g - mean).powi(2)).sum::<f64>() / (k - 1.0).max(1.0) / k).sqrt();
    let n = n.max(1) as f64;
    Recalibration { by: by.into(), log_loss_before: before / n, log_loss_after: after / n, z: if se > 0.0 { mean / se } else { 0.0 } }
}

/// The evaluation of one model: everything together, then each competition, then each role.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelEval {
    pub model: String,
    pub overall: Score,
    pub by_competition: Vec<Score>,
    pub by_role: Vec<Score>,
    #[serde(default)]
    pub recalibration: Vec<Recalibration>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Evaluation {
    /// what the matches are and where they came from
    pub data: String,
    pub matches: usize,
    /// version of the scored models
    #[serde(default)]
    pub version: String,
    pub models: Vec<ModelEval>,
}

impl Evaluation {
    pub fn get(&self, model: &str) -> Option<&ModelEval> {
        self.models.iter().find(|m| m.model == model)
    }
}

/// Scores predictions grouped by competition name.
pub fn evaluate(data: &str, matches: usize, sets: &BTreeMap<String, Preds>) -> Evaluation {
    let models = (0..4)
        .map(|k| {
            let all: Vec<Pred> = sets.values().flat_map(|p| p.by_model()[k].1.iter().copied()).collect();
            let roles: Vec<Vec<Pred>> = ScoutRole::ALL.iter().map(|r| all.iter().filter(|x| x.role == Some(*r)).copied().collect()).collect();
            let comps: Vec<Vec<Pred>> = sets.values().map(|p| p.by_model()[k].1.clone()).collect();
            let name = Preds::default().by_model()[k].0;
            ModelEval {
                model: name.into(),
                overall: score("all", &all),
                by_competition: sets.iter().map(|(c, p)| score(c, p.by_model()[k].1)).filter(|s| s.n > 0).collect(),
                by_role: ScoutRole::ALL.iter().zip(&roles).map(|(r, v)| score(r.label(), v)).filter(|s| s.n > 0).collect(),
                recalibration: vec![recalibration("all", std::slice::from_ref(&all)), recalibration("competition", &comps), recalibration("role", &roles)],
            }
        })
        .collect();
    Evaluation { data: data.into(), matches, version: String::new(), models }
}

/// Plain table for the terminal.
pub fn table(e: &Evaluation) -> String {
    let mut s = format!("{} ({} matches)\n", e.data, e.matches);
    for m in &e.models {
        s.push_str(&format!("\n{:<24}{:>9}{:>9}{:>10}{:>8}{:>8}{:>10}{:>10}{:>8}\n", m.model, "n", "observed", "predicted", "ratio", "+/-", "log-loss", "baseline", "ece"));
        for g in std::iter::once(&m.overall).chain(&m.by_competition).chain(&m.by_role) {
            s.push_str(&format!("{:<24}{:>9}{:>9.0}{:>10.1}{:>8.3}{:>8.3}{:>10.4}{:>10.4}{:>8.4}\n", g.group, g.n, g.observed, g.predicted, g.ratio(), g.ratio_se(), g.log_loss, g.log_loss_base, g.ece));
        }
        for r in &m.recalibration {
            s.push_str(&format!("  correction by {:<12} log-loss {:.5} -> {:.5} on matches it was not fitted on, z {:+.1}: {}\n", r.by, r.log_loss_before, r.log_loss_after, r.z, if r.helps() { "helps" } else { "no reliable gain" }));
        }
    }
    s
}

/// One line for the provenance manifest.
pub fn summary(e: &Evaluation, model: &str) -> Option<String> {
    let m = e.get(model).filter(|m| m.overall.n > 0)?;
    let o = &m.overall;
    Some(format!("holdout log-loss {:.4} against {:.4} for a constant rate, observed/predicted {:.2} +/- {:.2} ({} cases, {} matches)", o.log_loss, o.log_loss_base, o.ratio(), o.ratio_se(), o.n, e.matches))
}

/// Evaluates over many matches on all cores. `load` returns the competition name and the match, or None to skip.
pub fn run<F>(models: &Models, data: &str, n: usize, load: F) -> Evaluation
where
    F: Fn(usize) -> Option<(String, Match)> + Sync,
{
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(1);
    let mut parts: Vec<(usize, String, Preds)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut out = vec![];
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= n {
                            return out;
                        }
                        if let Some((c, m)) = load(i) {
                            out.push((i, c, predict(models, &m, i as u32)));
                        }
                    }
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().expect("evaluation worker")).collect()
    });
    parts.sort_by_key(|p| p.0);
    let k = parts.len();
    let mut sets: BTreeMap<String, Preds> = BTreeMap::new();
    for (_, c, p) in parts {
        sets.entry(c).or_default().extend(p);
    }
    Evaluation { version: models.version.clone(), ..evaluate(data, k, &sets) }
}
