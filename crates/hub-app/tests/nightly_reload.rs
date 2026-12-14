//! The nightly ingest runs under the app: when it rewrites catalog.json, the open window reloads the
//! data by itself instead of asking for a restart (and says so once).
use hub_app::App;

fn temp_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("datahub_nightly_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("catalog")).unwrap();
    let fx = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout");
    std::fs::copy(fx.join("catalog.json"), dir.join("catalog").join("catalog.json")).unwrap();
    dir
}

fn matches_catalog(dir: &std::path::Path) -> (serde_json::Value, usize) {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("catalog").join("catalog.json")).unwrap()).unwrap();
    let n = v["leagues"].as_array().unwrap().iter().map(|l| l["matches"].as_array().map(|m| m.len()).unwrap_or(0)).sum();
    (v, n)
}

#[test]
fn a_catalog_rewritten_under_the_app_is_reloaded_once() {
    let dir = temp_root("reload");
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    app.data.refresh_started = true; // never touch the network in tests
    let before = app.data.catalog.as_ref().map(|c| c.total_matches()).unwrap_or(0);
    assert!(before > 0, "fixture catalog loads");
    assert!(!app.watch_data_now(&ctx), "nothing changed yet");

    // the nightly run appends a match and rewrites the file, with a newer mtime
    let (mut v, n) = matches_catalog(&dir);
    let extra = v["leagues"][0]["matches"][0].clone();
    v["leagues"][0]["matches"].as_array_mut().unwrap().push(extra);
    v["generated_at"] = serde_json::json!("2026-08-14T06:03:00Z");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(dir.join("catalog").join("catalog.json"), serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(n + 1, v["leagues"].as_array().unwrap().iter().map(|l| l["matches"].as_array().map(|m| m.len()).unwrap_or(0)).sum::<usize>());

    assert!(app.watch_data_now(&ctx), "the newer catalog is picked up");
    assert_eq!(app.data.catalog.as_ref().map(|c| c.total_matches()).unwrap_or(0), before + 1);
    assert!(app.toast.as_ref().is_some_and(|(m, _)| m.contains("New data from the nightly run")), "the window says so once");
    assert!(!app.watch_data_now(&ctx), "and only once per write");
}

#[test]
fn a_missing_catalog_is_not_a_change() {
    let dir = std::env::temp_dir().join(format!("datahub_nightly_{}_empty", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir);
    app.prefs.onboarded = true;
    app.data.refresh_started = true;
    assert!(!app.watch_data_now(&ctx));
    assert!(app.data.catalog.is_none());
}
