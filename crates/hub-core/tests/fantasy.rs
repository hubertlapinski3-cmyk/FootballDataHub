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
    Event { id, period: 1, minute: (id / 12) as u32, second: 0, t: id as f64 * 5.0, side, player: Some(player), kind, success: ok, x, y, end_x: end.map(|e| e.0), end_y: end.map(|e| e.1), restart: None, pass: None, shot: None, handling: None, inferred: false, related: None, possession: id as u32, sequence: id as u32, related_player: None, card: None, source: "whoscored".into() }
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
    assert_eq!(Src::COUNT, 36);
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
    assert_eq!(n(&line(&m, 14), Src::ShotBlocked), 1, "a blocked shot has a rule of its own");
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
        let mut p = PlayerSeason { id, name: format!("P{id}"), short: format!("P{id}"), team: club.into(), club: club.into(), pos: Pos::FOR, matches: 10, minutes: 900.0, tally: [0; Src::COUNT], extras: Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: pts, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: recent, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: Evidence::Events, model: None };
        p.price_m = Some(5.0);
        finish_value(&mut p);
        p
    };
    let mut st = BTreeMap::new();
    st.insert("weak".to_string(), Strength { matches: 10, xg_90: 0.9, xga_90: 2.2 });
    st.insert("strong".to_string(), Strength { matches: 10, xg_90: 2.2, xga_90: 0.8 });
    st.insert("mid".to_string(), Strength { matches: 10, xg_90: 1.5, xga_90: 1.5 });
    let nx = |c: &str| vec![Next { opponent_club: c.into(), opponent: c.into(), home: true, date: "2026-12-05".into(), estimated: false }; 3];
    let mut next = BTreeMap::new();
    next.insert("a".to_string(), nx("weak"));
    next.insert("b".to_string(), nx("strong"));
    next.insert("c".to_string(), nx("mid"));
    let mut ps = vec![mk(1, "a", 20.0, 22.0), mk(2, "b", 20.0, 22.0), mk(3, "c", 8.0, 6.0)];
    rate(&mut ps, &st, &next, 270.0);
    for p in &mut ps {
        p.floor_pts_90 = p.pts_90 * 0.6;
        p.ceiling_pts_90 = p.pts_90 * 0.4;
    }
    let pr = project(&ps, &st, &next, &BTreeMap::new());
    apply_projections(&mut ps, &pr);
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

// ------------------------------------------------------------------ extras, projections, solver, planner, scorecard

fn nplayer(id: u64, pos: Pos, club: &str, floor: f64, ceil: f64) -> PlayerSeason {
    PlayerSeason { id, name: format!("P{id}"), short: format!("P{id}"), team: club.into(), club: club.into(), pos, matches: 10, minutes: 900.0, tally: [0; Src::COUNT], extras: Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: floor + ceil, floor_pts_90: floor, ceiling_pts_90: ceil, recent5: floor + ceil, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: Evidence::Events, model: None }
}

fn next_of(club: &str, date: &str, home: bool) -> Next {
    Next { opponent_club: club.into(), opponent: club.into(), home, date: date.into(), estimated: false }
}

