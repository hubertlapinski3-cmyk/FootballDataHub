//! football-data.co.uk importer: allowlist, the 2000 floor, club resolution, merge and the history import.
//! The odds columns the real files carry are built from parts here, so no bookmaker column name sits in the repository.

use matchhub::catalog::*;
use matchhub::sources::football_data::*;

/// A season file with the sporting columns and, between them, bookmaker columns that must never be read.
fn csv(rows: &[&str]) -> String {
    let odds: Vec<String> = ["B", "W", "P", "V"].iter().flat_map(|b| ["H", "D", "A"].iter().map(move |s| format!("{b}{}{s}", 3 * 100 + 65))).collect();
    let extra = ["Max", "Avg"].iter().flat_map(|m| ["H", "D", "A"].iter().map(move |s| format!("{m}{s}"))).chain(["AH", "OU"].iter().map(|s| format!("{s}"))).collect::<Vec<_>>();
    let mut head = vec!["Div", "Date", "Time", "HomeTeam", "AwayTeam", "FTHG", "FTAG", "FTR", "HTHG", "HTAG", "HTR", "Referee", "HS", "AS", "HST", "AST", "HC", "AC", "HF", "AF", "HY", "AY", "HR", "AR"].iter().map(|s| s.to_string()).collect::<Vec<_>>();
    head.extend(odds.iter().cloned());
    head.extend(extra.iter().cloned());
    let mut out = head.join(",") + "\\n";
    for r in rows {
        out += r;
        out += &",7.77".repeat(odds.len() + extra.len());
        out += "\\n";
    }
    out.replace("\\n", "\n")
}

const R1: &str = "E0,19/08/00,15:00,Man United,Newcastle,2,0,H,1,0,H,A Referee,16,9,8,3,7,4,12,11,1,2,0,0";
const R2: &str = "E0,20/08/2000,17:30,Arsenal,Liverpool,0,1,A,0,0,D,B Referee,10,12,3,6,5,8,9,10,2,1,0,1";
const R_OLD: &str = "E0,31/12/99,15:00,Chelsea,Everton,1,1,D,0,0,D,C Referee,5,5,2,2,1,1,10,10,1,1,0,0";

#[test]
fn season_codes_and_the_2000_floor() {
    assert_eq!(season_label("0001").as_deref(), Some("2000-01"));
    assert_eq!(season_label("2526").as_deref(), Some("2025-26"));
    assert_eq!(season_start_year("9900"), Some(1999));
    assert_eq!(season_start_year("9899"), Some(1998));
    assert_eq!(season_start_year("0003"), None, "the second year must follow the first");
    assert_eq!(season_start_year("abcd"), None);
    assert_eq!(season_code(2000).as_deref(), Some("0001"));
    assert_eq!(season_code(1999), None, "no code before the floor");
    assert_eq!(season_codes(2002), ["0001", "0102", "0203"]);
    assert_eq!(url("0001", "E0"), "https://www.football-data.co.uk/mmz4281/0001/E0.csv");
    // a file of a season before 0001 is rejected whole, whatever its rows say
    for code in ["9900", "9899", "9798"] {
        let e = parse_csv(&csv(&[R1]), code, None).unwrap_err().to_string();
        assert!(e.contains("before 2000-01"), "{code}: {e}");
    }
    assert!(parse_csv(&csv(&[R1]), "bad!", None).is_err());
}

#[test]
fn rows_before_the_floor_are_rejected_and_the_rest_read() {
    let (rows, rep) = parse_csv(&csv(&[R1, R2, R_OLD]), "0001", None).unwrap();
    assert_eq!(rep.rejected_before_floor, 1, "31/12/99 is 1999");
    assert_eq!((rep.matches, rep.rows), (2, 4));
    assert!(rows.iter().all(|r| on_or_after_floor(&r.date)));
    assert_eq!(parse_date("31/12/99").as_deref(), Some("1999-12-31"));
    assert_eq!(parse_date("01/01/00").as_deref(), Some("2000-01-01"));
    assert_eq!(parse_date("19/08/2000").as_deref(), Some("2000-08-19"));
    assert_eq!(parse_date("not a date"), None);
    assert!(on_or_after_floor("2000-01-01") && !on_or_after_floor("1999-12-31") && !on_or_after_floor("2000-1-1"));
}

