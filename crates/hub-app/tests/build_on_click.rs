//! The on-click path on a real packet: spawn the build the Matches screen spawns, watch the boards arrive.
//!
//! Run against the Dortmund v Augsburg packet with:
//!   DATAHUB_PACKET="$HOME/Library/Application Support/Data Hub/ingest/data/matches/bundesliga/ws-1995514.json.gz" \
//!     cargo test -p hub-app --test build_on_click -- --ignored --nocapture

use hub_app::library::{self, PacketJob, Shared, Source};
use matchhub::catalog::CatalogMatch;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn temp_root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("datahub_click_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
#[ignore = "needs DATAHUB_PACKET pointing at a real packet"]
fn dortmund_report_builds_on_click() {
    let Ok(packet) = std::env::var("DATAHUB_PACKET") else {
        eprintln!("DATAHUB_PACKET not set: nothing to build");
        return;
    };
    let id = std::env::var("DATAHUB_MATCH_ID").unwrap_or_else(|_| "ws-1995514".to_string());
    let league = std::env::var("DATAHUB_LEAGUE").unwrap_or_else(|_| "bundesliga".to_string());
    let root = temp_root("click");
    let rel = format!("matches/{league}/{id}.json.gz");
    let dst = root.join("catalog").join(&rel);
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    std::fs::copy(&packet, &dst).unwrap();

    let entry = CatalogMatch {
        id: id.clone(),
        date: "2026-12-12".into(),
        home: id.clone(),
        away: "away".into(),
        home_short: id.clone(),
        away_short: "away".into(),
        score: [0, 0],
        url: rel,
        bytes: 0,
    };
    let state = Shared::default();
    let started = Instant::now();
    library::spawn_build(
        root.clone(),
        Source::Packet(Box::new(PacketJob { remote: None, entry, store: root.join("catalog") })),
        false,
        None,
        None,
        state.clone(),
        egui::Context::default(),
    );

    let dir = library::report_dir(&root, &id);
    let boards_dir = dir.join("boards");
    let mut first_board = None;
    let deadline = started + Duration::from_secs(240);
    while Instant::now() < deadline {
        if first_board.is_none() && boards_dir.exists() {
            if let Ok(rd) = std::fs::read_dir(&boards_dir) {
                if rd.flatten().any(|e| e.path().extension().map(|x| x == "svg").unwrap_or(false)) {
                    first_board = Some(started.elapsed());
                }
            }
        }
        if !state.lock().unwrap().running {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let st = state.lock().unwrap().clone();
    assert!(st.error.is_none(), "build failed: {:?}", st.error);
    let summary: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("summary.json")).unwrap()).unwrap();
    let boards = summary["boards"].as_array().map(|b| b.len()).unwrap_or(0);
    let svgs = std::fs::read_dir(&boards_dir).map(|rd| rd.flatten().filter(|e| e.path().extension().map(|x| x == "svg").unwrap_or(false)).count()).unwrap_or(0);
    eprintln!(
        "first board {:?} · whole report {:?} · {boards} boards, {svgs} svg",
        first_board, started.elapsed()
    );
    assert!(boards > 20, "expected the full board set, got {boards}");
    assert_eq!(svgs, boards, "every board in the summary is on disk");

    // second click: the report is fresh against this packet, so nothing rebuilds
    let stamp = library::packet_stamp(&dst);
    assert!(!summary["packet_stamp"].as_str().unwrap_or("").is_empty());
    assert!(!library::needs_build(&root, &id, &stamp), "a fresh report must open without a rebuild");
    // a re-ingested packet invalidates it
    std::fs::write(dst.with_extension("json.gz.tmp"), b"larger packet").unwrap();
    std::fs::rename(dst.with_extension("json.gz.tmp"), &dst).unwrap();
    assert!(library::needs_build(&root, &id, &library::packet_stamp(&dst)));
}