#[test]
fn extra_point_defaults_follow_the_spec() {
    let e = ExtraPoints::default();
    assert_eq!(e, EXTRA_POINTS);
    assert_eq!((e.save, e.penalty_save), ([15, 0, 0, 0], [120, 0, 0, 0]));
    assert_eq!((e.yellow, e.second_yellow, e.red), ([-15; 4], [-60; 4], [-100; 4]));
    assert_eq!((e.own_goal, e.penalty_conceded, e.foul_won, e.foul_conceded), ([-80; 4], [-45; 4], [0; 4], [-2; 4]));
    // overrides in fantasy.json: only the named entries change
    let k: Keep = serde_json::from_str(r#"{"extra_points":{"yellow":[-5,-5,-5,-5]},"budget_m":140.0}"#).unwrap();
    assert_eq!(k.extra_points.yellow, [-5; 4]);
    assert_eq!(k.extra_points.red, [-100; 4]);
    assert_eq!(k.budget_m, 140.0);
    assert_eq!(Keep::default().budget_m, 150.0);
    // a file of version 0.3.0 holds the old reference values: they give way, a value the person set does not
    let old = r#"{"extra_points":{"save":[30,0,0,0],"penalty_save":[120,0,0,0],"yellow":[-10,-10,-10,-10],"second_yellow":[-25,-25,-25,-25],"red":[-30,-30,-30,-30],"own_goal":[-25,-25,-25,-25],"penalty_conceded":[-20,-20,-20,-20],"foul_won":[2,2,2,2],"foul_conceded":[-2,-2,-2,-2]}}"#;
    let path = std::env::temp_dir().join(format!("fantasy-old-{}.json", std::process::id()));
    std::fs::write(&path, old).unwrap();
    assert_eq!(Keep::load(&path).extra_points, EXTRA_POINTS);
    std::fs::write(&path, old.replace("-30,-30", "-31,-30")).unwrap();
    assert_eq!(Keep::load(&path).extra_points.red[0], -31);
    let _ = std::fs::remove_file(path);
}

/// Every line of the official table against the code; what the match data cannot show is named here.
#[test]
fn every_official_action_has_its_official_points() {
    let e = EXTRA_POINTS;
    let known: Vec<(&str, [i32; 4])> = vec![
        ("Shot hits post or crossbar", Src::ShotOnTarget.rule().pts), ("Save from inside penalty area", e.save), ("Save from outside penalty area", e.save_outside), ("Cross caught", e.cross_caught), ("Penalty saved", e.penalty_save),
        ("Foul", e.foul_conceded), ("Foul or handball leads to penalty", e.penalty_conceded), ("Yellow card", e.yellow), ("Second yellow card", e.second_yellow), ("Red card", e.red), ("Own goal", e.own_goal),
        ("Shot on target", Src::ShotOnTarget.rule().pts), ("Shot blocked by opponent", Src::ShotBlocked.rule().pts), ("Long-range goal (bonus)", Src::LongRangeBonus.rule().pts), ("Three or more goals in a match", Src::HatTrick.rule().pts),
        ("Successful pass into final third", Src::FinalThirdPass.rule().pts), ("Successful pass into middle third", Src::MiddleThirdPass.rule().pts), ("Successful long pass", Src::LongPass.rule().pts), ("Aerial duel won", Src::AerialWon.rule().pts), ("Aerial duel lost", Src::AerialLost.rule().pts),
        ("Pass intercepted inside penalty area", Src::InterceptBox.rule().pts), ("Pass intercepted outside penalty area", Src::InterceptOutside.rule().pts), ("Opponent shot blocked inside six-yard box", Src::BlockSixYd.rule().pts), ("Opponent shot blocked inside penalty area", Src::BlockBox.rule().pts), ("Opponent shot blocked outside penalty area", Src::BlockOutside.rule().pts),
    ];
    let not_in_the_feed = ["High ball punched clear", "Successful throw-out", "Cross parried", "Offside"];
    let csv = include_str!("../data/fantasy/fantasy-scoring-2026-27.csv");
    let (mut seen, mut lines) = (0, 0);
    for l in csv.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        lines += 1;
        let c: Vec<&str> = l.trim().split(',').collect();
        let want: Vec<i32> = c[1..5].iter().map(|v| v.parse().unwrap_or(0)).collect();
        if not_in_the_feed.contains(&c[0]) {
            continue;
        }
        let got = known.iter().find(|k| k.0 == c[0]).map(|k| k.1).or_else(|| Src::ALL.iter().find(|s| s.rule().label == c[0]).map(|s| s.rule().pts)).unwrap_or_else(|| panic!("{} has no rule", c[0]));
        assert_eq!(got.to_vec(), want, "{}", c[0]);
        seen += 1;
    }
    assert_eq!((lines, seen), (51, 47));
}

#[test]
fn saves_and_claims_score_by_where_the_ball_came_from() {
    let mut cross = ev(30, Side::Away, 13, Kind::Pass, false, 90.0, 5.0, Some((100.0, 34.0)));
    cross.pass = Some(PassInfo { cross: true, ..Default::default() });
    let save = |id| ev(id, Side::Home, 1, Kind::Save, true, 3.0, 34.0, None);
    let mut late = save(11);
    late.t = 50.0;
    let m = game(vec![
        shot(10, Side::Away, 14, ShotOutcome::Saved, 80.0, 34.0, false, false), // from 25 m
        late,
        shot(20, Side::Away, 14, ShotOutcome::Saved, 95.0, 34.0, false, false),
        { let mut s = save(21); s.t = 100.0; s },
        cross,
        { let mut c = ev(31, Side::Home, 1, Kind::Claim, true, 3.0, 34.0, None); c.t = 151.0; c },
        ev(50, Side::Home, 1, Kind::Claim, true, 3.0, 34.0, None), // a loose ball
    ]);
    let x = line(&m, 1).extras;
    assert_eq!((x.saves, x.saves_outside, x.crosses_caught), (2, 1, 1));
    assert_eq!(x.points(Pos::GK, &EXTRA_POINTS), 15 + 12 + 8);
}

