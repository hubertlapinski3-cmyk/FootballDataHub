//! WhoScored parser against Opta event-type and qualifier IDs.
//!
//! The fixture `fixtures/opta_edge_cases.json` carries numeric `type.value` only (no display names), so a wrong or
//! changed ID in `sources/opta_ids.rs` changes what is parsed and fails here. IDs follow the Opta F24 tables
//! (football-docs, opta/event-types.md and opta/qualifiers.md).

use matchhub::derive::metrics::{analyse_with, PpdaVariant};
use matchhub::model::*;
use matchhub::sources::opta_ids::*;
use matchhub::sources::whoscored;

fn fixture() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/opta_edge_cases.json")).unwrap()).unwrap()
}

fn parsed() -> Match {
    whoscored::parse(&fixture(), "edge").unwrap()
}

fn analysed(m: &Match, v: PpdaVariant) -> matchhub::derive::metrics::Analysis {
    let mut an = m.clone();
    let values = matchhub::embedded_models().apply(&mut an);
    analyse_with(&an, values, matchhub::sim::simulate(&an, 50), matchhub::sim::live_curve(&an, 5.0), v)
}

#[test]
fn id_tables_match_the_opta_f24_reference() {
    // typeId -> name, from the F24 event type table
    for (id, name) in [(1, "Pass"), (2, "OffsidePass"), (3, "TakeOn"), (4, "Foul"), (7, "Tackle"), (8, "Interception"), (10, "Save"), (12, "Clearance"), (13, "MissedShots"), (14, "ShotOnPost"), (15, "SavedShot"), (16, "Goal"), (44, "Aerial"), (45, "Challenge"), (49, "BallRecovery"), (50, "Dispossessed"), (61, "BallTouch"), (74, "BlockedPass")] {
        assert_eq!(event_name_of(id), Some(name), "typeId {id}");
    }
    // qualifier id -> name, from the F24 qualifier table
    for (id, name) in [(1, "Longball"), (2, "Cross"), (3, "HeadPass"), (4, "Throughball"), (5, "FreekickTaken"), (6, "CornerTaken"), (9, "Penalty"), (15, "Head"), (20, "RightFoot"), (21, "OtherBodyPart"), (26, "DirectFreekick"), (28, "OwnGoal"), (72, "LeftFoot"), (82, "Blocked"), (102, "GoalMouthY"), (103, "GoalMouthZ"), (107, "ThrowIn"), (124, "GoalKick"), (140, "PassEndX"), (141, "PassEndY"), (210, "KeyPass"), (214, "BigChance"), (279, "KickOff"), (328, "FirstTouch")] {
        assert_eq!(qualifier_name_of(id), Some(name), "qualifier {id}");
    }
    assert_eq!(SHOT_TYPES, [13, 14, 15, 16]);
    assert_eq!(DELETED_TYPES, [43, 84]);
    // no two ids share a name
    let mut names: Vec<&str> = EVENT_TYPES.iter().map(|x| x.1).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), EVENT_TYPES.len());
}

#[test]
fn the_fixture_is_numeric_only() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/opta_edge_cases.json")).unwrap();
    assert!(!text.contains("displayName"), "the fixture must carry ids only");
}

#[test]
fn deleted_and_paired_events_are_not_analysed() {
    let m = parsed();
    let raw = fixture();
    let raw = raw["events"].as_array().unwrap();
    // the two deleted events (typeId 43 and 84) never reach the match
    for e in raw.iter().filter(|e| matches!(e["type"]["value"].as_u64(), Some(43) | Some(84))) {
        let id = e["eventId"].as_u64().unwrap();
        assert!(!m.events.iter().any(|x| x.id % 1_000_000 == id), "deleted event {id} was analysed");
    }
    // a foul comes as a pair: only the committed half is kept (the penalty foul and the PPDA foul)
    assert_eq!(m.events.iter().filter(|e| e.kind == Kind::Foul).count(), 2);
}

#[test]
fn a_penalty_awarded_is_a_foul_and_a_penalty_taken_is_a_shot() {
    let m = parsed();
    let shots: Vec<&Event> = m.events.iter().filter(|e| e.kind == Kind::Shot).collect();
    let pens: Vec<&&Event> = shots.iter().filter(|e| e.shot.as_ref().unwrap().penalty).collect();
    assert_eq!(pens.len(), 1, "only the taken penalty is a shot");
    let p = pens[0];
    assert_eq!(p.shot.as_ref().unwrap().outcome, ShotOutcome::Goal);
    assert_eq!(p.restart, Some(Restart::Penalty));
    assert_eq!(p.side, Side::Home);
    // the foul that earned it carries qualifier 9 but is not a shot and has no restart
    let foul = m.events.iter().find(|e| e.kind == Kind::Foul && e.side == Side::Away).unwrap();
    assert!(foul.shot.is_none() && foul.restart.is_none());
}

