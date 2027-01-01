//! SofaScore's shot map as our canonical events: the mirror into WhoScored's frame, the body part and the
//! situation the in-house xG model reads, and the xG the source itself publishes.

use matchhub::model::*;
use matchhub::sources::enrich::merge_cached_shots;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sofascore_shots_1985052.json")
}

/// A cache directory holding the fixture as ws-1985052's shot map. Each call gets its own directory: the
/// tests run in parallel and two payloads can share a length.
fn cache_with(shots_json: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("hub-sofa-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("sofascore")).unwrap();
    std::fs::write(dir.join("sofascore/match_1985052.json"), shots_json).unwrap();
    dir
}

fn empty_match() -> Match {
    let team = |name: &str| Team {
        source_id: name.to_lowercase(),
        name: name.to_string(),
        short_name: name[..3].to_uppercase(),
        manager: None,
        players: vec![],
        formations: vec![],
        score: 0,
        colour_hints: vec![],
        crest_url: None,
    };
    Match {
        id: "ws-1985052".into(),
        source: "whoscored".into(),
        competition: "Ekstraklasa".into(),
        season: "2026-27".into(),
        date: "2026-07-24".into(),
        teams: [team("Radomiak Radom"), team("Wieczysta Krakow")],
        events: vec![],
        periods: vec![],
        fallbacks: vec![],
    }
}

fn merged() -> Match {
    let mut m = empty_match();
    let n = merge_cached_shots(&mut m, &cache_with(&std::fs::read_to_string(fixture()).unwrap())).unwrap();
    assert_eq!(n, 10, "every shot of the map becomes an event");
    matchhub::sources::finalize(&mut m, false);
    m
}

fn shot_at(m: &Match, minute: u32, side: Side) -> ShotInfo {
    m.events.iter().find(|e| e.kind == Kind::Shot && e.minute == minute && e.side == side).expect("shot").shot.clone().unwrap()
}

#[test]
fn coordinates_mirror_both_axes_onto_the_pitch() {
    let m = merged();
    // SofaScore draws from behind the shooter with x = 0 at the goal line, so x and y both mirror.
    // 43' goal: sofa (8.6, 52.1) -> ours (105 * 0.914, 68 * 0.479)
    let goal = m.events.iter().find(|e| e.minute == 43 && e.kind == Kind::Shot).unwrap();
    assert!((goal.x - 95.97).abs() < 0.01, "x {}", goal.x);
    assert!((goal.y - 32.57).abs() < 0.01, "y {}", goal.y);
    // the tap-in from 1.5: inside the six-yard box, not on the far touchline
    let tap = m.events.iter().find(|e| e.minute == 57 && e.side == Side::Away && e.kind == Kind::Shot).unwrap();
    assert!(tap.x > 100.0 && tap.x <= PITCH_L, "x {}", tap.x);
    // no shot sits at the origin any more
    assert!(m.events.iter().all(|e| e.x > 0.0 && e.y > 0.0));
}

#[test]
fn goals_plot_inside_the_goalmouth() {
    let m = merged();
    let goals: Vec<&Event> = m.events.iter().filter(|e| e.kind == Kind::Shot && e.shot.as_ref().unwrap().outcome == ShotOutcome::Goal).collect();
    assert_eq!(goals.len(), 2);
    for g in goals {
        // the mouth spans 34 +/- 3.66 m: a scored shot's y has to be in it
        assert!((g.y - GOAL_Y).abs() <= 3.66, "goal at y {} is outside the mouth", g.y);
        assert!(g.x > 90.0, "goal from x {}", g.x);
    }
}

#[test]
fn body_part_and_situation_come_from_the_source() {
    let m = merged();
    assert_eq!(shot_at(&m, 43, Side::Home).body, Body::Left);
    assert_eq!(shot_at(&m, 57, Side::Away).body, Body::Right);
    assert_eq!(shot_at(&m, 66, Side::Home).body, Body::Head);
    // situations: a corner header and a fast break carry their flags into the model's features
    assert!(shot_at(&m, 66, Side::Home).fast_break);
    assert!(shot_at(&m, 90, Side::Home).fast_break);
    assert!(!shot_at(&m, 43, Side::Home).penalty && !shot_at(&m, 43, Side::Home).direct_free_kick);
}

#[test]
fn goal_mouth_is_centred_and_scaled() {
    let m = merged();
    // sofa 52.9 across the mouth -> +0.06 towards the shooter's left; 5.1 of the height -> 0.05
    let s = shot_at(&m, 90, Side::Home);
    assert!((s.goal_u.unwrap() - 0.018).abs() < 0.01, "u {:?}", s.goal_u);
    assert!((s.goal_z.unwrap() - 0.19).abs() < 0.01, "z {:?}", s.goal_z);
    // a wide shot keeps its side of the mouth: 67.2 across is +0.34 towards the shooter's left
    let wide = shot_at(&m, 22, Side::Away);
    assert!((wide.goal_u.unwrap() - 0.344).abs() < 0.01, "u {:?}", wide.goal_u);
    assert!((wide.goal_z.unwrap() - 0.306).abs() < 0.01, "z {:?}", wide.goal_z);
}

#[test]
fn a_shot_without_the_extra_fields_invents_nothing() {
    let json = r#"{"source":"sofascore","version":2,"event":1,"shots":[{"side":1,"minute":12,"player":"","x":10,"y":50,"xg":0.2,"xgot":0,"outcome":"save"}]}"#;
    let mut m = empty_match();
    assert_eq!(merge_cached_shots(&mut m, &cache_with(json)).unwrap(), 1);
    let s = shot_at(&m, 12, Side::Away);
    assert_eq!(s.body, Body::Other);
    assert!(!s.penalty && !s.direct_free_kick && !s.fast_break && !s.first_time);
    assert!(s.goal_u.is_none() && s.goal_z.is_none(), "no made-up goal mouth");
    assert_eq!(s.outcome, ShotOutcome::Saved);
    assert_eq!(s.xg_ext, Some(0.2));
    assert!(s.xgot_ext.is_none(), "xGOT of 0 is 'not on target', not a value");
}

#[test]
fn a_cache_written_before_the_mirror_is_refused() {
    // version 1 stored x already flipped and y raw, so merging it would put shots on the wrong side
    let json = r#"{"source":"sofascore","event":1,"shots":[{"side":0,"minute":5,"player":"","x":90,"y":50,"xg":0.1,"outcome":"miss"}]}"#;
    let mut m = empty_match();
    let err = merge_cached_shots(&mut m, &cache_with(json)).unwrap_err().to_string();
    assert!(err.contains("stale SofaScore shot cache"), "{err}");
}

#[test]
fn source_xg_is_kept_and_becomes_the_headline() {
    let m = merged();
    let total: f64 = m.events.iter().filter(|e| e.kind == Kind::Shot).map(|e| e.shot.as_ref().unwrap().xg_ext.unwrap()).sum();
    assert!((total - 2.3031).abs() < 1e-3, "total {total}");
    assert!(m.events.iter().filter(|e| e.kind == Kind::Shot).all(|e| e.shot.as_ref().unwrap().xg_from_source()));
    // xGOT of 0 means "not on target" in SofaScore's feed, not a saved shot worth nothing
    assert!(m.events.iter().filter(|e| e.kind == Kind::Shot).all(|e| e.shot.as_ref().unwrap().xgot_ext.is_none() || e.shot.as_ref().unwrap().outcome == ShotOutcome::Saved || e.shot.as_ref().unwrap().outcome == ShotOutcome::Goal));
}

#[test]
fn in_house_model_lands_near_the_source_on_this_match() {
    // the model reads distance, angle, body part, first-time, assist type, set piece, fast break; the source
    // supplies the first three plus situations, so the two totals are independent but comparable
    let mut m = merged();
    let models = matchhub::embedded_models();
    models.apply(&mut m);
    let shots: f64 = m.events.iter().filter(|e| e.kind == Kind::Shot).map(|e| e.shot.as_ref().unwrap().xg).sum();
    let src: f64 = m.events.iter().filter(|e| e.kind == Kind::Shot).map(|e| e.shot.as_ref().unwrap().xg_ext.unwrap()).sum();
    assert!(shots > 0.4 * src && shots < 1.6 * src, "our {shots:.2} vs source {src:.2}");
    assert!(m.events.iter().filter(|e| e.kind == Kind::Shot).all(|e| e.shot.as_ref().unwrap().xg > 0.0));
}

#[test]
fn team_headline_takes_the_source_total_and_keeps_ours() {
    let mut m = merged();
    let values = matchhub::embedded_models().apply(&mut m);
    let a = matchhub::derive::metrics::analyse(&m, values, matchhub::sim::simulate(&m, 200), matchhub::sim::live_curve(&m, 5.0));
    for s in Side::both() {
        let t = a.t(s);
        let src: f64 = t.shots.iter().map(|&q| m.events[q].shot.as_ref().unwrap().xg_ext.unwrap()).sum();
        assert!(t.xg_is_source(), "every shot carries a source value, so the total is theirs");
        assert!((t.xg_headline() - src).abs() < 1e-9, "headline {:.4} vs source {src:.4}", t.xg_headline());
        assert!((t.xg - src).abs() > 1e-6, "our model keeps its own total beside it");
        assert_eq!(t.xg_label(), "SofaScore");
        assert!(t.npxg_headline() <= t.xg_headline() + 1e-9);
    }
}

#[test]
fn a_shot_the_source_left_blank_falls_back_to_ours_and_says_so() {
    // SofaScore ships no xG on a few shots (a goal at 83' in ws-1985349 among them): the total still counts
    // the goal, using our model for that one shot, and the label says which part is ours.
    let json = r#"{"source":"sofascore","version":2,"event":1,"shots":[
        {"side":1,"minute":20,"player":"","x":9,"y":50,"xg":0.4,"xgot":0,"outcome":"save","body":"right-foot","situation":"assisted"},
        {"side":1,"minute":83,"player":"","x":6,"y":48,"xg":null,"xgot":0,"outcome":"goal","body":"left-foot","situation":"assisted"}]}"#;
    let mut m = empty_match();
    assert_eq!(merge_cached_shots(&mut m, &cache_with(json)).unwrap(), 2);
    matchhub::sources::finalize(&mut m, false);
    let values = matchhub::embedded_models().apply(&mut m);
    let a = matchhub::derive::metrics::analyse(&m, values, matchhub::sim::simulate(&m, 100), matchhub::sim::live_curve(&m, 5.0));
    let t = a.t(Side::Away);
    let shown: f64 = m.events.iter().filter(|e| e.kind == Kind::Shot).map(|e| e.shot.as_ref().unwrap().xg_headline()).sum();
    assert!(t.xg_is_source());
    assert!((t.xg_headline() - shown).abs() < 1e-9, "headline {:.4} vs shown {shown:.4}", t.xg_headline());
    assert!(t.xg_headline() > 0.4, "the blank goal is not worth nothing");
    assert_eq!(t.xg_label(), "SofaScore + our model for 1");
}

