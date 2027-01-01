//! Reads the match clock of recordings: `cargo run -p hub-core --example clock -- a.mp4 b.mp4`. For trying a new broadcaster.
use matchhub::clips::cut::{Tools, sync};
fn main() {
    let t = Tools::find(None).expect("ffmpeg on PATH");
    for f in std::env::args().skip(1) {
        let p = std::path::PathBuf::from(&f);
        match t.probe(&p).and_then(|pr| sync(&t, &p, &pr, &|_, _| true)) {
            Ok(Some(s)) => println!("{f}: {} readings, kick-offs {:?}", s.readings(), [1, 2, 3, 4].map(|k| s.kick_off(k))),
            Ok(None) => println!("{f}: no clock"),
            Err(e) => println!("{f}: {e:#}"),
        }
    }
}