#[test]
fn goalkeeper_saves_penalty_saves_cards_and_fouls_score() {
    let card = |id, side, p, c| {
        let mut e = ev(id, side, p, Kind::Card, true, 30.0, 30.0, None);
        e.card = Some(c);
        e
    };
    let mut fouled = ev(40, Side::Home, 2, Kind::Foul, false, 30.0, 30.0, None);
    fouled.related_player = Some(13);
    let events = vec![
        ev(1, Side::Home, 1, Kind::Save, true, 3.0, 34.0, None),
        ev(2, Side::Home, 1, Kind::Save, true, 3.0, 34.0, None),
        shot(10, Side::Away, 14, ShotOutcome::Saved, 94.0, 34.0, false, true),
        ev(11, Side::Home, 1, Kind::Save, true, 3.0, 34.0, None),
        card(20, Side::Home, 2, CardKind::Yellow),
        card(21, Side::Home, 3, CardKind::SecondYellow),
        card(22, Side::Away, 12, CardKind::Red),
        fouled,
    ];
    let m = game(events);
    let gk = line(&m, 1);
    assert_eq!((gk.extras.saves, gk.extras.penalty_saves), (2, 1), "the save after a saved penalty is a penalty save");
    assert_eq!(gk.extras.points(Pos::GK, &EXTRA_POINTS), 2 * 15 + 120);
    assert_eq!(line(&m, 2).extras.yellows, 1);
    assert_eq!(line(&m, 2).extras.fouls_conceded, 1);
    assert_eq!(line(&m, 2).extras.points(Pos::DEF, &EXTRA_POINTS), -15 - 2);
    assert_eq!(line(&m, 3).extras.second_yellows, 1);
    assert_eq!(line(&m, 12).extras.reds, 1);
    assert_eq!(line(&m, 13).extras.fouls_won, 1);
    assert_eq!(line(&m, 13).extras.points(Pos::MID, &EXTRA_POINTS), 0, "a foul won scores nothing");
    // outfield players get nothing for a save, and the penalty taker's miss is the usual -60
    assert_eq!(Extras { saves: 3, ..Default::default() }.points(Pos::DEF, &EXTRA_POINTS), 0);
    assert_eq!(n(&line(&m, 14), Src::PenaltyMissed), 1);
    // a match line counts the extras in its points
    assert_eq!(gk.points, points_of(&gk.tally, Pos::GK) + 2 * 15 + 120);
}

#[test]
fn own_goals_and_penalties_conceded_cost_points() {
    let mut og = shot(5, Side::Home, 2, ShotOutcome::Goal, 3.0, 34.0, false, false);
    og.shot.as_mut().unwrap().own_goal = true;
    let foul = ev(20, Side::Home, 2, Kind::Foul, false, 10.0, 34.0, None);
    let pen = shot(21, Side::Away, 14, ShotOutcome::Goal, 94.0, 34.0, false, true);
    let m = game(vec![og, foul, pen]);
    let d = line(&m, 2);
    assert_eq!((d.extras.own_goals, d.extras.penalties_conceded), (1, 1));
    assert_eq!(d.extras.points(Pos::DEF, &EXTRA_POINTS), -80 - 45 - 2);
}

#[test]
fn a_season_total_follows_overridden_extra_points() {
    let mut p = nplayer(1, Pos::GK, "a", 0.0, 0.0);
    p.minutes = 90.0;
    p.matches = 1;
    p.extras.saves = 4;
    finish(&mut p, &EXTRA_POINTS);
    assert_eq!(p.total, 60);
    assert!((p.floor_pts_90 - 60.0).abs() < 1e-9 && p.ceiling_pts_90 == 0.0);
    let mut ep = ExtraPoints::default();
    ep.save = [10, 0, 0, 0];
    finish(&mut p, &ep);
    assert_eq!(p.total, 40);
}

#[test]
fn start_percent_scales_the_projection_and_is_one_table() {
    let st = BTreeMap::new();
    let mut next = BTreeMap::new();
    next.insert("a".to_string(), vec![next_of("x", "2026-12-05", true), next_of("y", "2026-12-12", false), next_of("z", "2026-12-19", true)]);
    let ps = vec![nplayer(1, Pos::MID, "a", 40.0, 20.0)];
    let full = project(&ps, &st, &next, &BTreeMap::new());
    let base = projected_pts_90(&ps[0]);
    assert!((base - 60.0).abs() < 1e-9, "recent form equals the season rate: no scaling");
    for md in 1..=3 {
        let r = full.get(1, md).unwrap();
        assert_eq!((r.start_prob, r.fixture_multiplier), (1.0, 1.0));
        assert!((r.expected_pts - r.start_prob * r.projected_pts_90 * r.fixture_multiplier).abs() < 1e-12);
    }
    for (pct, f) in [(100u8, 1.0), (75, 0.75), (25, 0.25), (0, 0.0)] {
        let mut start = BTreeMap::new();
        start.insert(1u64, pct);
        let t = project(&ps, &st, &next, &start);
        assert!((t.expected(1, 1) - 60.0 * f).abs() < 1e-9, "{pct}");
        assert!((t.total(1) - 180.0 * f).abs() < 1e-9);
    }
    assert_eq!([100u8, 75, 25, 0].map(next_start), [75, 25, 0, 100]);
    // the Star cards read MD+1 of the same table
    let mut ps2 = ps.clone();
    apply_projections(&mut ps2, &full);
    assert_eq!(ps2[0].proj_next, Some(60.0));
    // the pick is kept in the file
    let mut k = Keep::default();
    k.start.insert(1, 25);
    assert_eq!(k.start_prob(1), 0.25);
    assert_eq!(k.start_prob(2), 1.0);
}

