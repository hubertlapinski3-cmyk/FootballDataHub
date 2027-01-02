//! The official price snapshot, the team sheet, the name matching, the forecast and the transfer path.

use matchhub::fantasy::*;
use matchhub::fantasy_model::{self as model, PARTS};
use matchhub::fantasy_official::*;
use std::collections::BTreeMap;

fn sheet() -> PriceSheet {
    PriceSheet::bundled().unwrap()
}
fn row<'a>(s: &'a PriceSheet, name: &str) -> &'a PriceRow {
    s.rows.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("{name}"))
}

/// A player with match data: `k` scales his figures.
fn player(id: u64, name: &str, team: &str, pos: Pos, matches: u32, k: u32) -> PlayerSeason {
    let mut t: Tally = [0; Src::COUNT];
    t[Src::PlayingTime as usize] = matches;
    t[Src::Recovery as usize] = matches * (2 + k);
    t[Src::FinalThirdPass as usize] = matches * (10 + 3 * k);
    t[Src::ShotOnTarget as usize] = matches * k / 2;
    t[Src::MisplacedPass as usize] = matches * 3;
    t[Src::Goal as usize] = k;
    let mut p = PlayerSeason { id, name: name.into(), short: name.into(), team: team.into(), club: club_key(team), pos, matches, minutes: matches as f64 * 90.0, tally: t, extras: Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: 0.0, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: 0.0, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: Evidence::Events, model: None };
    finish(&mut p, &EXTRA_POINTS);
    p.recent5 = p.total as f64 / matches.max(1) as f64;
    p
}

#[test]
fn the_bundled_snapshot_reads_whole() {
    let s = sheet();
    assert_eq!((s.rows.len(), s.rejected.len()), (566, 0));
    let prices: Vec<f32> = s.rows.iter().map(|r| r.price_m).collect();
    assert_eq!(prices.iter().copied().fold(0.0, f32::max), 38.66);
    assert_eq!(prices.iter().copied().fold(99.0, f32::min), 1.0);
    assert_eq!(s.rows.iter().filter(|r| r.owned).count(), 15);
    assert!(row(&s, "Harry Kane").unavailable && row(&s, "Jamal Musiala").unavailable);
    assert_eq!(s.rows.iter().filter(|r| r.unavailable).count(), 25);
    use Appeared::*;
    assert_eq!(row(&s, "Harry Kane").last5, [Started, Out, Out, Out, Out]);
    assert!(s.rows.iter().all(|r| !r.club.is_empty() && r.avg.is_some()));
    for (n, p) in [("Michael Olise", 38.66), ("Ibrahim Maza", 19.15), ("Lukas Petkov", 12.57), ("Harry Kane", 36.02)] {
        assert_eq!(row(&s, n).price_m, p, "{n}");
    }
    assert_eq!(row(&s, "Otávio").overall, -10, "points can be negative");
    assert_eq!(s.label(), "Official Bundesliga Fantasy data, read in the official app on 2 Jan 2027");
}

