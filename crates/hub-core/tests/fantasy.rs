//! Fantasy scoring: the position-scaled matrix, the match scorer, floor and ceiling, penalties, Star multipliers, squad rules
//! and the automatic top eleven.

use matchhub::fantasy::*;
use matchhub::model::*;
use std::collections::BTreeMap;

fn player(id: u64, role: Role, on: f64, off: Option<f64>) -> Player {
    Player { id, name: format!("Player {id}"), short: format!("P{id}"), shirt: id as u32, position: "".into(), role, starter: on == 0.0, age: None, on_t: on, off_t: off, replaced: None }
}

fn team(name: &str, players: Vec<Player>) -> Team {
    Team { source_id: name.into(), name: name.into(), short_name: name.into(), manager: None, players, formations: vec![], score: 0, colour_hints: vec![], crest_url: None }
}

fn ev(id: u64, side: Side, player: u64, kind: Kind, ok: bool, x: f64, y: f64, end: Option<(f64, f64)>) -> Event {
    Event { id, period: 1, minute: (id / 12) as u32, second: 0, t: id as f64 * 5.0, side, player: Some(player), kind, success: ok, x, y, end_x: end.map(|e| e.0), end_y: end.map(|e| e.1), restart: None, pass: None, shot: None, handling: None, inferred: false, related: None, possession: id as u32, sequence: id as u32, related_player: None }
}

fn shot(id: u64, side: Side, player: u64, outcome: ShotOutcome, x: f64, y: f64, big: bool, penalty: bool) -> Event {
    let mut e = ev(id, side, player, Kind::Shot, true, x, y, None);
    e.shot = Some(ShotInfo { outcome, body: Body::Right, first_time: false, big_chance: big, penalty, own_goal: false, direct_free_kick: false, fast_break: false, goal_u: None, goal_z: None, assist_cross: false, assist_through: false, assist_cutback: false, xg_ext: None, xgot_ext: None, xg: 0.0, psxg: None });
    if penalty {
        e.restart = Some(Restart::Penalty);
    }
    e
}

/// Home: 1 GK, 2 DEF, 3 MID, 4 FOR (ids 1 to 4 and so on), Away has players 11 to 14 in the same roles.
fn game(events: Vec<Event>) -> Match {
    let home = vec![player(1, Role::Goalkeeper, 0.0, None), player(2, Role::Defender, 0.0, None), player(3, Role::Midfielder, 0.0, None), player(4, Role::Forward, 0.0, None)];
    let away = vec![player(11, Role::Goalkeeper, 0.0, None), player(12, Role::Defender, 0.0, None), player(13, Role::Midfielder, 0.0, None), player(14, Role::Forward, 0.0, None)];
    Match { id: "f".into(), source: "test".into(), competition: "Bundesliga".into(), season: "2026-27".into(), date: "2026-08-29".into(), teams: [team("Home", home), team("Away", away)], events, periods: vec![PeriodInfo { period: 1, start_t: 0.0, end_t: 5400.0 }], fallbacks: vec![] }
}

fn line(m: &Match, id: u64) -> MatchLine {
    score_match(m).into_iter().find(|l| l.id == id).unwrap()
}

fn n(l: &MatchLine, s: Src) -> u32 {
    l.tally[s as usize]
}

#[test]
fn the_matrix_has_every_rule_with_its_four_positions() {
    use Src::*;
    let pts = |s: Src| s.rule().pts;
    assert_eq!(Src::COUNT, 35);
    assert_eq!(pts(PlayingTime), [25; 4]);
    assert_eq!(pts(CleanSheet), [80, 40, 20, 10]);
    assert_eq!(pts(GoalConceded), [-15, -8, -5, -2]);
    assert_eq!(pts(BigChanceCreated), [30, 25, 20, 15]);
    assert_eq!(pts(BigChanceMissed), [-8, -10, -12, -14]);
    assert_eq!(pts(InterceptBox), [5, 10, 8, 6]);
    assert_eq!(pts(GoalLineClearance), [0, 22, 18, 15]);
    assert_eq!(pts(Dribble), [5, 6, 6, 7]);
    assert_eq!(pts(AerialWon), [3, 5, 6, 10]);
    assert_eq!(pts(MisplacedPass), [-1, -3, -1, -1], "a misplaced pass costs a defender 3");
    assert_eq!(pts(Goal), [200, 120, 100, 90]);
    assert_eq!(pts(IndirectAssist), [40, 35, 30, 25]);
    assert_eq!(pts(PenaltyScored), [80; 4]);
    assert_eq!(pts(PenaltyMissed), [-60; 4]);
    assert_eq!(pts(HatTrick), [60; 4]);
}