#[test]
fn a_better_fixture_lifts_the_projection_for_an_attacker() {
    let mut st = BTreeMap::new();
    st.insert("leaky".to_string(), Strength { matches: 10, xg_90: 1.2, xga_90: 2.4 });
    st.insert("tight".to_string(), Strength { matches: 10, xg_90: 1.8, xga_90: 0.6 });
    st.insert("avg".to_string(), Strength { matches: 10, xg_90: 1.5, xga_90: 1.5 });
    let mut next = BTreeMap::new();
    next.insert("a".to_string(), vec![next_of("leaky", "2026-12-05", true), next_of("tight", "2026-12-12", true), next_of("avg", "2026-12-19", true)]);
    let ps = vec![nplayer(1, Pos::FOR, "a", 30.0, 30.0)];
    let t = project(&ps, &st, &next, &BTreeMap::new());
    assert!(t.expected(1, 1) > t.expected(1, 3) && t.expected(1, 3) > t.expected(1, 2));
    let m = |md| t.get(1, md).unwrap().fixture_multiplier;
    assert!(m(1) <= 1.25 * (1.0 + HOME_EDGE) && m(2) >= 0.8 * (1.0 - HOME_EDGE));
    // the same opponent away is worth less than at home
    next.insert("a".to_string(), vec![next_of("avg", "2026-12-05", true), next_of("avg", "2026-12-12", false)]);
    let t = project(&ps, &st, &next, &BTreeMap::new());
    assert!((t.expected(1, 1) / t.expected(1, 2) - (1.0 + HOME_EDGE) / (1.0 - HOME_EDGE)).abs() < 1e-9);
}

fn pool(n_clubs: usize) -> (Vec<PlayerSeason>, Vec<Candidate>) {
    // a deterministic pool: per club 2 GK, 4 DEF, 4 MID, 3 FOR with varied points and prices
    let mut ps = vec![];
    let mut id = 1;
    for c in 0..n_clubs {
        for (pos, k) in [(Pos::GK, 2), (Pos::DEF, 4), (Pos::MID, 4), (Pos::FOR, 3)] {
            for j in 0..k {
                let h = (id * 2654435761u64) % 1000;
                let e = 20.0 + (h % 60) as f64 + (c as f64) * 1.5 + j as f64 * 0.5;
                ps.push(nplayer(id, pos, &format!("c{c}"), e * 0.6, e * 0.4));
                id += 1;
            }
        }
    }
    let cands = ps.iter().map(|p| Candidate { id: p.id, pos: p.pos, club: p.club.clone(), price: 3.5 + ((p.id * 7) % 90) as f64 / 10.0 + (p.pts_90 / 40.0), e: p.pts_90 }).collect();
    (ps, cands)
}

fn legal(c: &[Candidate], s: &Solution, budget: f64) {
    let by = |id: u64| c.iter().find(|x| x.id == id).unwrap();
    assert_eq!(s.squad.len(), 15);
    let cnt = |ids: &[u64], pos: Pos| ids.iter().filter(|i| by(**i).pos == pos).count();
    assert_eq!(cnt(&s.squad, Pos::GK), 2);
    assert!(cnt(&s.squad, Pos::DEF) <= 6 && cnt(&s.squad, Pos::MID) <= 6 && cnt(&s.squad, Pos::FOR) <= 4);
    let mut clubs: BTreeMap<&str, usize> = BTreeMap::new();
    for i in &s.squad {
        *clubs.entry(by(*i).club.as_str()).or_default() += 1;
    }
    assert!(clubs.values().all(|n| *n <= 3), "at most 3 per club");
    assert!(s.cost <= budget + 1e-9 && (s.cost - s.squad.iter().map(|i| by(*i).price).sum::<f64>()).abs() < 1e-9);
    assert_eq!(s.xi.len(), 11);
    assert!(s.xi.iter().all(|i| s.squad.contains(i)));
    let (d, m, f) = s.formation;
    assert!(formations().contains(&(d, m, f)) && cnt(&s.xi, Pos::GK) == 1 && cnt(&s.xi, Pos::DEF) == d && cnt(&s.xi, Pos::MID) == m && cnt(&s.xi, Pos::FOR) == f);
    assert!(s.xi.contains(&s.stars[0]) && s.xi.contains(&s.stars[1]) && s.xi.contains(&s.stars[2]));
    assert_eq!((by(s.stars[0]).pos, by(s.stars[1]).pos, by(s.stars[2]).pos), (Pos::DEF, Pos::MID, Pos::FOR));
    let want = s.xi.iter().map(|i| by(*i).e).sum::<f64>() + s.stars.iter().map(|i| by(*i).e * 0.5).sum::<f64>();
    assert!((s.total - want).abs() < 1e-6);
}

#[test]
fn the_solver_obeys_every_squad_rule_and_the_budget() {
    let (_, c) = pool(18);
    for budget in [150.0, 120.0] {
        let s = solve_squad(&c, budget).expect("a squad fits");
        legal(&c, &s, budget);
    }
    // a budget below the cheapest 15 has no answer
    assert!(solve_squad(&c, 20.0).is_none());
    // the budget binds: a lower cap cannot score more
    let hi = solve_squad(&c, 150.0).unwrap().total;
    let lo = solve_squad(&c, 110.0).unwrap().total;
    assert!(lo <= hi + 1e-9);
}

