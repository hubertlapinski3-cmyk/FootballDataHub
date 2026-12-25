//! Match clips from a real packet: which moments are chosen, their titles and lengths, and where they land in a file.

use matchhub::clips::{self, LENGTH, PICKS, TITLE_CHARS, clock::MatchClock, cut};
use std::path::PathBuf;

fn packet() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scout/sample_packet.json.gz")
}

#[test]
fn moments_follow_the_rules() {
    let (m, x) = clips::from_packet(&packet()).unwrap();
    let goals = m.goals_timeline().len();
    assert_eq!(x.list.iter().filter(|k| k.kind == "goal" && k.pick).count(), goals, "every goal is ticked");
    let ticked = x.list.iter().filter(|k| k.pick).count();
    assert!(ticked > goals && ticked <= PICKS.max(goals), "{ticked}");
    assert!(!x.left_out.is_empty());
    for k in &x.list {
        assert!((LENGTH[0]..=LENGTH[1]).contains(&k.length()), "{}: {}", k.title[0], k.length());
        assert!(k.title.iter().all(|t| !t.is_empty() && t.chars().count() <= TITLE_CHARS), "{:?}", k.title);
        assert!((1.0..=10.0).contains(&k.mark));
        assert!(!clips::captions(&m, k).contains("Unknown"), "{:?}", k.title);
    }
    // in match order, and no two clips of the same seconds
    assert!(x.list.windows(2).all(|w| (w[0].period, w[0].clock) <= (w[1].period, w[1].clock) && (w[0].period != w[1].period || w[1].clock - w[0].clock >= 12.0)));
    let last = x.list.iter().rfind(|k| k.kind == "goal").unwrap();
    assert_eq!((last.title[0].as_str(), last.mark), ("Oyarzabal makes it 2-1", 10.0), "a late winner is the best there is");
}

/// The whole way on a small made-up recording. Needs ffmpeg, so it is run by hand:
/// `cargo test -p hub-core --test clips recording -- --ignored`
#[test]
#[ignore]
fn recording() {
    let t = cut::Tools::find(None).expect("ffmpeg");
    let dir = std::env::temp_dir().join(format!("datahub_clips_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let video = dir.join("half two.mp4");
    let ok = std::process::Command::new(&t.ffmpeg)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=10:d=200", "-f", "lavfi", "-i", "sine=f=300:d=200", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"])
        .arg(&video)
        .status()
        .unwrap();
    assert!(ok.success());
    let (m, list) = clips::from_packet(&packet()).unwrap();
    let p = t.probe(&video).unwrap();
    // the second half kicks off a minute into the file: only the goal of the 47th minute is in it
    let spots = cut::place(&list, &MatchClock::from_kick_offs(&[-3000.0, 60.0]), &p);
    let there: Vec<_> = spots.iter().filter(|s| s.at.is_some()).cloned().collect();
    assert_eq!(there.iter().map(|s| s.m.title[0].as_str()).collect::<Vec<_>>(), ["Williams makes it 1-0"]);
    for frame in [cut::Frame::Vertical, cut::Frame::Close, cut::Frame::Wide] {
        let r = cut::cut(&t, &video, &p, &m, &there, frame, &dir.join("out"), &|_, _| true).unwrap();
        assert!(r.clips[0].file.is_file() && r.clips[0].problems.is_empty(), "{:?}", r.clips[0].problems);
        assert!((LENGTH[0]..=LENGTH[1] + 0.1).contains(&r.clips[0].secs));
    }
    assert!(dir.join("out/older/2").is_dir(), "earlier cuts are kept");
    std::fs::remove_dir_all(&dir).unwrap();
}
