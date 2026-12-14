//! "Fetch crests": runs `scripts/fetch_crests.py` for the clubs of the cached catalog, into `<data>/crests/<tm id>.png`.
//! The job runs on a worker thread and reports through `CrestState`; the UI never waits for it.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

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

/// The interpreter: the ingest environment's Python when set up, else the system one.
fn python(root: &Path) -> PathBuf {
    let venv = root.join("ingest-venv").join("bin").join("python");
    if venv.exists() {
        venv
    } else if cfg!(target_os = "windows") {
        PathBuf::from("python")
    } else {
        PathBuf::from("python3")
    }
}

/// The command and its arguments, or why it cannot run.
pub fn command(root: &Path, mode: &str) -> Result<(PathBuf, Vec<String>), String> {
    command_in(crate::local_ingest::scripts_dir(), root, mode)
}

fn command_in(scripts: Option<PathBuf>, root: &Path, mode: &str) -> Result<(PathBuf, Vec<String>), String> {
    let scripts = scripts.ok_or("The scripts folder is not next to the app")?;
    let script = scripts.join("fetch_crests.py");
    if !script.exists() {
        return Err("fetch_crests.py is missing from the scripts folder".into());
    }
    let catalog = crate::data::store_dir(root, mode).join("catalog.json");
    if !catalog.exists() {
        return Err("Download the league data first: crests are fetched for the clubs of the catalog".into());
    }
    Ok((python(root), vec![script.display().to_string(), crest_dir(root).display().to_string(), "--catalog".into(), catalog.display().to_string()]))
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
    let (py, args) = command(root, mode)?;
    let mut child = Command::new(&py).args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Could not start {}: {e}", py.display()))?;
    let out = child.stdout.take().ok_or("no output")?;
    let mut done_line = String::new();
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        let mut g = state.lock().unwrap();
        if line.starts_with("DONE ") {
            done_line = line.clone();
        } else if line.contains("-> Transfermarkt") {
            g.clubs += 1;
            g.line = line.split(" -> ").next().unwrap_or("").to_string();
        }
        ctx.request_repaint();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            use std::io::Read;
            let _ = e.read_to_string(&mut err);
        }
        return Err(format!("fetch_crests.py failed: {}", err.lines().last().unwrap_or("unknown error")));
    }
    Ok(summarise(&done_line, matchhub::crests::count(&crest_dir(root))))
}

/// "DONE fetched=12 cached=3 failed=1 unmatched=4 clubs=20" -> a sentence for Settings.
pub fn summarise(done: &str, on_device: usize) -> String {
    let get = |k: &str| done.split_whitespace().find_map(|w| w.strip_prefix(&format!("{k}="))).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let (fetched, failed, unmatched) = (get("fetched"), get("failed"), get("unmatched"));
    let mut s = format!("{fetched} new crests, {on_device} on this device");
    if failed > 0 {
        s += &format!(" · {failed} downloads failed, press again to retry");
    }
    if unmatched > 0 {
        s += &format!(" · {unmatched} clubs without a Transfermarkt match show the shield");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_reads_the_done_line() {
        let s = summarise("DONE fetched=12 cached=3 failed=1 unmatched=4 clubs=20", 15);
        assert!(s.contains("12 new crests") && s.contains("15 on this device") && s.contains("1 downloads failed") && s.contains("4 clubs"));
        assert_eq!(summarise("", 0), "0 new crests, 0 on this device");
    }
    #[test]
    fn without_a_catalog_the_command_says_so() {
        let d = std::env::temp_dir().join(format!("datahub_crest_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let scripts = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts"));
        let e = command_in(Some(scripts.clone()), &d, "download").unwrap_err();
        assert!(e.contains("Download the league data first"), "{e}");
        std::fs::create_dir_all(d.join("catalog")).unwrap();
        std::fs::write(d.join("catalog").join("catalog.json"), "{}").unwrap();
        let (_, args) = command_in(Some(scripts), &d, "download").unwrap();
        assert!(args[0].ends_with("fetch_crests.py") && args[1].ends_with("crests") && args[2] == "--catalog");
        assert!(command_in(None, &d, "download").unwrap_err().contains("scripts folder"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
