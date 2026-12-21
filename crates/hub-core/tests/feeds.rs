//! ESPN fixtures and standings notes, FPL difficulty and availability, and the user-triggered pull.

use matchhub::entities::entities;
use matchhub::feeds::{pull, Feeds};
use matchhub::sources::{espn, fpl};

fn fx(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/feeds/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn js(name: &str) -> serde_json::Value {
    serde_json::from_str(&fx(name)).unwrap()
}
fn day(y: i32, m: u32, d: u32) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn the_tracked_espn_competitions_and_their_urls() {
    let codes: Vec<&str> = espn::LEAGUES.iter().map(|l| l.0).collect();
    assert_eq!(codes, ["eng.1", "esp.1", "ger.1", "ita.1", "fra.1", "uefa.champions"], "Top 5 plus Champions League for the BVB tab");
    assert_eq!(espn::scoreboard_url("eng.1", day(2026, 12, 1)), "https://site.api.espn.com/apis/site/v2/sports/soccer/eng.1/scoreboard?dates=20261201-20261222");
    assert_eq!(espn::standings_url("esp.1"), "https://site.api.espn.com/apis/v2/sports/soccer/esp.1/standings", "standings use apis/v2, the scoreboard apis/site/v2");
    assert_eq!(espn::league_of("uefa.champions"), Some(("champions-league", "Champions League")));
    assert_eq!(espn::league_of("uefa.europa"), None, "dormant competitions are not pulled");
}

#[test]
fn the_scoreboard_gives_upcoming_fixtures_only_with_utc_kickoffs_and_canonical_clubs() {
    let fixtures = espn::parse_scoreboard(&js("espn_scoreboard_eng1.json"), "eng.1");
    // state pre only: the finished (post) game, the one in play and the 1999 fixture are not upcoming fixtures
    let ids: Vec<&str> = fixtures.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["1002", "1001"], "soonest first");
    let f = &fixtures[1];
    assert_eq!((f.home.as_str(), f.away.as_str(), f.kickoff.as_str()), ("Arsenal", "Liverpool", "2026-12-06T16:30Z"));
    assert_eq!((f.home_id.as_str(), f.away_id.as_str()), ("359", "364"), "ESPN ids stay strings and sides come from homeAway, not array order");
    assert_eq!((f.league.as_str(), f.competition.as_str()), ("premier-league", "Premier League"));
    let e = entities();
    assert_eq!(f.home_club, e.club("Arsenal", Some("England")).unwrap().reep_id);
    assert_eq!(f.away_club, e.club("Liverpool", Some("England")).unwrap().reep_id);
    // an empty day is an empty list, not an error
    assert!(espn::parse_scoreboard(&js("espn_empty.json"), "eng.1").is_empty());
    assert!(espn::parse_scoreboard(&js("espn_scoreboard_eng1.json"), "xx.9").is_empty());
}

#[test]
fn standings_keep_only_notes_and_point_adjustments() {
    let notes = espn::parse_standings(&js("espn_standings_eng1.json"), "eng.1");
    let by = |t: &str| notes.iter().find(|n| n.team == t).unwrap();
    assert_eq!(notes.len(), 4, "Manchester United has neither a note nor an adjustment");
    assert_eq!(by("Arsenal").note, "Champions League");
    assert_eq!((by("Arsenal").rank, by("Arsenal").points), (Some(1), Some(34.0)));
    assert_eq!(by("Everton").deduction, Some(2.0), "a deduction is reported as points taken off");
    assert!(by("Everton").note.is_empty());
    assert_eq!(by("Burnley").note, "Relegation");
    assert_eq!(by("Liverpool").club, entities().club("Liverpool", Some("England")).unwrap().reep_id);
}