#[test]
fn misplaced_passes_cost_a_defender_three_and_others_one() {
    let passes = |p: u64| (0..4).map(|i| ev(1 + i, if p < 10 { Side::Home } else { Side::Away }, p, Kind::Pass, false, 20.0, 30.0, Some((30.0, 30.0)))).collect::<Vec<_>>();
    let mut e = passes(2);
    e.extend(passes(3).into_iter().map(|mut x| {
        x.id += 10;
        x
    }));
    let m = game(e);
    let (d, mid) = (line(&m, 2), line(&m, 3));
    assert_eq!(n(&d, Src::MisplacedPass), 4);
    // playing time 25, a goalless draw is a clean sheet for both sides (60 minutes or more): DEF 40, MID 20
    assert_eq!(d.points, 25 + 40 - 12);
    assert_eq!(mid.points, 25 + 20 - 4);
}

#[test]
fn a_penalty_replaces_the_open_play_goal_and_a_miss_costs_sixty() {
    let m = game(vec![shot(1, Side::Home, 4, ShotOutcome::Goal, 94.0, 34.0, false, true), shot(30, Side::Home, 3, ShotOutcome::Goal, 94.0, 34.0, false, false), shot(60, Side::Home, 4, ShotOutcome::Saved, 94.0, 34.0, false, true)]);
    let f = line(&m, 4);
    assert_eq!((n(&f, Src::PenaltyScored), n(&f, Src::Goal), n(&f, Src::PenaltyMissed)), (1, 0, 1));
    // 25 time + 2 team goals x 5 + 80 penalty - 60 missed, plus the clean sheet of 10 (60 minutes or more, nothing conceded)
    assert_eq!(f.points, 25 + 10 + 80 - 60 + 10);
    let g = line(&m, 3);
    // open play goal for a midfielder: 100, a shot on target 16, team goals 2 x 5, the 20 clean sheet and 25 time
    assert_eq!((n(&g, Src::Goal), n(&g, Src::PenaltyScored)), (1, 0));
    assert_eq!(g.points, 25 + 10 + 20 + 100 + 16);
}

#[test]
fn a_long_range_goal_earns_the_bonus_and_three_goals_a_hat_trick() {
    let m = game(vec![shot(1, Side::Home, 4, ShotOutcome::Goal, 70.0, 34.0, false, false), shot(20, Side::Home, 4, ShotOutcome::Goal, 95.0, 34.0, false, false), shot(40, Side::Home, 4, ShotOutcome::Goal, 96.0, 30.0, false, false)]);
    let f = line(&m, 4);
    assert_eq!((n(&f, Src::Goal), n(&f, Src::LongRangeBonus), n(&f, Src::HatTrick)), (3, 1, 1));
    assert_eq!(f.points, 25 + 15 + 10 + 3 * 90 + 3 * 14 + 15 + 60);
}

