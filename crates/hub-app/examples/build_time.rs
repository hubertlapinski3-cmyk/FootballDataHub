//! How long one match takes to build, step by step: `cargo run --release -p hub-app --example build_time -- <empty dir>`.
use hub_app::library::{build_match, Shared, Source};

fn main() {
    let root = std::path::PathBuf::from(std::env::args().nth(1).expect("data dir"));
    let st = Shared::default();
    let s2 = st.clone();
    let t = std::time::Instant::now();
    let h = std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            let g = s2.lock().unwrap().clone();
            if g.step != last {
                println!("{:>6.0} ms  {} {}", t.elapsed().as_secs_f64() * 1e3, g.step, g.detail);
                last = g.step.clone();
            }
            if g.step == "done" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    build_match(&root, Source::Sample, false, None, None, st).unwrap();
    println!("{:>6.0} ms  total", t.elapsed().as_secs_f64() * 1e3);
    let _ = h.join();
}
