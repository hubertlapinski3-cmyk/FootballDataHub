//! Metric reference checks against the football-docs cards (ppda, field_tilt, xt, progressive passes and carries): small
//! hand-built matches whose expected values follow from the definitions, in this app's 105 x 68 frame (40% = 42, 60% = 63,
//! final third = 70).

use matchhub::derive::metrics::{analyse_with, PpdaVariant};
use matchhub::ml::{Models, Values, XT_NX, XT_NY};
use matchhub::model::*;
use matchhub::sim::{LiveCurve, WinSim};

fn ev(id: u64, side: Side, kind: Kind, success: bool, x: f64, y: f64, end: Option<(f64, f64)>) -> Event {
    Event { id, period: 1, minute: (id / 10) as u32, second: 0, t: id as f64 * 5.0, side, player: None, kind, success, x, y, end_x: end.map(|e| e.0), end_y: end.map(|e| e.1), restart: None, pass: None, shot: None, handling: None, inferred: false, related: None, possession: id as u32, sequence: id as u32, related_player: None, card: None, source: "whoscored".into() }
}

fn team(name: &str) -> Team {
    Team { source_id: name.into(), name: name.into(), short_name: name.into(), manager: None, players: vec![], formations: vec![], score: 0, colour_hints: vec![], crest_url: None }
}

fn game(events: Vec<Event>) -> Match {
    Match { id: "ref".into(), source: "test".into(), competition: "test".into(), season: "2026-27".into(), date: "2026-12-01".into(), teams: [team("Home"), team("Away")], events, periods: vec![PeriodInfo { period: 1, start_t: 0.0, end_t: 2700.0 }], fallbacks: vec![] }
}

fn run(m: &Match, v: PpdaVariant) -> matchhub::derive::metrics::Analysis {
    let n = m.events.len();
    analyse_with(m, Values { xt_added: vec![0.0; n], vaep_off: vec![0.0; n], vaep_def: vec![0.0; n] }, WinSim::default(), LiveCurve::default(), v)
}

/// Away passes: 6 completed and 2 failed inside the zone (their x at most 63), 3 outside it. Home defensive actions in the
/// zone (x at least 42): a tackle, an interception, a challenge and a foul; one tackle outside it.
fn pressing_match() -> Match {
    let mut e = vec![];
    let mut id = 1;
    let mut push = |side, kind, ok, x| {
        e.push(ev(id, side, kind, ok, x, 34.0, if kind == Kind::Pass { Some((x + 8.0, 34.0)) } else { None }));
        id += 1;
    };
    for x in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
        push(Side::Away, Kind::Pass, true, x);
    }
    push(Side::Away, Kind::Pass, false, 25.0);
    push(Side::Away, Kind::Pass, false, 62.0);
    for x in [64.0, 80.0, 95.0] {
        push(Side::Away, Kind::Pass, true, x);
    }
    push(Side::Home, Kind::Tackle, true, 50.0);
    push(Side::Home, Kind::Interception, true, 60.0);
    push(Side::Home, Kind::Challenge, false, 45.0);
    push(Side::Home, Kind::Foul, false, 42.0);
    push(Side::Home, Kind::Tackle, true, 41.9);
    // the same defensive actions by Away have no Home passes to count against
    game(e)
}

#[test]
fn ppda_standard_counts_all_opponent_passes_in_the_zone() {
    // 8 passes in the zone (6 completed, 2 failed) over 4 defensive actions
    let a = run(&pressing_match(), PpdaVariant::Standard);
    assert_eq!(a.t(Side::Home).ppda, Some(8.0 / 4.0));
}

#[test]
fn ppda_hudl_counts_completed_opponent_passes_only() {
    let a = run(&pressing_match(), PpdaVariant::Hudl);
    assert_eq!(a.t(Side::Home).ppda, Some(6.0 / 4.0));
    // both are always stored, indexed by variant
    assert_eq!(a.t(Side::Home).ppda_variants, [Some(2.0), Some(1.5)]);
}

#[test]
fn ppda_is_undefined_without_a_defensive_action() {
    let a = run(&pressing_match(), PpdaVariant::Standard);
    assert_eq!(a.t(Side::Away).ppda, None);
}

#[test]
fn field_tilt_is_the_share_of_final_third_passes() {
    let mut e = vec![];
    for i in 0..3 {
        e.push(ev(i + 1, Side::Home, Kind::Pass, true, 72.0 + i as f64, 30.0, Some((90.0, 30.0))));
    }
    e.push(ev(10, Side::Away, Kind::Pass, true, 75.0, 30.0, Some((80.0, 30.0))));
    // passes starting below x of 70 are not final-third passes
    e.push(ev(11, Side::Home, Kind::Pass, true, 69.9, 30.0, Some((80.0, 30.0))));
    e.push(ev(12, Side::Away, Kind::Pass, true, 20.0, 30.0, Some((40.0, 30.0))));
    let a = run(&game(e), PpdaVariant::Standard);
    assert!((a.t(Side::Home).field_tilt - 0.75).abs() < 1e-9);
    assert!((a.t(Side::Away).field_tilt - 0.25).abs() < 1e-9);
}