#[test]
fn goals_assists_and_the_chain_behind_them() {
    // 3 (indirect) passes to 2, who passes to 4, who scores; 13 carries just before the indirect pass
    let mut cross = ev(10, Side::Home, 2, Kind::Pass, true, 80.0, 20.0, Some((92.0, 34.0)));
    cross.pass = Some(PassInfo { assist: true, key_pass: true, ..Default::default() });
    let mut e = vec![ev(5, Side::Home, 1, Kind::Carry, true, 40.0, 34.0, Some((50.0, 34.0))), ev(6, Side::Home, 3, Kind::Pass, true, 60.0, 34.0, Some((75.0, 25.0))), cross, shot(11, Side::Home, 4, ShotOutcome::Goal, 95.0, 34.0, true, false)];
    for x in &mut e {
        x.possession = 1;
    }
    let m = game(e);
    assert_eq!(n(&line(&m, 2), Src::DirectAssist), 1);
    assert_eq!(n(&line(&m, 3), Src::IndirectAssist), 1);
    assert_eq!(n(&line(&m, 4), Src::Goal), 1);
    assert_eq!(n(&line(&m, 4), Src::BigChanceMissed), 0, "a goal is never a missed big chance");
    // the assist gives the defender 50 whatever its other credits
    let d = line(&m, 2);
    assert!(d.points >= 25 + 50);
}

#[test]
fn floor_and_ceiling_split_the_points() {
    let mut t: Tally = [0; Src::COUNT];
    t[Src::PlayingTime as usize] = 1;
    t[Src::Recovery as usize] = 5;
    t[Src::Goal as usize] = 1;
    t[Src::ShotOnTarget as usize] = 2;
    t[Src::MisplacedPass as usize] = 4;
    t[Src::BigChanceMissed as usize] = 1;
    let (f, c) = floor_ceiling(&t, Pos::DEF);
    assert_eq!(c, 120 + 2 * 20, "goals and shots are the ceiling");
    assert_eq!(f, 25 + 5 * 6 - 4 * 3 - 10, "time, recoveries and every deduction are the floor");
    assert_eq!(f + c, points_of(&t, Pos::DEF));
    let b = breakdown(&t, Pos::DEF);
    let get = |p: Panel| b.iter().find(|x| x.0 == p).unwrap().1;
    assert_eq!(get(Panel::Deductions), -12 - 10);
    assert_eq!(get(Panel::GoalsAssists), 120);
    assert_eq!(b.iter().map(|x| x.1).sum::<i32>(), points_of(&t, Pos::DEF));
}

#[test]
fn defensive_events_follow_their_zones() {
    let blocked = shot(1, Side::Away, 14, ShotOutcome::Blocked, 90.0, 34.0, false, false);
    let mut block = ev(2, Side::Home, 2, Kind::Block, true, 4.0, 34.0, None);
    block.t = blocked.t + 1.0;
    let intercept_in = ev(30, Side::Home, 2, Kind::Interception, true, 10.0, 30.0, None);
    let intercept_out = ev(31, Side::Home, 2, Kind::Interception, true, 40.0, 30.0, None);
    let m = game(vec![blocked, block, intercept_in, intercept_out]);
    let d = line(&m, 2);
    assert_eq!((n(&d, Src::BlockSixYd), n(&d, Src::InterceptBox), n(&d, Src::InterceptOutside)), (1, 1, 1));
    assert_eq!(n(&line(&m, 14), Src::ShotOffTarget), 1, "a blocked shot counts as off target");
}

#[test]
fn a_clean_sheet_needs_sixty_minutes_and_goals_conceded_count_while_on() {
    let mut m = game(vec![shot(1, Side::Away, 14, ShotOutcome::Goal, 95.0, 34.0, false, false)]);
    // the home midfielder leaves at the 50th minute, the home forward joins at the 80th (after the only goal)
    m.teams[0].players[2].off_t = Some(3000.0);
    m.teams[0].players[3].on_t = 4800.0;
    assert_eq!(n(&line(&m, 3), Src::GoalConceded), 1);
    assert_eq!(n(&line(&m, 4), Src::GoalConceded), 0, "the goal came before the forward was on");
    assert_eq!(n(&line(&m, 1), Src::CleanSheet), 0);
    // the away side kept no clean sheet either way: their goalkeeper conceded nothing and played the match
    assert_eq!(n(&line(&m, 11), Src::CleanSheet), 1);
    assert_eq!(n(&line(&m, 11), Src::TeamGoal), 1);
}