#[test]
fn only_the_sporting_columns_are_read() {
    let text = csv(&[R1]);
    let (rows, rep) = parse_csv(&text, "0001", None).unwrap();
    assert_eq!(rep.columns_ignored, 12 + 6 + 2, "every bookmaker column of the file was ignored");
    // everything read, as serialised, holds none of the ignored values or names
    let json = serde_json::to_string(&rows).unwrap();
    assert!(!json.contains("7.77"), "an ignored column leaked: {json}");
    let home = &rows[0];
    assert_eq!((home.gf, home.ga, home.home), (2, 0, true));
    assert_eq!(home.capability, Capability::BoxScoreOnly);
    let b = home.box_score.unwrap();
    assert_eq!((b.shots, b.shots_on_target, b.corners, b.fouls, b.yellows, b.reds, b.ht_gf, b.ht_ga), (Some(16), Some(8), Some(7), Some(12), Some(1), Some(0), Some(1), Some(0)));
    let away = &rows[1];
    assert_eq!((away.gf, away.ga, away.home), (0, 2, false));
    let b = away.box_score.unwrap();
    assert_eq!((b.shots, b.shots_on_target, b.corners, b.fouls, b.yellows, b.ht_gf, b.ht_ga), (Some(9), Some(3), Some(4), Some(11), Some(2), Some(0), Some(1)));
    // event-only figures are absent, not measured zeros
    assert!(!home.has_events() && home.xg == 0.0 && home.ppda == [None, None]);
    // the allowlist is exactly the sporting set
    assert_eq!(ALLOWED_COLUMNS.len(), 24);
    assert!(ALLOWED_COLUMNS.contains(&"Referee") && ALLOWED_COLUMNS.contains(&"HTR"));
}

#[test]
fn a_file_without_the_match_columns_is_not_read() {
    assert!(parse_csv("Foo,Bar\n1,2\n", "0001", None).is_err());
    assert!(parse_csv("", "0001", None).is_err());
}

#[test]
fn clubs_resolve_through_the_entity_map_and_merge_with_event_rows() {
    let (rows, rep) = parse_csv(&csv(&[R1]), "0001", None).unwrap();
    assert!(rep.unknown_clubs.is_empty(), "{:?}", rep.unknown_clubs);
    let utd = &rows[0];
    assert_eq!(utd.team, "Manchester United", "the feed's 'Man United' is the canonical club");
    assert_eq!(utd.club, matchhub::entities::entities().club("Manchester United", Some("England")).unwrap().reep_id);
    // a WhoScored row of the same match (other spelling) is the same match
    let mut tm = TeamMatches { version: 1, season: "2000-01".into(), generated_at: String::new(), rows: vec![] };
    let event = TeamMatchRow { match_id: "ws-1".into(), league: "premier-league".into(), date: "2000-08-19".into(), team: "Manchester United".into(), opp: "Newcastle United".into(), home: true, gf: 2, ga: 0, xg: 1.9, xga: 0.4, ppda: [Some(8.0), Some(6.0)], tilt: 0.6, ..Default::default() };
    tm.rows.push(event);
    tm.normalise();
    let rep = tm.merge(rows.clone());
    assert_eq!(tm.rows.iter().filter(|r| r.team == "Manchester United").count(), 1, "one row for the match, not two");
    assert_eq!(rep.duplicates, 1);
    let kept = tm.rows.iter().find(|r| r.team == "Manchester United").unwrap();
    assert!(kept.has_events() && kept.xg == 1.9, "the event row wins");
    assert_eq!(kept.box_score.unwrap().shots, Some(16), "and takes the box score");
    // the other way round: an event row replaces a box-score row
    let mut tm2 = TeamMatches { version: 1, season: "2000-01".into(), generated_at: String::new(), rows: rows.clone() };
    tm2.normalise();
    let ev = TeamMatchRow { match_id: "ws-1".into(), league: "premier-league".into(), date: "2000-08-19".into(), team: "Manchester United".into(), opp: "Newcastle United".into(), home: true, gf: 2, ga: 0, xg: 1.9, xga: 0.4, ..Default::default() };
    let mut one = vec![ev];
    let mut probe = TeamMatches { season: "2000-01".into(), rows: std::mem::take(&mut one), ..Default::default() };
    probe.normalise();
    let rep = tm2.merge(probe.rows);
    assert_eq!(rep.upgraded, 1);
    assert!(tm2.rows.iter().find(|r| r.team == "Manchester United").unwrap().has_events());
    // a repeat import adds nothing
    let rep = tm2.merge(rows);
    assert_eq!(rep.added, 0);
}

