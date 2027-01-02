//! The model layer's checks: holdout scoring, small-sample shrinkage, the VAEP split and row upgrades.

use matchhub::catalog::*;
use matchhub::derive::metrics::ACTION_FAMILIES;
use matchhub::ingest;
use matchhub::ml::eval::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
    }
}

/// Outcomes drawn from `truth(p)` for predictions p.
fn preds(n: usize, truth: impl Fn(f64) -> f64) -> Preds {
    let mut r = Rng(42);
    let xg = (0..n)
        .map(|i| {
            let p = 0.02 + 0.4 * r.next();
            Pred { p, y: (r.next() < truth(p)) as u8 as f64, role: Some(ScoutRole::FW), game: (i / 25) as u32 }
        })
        .collect();
    Preds { xg, ..Default::default() }
}

fn evaluate_one(p: Preds) -> ModelEval {
    evaluate("test", 1, &BTreeMap::from([("League".to_string(), p)])).get("xg").unwrap().clone()
}

#[test]
fn a_calibrated_model_scores_near_one_and_needs_no_correction() {
    let e = evaluate_one(preds(8000, |p| p));
    assert!((e.overall.ratio() - 1.0).abs() < 3.0 * e.overall.ratio_se(), "{:?}", e.overall);
    assert!(e.overall.log_loss < e.overall.log_loss_base);
    assert!(e.recalibration.iter().all(|r| !r.helps()), "{:?}", e.recalibration);
    assert_eq!(e.by_role.len(), 1, "roles without a case are left out");
}

#[test]
fn a_model_that_is_too_low_is_caught_and_the_correction_helps_out_of_sample() {
    let e = evaluate_one(preds(8000, |p| p * 1.6));
    assert!(e.overall.ratio() > 1.4);
    assert!(e.recalibration.iter().all(|r| r.helps() && r.log_loss_after < r.log_loss_before), "{:?}", e.recalibration);
}

#[test]
fn the_bundled_models_carry_a_holdout_from_seasons_they_were_not_trained_on() {
    let m = matchhub::embedded_models();
    let h = m.holdout.as_ref().expect("run `matchhub evaluate --sb-root <dir> --write assets/models.json`");
    assert!(!m.train_seasons.is_empty() && h.matches >= 400);
    for x in &h.models {
        assert!(x.overall.log_loss < x.overall.log_loss_base, "{} is no better than a constant", x.model);
        assert!(summary(h, &x.model).unwrap().starts_with("holdout log-loss"));
    }
    // the five leagues the app covers, plus one tournament
    assert_eq!(h.get("xg").unwrap().by_competition.len(), 6);
}

fn row(id: u64, game: usize, minutes: f64, xg90: f64) -> PlayerMatchRow {
    let mut m = vec![0.0; METRICS.len()];
    m[metric_index("xG").unwrap()] = xg90 * minutes / 90.0;
    PlayerMatchRow { match_id: format!("m{game}"), league: "la-liga".into(), date: format!("2026-09-{:02}", game + 1), player_id: id, name: format!("P{id}"), short: format!("P{id}"), team: "T".into(), position: "FW".into(), role: Some(ScoutRole::FW), minutes, m, avg_x: 0.0, avg_y: 0.0, actions: vec![], x: vec![] }
}

#[test]
fn a_short_hot_streak_does_not_outrank_a_proven_starter() {
    let mut r = Rng(7);
    let mut rows = vec![];
    // thirty regulars, xG per 90 from 0.10 to 0.68, noisy from match to match
    for id in 0..30u64 {
        for g in 0..15 {
            rows.push(row(id, g, 90.0, (0.10 + 0.02 * id as f64) * (0.2 + 1.6 * r.next())));
        }
    }
    // 60 minutes at 0.9 per 90
    rows.push(row(99, 0, 30.0, 0.8));
    rows.push(row(99, 1, 30.0, 1.0));
    let ix = build_index(&rows, "2026-27", "now", 270.0);
    let (star, hot) = (ix.find(29).unwrap(), ix.find(99).unwrap());
    assert!(hot.value("xG") > star.value("xG"), "the plain figure stays as it was measured");
    assert!(hot.percentile_of("xG") < star.percentile_of("xG"));
    let k = metric_index("xG").unwrap();
    assert!(hot.est[k] < hot.m[k] && ix.prior_minutes[&ScoutRole::FW][k] > 0.0);
    // the regular keeps most of their own figure
    assert!((star.est[k] - star.m[k]).abs() < 0.25 * star.m[k]);
    assert!(hot.form.is_empty() && star.form.len() == 15);
    assert!(star.recent(5).is_some() && star.recent(15).is_none());
}

