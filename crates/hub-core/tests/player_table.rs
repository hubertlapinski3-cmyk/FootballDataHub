use matchhub::catalog::*;
use matchhub::ingest;
use matchhub::player_table::{self as pt, Stat, EXTRAS};

fn row(mid: &str, league: &str, team: &str, date: &str, minutes: f64, goals: f64, x: Option<f64>) -> PlayerMatchRow {
    let mut m = vec![0.0; METRICS.len()];
    m[metric_index("Goals").unwrap()] = goals;
    m[metric_index("Passes").unwrap()] = 20.0;
    m[metric_index("Completion").unwrap()] = 0.8;
    PlayerMatchRow { match_id: mid.into(), league: league.into(), date: date.into(), player_id: 7, name: "P".into(), short: "P".into(), team: team.into(), position: "FW".into(), role: Some(ScoutRole::FW), minutes, m, avg_x: 0.0, avg_y: 0.0, actions: vec![], x: x.map(|v| vec![v; EXTRAS.len()]).unwrap_or_default() }
}

#[test]
fn totals_and_per_90_are_split_per_league() {
    let rows = [
        row("1", "bundesliga", "A", "2026-09-01", 90.0, 1.0, Some(1.0)),
        row("2", "bundesliga", "A", "2026-09-08", 45.0, 2.0, Some(2.0)),
        row("2", "bundesliga", "A", "2026-09-08", 45.0, 2.0, Some(2.0)), // listed twice
        row("3", "la-liga", "B", "2027-01-05", 30.0, 0.0, None),
    ];
    let t = pt::build(&rows, "2026-27", "now");
    assert_eq!(t.players.len(), 2);
    let b = t.players.iter().find(|p| p.league == "bundesliga").unwrap();
    assert_eq!((b.matches, b.minutes, b.team.as_str()), (2, 135.0, "A"));
    let goals = Stat::of("Goals").unwrap();
    assert_eq!((goals.value(b, false), goals.value(b, true)), (Some(3.0), Some(2.0)));
    assert_eq!(Stat::of("Assists").unwrap().value(b, false), Some(3.0));
    // a share of two sums: 3 of 40 passes
    assert_eq!(Stat::of("Pass completion").unwrap().value(b, true), Some(0.075));
    // a row without the counts shows none instead of a zero
    let s = t.players.iter().find(|p| p.league == "la-liga").unwrap();
    assert_eq!(Stat::of("Assists").unwrap().value(s, false), None);
    assert!((Stat::of("Pass completion").unwrap().value(s, false).unwrap() - 0.8).abs() < 1e-6);
    assert_eq!(Stat::of("Goals minus xG").unwrap().text(-0.01, false), "0.0");
    assert_eq!(pt::quartiles(vec![1.0, 2.0, 3.0, 4.0, 5.0]), Some([2.0, 3.0, 4.0]));
}

/// Rows of the version before are completed from the packet on disk, and agree with a match that is analysed anew.
#[test]
fn old_row_files_are_topped_up_without_a_download() {
    let m = read_packet(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scout/sample_packet.json.gz")).unwrap();
    let out = std::env::temp_dir().join(format!("datahub_topup_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let new = ingest::ingest_match(m, League::PremierLeague, &out, &out.join("cache"), false).unwrap();
    let path = out.join(format!("rows/premier-league/{}.json", new.entry.id));
    let mut old = new.clone();
    old.rev = 1;
    old.rows.iter_mut().for_each(|r| r.x.clear());
    std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    // the version before had every list but this one
    ingest::finalize(&out, "2026-27", 90.0).unwrap();
    assert!(!ingest::stale(&out));
    std::fs::remove_file(out.join(pt::FILE)).unwrap();
    assert!(ingest::stale(&out));
    let t = std::time::Instant::now();
    assert_eq!((ingest::top_up(&out), ingest::top_up(&out)), (1, 0));
    println!("top up of one match: {:?}", t.elapsed());
    let back: ingest::RowFile = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(back.rev, ingest::ROWS_REV);
    assert!(back.rows.iter().zip(&new.rows).all(|(a, b)| a.x == b.x && a.x.len() == EXTRAS.len()));
    ingest::finalize(&out, "2026-27", 90.0).unwrap();
    let t: pt::PlayerTable = serde_json::from_slice(&std::fs::read(out.join(pt::FILE)).unwrap()).unwrap();
    assert!(t.players.len() >= 22);
    let sum = |l: &str| t.players.iter().map(|p| Stat::of(l).unwrap().value(p, false).unwrap()).sum::<f64>();
    assert!(sum("Assists") <= sum("Goals") && sum("Goals") <= sum("Shots on target") && sum("Shots on target") <= sum("Shots"));
    assert!(t.players.iter().filter_map(|p| Stat::of("Pass completion").unwrap().value(p, false)).all(|v| v <= 1.0));
    let _ = std::fs::remove_dir_all(&out);
}