#[test]
fn another_extraction_drops_in_and_bad_input_is_reported() {
    let s = PriceSheet::parse("fantasy-prices-2027-02-10.csv", "\u{feff}club,name,pos,price_m,avg_pts,overall_pts,unavailable,owned\n\"X, Y\",A B,GK,4.50,,0,yes,\nZ,C D,DEF,free,1,1,,\nZ,,DEF,0,1,1,,\n").unwrap();
    assert!(s.label().contains("from app screenshots on 10 Feb 2027"));
    assert_eq!((s.rows.len(), s.rows[0].club.as_str(), s.rows[0].unavailable), (1, "X, Y", true));
    assert_eq!(s.rejected.len(), 2, "a line without a price is not a price of 0");
    assert!(PriceSheet::parse("prices.csv", "name\n").unwrap_err().contains("date"));
    assert!(PriceSheet::parse("fantasy-prices-2027-02-10.csv", "name,pos\nA,GK\n").unwrap_err().contains("club"));
    // the import folder: a newer file wins, an older one does not, a broken one is named
    let dir = std::env::temp_dir().join(format!("fantasy-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let head = "name,pos,club,price_m,overall_pts,avg_pts,owned,unavailable\n";
    for (n, t) in [("fantasy-prices-2026-01-02.csv", format!("{head}Old,GK,Z,1,1,1,,\n")), ("fantasy-prices-2027-03-01.csv", format!("{head}New,GK,Z,1,1,1,,\n")), ("fantasy-prices-2027-04-01.csv", "nothing".into())] {
        std::fs::write(dir.join(n), t).unwrap();
    }
    let (s, t, err) = load(&dir);
    assert_eq!(s.as_ref().unwrap().rows[0].name, "New");
    assert!(err.len() == 1 && err[0].contains("2027-04-01"));
    // a team sheet of another day does not set the deadline
    assert_eq!(s.unwrap().valid_until(t.as_ref()).to_rfc3339(), "2027-03-08T00:00:00+00:00");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn contradicting_points_are_found() {
    let mut s = sheet();
    let odd = |s: &PriceSheet| s.rows.iter().filter(|r| r.appearances(14).is_none()).map(|r| r.name.clone()).collect::<Vec<_>>();
    assert!(odd(&s).is_empty(), "every pair of total and average of the official list fits: {:?}", odd(&s));
    s.rows[0].overall += 150;
    assert_eq!(odd(&s), ["Michael Olise"]);
    assert_eq!(row(&s, "Ibrahim Maza").appearances(14), Some(13));
}

#[test]
fn clubs_and_fixtures_of_the_snapshot_are_known() {
    let s = sheet();
    let clubs: std::collections::BTreeSet<String> = s.rows.iter().filter(|r| !r.club.is_empty()).map(|r| club_key(&r.club)).collect();
    assert_eq!(clubs.len(), 18);
    assert!(clubs.iter().all(|c| !c.starts_with("name:")), "{clubs:?}");
    assert_eq!(clubs.iter().filter_map(|c| code(c)).collect::<std::collections::BTreeSet<_>>().len(), 18);
    let next = scheduled_next("2027-01-02");
    assert_eq!(next.keys().cloned().collect::<std::collections::BTreeSet<_>>(), clubs);
    for (c, v) in &next {
        assert_eq!(v.len(), 3, "{c}");
        assert!(v.windows(2).all(|w| w[0].date < w[1].date));
    }
    let bvb = &next[&club_key("Borussia Dortmund")];
    assert_eq!((bvb[0].opponent.as_str(), bvb[0].home, bvb[1].home), ("1. FSV Mainz 05", true, false));
    assert_eq!(scheduled_next("2027-01-11")[&club_key("Borussia Dortmund")].len(), 2);
    // the spellings of WhoScored lead to the same clubs
    for (a, b) in [("Bayern Munich", "FC Bayern München"), ("Hamburg", "Hamburger SV"), ("Borussia M.Gladbach", "Borussia Mönchengladbach"), ("FC Koln", "1. FC Köln"), ("Mainz 05", "1. FSV Mainz 05"), ("Paderborn", "SC Paderborn 07"), ("Elversberg", "SV Elversberg"), ("RBL", "RB Leipzig"), ("Leverkusen", "Bayer 04 Leverkusen"), ("Schalke 04", "FC Schalke 04"), ("Werder Bremen", "SV Werder Bremen"), ("Union Berlin", "1. FC Union Berlin"), ("Hoffenheim", "TSG Hoffenheim"), ("Augsburg", "FC Augsburg"), ("Freiburg", "SC Freiburg"), ("Stuttgart", "VfB Stuttgart"), ("Eintracht Frankfurt", "Eintracht Frankfurt")] {
        assert_eq!(club_key(a), club_key(b), "{a}");
    }
}

#[test]
fn names_match_across_spellings_and_doubt_stays_open() {
    assert_eq!(fold("Großkreutz-Müller"), fold("Grosskreutz Mueller"));
    assert_eq!(fold("Keisuke Gotō"), fold("Keisuke Goto"));
    let r = |name: &str, club: &str| PriceRow { name: name.into(), pos: Pos::MID, club: club.into(), price_m: 5.0, overall: 0, avg: Some(0), owned: false, unavailable: false, last5: vec![], details: None, days: vec![] };
    let rows = vec![r("Berkay Yılmaz", "SC Freiburg"), r("Marktian Ryhan", "SC Freiburg"), r("Otávio", "Eintracht Frankfurt"), r("Jan Schmidt", "1. FC Köln"), r("Max Meier", "FC Augsburg"), r("Nobody Here", "FC Augsburg"), r("Yakhyam Kone", "SC Freiburg"), r("Minjae Kim", "FC Bayern München")];
    let ps = vec![
        player(1, "Berkay Yilmaz", "Freiburg", Pos::DEF, 3, 1),
        player(2, "Martian Ryhan", "Freiburg", Pos::MID, 3, 1),
        player(3, "Otavio Ataide", "Eintracht Frankfurt", Pos::DEF, 3, 1),
        // two namesakes: the club decides
        player(4, "Jan Schmidt", "FC Koln", Pos::MID, 3, 1),
        player(5, "Jan Schmidt", "Mainz 05", Pos::MID, 3, 1),
        // two players fit "Max Meier" equally well: nobody is picked
        player(6, "Max Alexander Meier", "Augsburg", Pos::MID, 3, 1),
        player(7, "Max Bernd Meier", "Augsburg", Pos::MID, 3, 1),
        // the club of the snapshot is misread: the whole name still counts
        player(8, "Yakhyam Kone", "Mainz 05", Pos::DEF, 3, 1),
        // the family name first, and the given name in two parts
        player(9, "Kim Min-Jae", "Bayern Munich", Pos::DEF, 3, 1),
    ];
    let m: BTreeMap<usize, u64> = match_rows(&rows, &ps).into_iter().map(|m| (m.row, m.id)).collect();
    assert_eq!(m, BTreeMap::from([(0, 1), (1, 2), (2, 3), (3, 4), (6, 8), (7, 9)]));
}

#[test]
fn the_official_figures_win_over_the_match_data() {
    let s = sheet();
    let ps = vec![player(11, "Ibrahim Maza", "Leverkusen", Pos::FOR, 13, 3), player(12, "Yannik Engelhardt", "Borussia M.Gladbach", Pos::DEF, 10, 1), player(13, "Not In The List", "Mainz 05", Pos::DEF, 4, 1)];
    let m = merge(ps, &s, TeamSheet::bundled().as_ref(), 14);
    assert_eq!(m.report.matched.len(), 2);
    assert_eq!(m.report.matched.len() + m.report.unmatched_rows.len(), 566, "every row is accounted for");
    assert_eq!(m.report.unmatched_players.iter().filter(|l| l.starts_with("Not In The List")).count(), 1);
    let eng = m.players.iter().find(|p| p.id == 12).unwrap();
    assert_eq!((eng.price_m, eng.pos, eng.club.clone()), (Some(10.68), Pos::MID, club_key("SC Freiburg")));
    assert!(m.players.iter().filter(|p| p.club == club_key("Mainz 05")).all(|p| p.team == "1. FSV Mainz 05"), "one spelling per club");
    assert_eq!(m.report.conflicts.iter().filter(|c| c.starts_with("Yannik Engelhardt")).count(), 2, "the club and the position");
    // for a player of his own the team tab settles the position
    let maza = m.players.iter().find(|p| p.id == 11).unwrap();
    assert_eq!((maza.pos, maza.official.as_ref().unwrap().overall), (Pos::MID, 2835));
    assert!(m.report.text(&s.label()).contains("Not In The List"));
}

/// A snapshot that misses some of the squad: no price of 0, and the official value tells what they cost together.
#[test]
fn squad_players_without_a_price_share_what_the_market_value_leaves() {
    let (mut s, t) = (sheet(), TeamSheet::bundled().unwrap());
    s.rows.retain(|r| !["Tom Rothe", "Louis Lemke", "Tom Wisbereit"].contains(&r.name.as_str()));
    let m = merge(vec![], &s, Some(&t), 14);
    let team = m.team.unwrap();
    let of = |id: &u64| m.players.iter().find(|p| p.id == *id).unwrap();
    assert_eq!(team.unpriced.iter().map(|i| of(i).name.as_str()).collect::<Vec<_>>(), ["Rothe", "Lemke", "Wisbereit"]);
    assert!(team.unpriced.iter().all(|i| of(i).price_m.is_none() && !of(i).club.is_empty()));
    assert!((team.open_m - 10.15).abs() < 0.01 && (team.share_m - 3.383).abs() < 0.01);
}

#[test]
fn no_club_has_more_players_than_a_squad_can_hold() {
    let mut s = sheet();
    let m = merge(vec![], &s, TeamSheet::bundled().as_ref(), 14);
    assert!(m.report.alarm.is_empty() && m.report.no_club.is_empty(), "{:?} {:?}", m.report.alarm, m.report.no_club);
    let scf = club_key("SC Freiburg");
    // a list that gives one club to every row it could not read, as the one of 0.3.0 did
    let mut bad = s.clone();
    bad.rows.iter_mut().step_by(8).for_each(|r| r.club = "SC Freiburg".into());
    let alarm = merge(vec![], &bad, None, 14).report.alarm;
    assert!(alarm.len() == 1 && alarm[0].starts_with("SC Freiburg: "), "{alarm:?}");
    // one more without a club, and with points
    let mut row = s.rows.iter().find(|r| r.name == "Mio Backhaus").unwrap().clone();
    row.name = "Somebody Unread".into();
    row.club.clear();
    s.rows.push(row);
    let m = merge(vec![], &s, TeamSheet::bundled().as_ref(), 14);
    assert!(m.report.text("").contains("Somebody Unread"));
    // unknown clubs never fill the limit of three, whatever the squad looks like
    let p = |n: &str| m.players.iter().find(|p| p.name == n).unwrap();
    let who = p("Somebody Unread");
    assert_eq!((who.club.as_str(), who.team.as_str()), ("", NO_CLUB));
    assert_eq!(transfer_block(who, &["", "", "", &scf, &scf, &scf]), None);
    assert!(transfer_block(p("Vincenzo Grifo"), &[&scf, &scf, &scf]).is_some());
    // and they still get a forecast, without an opponent
    let mut ps = m.players.clone();
    model::fit(&mut ps, &EXTRA_POINTS);
    let pr = project(&ps, &BTreeMap::new(), &scheduled_next("2027-01-02"), &BTreeMap::new());
    let r = pr.get(who.id, 1).unwrap();
    assert!(r.estimated && r.fixture_multiplier == 1.0 && r.expected_pts > 0.0);
}

#[test]
fn the_squad_loads_fifteen_of_fifteen() {
    let (s, t) = (sheet(), TeamSheet::bundled().unwrap());
    let m = merge(vec![], &s, Some(&t), 14);
    let team = m.team.clone().unwrap();
    assert_eq!((team.xi.len(), team.bench.len(), team.squad().len()), (11, 4, 15));
    let of = |id: &u64| m.players.iter().find(|p| p.id == *id).unwrap();
    assert!(team.squad().iter().all(|id| m.players.iter().filter(|p| p.id == *id).count() == 1));
    let mut stars: Vec<&str> = team.stars.iter().map(|i| of(i).name.as_str()).collect();
    stars.sort();
    assert_eq!(stars, ["Fabio Silva", "Ibrahim Maza", "Jordy Makengo"]);
    assert_eq!((t.bank_m, t.market_value_m), (39.18, 144.05));
    assert!(t.discrepancy().unwrap().contains("183.23M"));
    // all fifteen have a price, and the prices add up to the official market value, to a rounding
    assert!(team.unpriced.is_empty() && team.squad().iter().all(|i| of(i).price_m.is_some()));
    for (n, c, p) in [("Tom Rothe", "1. FC Union Berlin", 6.73), ("Louis Lemke", "Hamburger SV", 2.43), ("Tom Wisbereit", "FC Augsburg", 1.0), ("Cole Campbell", "SV Elversberg", 5.97)] {
        let x = m.players.iter().find(|p| p.name == n).unwrap();
        assert_eq!((x.club.clone(), x.price_m), (club_key(c), Some(p)), "{n}");
        assert!(team.squad().contains(&x.id));
    }
    let owned: f64 = s.rows.iter().filter(|r| r.owned).map(|r| r.price_m as f64).sum();
    assert!((owned - 144.06).abs() < 0.005 && (owned - t.market_value_m).abs() < 0.015, "{owned}");
    let pairs: Vec<(Pos, &str)> = team.squad().iter().map(|i| (of(i).pos, of(i).club.as_str())).collect();
    assert_eq!(squad_problems(&pairs, true), Vec::<String>::new());

    // put in once, kept afterwards, and carried over when match data arrives
    let mut k = Keep::default();
    assert!(settle(&mut k, &m, Some(&t)));
    assert_eq!((k.squad.len(), k.budget_m), (15, 183.23));
    let maza = official_id("Ibrahim Maza");
    k.squad.retain(|i| *i != team.xi[0]);
    k.start.insert(maza, 75);
    let m2 = merge(vec![player(77, "Ibrahim Maza", "Leverkusen", Pos::MID, 13, 3), player(78, "Tom Rothe", "Union Berlin", Pos::DEF, 9, 1)], &s, Some(&t), 14);
    assert!(settle(&mut k, &m2, Some(&t)));
    assert_eq!(k.squad.len(), 14, "a later start does not undo what the person changed");
    assert!(k.squad.contains(&77) && k.squad.contains(&78) && k.stars.contains(&77) && k.start[&77] == 75);
    // a squad saved by 0.3.0, when three of them had no price row and stood under their surname, follows to the rows
    let mut old = k.clone();
    for (full, short) in [("Tom Rothe", "Rothe"), ("Louis Lemke", "Lemke"), ("Tom Wisbereit", "Wisbereit")] {
        let id = if full == "Tom Rothe" { 78 } else { official_id(full) };
        old.squad.iter_mut().filter(|i| **i == id).for_each(|i| *i = official_id(short));
    }
    assert!(old.squad != k.squad && settle(&mut old, &m2, Some(&t)));
    assert_eq!(old.squad, k.squad);
}

fn season() -> Vec<PlayerSeason> {
    let s = sheet();
    // match data for four of five players: our scale is off by a known factor
    s.rows.iter().enumerate().filter(|(i, r)| i % 5 != 0 && r.appearances(14).is_some_and(|n| n > 0)).map(|(i, r)| player(1000 + i as u64, &r.name, &r.club, r.pos, r.appearances(14).unwrap(), (r.avg.unwrap() / 60).max(0) as u32)).collect()
}

#[test]
fn the_forecast_is_calibrated_per_position_and_adds_up() {
    let s = sheet();
    let mut ps = merge(season(), &s, None, 14).players;
    let cal = model::fit(&mut ps, &EXTRA_POINTS);
    for pos in Pos::ALL {
        let c = cal[pos.idx()];
        assert!(c.players >= model::MIN_CALIBRATION && c.after <= c.before, "{pos:?} {c:?}");
        // weighted by matches, ours and the official average now agree (form is 1 here)
        let (mut a, mut b) = (0.0, 0.0);
        for p in ps.iter().filter(|p| p.pos == pos && p.evidence == Evidence::Events) {
            let o = p.official.as_ref().unwrap();
            if let Some(n) = o.appearances.filter(|n| *n >= 3) {
                a += o.avg.unwrap() as f64 * n as f64;
                b += p.model.as_ref().unwrap().per_match * n as f64;
            }
        }
        assert!((a / b - 1.0).abs() < 1e-9, "{pos:?} {a} {b}");
    }
    assert_eq!(PARTS.len(), 7);
    for p in &ps {
        match (&p.model, p.evidence) {
            (Some(m), Evidence::Events) => assert!(!m.fallback && (m.parts.iter().sum::<f64>() - m.per_match).abs() < 1e-9),
            (Some(m), _) => assert!(m.fallback, "{} is labelled", p.name),
            (None, e) => assert!(e != Evidence::Events),
        }
    }
    // never played: no forecast rather than a number out of thin air
    let idle = ps.iter().find(|p| p.evidence == Evidence::OfficialOnly && p.official.as_ref().unwrap().overall == 0).unwrap();
    assert!(idle.model.is_none());
}

#[test]
fn a_few_good_minutes_do_not_beat_a_season_and_expected_goals_count_half() {
    let mut ps: Vec<PlayerSeason> = (0..10).map(|i| player(i, &format!("P{i}"), "Mainz 05", Pos::FOR, 12, 2)).collect();
    ps.push(player(50, "One Match Wonder", "Mainz 05", Pos::FOR, 1, 12));
    let mut lucky = player(51, "Lucky", "Mainz 05", Pos::FOR, 12, 6);
    lucky.xg = 2.0;
    let mut sound = lucky.clone();
    sound.id = 52;
    sound.xg = 6.0;
    ps.extend([lucky, sound]);
    model::fit(&mut ps, &EXTRA_POINTS);
    let m = |id: u64| ps.iter().find(|p| p.id == id).unwrap().model.clone().unwrap();
    assert!(m(50).per_match < 0.5 * ps.iter().find(|p| p.id == 50).unwrap().pts_90);
    assert!(m(52).parts[0] > m(51).parts[0] && m(52).parts[2] == m(51).parts[2]);
}

#[test]
fn blocked_players_say_why() {
    let s = sheet();
    let ps = merge(vec![player(5, "Without Price", "Mainz 05", Pos::DEF, 4, 1)], &s, None, 14).players;
    let p = |n: &str| ps.iter().find(|p| p.name == n).unwrap();
    assert!(transfer_block(p("Harry Kane"), &[]).unwrap().contains("unavailable"));
    assert!(transfer_block(p("Without Price"), &[]).unwrap().contains("no official price"));
    let fcb = p("Michael Olise").club.clone();
    assert_eq!(transfer_block(p("Michael Olise"), &[&fcb, &fcb]), None);
    assert!(transfer_block(p("Michael Olise"), &[&fcb, &fcb, &fcb]).unwrap().contains("already 3"));
}

/// A tiny pool: four clubs, a cheap weak squad and a few better players.
#[test]
fn the_path_leads_to_the_optimum_legally_and_its_gains_add_up() {
    let mut c: Vec<Candidate> = vec![];
    for (pos, k) in [(Pos::GK, 3), (Pos::DEF, 7), (Pos::MID, 7), (Pos::FOR, 5)] {
        for j in 0..k {
            let id = c.len() as u64 + 1;
            c.push(Candidate { id, pos, club: format!("c{}", id % 6), price: 4.0 + (id * 7 % 11) as f64, e: 40.0 + (id * 13 % 37) as f64 * 3.0 + j as f64 });
        }
    }
    let pool: Vec<PoolPlayer> = c.iter().map(|x| PoolPlayer { id: x.id, pos: x.pos, club: x.club.clone(), price: x.price }).collect();
    let e = |id: u64| c[id as usize - 1].e;
    // the worst squad there is: solved with the points turned round
    let budget = 130.0;
    let worst = solve_squad(&c.iter().map(|x| Candidate { e: 200.0 - x.e, ..x.clone() }).collect::<Vec<_>>(), budget).unwrap();
    let best = solve_squad(&c, budget).unwrap();
    let of = |ids: &[u64]| ids.iter().map(|i| pool[*i as usize - 1].clone()).collect::<Vec<_>>();
    for s in [&worst, &best] {
        let v = of(&s.squad);
        let pairs: Vec<(Pos, &str)> = v.iter().map(|p| (p.pos, p.club.as_str())).collect();
        assert!(squad_problems(&pairs, true).is_empty() && v.iter().map(|p| p.price).sum::<f64>() <= budget);
    }
    let path = transfer_path(&of(&worst.squad), &of(&best.squad), &e, budget);
    assert!(!path.is_empty());
    let start = optimize_xi(&of(&worst.squad).iter().map(|p| Member { id: p.id, pos: p.pos, club: 0, score: e(p.id) }).collect::<Vec<_>>()).unwrap().total;
    assert!((start + path.iter().map(|m| m.gain).sum::<f64>() - best.total).abs() < 1e-6);
    let mut now = of(&worst.squad);
    for m in &path {
        let k = now.iter().position(|p| p.id == m.out).unwrap();
        now[k] = pool[m.inn as usize - 1].clone();
        let pairs: Vec<(Pos, &str)> = now.iter().map(|p| (p.pos, p.club.as_str())).collect();
        let cost: f64 = now.iter().map(|p| p.price).sum();
        assert!((budget - cost - m.left).abs() < 1e-9);
        assert_eq!(m.legal, cost <= budget + 1e-6 && squad_problems(&pairs, true).is_empty());
    }
    assert!(path.last().unwrap().legal);
}

/// How long the real pool takes, and how many dear names the entity map knows; run with `-- --ignored --nocapture`.
#[test]
#[ignore]
fn real_pool() {
    let (s, t) = (sheet(), TeamSheet::bundled().unwrap());
    let known = |r: &&PriceRow| matchhub::entities::entities().players_named(&r.name).iter().any(|p| !p.whoscored.is_empty());
    let dear: Vec<&PriceRow> = s.rows.iter().filter(|r| r.price_m >= 9.0).collect();
    eprintln!("9M or more: {}, with a WhoScored id in the map: {}; unknown: {:?}", dear.len(), dear.iter().copied().filter(|r| known(r)).count(), dear.iter().copied().filter(|r| !known(r)).map(|r| r.name.as_str()).collect::<Vec<_>>());
    eprintln!("all: {} of {}", s.rows.iter().filter(known).count(), s.rows.len());
    let mut m = merge(vec![], &s, Some(&t), 14);
    model::fit(&mut m.players, &EXTRA_POINTS);
    let team = m.team.unwrap();
    let next = scheduled_next("2027-01-02");
    let pr = project(&m.players, &BTreeMap::new(), &next, &BTreeMap::new());
    let price = |p: &PlayerSeason| p.price_m.map(|v| v as f64).unwrap_or(team.share_m);
    let squad = team.squad();
    let c: Vec<Candidate> = m.players.iter().filter(|p| squad.contains(&p.id) || (transfer_block(p, &[]).is_none() && p.plays(450.0))).map(|p| Candidate { id: p.id, pos: p.pos, club: p.club.clone(), price: price(p), e: pr.expected(p.id, 1) }).collect();
    let now = std::time::Instant::now();
    let sol = solve_squad(&c, t.spend_m()).unwrap();
    eprintln!("{} candidates, {} pruned, {:?}, total {:.0}, cost {:.2}", c.len(), prune(&c).len(), now.elapsed(), sol.total, sol.cost);
    let pool: Vec<PoolPlayer> = c.iter().map(|x| PoolPlayer { id: x.id, pos: x.pos, club: x.club.clone(), price: x.price }).collect();
    let of = |ids: &[u64]| ids.iter().map(|i| pool.iter().find(|p| p.id == *i).unwrap().clone()).collect::<Vec<_>>();
    let now = std::time::Instant::now();
    let path = transfer_path(&of(&squad), &of(&sol.squad), &|id| pr.expected(id, 1), t.spend_m());
    let n = |id: u64| m.players.iter().find(|p| p.id == id).unwrap().name.clone();
    for x in &path {
        eprintln!("{} -> {} {:+.0} {:+.2}M left {:.2} {}", n(x.out), n(x.inn), x.gain, x.cost, x.left, x.legal);
    }
    eprintln!("path {:?}", now.elapsed());
}

#[test]
fn the_pages_of_the_players_fit_the_list() {
    let s = sheet();
    assert!(s.rejected.is_empty(), "{:?}", &s.rejected[..3.min(s.rejected.len())]);
    for r in &s.rows {
        assert!(r.details.is_some(), "{}", r.name);
        assert_eq!(r.days.iter().map(|d| d.points).sum::<i32>(), r.overall, "the matchdays of {} add up to the total", r.name);
        assert!(r.days.windows(2).all(|w| w[0].matchday < w[1].matchday));
    }
    let o = row(&s, "Michael Olise");
    assert_eq!(o.details, Some(Details { owned_pct: 26.0, avg_minutes: 88, starts: 11, last_season: 8700 }));
    assert_eq!(o.days[3], Day { matchday: 4, points: 784, minutes: 97, status: None });
    // a line for somebody who is not on the list is reported, a wrong file refused
    let mut s = s.clone();
    s.add_pages("x.csv", "name,club,matchday,points,minutes,status\nNobody,FC Bayern München,1,5,90,started\n").unwrap();
    assert_eq!(s.rejected.len(), 1);
    assert!(s.add_pages("x.csv", "name,club\na,b\n").is_err());
}

#[test]
fn the_next_opponent_counts_without_any_match_data() {
    let m = merge(vec![], &sheet(), TeamSheet::bundled().as_ref(), 14);
    let mut st = BTreeMap::new();
    fill_strengths(&mut st, &m.players);
    assert_eq!(st.len(), 18);
    let (bayern, union) = (st[&club_key("FC Bayern München")], st[&club_key("1. FC Union Berlin")]);
    assert!(bayern.xg_90 > 1.3 && bayern.xga_90 < 0.8 && union.xg_90 < 0.8);
    let next = |c: &str, home| vec![Next { opponent_club: club_key(c), opponent: c.into(), home, date: "2027-01-09".into(), estimated: false }];
    let any = vec![Next { opponent_club: String::new(), opponent: String::new(), home: true, date: String::new(), estimated: true }];
    for pos in Pos::ALL {
        assert!(ease(pos, &next("1. FC Union Berlin", true), &st) > ease(pos, &next("FC Bayern München", true), &st), "{pos:?}");
        assert_eq!(ease(pos, &any, &st), None, "a guessed opponent has no say");
    }
}

#[test]
fn a_squad_gets_other_figures_each_matchday_and_one_freak_match_makes_no_giant() {
    let team = TeamSheet::bundled();
    let mut m = merge(vec![], &sheet(), team.as_ref(), 14);
    matchhub::fantasy_model::fit(&mut m.players, &EXTRA_POINTS);
    let squad = m.team.as_ref().unwrap().squad();
    let (union, bayern, bvb) = (club_key("1. FC Union Berlin"), club_key("FC Bayern München"), club_key("Borussia Dortmund"));
    // no match on the device, then one in which the outsider shot the favourite to pieces
    for freak in [false, true] {
        let mut st = BTreeMap::new();
        if freak {
            st.insert(union.clone(), Strength { matches: 1, xg_90: 4.5, xga_90: 0.1 });
            st.insert(bayern.clone(), Strength { matches: 1, xg_90: 0.1, xga_90: 4.5 });
        }
        fill_strengths(&mut st, &m.players);
        assert_eq!(st.len(), 18);
        assert!(st.values().all(|s| s.xg_90 > 0.3 && s.xg_90 < 6.0 && s.xga_90 > 0.3));
        assert!(st[&bayern].xg_90 > st[&bvb].xg_90 * 0.8, "{:?} {:?}", st[&bayern], st[&bvb]);
        let pr = project(&m.players, &st, &scheduled_next("2027-01-02"), &BTreeMap::new());
        let sum = |md| squad.iter().map(|i| pr.expected(*i, md)).sum::<f64>().round();
        assert!(sum(1) != sum(2) && sum(2) != sum(3) && sum(1) != sum(3), "{} {} {}", sum(1), sum(2), sum(3));
    }
    // a season of matches outweighs the estimate
    let mut st = BTreeMap::from([(union.clone(), Strength { matches: 14, xg_90: 2.5, xga_90: 0.7 }), (bayern.clone(), Strength { matches: 14, xg_90: 1.0, xga_90: 1.8 })]);
    fill_strengths(&mut st, &m.players);
    assert!(st[&union].xg_90 > st[&bayern].xg_90 && st[&union].matches == 14);
}

#[test]
fn a_matchday_under_way_is_over_for_every_club() {
    for (today, first) in [("2027-01-02", "2027-01-08"), ("2027-01-08", "2027-01-08"), ("2027-01-09", "2027-01-12"), ("2027-01-10", "2027-01-12"), ("2027-01-11", "2027-01-12")] {
        let next = scheduled_next(&fixtures_from(today));
        assert_eq!(next.len(), 18);
        let days: Vec<&str> = next.values().map(|v| &v[0].date[..10]).collect();
        assert_eq!(days.iter().min(), Some(&first), "{today}");
        assert_eq!(next.values().map(|v| v.len()).min(), next.values().map(|v| v.len()).max(), "{today}: one matchday for all");
    }
}

#[test]
fn a_squad_survives_the_loss_of_the_match_data() {
    let (s, t) = (sheet(), TeamSheet::bundled().unwrap());
    let mut keep = Keep::default();
    let m = merge(vec![], &s, Some(&t), 14);
    settle(&mut keep, &m, Some(&t));
    let good = keep.squad.clone();
    // the same players under the ids of match data that is gone now
    let old = |id: u64| id % 1_000_000 + 7;
    for v in [&mut keep.squad, &mut keep.xi, &mut keep.stars] {
        v.iter_mut().for_each(|i| *i = old(*i));
    }
    keep.names = good.iter().map(|i| (old(*i), m.players.iter().find(|p| p.id == *i).unwrap().name.clone())).collect();
    assert!(settle(&mut keep, &m, Some(&t)));
    assert_eq!(keep.squad, good);
    assert!(keep.xi.iter().chain(&keep.stars).all(|i| good.contains(i)));
}

#[test]
fn a_star_counts_half_as_much_again_with_the_half_rounded_up() {
    use matchhub::fantasy::with_star;
    assert_eq!([with_star(89.0, true), with_star(196.0, true), with_star(89.0, false), with_star(0.0, true)], [134, 294, 89, 0]);
}