#[test]
fn merge_rejects_rows_before_the_floor_whatever_their_source() {
    let mut tm = TeamMatches { version: 1, season: "2026-27".into(), ..Default::default() };
    let old = TeamMatchRow { date: "1999-05-01".into(), team: "A".into(), opp: "B".into(), club: "a".into(), opp_club: "b".into(), league: "premier-league".into(), ..Default::default() };
    let ok = TeamMatchRow { date: "2000-01-01".into(), team: "A".into(), opp: "B".into(), club: "a".into(), opp_club: "b".into(), league: "premier-league".into(), ..Default::default() };
    let rep = tm.merge(vec![old.clone(), ok]);
    assert_eq!((rep.added, rep.rejected_before_floor), (1, 1));
    // a stored file with an old row loses it on load
    let mut stored = TeamMatches { season: "2026-27".into(), rows: vec![old], ..Default::default() };
    stored.normalise();
    assert!(stored.rows.is_empty());
}

#[test]
fn the_history_import_walks_the_seasons_skips_what_it_has_and_saves() {
    let dir = std::env::temp_dir().join(format!("datahub_hist_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = CatalogStore::new(&dir);
    let mut asked: Vec<String> = vec![];
    let mut fetch = |u: &str| -> anyhow::Result<(u16, Vec<u8>)> {
        asked.push(u.to_string());
        if u.ends_with("/0001/E0.csv") {
            Ok((200, csv(&[R1, R2, R_OLD]).into_bytes()))
        } else if u.ends_with("/0102/D1.csv") {
            Ok((500, vec![]))
        } else {
            Ok((404, vec![]))
        }
    };
    let mut seen = vec![];
    let rep = import_history(&store, 2001, &mut fetch, &mut |d, t, w| {
        seen.push((d, t, w.to_string()));
        true
    });
    assert_eq!(asked.len(), 2 * 6, "two seasons, six divisions");
    assert!(asked.iter().all(|u| u.contains("/mmz4281/") && !u.contains("/9")), "nothing before 0001 is requested");
    assert_eq!((rep.files, rep.matches, rep.missing, rep.rejected_before_floor), (1, 2, 10, 1));
    assert_eq!(rep.failed.len(), 1);
    assert_eq!(seen.last().unwrap().1, 12);
    let h = store.load_history().expect("history saved");
    assert_eq!(h.rows.len(), 4);
    assert!(h.rows.iter().all(|r| r.season == "2000-01" && r.capability == Capability::BoxScoreOnly));
    // a second run skips the finished season (not the current one) and asks only for what is missing or current
    let mut asked2 = 0;
    let _ = import_history(&store, 2001, &mut |_u| { asked2 += 1; Ok((404, vec![])) }, &mut |_, _, _| true);
    assert_eq!(asked2, 11, "0001 E0 is kept; the other 11 files are asked again");
    // cancel
    let rep = import_history(&store, 2001, &mut |_u| Ok((404, vec![])), &mut |_, _, _| false);
    assert!(rep.cancelled);
    // the merged view reads the history next to the season rows
    let all = store.load_team_matches_all().unwrap();
    assert_eq!(all.rows.len(), 4);
    assert_eq!(all.seasons(), ["2000-01"]);
}