#[test]
fn an_index_from_before_these_fields_still_reads() {
    let mut v = serde_json::to_value(build_index(&[row(1, 0, 90.0, 0.3)], "2026-27", "now", 90.0)).unwrap();
    v.as_object_mut().unwrap().retain(|k, _| k != "prior_minutes" && k != "evaluation");
    v["players"][0].as_object_mut().unwrap().retain(|k, _| !["est", "actions", "form"].contains(&k.as_str()));
    let ix: ScoutIndex = serde_json::from_value(v).unwrap();
    let sc = matchhub::render::scout::scout_scene(&ix.players[0], &ix, matchhub::theme::ACCENT);
    assert!(sc.h > 0.0);
}

fn packet() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scout/sample_packet.json.gz")
}

#[test]
fn action_families_add_up_and_old_row_files_are_rebuilt_from_the_packet() {
    let out = std::env::temp_dir().join(format!("datahub_rows_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let mut m = read_packet(&packet()).unwrap();
    m.id = "ws-1".into();
    let fresh = ingest::ingest_match(m, League::LaLiga, &out, &out.join("cache"), false).unwrap();
    let vaep = metric_index("VAEP").unwrap();
    for r in &fresh.rows {
        assert_eq!(r.actions.len(), ACTION_FAMILIES.len());
        let sum: f64 = r.actions.iter().map(|a| a[1]).sum();
        assert!((sum - r.m[vaep]).abs() < 1e-3, "{}: {sum} vs {}", r.name, r.m[vaep]);
    }
    let goals: f64 = fresh.rows.iter().map(|r| r.actions[0][0]).sum();
    assert_eq!(goals, fresh.rows.iter().map(|r| r.m[metric_index("Goals").unwrap()]).sum::<f64>());

    // an older row file: no split, no revision
    let path = out.join("rows/la-liga/ws-1.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("rev");
    for r in v["rows"].as_array_mut().unwrap() {
        r.as_object_mut().unwrap().remove("actions");
    }
    std::fs::write(&path, v.to_string()).unwrap();
    std::fs::create_dir_all(out.join("raw/la-liga")).unwrap();
    std::fs::write(out.join("raw/la-liga/1.json.gz"), b"never read").unwrap();
    let (_, ix) = ingest::finalize(&out, "2026-27", 30.0).unwrap();
    assert!(ix.players.iter().all(|p| p.actions.is_empty()), "no split is shown until every match has it");
    let opts = ingest::IngestOptions { raw_dir: out.join("raw"), out_dir: out.clone(), cache_dir: out.join("cache"), season: "2026-27".into(), league: None, max_matches: None, online: false, force: false, pool_minutes: 30.0 };
    // Cancel stops a rebuild of many matches after the one at hand, and the next run does the rest
    let raw = |n: u32| out.join(format!("raw/la-liga/{n}.json.gz"));
    for n in 2..=3 {
        std::fs::write(raw(n), b"never read").unwrap();
        std::fs::copy(&path, out.join(format!("rows/la-liga/ws-{n}.json"))).unwrap();
        std::fs::copy(out.join("matches/la-liga/ws-1.json.gz"), out.join(format!("matches/la-liga/ws-{n}.json.gz"))).unwrap();
    }
    let rep = ingest::ingest_while(&opts, &mut |_| false).unwrap();
    assert!(rep.cancelled && rep.rebuilt == 1);
    let rep = ingest::ingest(&opts, &mut |_| {}).unwrap();
    assert!(!rep.cancelled && rep.rebuilt == 2);
    for n in 2..=3 {
        for p in [raw(n), out.join(format!("rows/la-liga/ws-{n}.json")), out.join(format!("matches/la-liga/ws-{n}.json.gz"))] {
            std::fs::remove_file(p).unwrap();
        }
    }
    std::fs::write(&path, v.to_string()).unwrap();

    let rep = ingest::ingest(&opts, &mut |_| {}).unwrap();
    assert_eq!((rep.rebuilt, rep.skipped, rep.processed, rep.failed.len()), (1, 1, 0, 0));
    assert_eq!(ingest::ingest(&opts, &mut |_| {}).unwrap().rebuilt, 0, "once is enough");

    // the season's own matches are a holdout too, and the result travels in the index
    let e = ingest::evaluate(&out, "2026-27", &matchhub::embedded_models()).unwrap();
    assert_eq!(e.matches, 1);
    let (_, ix) = ingest::finalize(&out, "2026-27", 30.0).unwrap();
    assert_eq!(ix.evaluation.as_ref().map(|e| e.matches), Some(1));
    let p = ix.players.iter().find(|p| p.minutes >= 80.0).unwrap();
    let sum: f32 = p.actions.iter().map(|a| a[1]).sum();
    assert!((sum - p.value("VAEP") as f32).abs() < 2e-3);
    let sc = matchhub::render::scout::scout_scene(p, &ix, matchhub::theme::ACCENT);
    assert!(serde_json::to_string(&sc).unwrap().contains("Where the VAEP comes from"));
    let _ = std::fs::remove_dir_all(&out);
}