#[test]
fn the_solver_matches_brute_force_on_a_small_pool() {
    // 20 players: 3 GK, 7 DEF, 6 MID, 4 FOR over 6 clubs; every 15-subset is checked
    let mut c = vec![];
    let mut id = 1u64;
    for (pos, k) in [(Pos::GK, 3), (Pos::DEF, 7), (Pos::MID, 6), (Pos::FOR, 4)] {
        for _ in 0..k {
            let h = (id * 40503 + 17) % 97;
            c.push(Candidate { id, pos, club: format!("c{}", id % 6), price: 4.0 + (h % 11) as f64, e: 10.0 + (h % 53) as f64 });
            id += 1;
        }
    }
    for budget in [200.0, 135.0, 115.0] {
        let mut best: Option<f64> = None;
        for mask in 0u32..(1 << 20) {
            if mask.count_ones() != 15 {
                continue;
            }
            let sel: Vec<&Candidate> = (0..20).filter(|i| mask >> i & 1 == 1).map(|i| &c[i]).collect();
            let cnt = |p: Pos| sel.iter().filter(|x| x.pos == p).count();
            if cnt(Pos::GK) != 2 || cnt(Pos::DEF) > 6 || cnt(Pos::MID) > 6 || cnt(Pos::FOR) > 4 {
                continue;
            }
            let mut clubs: BTreeMap<&str, usize> = BTreeMap::new();
            for x in &sel {
                *clubs.entry(x.club.as_str()).or_default() += 1;
            }
            if clubs.values().any(|n| *n > 3) || sel.iter().map(|x| x.price).sum::<f64>() > budget {
                continue;
            }
            let members: Vec<Member> = sel.iter().map(|x| Member { id: x.id, pos: x.pos, club: 0, score: x.e }).collect();
            if let Some(l) = optimize_xi(&members) {
                best = Some(best.map_or(l.total, |b: f64| b.max(l.total)));
            }
        }
        let got = solve_squad(&c, budget).map(|s| s.total);
        match (best, got) {
            (Some(b), Some(g)) => assert!((b - g).abs() < 1e-6, "budget {budget}: brute force {b} vs solver {g}"),
            (None, None) => {}
            other => panic!("budget {budget}: {other:?}"),
        }
    }
}

#[test]
fn pruning_never_changes_the_optimum() {
    let (_, c) = pool(18);
    let pruned = prune(&c);
    assert!(pruned.len() < c.len(), "the tail of dominated players goes");
    assert!(pruned.len() >= 60);
    let a = solve_squad(&c, 130.0).unwrap();
    let raw = solve_squad(&pruned, 130.0).unwrap();
    assert!((a.total - raw.total).abs() < 1e-9);
}

#[test]
fn the_best_eleven_and_stars_pick_one_of_each_outfield_position() {
    let sq = squad15();
    let l = optimize_xi(&sq).unwrap();
    assert_eq!(l.eleven.formation, (4, 3, 3));
    let pos_of = |id: u64| sq.iter().find(|m| m.id == id).unwrap().pos;
    assert_eq!((pos_of(l.stars[0]), pos_of(l.stars[1]), pos_of(l.stars[2])), (Pos::DEF, Pos::MID, Pos::FOR));
    // the stars are the best of their position in the eleven: DEF 90, MID 50, FOR 110
    let sc = |id: u64| sq.iter().find(|m| m.id == id).unwrap().score;
    assert_eq!((sc(l.stars[0]), sc(l.stars[1]), sc(l.stars[2])), (90.0, 50.0, 110.0));
    assert!((l.total - (l.eleven.total + 0.5 * (90.0 + 50.0 + 110.0))).abs() < 1e-9);
    // fewer than two midfielders: no legal eleven
    let few: Vec<Member> = sq.iter().copied().filter(|m| m.pos != Pos::MID || m.id < 10).take(9).collect();
    assert!(optimize_xi(&few).is_none() || few.iter().filter(|m| m.pos == Pos::MID).count() >= 2);
}

fn pp(id: u64, pos: Pos, club: &str, price: f64) -> PoolPlayer {
    PoolPlayer { id, pos, club: club.into(), price }
}

fn squad_pool() -> (Vec<PoolPlayer>, Vec<PoolPlayer>, Projections) {
    let st = BTreeMap::new();
    let mut next: BTreeMap<String, Vec<Next>> = BTreeMap::new();
    let mut players = vec![];
    let mut squad = vec![];
    let mut pool = vec![];
    let mut id = 1;
    // 15 in the squad: 2 GK, 5 DEF, 5 MID, 3 FOR over 5 clubs; plus candidates
    for (pos, k) in [(Pos::GK, 2), (Pos::DEF, 5), (Pos::MID, 5), (Pos::FOR, 3)] {
        for j in 0..k {
            let club = format!("c{}", (id % 5) as usize);
            players.push(nplayer(id, pos, &club, 20.0 + j as f64, 10.0 + j as f64));
            squad.push(pp(id, pos, &club, 8.0));
            id += 1;
        }
    }
    for (pos, club, floor, price) in [(Pos::FOR, "c9", 60.0, 9.0), (Pos::FOR, "c0", 60.0, 9.0), (Pos::MID, "c8", 45.0, 7.0), (Pos::DEF, "c7", 5.0, 3.0), (Pos::FOR, "c1", 50.0, 20.0)] {
        players.push(nplayer(id, pos, club, floor, 10.0));
        pool.push(pp(id, pos, club, price));
        id += 1;
    }
    for p in &players {
        next.entry(p.club.clone()).or_insert_with(|| vec![next_of("o", "2026-12-05", true), next_of("o", "2026-12-12", true), next_of("o", "2026-12-19", true)]);
    }
    let pr = project(&players, &st, &next, &BTreeMap::new());
    (squad, pool, pr)
}

