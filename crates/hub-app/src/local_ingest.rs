//! "Fetch on this Mac" (or PC): runs the same nightly ingest on the computer the app is on. A real Chrome on a normal
//! connection passes WhoScored's bot wall, so no repository or runner is needed.
//!
//! Two steps, both writing the data-branch layout under `<data>/ingest/`:
//! 1. `scripts/ingest_leagues.py` (Python + Playwright, driving the installed Chrome) saves raw match files;
//! 2. `matchhub::ingest` (in this process) turns them into packets, the catalog and the scouting indexes.
//!
//! One-time setup (`scripts/mac_ingest_setup.sh`, `scripts/windows_ingest_setup.ps1`) creates the Python environment inside the data folder.

use crate::data::{SharedTask, WeeklySummary};
use anyhow::{bail, Context, Result};
use matchhub::catalog::*;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the app calls the machine it runs on: "Fetch on this Mac", "Fetch on this PC".
pub const COMPUTER: &str = if cfg!(target_os = "macos") { "Mac" } else { "PC" };

#[derive(Clone)]
pub struct Status {
    pub ready: bool,
    pub python: Option<PathBuf>,
    pub scripts: Option<PathBuf>,
    pub chrome: bool,
    /// one line for Settings: what is missing, or that all is ready
    pub message: String,
}

/// The environment's interpreter: Windows keeps it under `Scripts`, everything else under `bin`.
pub fn venv_python(root: &Path) -> PathBuf {
    let venv = root.join("ingest-venv");
    if cfg!(target_os = "windows") { venv.join("Scripts").join("python.exe") } else { venv.join("bin").join("python") }
}

/// A child process without a console window flashing up behind the app (Windows).
fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub fn scraper_src(root: &Path) -> PathBuf {
    root.join("fat").join("src")
}

/// Where the ingest scripts are: next to the app in a bundle (`Contents/Resources/scripts`), or in the repo.
pub fn scripts_dir() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Ok(p) = std::env::var("DATAHUB_SCRIPTS") {
        c.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            c.push(d.join("../Resources/scripts"));
            c.push(d.join("scripts"));
            // a build run from its checkout: target/release/datahub, started from any folder
            c.push(d.join("../../scripts"));
        }
    }
    c.push(PathBuf::from("scripts"));
    // absolute: the fetch step runs in the data folder, where a relative path would not resolve
    c.into_iter().find(|d| d.join("ingest_leagues.py").exists()).map(|d| std::path::absolute(&d).unwrap_or(d))
}

pub fn chrome_installed() -> bool {
    if cfg!(target_os = "macos") {
        return Path::new("/Applications/Google Chrome.app").exists();
    }
    if cfg!(target_os = "windows") {
        // the places Playwright's "chrome" channel looks in: per user, then for all users
        return ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"].iter().filter_map(std::env::var_os).any(|d| Path::new(&d).join("Google/Chrome/Application/chrome.exe").exists());
    }
    true
}

pub fn status(root: &Path) -> Status {
    let python = Some(venv_python(root)).filter(|p| p.exists());
    let scripts = scripts_dir();
    let have_scraper = scraper_src(root).exists();
    let chrome = chrome_installed();
    let message = if !chrome {
        "Google Chrome is not installed".to_string()
    } else if scripts.is_none() {
        "The ingest scripts are not next to the app".to_string()
    } else if python.is_none() || !have_scraper {
        "One-time setup needed: creates a Python environment in the app's data folder".to_string()
    } else {
        format!("Ready: uses the Chrome installed on this {COMPUTER}")
    };
    Status { ready: python.is_some() && have_scraper && scripts.is_some() && chrome, python, scripts, chrome, message }
}

/// `status`, looked up at most every three seconds: it stats a dozen files, and the sidebar asks on every frame.
pub fn status_soon(root: &Path) -> Status {
    static LAST: std::sync::Mutex<Option<(std::time::Instant, PathBuf, Status)>> = std::sync::Mutex::new(None);
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    let mut g = LAST.lock().unwrap();
    match &*g {
        Some((at, r, s)) if r == root => {
            // older than three seconds: a worker looks again, the screen goes on with what it knows
            if at.elapsed().as_secs_f32() >= 3.0 && !BUSY.swap(true, SeqCst) {
                let root = root.to_path_buf();
                std::thread::spawn(move || {
                    let s = status(&root);
                    *LAST.lock().unwrap() = Some((std::time::Instant::now(), root, s));
                    BUSY.store(false, SeqCst);
                });
            }
            s.clone()
        }
        _ => {
            let s = status(root);
            *g = Some((std::time::Instant::now(), root.to_path_buf(), s.clone()));
            s
        }
    }
}

/// The command that fetches raw match files: program, arguments and the scraper's import path.
pub fn fetch_command(root: &Path, scripts: &Path, backfill: bool) -> (PathBuf, Vec<String>, PathBuf) {
    let mut args = vec![scripts.join("ingest_leagues.py").display().to_string(), "--out".into(), root.join("ingest").join("raw").display().to_string(), "--cache".into(), root.join("cache").display().to_string(), "--league".into(), "all".into(), "--channel".into(), "chrome".into()];
    if backfill {
        args.push("--backfill".into());
    }
    (venv_python(root), args, scraper_src(root))
}