#[test]
fn fpl_teams_and_players_are_matched_through_opta_codes() {
    let (teams, players) = fpl::parse_bootstrap(&js("fpl_bootstrap.json"));
    let e = entities();
    // team code 3 is Arsenal's Opta id; 'Man Utd' resolves by its code as well
    assert_eq!(teams[&1].1, e.club("Arsenal", Some("England")).unwrap().reep_id);
    assert_eq!(teams[&4].1, e.club("Manchester United", Some("England")).unwrap().reep_id);
    // only players who are not simply available
    let names: Vec<&str> = players.iter().map(|p| p.web_name.as_str()).collect();
    assert_eq!(names, ["Saka", "Saliba", "Newcomer", "M.Salah"], "ordered by team, then name");
    let saka = players.iter().find(|p| p.web_name == "Saka").unwrap();
    assert_eq!((saka.status.as_str(), saka.chance), ("d", Some(75)));
    assert_eq!(saka.whoscored, Some(367185), "FPL code 223340 is Saka's Opta id: the map gives the WhoScored id of the scouting index");
    let salah = players.iter().find(|p| p.web_name == "M.Salah").unwrap();
    assert_eq!((salah.status.as_str(), salah.chance, salah.whoscored), ("i", Some(0), Some(108226)));
    assert_eq!(fpl::status_label("d", Some(75)), "Doubtful 75%");
    assert_eq!(fpl::status_label("s", Some(0)), "Suspended");
    assert_eq!(fpl::status_label("i", None), "Injured");
    // an unknown code leaves the WhoScored id empty
    assert_eq!(players.iter().find(|p| p.web_name == "Newcomer").unwrap().whoscored, None);
}

#[test]
fn fpl_fixtures_carry_difficulty_one_to_five_for_both_sides() {
    let (teams, _) = fpl::parse_bootstrap(&js("fpl_bootstrap.json"));
    let fixtures = fpl::parse_fixtures(&js("fpl_fixtures.json"), &teams);
    // the finished game is dropped; 5 are left, soonest first
    assert_eq!(fixtures.len(), 5);
    assert!(fixtures.windows(2).all(|w| w[0].kickoff <= w[1].kickoff));
    let ars_liv = fixtures.iter().find(|f| f.home == "Arsenal" && f.away == "Liverpool").unwrap();
    assert_eq!((ars_liv.home_fdr, ars_liv.away_fdr, ars_liv.gameweek), (5, 3, Some(15)));
    assert!(fixtures.iter().all(|f| (1..=5).contains(&f.home_fdr) && (1..=5).contains(&f.away_fdr)), "ratings are clamped to 1..=5");
    assert_eq!(fixtures.iter().find(|f| f.home == "Man Utd" && f.away == "Arsenal").unwrap().away_fdr, 5, "9 clamps to 5");
    assert_eq!(fixtures.iter().find(|f| f.home == "Arsenal" && f.away == "Chelsea").unwrap().home_fdr, 1, "0 clamps to 1");
}

/// Serves the fixture files by URL, counting requests.
fn serve(url: &str) -> anyhow::Result<(u16, Vec<u8>)> {
    let body = match url {
        u if u.contains("/eng.1/scoreboard") => fx("espn_scoreboard_eng1.json"),
        u if u.contains("/esp.1/scoreboard") => fx("espn_scoreboard_esp1.json"),
        u if u.contains("/ned.1/scoreboard") => fx("espn_scoreboard_ned1.json"),
        u if u.contains("/uefa.champions/scoreboard") => fx("espn_scoreboard_ucl.json"),
        u if u.contains("/eng.1/standings") => fx("espn_standings_eng1.json"),
        u if u.contains("/ger.1/standings") => return Ok((500, vec![])),
        u if u.contains("/scoreboard") || u.contains("/standings") => fx("espn_empty.json"),
        u if u.contains("bootstrap-static") => fx("fpl_bootstrap.json"),
        u if u.contains("fixtures") => fx("fpl_fixtures.json"),
        _ => return Ok((404, vec![])),
    };
    Ok((200, body.into_bytes()))
}