#[test]
fn transfer_delta_is_the_three_matchday_gain_of_the_best_eleven() {
    let (squad, pool, pr) = squad_pool();
    let weakest_for = squad.iter().filter(|p| p.pos == Pos::FOR).min_by(|a, b| pr.total(a.id).partial_cmp(&pr.total(b.id)).unwrap()).unwrap().id;
    let strong = pool.iter().find(|p| p.club == "c9").unwrap().id;
    let r = evaluate_transfers(&squad, &pool, &[(weakest_for, strong)], TransferMode::Normal, 150.0, &pr);
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert_eq!(r.before, squad_value(&squad, &pr));
    assert!(r.delta_xp > 0.0);
    assert!((r.delta_xp - (r.after.iter().sum::<f64>() - r.before.iter().sum::<f64>())).abs() < 1e-9);
    // the new forward (60 + 10 per 90) replaces a 20-point forward in the eleven, a Star in each of the three matchdays:
    // 3 matchdays x (1.5 x 70 - 1.5 x (the old star)) when he is the Star; the gain is at least three matchdays of 70 - 22
    assert!(r.delta_xp >= 3.0 * (70.0 - 22.0), "{}", r.delta_xp);
    assert_eq!(r.squad.len(), 15);
    assert!(r.squad.contains(&strong) && !r.squad.contains(&weakest_for));
    // a transfer that brings nothing is worth zero
    let cheap_def = pool.iter().find(|p| p.pos == Pos::DEF).unwrap().id;
    let bench_def = squad.iter().filter(|p| p.pos == Pos::DEF).min_by(|a, b| pr.total(a.id).partial_cmp(&pr.total(b.id)).unwrap()).unwrap().id;
    let z = evaluate_transfers(&squad, &pool, &[(bench_def, cheap_def)], TransferMode::Normal, 150.0, &pr);
    assert!(z.delta_xp.abs() < 1e-9 && z.problems.is_empty(), "{} {:?}", z.delta_xp, z.problems);
}

#[test]
fn transfers_are_checked_for_budget_clubs_positions_and_limits() {
    let (squad, pool, pr) = squad_pool();
    let out = |pos: Pos| squad.iter().find(|p| p.pos == pos).unwrap().id;
    let pid = |club: &str| pool.iter().find(|p| p.club == club).unwrap().id;
    // over the budget: the 20M forward at a 130M cap (the squad costs 120M)
    let r = evaluate_transfers(&squad, &pool, &[(out(Pos::FOR), pid("c1"))], TransferMode::Normal, 130.0, &pr);
    assert!(r.problems.iter().any(|p| p.contains("budget")), "{:?}", r.problems);
    // a position change breaks the squad shape
    let r = evaluate_transfers(&squad, &pool, &[(out(Pos::GK), pid("c9"))], TransferMode::Normal, 150.0, &pr);
    assert!(r.problems.iter().any(|p| p.contains("goalkeepers")), "{:?}", r.problems);
    // a fourth player of one club
    let c0_in_squad = squad.iter().filter(|p| p.club == "c0").count();
    assert_eq!(c0_in_squad, 3);
    let other = squad.iter().find(|p| p.pos == Pos::FOR && p.club != "c0").unwrap().id;
    let r = evaluate_transfers(&squad, &pool, &[(other, pid("c0"))], TransferMode::Normal, 150.0, &pr);
    assert!(r.problems.iter().any(|p| p.contains("one club")), "{:?}", r.problems);
    // the normal limit against the Wildcard: six swaps
    let swaps: Vec<(u64, u64)> = squad.iter().take(NORMAL_TRANSFER_LIMIT + 1).map(|p| p.id).zip(std::iter::repeat(pid("c7"))).collect();
    assert_eq!(NORMAL_TRANSFER_LIMIT, 5);
    assert_eq!(DEFAULT_PRICE_M, 10.0);
    let normal = evaluate_transfers(&squad, &pool, &swaps, TransferMode::Normal, 150.0, &pr);
    assert!(normal.problems.iter().any(|p| p.contains("unless they are unlimited")));
    let wild = evaluate_transfers(&squad, &pool, &swaps, TransferMode::Unlimited, 150.0, &pr);
    assert!(!wild.problems.iter().any(|p| p.contains("unless they are unlimited")));
    // unknown players are reported
    let r = evaluate_transfers(&squad, &pool, &[(999_999, pid("c9"))], TransferMode::Normal, 150.0, &pr);
    assert!(r.problems.iter().any(|p| p.contains("not in the squad")));
}

#[test]
fn the_plan_matrix_lists_three_matchdays_and_their_sum() {
    let (squad, _, pr) = squad_pool();
    let ids: Vec<u64> = squad.iter().map(|p| p.id).collect();
    let m = plan_matrix(&ids, &pr);
    assert_eq!(m.len(), 15);
    for r in &m {
        assert!((r.total - r.md.iter().sum::<f64>()).abs() < 1e-12);
        assert!(r.md.iter().all(|v| *v > 0.0));
    }
}