/// True when a configured league has no raw match file yet: that league's first run needs the whole season.
/// The league list comes from the embedded copy of scripts/leagues.json (`matchhub::leagues`).
fn first_run_leagues(root: &Path) -> bool {
    matchhub::leagues::enabled_slugs().iter().any(|s| {
        std::fs::read_dir(root.join("ingest").join("raw").join(s)).map(|mut d| d.next().is_none()).unwrap_or(true)
    })
}

fn say(task: &SharedTask, ctx: &egui::Context, label: &str, done: usize, total: usize) -> bool {
    let mut t = task.lock().unwrap();
    t.label = label.to_string();
    t.done = done;
    t.total = total;
    ctx.request_repaint();
    !t.cancel
}

/// Runs a child process, mirroring its output lines into the task label; kills it when the task is cancelled.
fn run_child(mut cmd: Command, task: &SharedTask, ctx: &egui::Context) -> Result<bool> {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("could not start the fetch step")?;
    let out = BufReader::new(child.stdout.take().unwrap());
    // stderr is read on its own thread so a full pipe never stalls the child
    let err = child.stderr.take().unwrap();
    let (t2, c2) = (task.clone(), ctx.clone());
    let h = std::thread::spawn(move || {
        for l in BufReader::new(err).lines().map_while(|l| l.ok()) {
            if !l.trim().is_empty() {
                t2.lock().unwrap().label = l.chars().take(120).collect();
                c2.request_repaint();
            }
        }
    });
    for l in out.lines().map_while(|l| l.ok()) {
        if !say(task, ctx, &l.chars().take(120).collect::<String>(), 0, 0) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
    }
    let status = child.wait()?;
    let _ = h.join();
    Ok(status.success())
}

/// One-time setup: runs the setup script of this system against the data folder.
pub fn setup(root: &Path, task: &SharedTask, ctx: &egui::Context) -> Result<()> {
    let Some(scripts) = scripts_dir() else { bail!("the ingest scripts are not next to the app") };
    let cmd = if cfg!(target_os = "windows") {
        let mut c = command("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(scripts.join("windows_ingest_setup.ps1")).arg(root);
        c
    } else {
        let mut c = command("bash");
        c.arg(scripts.join("mac_ingest_setup.sh")).arg(root);
        c
    };
    if !run_child(cmd, task, ctx)? {
        bail!("setup did not finish: {}", task.lock().unwrap().label);
    }
    Ok(())
}

fn counts(store: &CatalogStore) -> (usize, [usize; 3]) {
    match store.load_catalog() {
        Some(c) => {
            // Top 5 league matches, Champions League apart; dormant competitions are not counted
            let league = League::TOP5.iter().map(|l| c.league(l.slug()).map(|x| x.matches.len()).unwrap_or(0)).sum();
            let european = [c.league(League::ChampionsLeague.slug()).map(|x| x.matches.len()).unwrap_or(0), 0, 0];
            (league, european)
        }
        None => (0, [0; 3]),
    }
}

/// Fetch new matches with Chrome, then build packets, catalog and indexes; returns what is new, league
/// matches and Champions League matches counted apart.
pub fn run(root: &Path, task: &SharedTask, ctx: &egui::Context) -> Result<WeeklySummary> {
    let st = status(root);
    if !st.ready {
        bail!("{}", st.message);
    }
    let scripts = st.scripts.unwrap();
    let store = CatalogStore::new(&crate::data::store_dir(root, crate::data::MODE_MAC));
    let before = counts(&store);
    std::fs::create_dir_all(root.join("ingest").join("raw"))?;
    say(task, ctx, "Opening Chrome", 0, 0);
    // a league with nothing on disk yet gets the backfill walk; later runs only add the recent results
    let backfill = first_run_leagues(root);
    let (python, args, src) = fetch_command(root, &scripts, backfill);
    let mut cmd = command(python);
    // UTF-8 whatever the system code page: club names go through the child's output
    cmd.args(args).env("PYTHONPATH", src).env("PYTHONUTF8", "1").env("PYTHONUNBUFFERED", "1").current_dir(root.join("ingest"));
    // a failed fetch step (bot wall, no new matches) still lets the ingest build what is already on disk
    let _fetched_ok = run_child(cmd, task, ctx)?;
    if task.lock().unwrap().cancel {
        return Ok(WeeklySummary { cancelled: true, ..Default::default() });
    }
    let season = matchhub::leagues::season();
    let opts = matchhub::ingest::IngestOptions { raw_dir: root.join("ingest").join("raw"), out_dir: root.join("ingest").join("data"), cache_dir: root.join("cache"), season: season.clone(), league: None, max_matches: None, online: true, force: false, pool_minutes: 270.0 };
    let (t2, c2) = (task.clone(), ctx.clone());
    let rep = matchhub::ingest::ingest_while(&opts, &mut |s| say(&t2, &c2, &format!("Building {s}"), 0, 0))?;
    if rep.cancelled {
        return Ok(WeeklySummary { cancelled: true, ..Default::default() });
    }
    say(task, ctx, "Building the catalog and scouting indexes", 0, 0);
    matchhub::ingest::finalize(&opts.out_dir, &season, 270.0)?;
    let after = counts(&store);
    Ok(WeeklySummary { league: after.0.saturating_sub(before.0), european: [0, 1, 2].map(|i| after.1[i].saturating_sub(before.1[i])), failed: rep.failed.len(), cancelled: false })
}