#[test]
fn progressive_passes_follow_the_distance_to_goal_rule() {
    let p = |id, x, y, ex, ey, ok, restart| {
        let mut e = ev(id, Side::Home, Kind::Pass, ok, x, y, Some((ex, ey)));
        e.restart = restart;
        e
    };
    let events = vec![
        p(1, 40.0, 34.0, 80.0, 34.0, true, None),               // from the opponent half, much closer: progressive
        p(2, 40.0, 34.0, 80.0, 34.0, false, None),              // failed: no
        p(3, 30.0, 34.0, 60.0, 34.0, true, None),               // starts behind x of 35: no
        p(4, 60.0, 34.0, 63.0, 34.0, true, None),               // under 5 m forward: no
        p(5, 40.0, 34.0, 80.0, 34.0, true, Some(Restart::ThrowIn)), // restarts never count
        p(6, 30.0, 34.0, 95.0, 34.0, true, None),               // enters the box from outside: yes whatever the start
    ];
    let a = run(&game(events), PpdaVariant::Standard);
    assert_eq!(a.t(Side::Home).progressive_passes, 2);
}

#[test]
fn carries_never_add_to_the_progressive_pass_total() {
    let events = vec![ev(1, Side::Home, Kind::Carry, true, 50.0, 34.0, Some((70.0, 34.0))), ev(2, Side::Home, Kind::Carry, true, 50.0, 34.0, Some((52.0, 34.0)))];
    let n = events.len();
    let m = game(events);
    let a = analyse_with(&m, Values { xt_added: vec![0.0; n], vaep_off: vec![0.0; n], vaep_def: vec![0.0; n] }, WinSim::default(), LiveCurve::default(), PpdaVariant::Standard);
    // team totals count passes; a carry never adds to the pass total
    assert_eq!(a.t(Side::Home).progressive_passes, 0);
}

/// xT as value iteration of the cited recursion, xT(z) = s(z) g(z) + m(z) sum T(z,z') xT(z'), on a grid of 16 x 12 cells.
/// One cell shoots and scores 1 time in 2; a second cell moves to it every time and never shoots.
#[test]
fn xt_follows_the_markov_recursion() {
    let shot = |id, x, y, goal| {
        let mut e = ev(id, Side::Home, Kind::Shot, true, x, y, None);
        e.shot = Some(ShotInfo { outcome: if goal { ShotOutcome::Goal } else { ShotOutcome::Saved }, body: Body::Right, first_time: false, big_chance: false, penalty: false, own_goal: false, direct_free_kick: false, fast_break: false, goal_u: None, goal_z: None, assist_cross: false, assist_through: false, assist_cutback: false, xg_ext: None, xgot_ext: None, xg: 0.0, psxg: None });
        e
    };
    // cell (14, 6): x 91.9 to 98.4 on 105 / 16 = 6.56 m cells; y 34..39.7 on 68 / 12 = 5.67 m cells
    let events = vec![shot(1, 95.0, 36.0, true), shot(2, 95.0, 36.0, false), ev(3, Side::Home, Kind::Pass, true, 60.0, 36.0, Some((95.0, 36.0)))];
    let models = Models::train(&[game(events)]);
    assert_eq!(models.xt.len(), XT_NX * XT_NY);
    let (shooting, passing) = (models.xt_at(95.0, 36.0), models.xt_at(60.0, 36.0));
    // the shooting cell has one pass-free, two-shot history: s = 1, g = 1/2
    assert!((shooting - 0.5).abs() < 1e-9, "shooting cell {shooting}");
    // the passing cell only moves, always to the shooting cell: xT = 0 + 1 * xT(shooting cell)
    assert!((passing - shooting).abs() < 1e-9, "passing cell {passing}");
    // cells never visited have no value
    assert_eq!(models.xt_at(5.0, 5.0), 0.0);
}

#[test]
fn xt_added_is_the_difference_of_cell_values_for_completed_moves() {
    let mut models = Models::train(&[game(vec![])]);
    models.xt = vec![0.0; XT_NX * XT_NY];
    let cell = |x: f64, y: f64| ((x / 105.0 * XT_NX as f64).floor() as usize) * XT_NY + (y / 68.0 * XT_NY as f64).floor() as usize;
    models.xt[cell(60.0, 36.0)] = 0.01;
    models.xt[cell(95.0, 36.0)] = 0.2;
    assert!((models.xt_at(95.0, 36.0) - models.xt_at(60.0, 36.0) - 0.19).abs() < 1e-12);
}
