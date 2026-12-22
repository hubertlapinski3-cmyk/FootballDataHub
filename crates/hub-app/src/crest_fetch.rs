//! "Fetch crests": downloads Transfermarkt crests for the clubs of the cached catalog into
//! `<data>/crests/<tm id>.png`, natively in Rust (`matchhub::crests::fetch_all`) — no Python and no
//! scripts folder, so it works the same on the phone and the Mac. The job runs on a worker thread
//! and reports through `CrestState`; the UI never waits for it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Default)]
pub struct CrestState {
    pub running: bool,
    /// clubs handled so far
    pub clubs: usize,
    pub line: String,
    pub summary: Option<String>,
    pub error: Option<String>,
    /// set when a job ended: the app drops its crest textures once and clears it
    pub finished: bool,
}

pub type Shared = Arc<Mutex<CrestState>>;

pub fn crest_dir(root: &Path) -> PathBuf {
    root.join("crests")
}

/// The clubs to fetch for, or why there are none yet.
pub fn clubs(root: &Path, mode: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let catalog = crate::data::store_dir(root, mode).join("catalog.json");
    let bytes = std::fs::read(&catalog)
        .map_err(|_| "Download the league data first: crests are fetched for the clubs of the catalog".to_string())?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| format!("The cached catalog could not be read: {e}"))?;
    Ok(matchhub::crests::catalog_clubs(&value))
}

/// Starts the job unless one is running.
pub fn spawn(root: &Path, mode: &str, state: &Shared, ctx: &egui::Context) {
    {
        let mut g = state.lock().unwrap();
        if g.running {
            return;
        }
        *g = CrestState { running: true, line: "Starting".into(), ..Default::default() };
    }
    let (state, ctx, root, mode) = (state.clone(), ctx.clone(), root.to_path_buf(), mode.to_string());
    std::thread::spawn(move || {
        let result = run(&root, &mode, &state, &ctx);
        let mut g = state.lock().unwrap();
        g.running = false;
        g.finished = true;
        match result {
            Ok(s) => g.summary = Some(s),
            Err(e) => g.error = Some(e),
        }
        ctx.request_repaint();
    });
}

fn run(root: &Path, mode: &str, state: &Shared, ctx: &egui::Context) -> Result<String, String> {
    let clubs = clubs(root, mode)?;
    let (state2, ctx2) = (state.clone(), ctx.clone());
    // one request per second, like the Python twin: Transfermarkt's image host is not ours to hammer
    let rep = matchhub::crests::fetch_all(&crest_dir(root), &clubs, Duration::from_secs(1), &mut matchhub::crests::download, &mut |n, name| {
        let mut g = state2.lock().unwrap();
        g.clubs = n;
        g.line = name.to_string();
        ctx2.request_repaint();
    })?;
    Ok(summarise(&rep, matchhub::crests::count(&crest_dir(root))))
}

/// A fetch report as a sentence for Settings.
pub fn summarise(rep: &matchhub::crests::FetchReport, on_device: usize) -> String {
    let mut s = format!("{} new crests, {on_device} on this device", rep.fetched);
    if rep.failed > 0 {
        s += &format!(" · {} downloads failed, press again to retry", rep.failed);
    }
    if rep.unmatched > 0 {
        s += &format!(" · {} clubs without a Transfermarkt match show the shield", rep.unmatched);
    }
    if !rep.missing.is_empty() {
        s += &format!(" · Missing: {}", rep.missing.join(", "));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_reads_the_report() {
        let rep = matchhub::crests::FetchReport { fetched: 12, cached: 3, failed: 1, unmatched: 4, clubs: 20, missing: vec!["Foo".into()] };
        let s = summarise(&rep, 15);
        assert!(s.contains("12 new crests") && s.contains("15 on this device") && s.contains("1 downloads failed") && s.contains("4 clubs") && s.ends_with("Missing: Foo"));
        assert_eq!(summarise(&Default::default(), 0), "0 new crests, 0 on this device");
    }
    #[test]
    fn without_a_catalog_it_says_so_and_with_one_it_lists_clubs() {
        let d = std::env::temp_dir().join(format!("datahub_crest_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let e = clubs(&d, "download").unwrap_err();
        assert!(e.contains("Download the league data first"), "{e}");
        std::fs::create_dir_all(d.join("catalog")).unwrap();
        std::fs::write(d.join("catalog").join("catalog.json"), r#"{"leagues":[{"slug":"bundesliga","teams":[{"name":"Borussia Dortmund"}],"matches":[]}]}"#).unwrap();
        assert_eq!(clubs(&d, "download").unwrap(), vec![("Borussia Dortmund".to_string(), Some("Germany".to_string()))]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