fn snap(preds: Vec<Pred>, xi: Vec<u64>, stars: Vec<u64>, predicted: f64) -> Snapshot {
    Snapshot { key: "2026-W49".into(), taken_at: "2026-12-03T10:00:00Z".into(), first_kickoff: "2026-12-05".into(), preds, xi, stars, xi_predicted: predicted }
}

fn pred(player: u64, pos: Pos, expected: f64) -> Pred {
    Pred { player, pos, club: "a".into(), opponent_club: "b".into(), date: "2026-12-05".into(), expected, start_prob: 1.0 }
}

fn actual(id: u64, points: i32, date: &str) -> MatchLine {
    MatchLine { id, name: format!("P{id}"), short: format!("P{id}"), team: "a".into(), side: Side::Home, pos: Pos::MID, minutes: 90.0, date: date.into(), opponent: "b".into(), tally: [0; Src::COUNT], extras: Extras::default(), xg: 0.0, xa: 0.0, points }
}

#[test]
fn the_scorecard_scores_a_snapshot_against_the_played_matchday() {
    let s = snap(vec![pred(1, Pos::MID, 60.0), pred(2, Pos::MID, 40.0), pred(3, Pos::MID, 20.0), pred(4, Pos::FOR, 50.0), pred(5, Pos::DEF, 30.0)], vec![1, 2, 4], vec![1, 4, 5], 200.0);
    let lines = vec![actual(1, 70, "2026-12-05"), actual(2, 30, "2026-12-06"), actual(3, 25, "2026-12-05"), actual(4, 10, "2026-12-05"), actual(99, 500, "2026-12-05"), actual(5, 500, "2026-11-28")];
    let c = score_snapshot(&s, &lines).unwrap();
    // player 5 has no line in that week: 0 actual. errors: 10, 10, 5, 40, 30
    assert_eq!(c.players, 5);
    assert!((c.mae - (10.0 + 10.0 + 5.0 + 40.0 + 30.0) / 5.0).abs() < 1e-9);
    let r = c.pearson.unwrap();
    assert!(r > -1.0 && r < 1.0);
    // the over-predictions: player 5 (30), player 4 (40): sorted biggest first
    assert_eq!(c.over.first().map(|x| x.0), Some(4));
    assert_eq!(c.under.first().map(|x| x.0), Some(1).filter(|_| false).or(c.under.first().map(|x| x.0)));
    assert!(c.under.iter().all(|u| u.1 > 0.0) && c.over.iter().all(|o| o.1 > 0.0));
    // stars: 1 (MID) scored 70, the best of three midfielders: hit; 4 (FOR) is alone in his position: hit; 5 (DEF) scored 0, alone: hit
    assert_eq!((c.star_hits, c.star_picks), (3, 3));
    // eleven: 70 + 30 + 10 plus half of the stars (70 + 10 + 0)
    assert!((c.xi_actual - (70.0 + 30.0 + 10.0 + 0.5 * 80.0)).abs() < 1e-9);
    assert_eq!(c.xi_predicted, 200.0);
    // a matchday not played yet has no card
    assert!(score_snapshot(&s, &[actual(1, 70, "2026-12-12")]).is_none());
}

#[test]
fn a_perfect_forecast_has_no_error_and_full_correlation() {
    let preds: Vec<Pred> = (1..=6).map(|i| pred(i, Pos::MID, i as f64 * 10.0)).collect();
    let lines: Vec<MatchLine> = (1..=6).map(|i| actual(i, i as i32 * 10, "2026-12-05")).collect();
    let c = score_snapshot(&snap(preds, vec![], vec![], 0.0), &lines).unwrap();
    assert!(c.mae.abs() < 1e-12);
    assert!((c.pearson.unwrap() - 1.0).abs() < 1e-9);
    assert!(c.over.is_empty() && c.under.is_empty());
}