#[test]
fn star_players_score_one_and_a_half_times() {
    let squad = squad15();
    let eleven = auto_eleven(&squad).unwrap();
    let base = eleven.total;
    let best = squad.iter().filter(|m| eleven.ids.contains(&m.id)).max_by(|a, b| a.score.partial_cmp(&b.score).unwrap()).unwrap();
    assert!((with_stars(&eleven, &squad, &[best.id]) - (base + 0.5 * best.score)).abs() < 1e-9);
    // at most three Stars count: five named, three add their half
    let five: Vec<u64> = eleven.ids.iter().copied().take(5).collect();
    let mut halves: Vec<f64> = five.iter().map(|i| squad.iter().find(|m| m.id == *i).unwrap().score * 0.5).collect();
    let expect_first_three: f64 = halves.drain(..3).sum();
    let got = with_stars(&eleven, &squad, &five) - base;
    assert!((got - expect_first_three).abs() < 1e-9, "{got} vs {expect_first_three}");
    // a player outside the eleven adds nothing
    let outside = squad.iter().find(|m| !eleven.ids.contains(&m.id)).unwrap().id;
    assert!((with_stars(&eleven, &squad, &[outside]) - base).abs() < 1e-9);
    assert_eq!(STAR_MULTIPLIER, 1.5);
}

fn squad15() -> Vec<Member> {
    // 2 GK, 5 DEF, 5 MID, 3 FOR: scores chosen so the best eleven is not the same shape as the squad
    let mut v = vec![];
    let mut id = 1;
    for (pos, scores) in [(Pos::GK, vec![60.0, 40.0]), (Pos::DEF, vec![90.0, 85.0, 80.0, 70.0, 20.0]), (Pos::MID, vec![50.0, 45.0, 30.0, 25.0, 20.0]), (Pos::FOR, vec![110.0, 100.0, 95.0])] {
        for s in scores {
            v.push(Member { id, pos, club: id % 6, score: s });
            id += 1;
        }
    }
    v
}

#[test]
fn the_automatic_eleven_is_the_best_legal_formation() {
    let e = auto_eleven(&squad15()).unwrap();
    // 4 defenders (90 85 80 70), 3 midfielders (50 45 30) and 3 forwards beat 5-2-3 only if the fifth defender (20) is worth
    // less than the third midfielder (30): 4-3-3 is the best shape
    assert_eq!(e.formation, (4, 3, 3));
    assert_eq!(e.ids.len(), 11);
    assert!((e.total - (60.0 + 90.0 + 85.0 + 80.0 + 70.0 + 50.0 + 45.0 + 30.0 + 110.0 + 100.0 + 95.0)).abs() < 1e-9);
    assert!(formations().contains(&(5, 2, 3)));
    assert!(formations().iter().all(|f| f.0 + f.1 + f.2 == 10 && (3..=5).contains(&f.0) && (2..=5).contains(&f.1) && (1..=3).contains(&f.2)));
    // with weak midfielders the 5-2-3 shape wins
    let mut sq = squad15();
    for m in sq.iter_mut().filter(|m| m.pos == Pos::MID) {
        m.score = if m.id < 14 { 50.0 } else { 1.0 };
    }
    for m in sq.iter_mut().filter(|m| m.pos == Pos::DEF) {
        m.score = 80.0;
    }
    assert_eq!(auto_eleven(&sq).unwrap().formation.0, 5);
    // without a goalkeeper or without enough players there is no eleven
    assert!(auto_eleven(&sq.iter().copied().filter(|m| m.pos != Pos::GK).collect::<Vec<_>>()).is_none());
}