#[test]
fn an_own_goal_belongs_to_the_scorer_s_team_and_counts_for_the_opponent() {
    let m = parsed();
    let og = m.events.iter().find(|e| e.shot.as_ref().map(|s| s.own_goal).unwrap_or(false)).expect("own goal parsed");
    assert_eq!(og.side, Side::Away, "contestantId is the team that put it in");
    assert!(og.success && og.shot.as_ref().unwrap().outcome == ShotOutcome::Goal);
    assert!(og.x < 20.0, "own-goal coordinates sit at the defending end: {}", og.x);
    let credited: Vec<Side> = m.goals_timeline().iter().map(|(s, _)| *s).collect();
    assert_eq!(credited, vec![Side::Home, Side::Home], "the penalty and the own goal both count for the home side");
    assert_eq!(m.shots(Side::Away).count(), 1, "an own goal is not an away shot (only the big chance miss)");
    let a = analysed(&m, PpdaVariant::Standard);
    assert_eq!(a.t(Side::Home).goals, 1, "own goals are not the scorer's goals");
    assert_eq!(a.t(Side::Home).own_goals_for, 1);
    assert_eq!(a.t(Side::Home).xg > 0.0, true);
}

#[test]
fn blocked_shots_big_chances_and_key_passes() {
    let m = parsed();
    let blocked = m.events.iter().find(|e| e.kind == Kind::Shot && e.shot.as_ref().unwrap().outcome == ShotOutcome::Blocked).expect("type 15 with qualifier 82 is a blocked shot");
    assert_eq!(blocked.side, Side::Home);
    assert_eq!(blocked.shot.as_ref().unwrap().body, Body::Right);
    let miss = m.events.iter().find(|e| e.kind == Kind::Shot && e.shot.as_ref().unwrap().outcome == ShotOutcome::OffTarget).unwrap();
    assert!(miss.shot.as_ref().unwrap().big_chance, "qualifier 214");
    // qualifier 210 marks the key pass, and the blocked shot links back to it
    let kp = m.events.iter().find(|e| e.pass.as_ref().map(|p| p.key_pass).unwrap_or(false)).expect("qualifier 210 is a key pass");
    assert_eq!(kp.side, Side::Home);
    let a = analysed(&m, PpdaVariant::Standard);
    assert_eq!(a.t(Side::Home).key_passes, 1);
    assert_eq!(a.t(Side::Home).blocked, 1);
}

#[test]
fn passes_completed_and_attempted() {
    let m = parsed();
    let a = analysed(&m, PpdaVariant::Standard);
    let h = a.t(Side::Home);
    // home passes: progressive ok, incomplete, box entry ok, key pass ok
    assert_eq!((h.passes_completed, h.passes), (3, 4));
    let away = a.t(Side::Away);
    assert_eq!((away.passes_completed, away.passes), (8, 10), "6 + 2 completed in the zone and the 2 outside it; the 2 incomplete ones fail");
}

#[test]
fn progressive_passes_and_box_entries() {
    let m = parsed();
    let a = analysed(&m, PpdaVariant::Standard);
    let h = a.t(Side::Home);
    assert!(h.progressive_passes >= 1, "a completed pass from x 40 to 65 that cuts the distance to goal is progressive");
    assert_eq!(h.entries.len(), 2, "the box-entry pass (70,50 to 92,50) and the key pass (75,30 to 90,40) both end inside the box from outside");
}

#[test]
fn defensive_actions_and_both_ppda_variants() {
    let m = parsed();
    let std = analysed(&m, PpdaVariant::Standard);
    let hudl = analysed(&m, PpdaVariant::Hudl);
    let h = |a: &matchhub::derive::metrics::Analysis| a.t(Side::Home).clone();
    // 5 home defensive actions in the zone: tackle won, tackle lost, interception, foul, challenge
    // 8 opponent passes in the zone, 6 of them completed
    let (s, d) = (h(&std), h(&hudl));
    assert!((s.ppda_variants[0].unwrap() - 8.0 / 5.0).abs() < 1e-9, "{:?}", s.ppda_variants);
    assert!((s.ppda_variants[1].unwrap() - 6.0 / 5.0).abs() < 1e-9, "{:?}", s.ppda_variants);
    assert_eq!(s.ppda, s.ppda_variants[0]);
    assert_eq!(d.ppda, d.ppda_variants[1]);
    assert_eq!(std.ppda_variant, PpdaVariant::Standard);
    assert_eq!(hudl.ppda_variant, PpdaVariant::Hudl);
    assert!(d.ppda.unwrap() < s.ppda.unwrap(), "completed passes only can never raise PPDA");
    // the away side did no defensive actions in the zone of the home passes: no value, not zero
    assert!(std.t(Side::Away).ppda.is_none() || std.t(Side::Away).ppda.unwrap() > 0.0);
}

#[test]
fn keepers_save_and_outfield_blocks_differ() {
    let m = parsed();
    assert_eq!(m.events.iter().filter(|e| e.kind == Kind::Save).count(), 1, "type 10 by the keeper");
    assert!(m.events.iter().any(|e| e.kind == Kind::Block && e.player == Some(2)), "type 10 by an outfield player is a block");
}

#[test]
fn display_names_still_parse_when_ids_are_missing() {
    // the same pass, named only by its label
    let mut v = fixture();
    let e = serde_json::json!({"eventId": 900, "teamId": 100, "playerId": 2, "minute": 90, "second": 1, "expandedMinute": 90, "period": {"value": 2}, "outcomeType": {"value": 1}, "x": 50.0, "y": 50.0, "endX": 60.0, "endY": 50.0, "type": {"displayName": "Pass"}, "qualifiers": [{"type": {"displayName": "Cross"}}]});
    v["events"].as_array_mut().unwrap().push(e);
    let m = whoscored::parse(&v, "edge").unwrap();
    let last = m.events.iter().find(|e| e.id == 900).unwrap();
    assert_eq!(last.kind, Kind::Pass);
    assert!(last.pass.as_ref().unwrap().cross);
}