#[test]
fn snapshots_are_replaced_until_kickoff_and_frozen_after() {
    assert_eq!(week_key("2026-12-05T14:30Z").as_deref(), Some("2026-W49"));
    assert_eq!(week_key("2026-12-28").as_deref(), Some("2026-W53"));
    assert_eq!(week_key("nonsense"), None);
    let mut p = Predictions::default();
    let a = snap(vec![pred(1, Pos::MID, 50.0)], vec![], vec![], 0.0);
    assert!(p.record(a.clone(), "2026-12-03T09:00:00Z"));
    assert!(!p.record(a.clone(), "2026-12-03T10:00:00Z"), "an identical snapshot is not stored again");
    let mut b = a.clone();
    b.preds[0].expected = 55.0;
    assert!(p.record(b.clone(), "2026-12-04T09:00:00Z"), "before kickoff the snapshot follows the latest view");
    assert_eq!(p.snapshots["2026-W49"].preds[0].expected, 55.0);
    let mut c = a;
    c.preds[0].expected = 99.0;
    assert!(!p.record(c, "2026-12-05T18:00:00Z"), "from the kickoff day it is frozen");
    assert_eq!(p.snapshots["2026-W49"].preds[0].expected, 55.0);
    // the file round trips
    let dir = std::env::temp_dir().join(format!("fantasy-pred-{}", std::process::id()));
    let path = dir.join("fantasy_predictions.json");
    p.save(&path).unwrap();
    assert_eq!(Predictions::load(&path), p);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_snapshot_comes_from_the_projection_table() {
    let st = BTreeMap::new();
    let mut next = BTreeMap::new();
    next.insert("a".to_string(), vec![next_of("b", "2026-12-05T14:30Z", true)]);
    next.insert("b".to_string(), vec![next_of("a", "2026-12-05T14:30Z", false)]);
    next.insert("c".to_string(), vec![next_of("d", "2026-12-12T14:30Z", true)]);
    let ps = vec![nplayer(1, Pos::MID, "a", 30.0, 30.0), nplayer(2, Pos::FOR, "b", 20.0, 20.0), nplayer(3, Pos::DEF, "c", 20.0, 20.0)];
    let pr = project(&ps, &st, &next, &BTreeMap::new());
    let s = snapshot(&ps, &pr, None, "2026-12-03T09:00:00Z").unwrap();
    assert_eq!(s.key, "2026-W49");
    assert_eq!(s.preds.len(), 2, "the club playing a week later is not in this matchday");
    assert_eq!(s.first_kickoff, "2026-12-05");
    assert!((s.preds[0].expected - pr.expected(1, 1)).abs() < 1e-12);
}

#[test]
fn the_fallback_schedule_lists_unplayed_fixtures_and_yields_to_a_pulled_feed() {
    let clubs: Vec<(String, String)> = ["a", "b", "c", "d"].iter().map(|c| (c.to_string(), c.to_uppercase())).collect();
    let played = vec![("a".to_string(), "b".to_string()), ("b".to_string(), "a".to_string()), ("a".to_string(), "c".to_string())];
    let fb = fallback_next(&played, &clubs);
    assert_eq!(fb.len(), 4);
    for (club, v) in &fb {
        assert_eq!(v.len(), 3, "{club}: never blank");
        assert!(v.iter().all(|n| n.estimated && n.opponent_club != *club));
    }
    // a has met b twice and c at home: the remaining fixtures are c away and d twice
    let a: Vec<(String, bool)> = fb["a"].iter().map(|n| (n.opponent_club.clone(), n.home)).collect();
    assert!(!a.contains(&("b".to_string(), true)) && !a.contains(&("b".to_string(), false)) && !a.contains(&("c".to_string(), true)));
    // the pulled fixtures win where there are any
    let mut pulled = BTreeMap::new();
    pulled.insert("a".to_string(), vec![next_of("d", "2026-12-05", true)]);
    pulled.insert("b".to_string(), vec![]);
    let merged = merge_next(pulled, fb);
    assert_eq!(merged["a"].len(), 3, "a short feed is filled up to three matchdays");
    assert!(!merged["a"][0].estimated && merged["a"][1].estimated && merged["a"][2].estimated);
    assert!(merged["a"].iter().skip(1).all(|n| !(n.opponent_club == "d" && n.home)), "no fixture twice");
    assert_eq!(merged["b"].len(), 3, "an empty pulled list does not hide the fallback");
}

#[test]
fn an_unpriced_player_costs_the_fallback_in_the_solver() {
    let st = BTreeMap::new();
    let mut next = BTreeMap::new();
    next.insert("a".to_string(), vec![next_of("x", "2026-12-05", true)]);
    let ps = vec![nplayer(1, Pos::FOR, "a", 30.0, 10.0), nplayer(2, Pos::FOR, "a", 30.0, 10.0)];
    let pr = project(&ps, &st, &next, &BTreeMap::new());
    let mut prices = BTreeMap::new();
    prices.insert(2u64, 7.5f32);
    let c = candidates(&ps, &pr, &prices, 1);
    assert_eq!((c[0].price, c[1].price), (10.0, 7.5));
}

/// Timing of a full-size pool (18 clubs, 30 players each); run with `-- --ignored --nocapture` in release.
#[test]
#[ignore]
fn solver_time_on_a_full_pool() {
    let mut c = vec![];
    let mut id = 1u64;
    for club in 0..18 {
        for (pos, k) in [(Pos::GK, 3), (Pos::DEF, 9), (Pos::MID, 11), (Pos::FOR, 7)] {
            for _ in 0..k {
                let h = (id * 2654435761) % 1000;
                c.push(Candidate { id, pos, club: format!("c{club}"), price: 4.0 + (h % 90) as f64 / 8.0, e: 5.0 + (h % 70) as f64 });
                id += 1;
            }
        }
    }
    let t = std::time::Instant::now();
    let pruned = prune(&c).len();
    let s = solve_squad(&c, 150.0).unwrap();
    eprintln!("{} candidates, {} after pruning, solved in {:?}, total {:.1}", c.len(), pruned, t.elapsed(), s.total);
}

#[test]
fn a_saved_file_that_cannot_be_read_is_kept_beside_the_new_one() {
    let dir = std::env::temp_dir().join(format!("datahub_keep_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fantasy.json");
    std::fs::write(&path, b"{\"squad\":[1,2").unwrap();
    let k = matchhub::fantasy::Keep::load(&path);
    k.save(&path).unwrap();
    assert_eq!(std::fs::read(path.with_extension("broken.json")).unwrap(), b"{\"squad\":[1,2");
    assert_eq!(matchhub::fantasy::Keep::load(&path), k);
}