#[test]
fn squad_rules() {
    let ok: Vec<(Pos, &str)> = vec![(Pos::GK, "a"), (Pos::GK, "b"), (Pos::DEF, "c"), (Pos::DEF, "d"), (Pos::DEF, "e"), (Pos::DEF, "a"), (Pos::DEF, "b"), (Pos::MID, "c"), (Pos::MID, "d"), (Pos::MID, "e"), (Pos::MID, "f"), (Pos::FOR, "f"), (Pos::FOR, "g"), (Pos::FOR, "h"), (Pos::FOR, "i")];
    assert!(squad_problems(&ok, true).is_empty(), "{:?}", squad_problems(&ok, true));
    let mut four = ok.clone();
    four[12].1 = "a";
    four[13].1 = "a";
    assert!(squad_problems(&four, true).iter().any(|p| p.contains("one club")));
    let mut too_many = ok.clone();
    too_many.push((Pos::FOR, "z"));
    let p = squad_problems(&too_many, true);
    assert!(p.iter().any(|x| x.contains("FOR")) && p.iter().any(|x| x.contains("16")));
    assert!(squad_problems(&ok[..10], false).is_empty());
    assert!(!squad_problems(&ok[..10], true).is_empty());
}

#[test]
fn the_buy_score_rewards_points_form_and_fixtures() {
    let mk = |id: u64, club: &str, pts: f64, recent: f64| {
        let mut p = PlayerSeason { id, name: format!("P{id}"), short: format!("P{id}"), team: club.into(), club: club.into(), pos: Pos::FOR, matches: 10, minutes: 900.0, tally: [0; Src::COUNT], total: 0, pts_90: pts, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: recent, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None };
        p.price_m = Some(5.0);
        finish_value(&mut p);
        p
    };
    let mut st = BTreeMap::new();
    st.insert("weak".to_string(), Strength { matches: 10, xg_90: 0.9, xga_90: 2.2 });
    st.insert("strong".to_string(), Strength { matches: 10, xg_90: 2.2, xga_90: 0.8 });
    st.insert("mid".to_string(), Strength { matches: 10, xg_90: 1.5, xga_90: 1.5 });
    let nx = |c: &str| vec![Next { opponent_club: c.into(), opponent: c.into(), home: true }; 3];
    let mut next = BTreeMap::new();
    next.insert("a".to_string(), nx("weak"));
    next.insert("b".to_string(), nx("strong"));
    next.insert("c".to_string(), nx("mid"));
    let mut ps = vec![mk(1, "a", 20.0, 22.0), mk(2, "b", 20.0, 22.0), mk(3, "c", 8.0, 6.0)];
    rate(&mut ps, &st, &next, 270.0);
    assert!(ps[0].buy_score > ps[1].buy_score, "same form, easier fixtures");
    assert!(ps[1].buy_score > ps[2].buy_score, "better form wins over a middling fixture");
    assert!(ps.iter().all(|p| p.buy_score <= 99));
    assert!(ps[0].proj_next.unwrap() > ps[1].proj_next.unwrap());
    // star picks are one player per outfield position with a fixture: only a forward exists here
    let stars = star_picks(&ps, 270.0);
    assert_eq!(stars.len(), 1);
    assert_eq!(stars[0].id, 1);
    assert!((stars[0].star_pts().unwrap() - stars[0].proj_next.unwrap() * 1.5).abs() < 1e-9);
    // value per million
    assert!((ps[0].value_per_m.unwrap() - 4.0).abs() < 1e-9);
    // a player under the minutes floor scores 0
    let mut low = vec![mk(9, "a", 30.0, 30.0)];
    low[0].minutes = 100.0;
    rate(&mut low, &st, &next, 270.0);
    assert_eq!(low[0].buy_score, 0);
}

fn finish_value(p: &mut PlayerSeason) {
    p.value_per_m = p.price_m.filter(|m| *m > 0.0).map(|m| p.pts_90 / m as f64);
}

#[test]
fn keep_round_trips() {
    let dir = std::env::temp_dir().join(format!("fantasy-keep-{}", std::process::id()));
    let path = dir.join("fantasy.json");
    let mut k = Keep::default();
    k.prices.insert(7, 6.5);
    k.shortlist = vec![7, 9];
    k.squad = vec![7];
    k.stars = vec![7];
    k.save(&path).unwrap();
    assert_eq!(Keep::load(&path), k);
    assert_eq!(Keep::load(&dir.join("missing.json")), Keep::default());
    let _ = std::fs::remove_dir_all(dir);
}