#[test]
fn a_pull_reads_every_competition_and_the_fpl_once_and_survives_a_failing_feed() {
    let mut asked: Vec<String> = vec![];
    let mut seen = vec![];
    let (feeds, rep) = pull(day(2026, 12, 1), true, &mut |u| {
        asked.push(u.to_string());
        serve(u)
    }, &mut |d, t, w| {
        seen.push((d, t, w.to_string()));
        true
    });
    assert_eq!(asked.len(), 6 * 2 + 2, "a scoreboard and a standings per competition, and the two FPL files; nothing else");
    assert!(asked.iter().all(|u| u.starts_with("https://site.api.espn.com/") || u.starts_with("https://fantasy.premierleague.com/")));
    assert_eq!(seen.last().unwrap().1, 14);
    assert_eq!(rep.fixtures, 4, "two Premier League, one La Liga, one Champions League");
    assert_eq!(rep.notes, 4);
    assert_eq!((rep.fpl_fixtures, rep.fpl_players), (5, 4));
    assert_eq!(rep.failed.len(), 1, "{:?}", rep.failed);
    assert!(rep.failed[0].contains("Bundesliga standings") && rep.failed[0].contains("HTTP 500"));
    assert!(feeds.fixtures.windows(2).all(|w| w[0].kickoff <= w[1].kickoff));
    assert!(feeds.espn_ids.contains_key("359"), "the ESPN team ids matched along the way are remembered");
    assert_eq!(rep.line(), "4 fixtures, 4 standings notes, FPL 5 fixtures and 4 availability notes · 1 feeds failed (Bundesliga standings: HTTP 500)");
    // no FPL when the pull is not for the Premier League
    let (feeds, rep) = pull(day(2026, 12, 1), false, &mut |u| serve(u), &mut |_, _, _| true);
    assert!(feeds.fpl.is_none() && rep.fpl_fixtures == 0);
    // cancel
    let (_, rep) = pull(day(2026, 12, 1), true, &mut |u| serve(u), &mut |d, _, _| d < 3);
    assert!(rep.cancelled);
}

#[test]
fn feeds_answer_questions_about_clubs_difficulty_and_availability() {
    let (feeds, _) = pull(day(2026, 12, 1), true, &mut |u| serve(u), &mut |_, _, _| true);
    let e = entities();
    let (ars, liv) = (e.club("Arsenal", Some("England")).unwrap().reep_id.clone(), e.club("Liverpool", Some("England")).unwrap().reep_id.clone());
    let next = feeds.fixtures_of(&ars, 3);
    assert_eq!(next.len(), 2, "the league match and the Champions League tie");
    assert_eq!(next[0].away, "Liverpool");
    assert_eq!(feeds.next(2).len(), 2);
    // FDR from the club's own side
    assert_eq!(feeds.fdr(&ars, &liv), Some(5));
    assert_eq!(feeds.fdr(&liv, &ars), Some(3));
    let list = feeds.fpl_fixtures_of(&ars, 5);
    assert_eq!(list.len(), 3);
    assert!(list[0].2 && list[0].1 == 5, "home, difficulty 5");
    // availability by WhoScored id, then by name within the club
    let saka = feeds.availability(367185, "Bukayo Saka", &ars).unwrap();
    assert_eq!(saka.status, "d");
    assert_eq!(feeds.availability(0, "Newcomer", &e.club("Chelsea", Some("England")).unwrap().reep_id).unwrap().chance, Some(25));
    assert!(feeds.availability(1, "Nobody", &ars).is_none());
}

#[test]
fn feeds_round_trip_through_the_store() {
    let dir = std::env::temp_dir().join(format!("datahub_feeds_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = matchhub::catalog::CatalogStore::new(&dir);
    assert!(store.load_feeds().is_none());
    let (feeds, _) = pull(day(2026, 12, 1), true, &mut |u| serve(u), &mut |_, _, _| true);
    store.save_feeds(&feeds).unwrap();
    let back: Feeds = store.load_feeds().unwrap();
    assert_eq!(back.fixtures, feeds.fixtures);
    assert_eq!(back.fpl, feeds.fpl);
}
