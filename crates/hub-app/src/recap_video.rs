//! Recap video: renders a built match into a 9:16 short (or a 16:9 video) with the Remotion project in
//! `video/` (the matchday-recap-toons skill): the build-up of each key action on a tactics board, then the
//! last pass and the shot in 3D with cartoon players, from the event data. The input is the match's `recap_input.json`
//! (`matchhub::recap`), written with every build.
//!
//! Desktop only. Needs Node.js 20+ on PATH and a Chrome (or Edge) install; nothing here assumes bash or a
//! Mac path, so it runs the same on Windows (`npx.cmd`, no console window), macOS and Linux. The job runs
//! on a worker thread and reports through `RecapState`; Cancel kills the render.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Vertical,
    Wide,
}

impl Format {
    pub fn composition(self) -> &'static str {
        match self {
            Format::Vertical => "Recap",
            Format::Wide => "RecapWide",
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Format::Vertical => "vertical",
            Format::Wide => "wide",
        }
    }
}

#[derive(Clone, Default)]
pub struct RecapState {
    pub running: bool,
    /// the match the job (or its result) belongs to
    pub match_id: String,
    pub line: String,
    /// 0..1 while frames render
    pub frac: f32,
    pub done: Option<PathBuf>,
    pub error: Option<String>,
    pub cancel: bool,
    pub format: Format,
}

pub type Shared = Arc<Mutex<RecapState>>;

/// The Remotion project: `DATAHUB_VIDEO_DIR`, else a `video/` folder next to the app or in any parent
/// folder of the app or of the working folder (a checkout run with `cargo run`), else the macOS bundle's
/// `Contents/Resources/video`.
pub fn video_dir() -> Option<PathBuf> {
    let ok = |p: &Path| p.join("package.json").is_file() && p.join("src").join("recap").is_dir();
    if let Ok(p) = std::env::var("DATAHUB_VIDEO_DIR") {
        let p = PathBuf::from(p);
        if ok(&p) {
            return Some(p);
        }
    }
    let mut starts = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            starts.push(d.to_path_buf());
            starts.push(d.join("..").join("Resources"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for s in starts {
        let mut d = Some(s.as_path());
        for _ in 0..6 {
            let Some(here) = d else { break };
            let v = here.join("video");
            if ok(&v) {
                return Some(v);
            }
            d = here.parent();
        }
    }
    None
}

/// `npx` / `npm` as the system names them: Windows ships them as `.cmd` scripts.
pub fn node_tool(name: &str, os: &str) -> String {
    if os == "windows" { format!("{name}.cmd") } else { name.to_string() }
}

/// An installed Chrome or Edge: `DATAHUB_CHROME`, else the usual install places of this system.
pub fn chrome() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("DATAHUB_CHROME") {
        if Path::new(&p).is_file() {
            return Some(p.into());
        }
    }
    chrome_candidates(std::env::consts::OS, &|k| std::env::var(k).ok()).into_iter().find(|p| p.is_file())
}

pub fn chrome_candidates(os: &str, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    match os {
        "windows" => {
            let mut v = vec![];
            for k in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
                if let Some(b) = env(k) {
                    v.push(PathBuf::from(&b).join("Google").join("Chrome").join("Application").join("chrome.exe"));
                }
            }
            for k in ["ProgramFiles(x86)", "ProgramFiles"] {
                if let Some(b) = env(k) {
                    v.push(PathBuf::from(&b).join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
                }
            }
            v
        }
        "macos" => vec![PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")],
        _ => ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser"].iter().map(PathBuf::from).collect(),
    }
}

fn quiet(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up behind the app
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd;
}

/// What is missing before a video can be made, as one sentence for the card; None when ready.
pub fn missing() -> Option<String> {
    if video_dir().is_none() {
        return Some("The video project (the video folder of FootballDataHub) is not next to the app. Run Data Hub from the repository, or set DATAHUB_VIDEO_DIR to that folder, then reopen Data Hub.".into());
    }
    let mut c = Command::new("node");
    c.arg("--version").stdout(Stdio::piped()).stderr(Stdio::null());
    quiet(&mut c);
    let v = c.output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    match v {
        None => Some("Needs Node.js 20 or newer: install it from nodejs.org, then reopen Data Hub.".into()),
        Some(v) => {
            let major: u32 = v.trim_start_matches('v').split('.').next().and_then(|x| x.parse().ok()).unwrap_or(0);
            (major < 20).then(|| format!("Node.js {v} is too old: install version 20 or newer from nodejs.org."))
        }
    }
}

/// `missing()` for the card, which is drawn on every frame: asked once per run of the app, because it starts
/// `node`. Every fix it names needs the app reopened anyway.
pub fn missing_once() -> Option<String> {
    static ANSWER: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ANSWER.get_or_init(missing).clone()
}

/// Stops a child and what it started. On Windows `npx.cmd` is a shell around node: killing only the shell
/// leaves the render running.
fn stop(child: &mut std::process::Child) {
    if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/T", "/F", "/PID", &child.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
        quiet(&mut c);
        let _ = c.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Where the finished file goes.
pub fn out_path(root: &Path, match_id: &str, f: Format) -> PathBuf {
    root.join("videos").join(format!("{}_{}.mp4", match_id.replace(['/', ':', '\\'], "_"), f.suffix()))
}

/// "Rendered 120/1574, time remaining: 4m" -> 120/1574
pub fn parse_progress(line: &str) -> Option<(u32, u32)> {
    let i = line.find("Rendered ")?;
    let rest = &line[i + 9..];
    let (a, b) = rest.split_once('/')?;
    let n: u32 = a.trim().parse().ok()?;
    let m: u32 = b.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
    Some((n, m))
}

/// Whether a `recap_input.json` says how each shot was struck (foot, outcome, placement), which the 3D finishes use.
pub fn has_shot_detail(json: &str) -> bool {
    json.contains("\"outcome\"")
}

/// Makes the 3D video of a move from the action creator.
pub fn spawn_created(root: &Path, c: &matchhub::creator::Creation, format: Format, state: &Shared, ctx: &egui::Context) {
    let c = c.clone();
    start(root, &c.id.clone(), format, state, ctx, move |root, state, ctx| {
        if let Some(m) = missing() {
            return Err(m);
        }
        let props = matchhub::creator::dir(root).join(format!("{}.props", c.id));
        let v = matchhub::creator::props(&c, matchhub::creator::characters(root).as_ref());
        std::fs::create_dir_all(props.parent().unwrap()).and_then(|_| std::fs::write(&props, v.to_string())).map_err(|e| e.to_string())?;
        let r = render(root, &c.id, &props, if format == Format::Wide { "CreatedWide" } else { "Created" }, format, state, ctx);
        let _ = std::fs::remove_file(&props);
        r
    });
}

/// Starts the render unless a job is running. `packet` rebuilds the recap input when the match was built
/// before recap videos existed.
pub fn spawn(root: &Path, match_id: &str, match_dir: &Path, packet: Option<PathBuf>, format: Format, state: &Shared, ctx: &egui::Context) {
    let (id, dir) = (match_id.to_string(), match_dir.to_path_buf());
    start(root, match_id, format, state, ctx, move |root, state, ctx| run(root, &id, &dir, packet, format, state, ctx));
}

/// Runs a job on a worker thread, one at a time, and leaves its result in `state`.
fn start(root: &Path, id: &str, format: Format, state: &Shared, ctx: &egui::Context, job: impl FnOnce(&Path, &Shared, &egui::Context) -> Result<Option<PathBuf>, String> + Send + 'static) {
    {
        let mut g = state.lock().unwrap();
        if g.running {
            return;
        }
        *g = RecapState { running: true, match_id: id.to_string(), line: "Starting".into(), format, ..Default::default() };
    }
    let (state, ctx, root) = (state.clone(), ctx.clone(), root.to_path_buf());
    std::thread::spawn(move || {
        let result = job(&root, &state, &ctx);
        let mut g = state.lock().unwrap();
        g.running = false;
        match result {
            Ok(p) => g.done = p,
            Err(e) => g.error = Some(e),
        }
        ctx.request_repaint();
    });
}

fn say(state: &Shared, ctx: &egui::Context, line: &str, frac: f32) -> bool {
    let mut g = state.lock().unwrap();
    g.line = line.to_string();
    g.frac = frac;
    ctx.request_repaint();
    !g.cancel
}

/// Runs a child, streaming both pipes into the card; false when cancelled or it failed.
fn run_child(mut cmd: Command, state: &Shared, ctx: &egui::Context, progress: bool) -> Result<bool, String> {
    quiet(&mut cmd);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| format!("could not start {:?}: {e}", cmd.get_program()))?;
    let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let tail: Arc<Mutex<Vec<String>>> = Default::default();
    let pump = |r: Box<dyn std::io::Read + Send>, state: Shared, ctx: egui::Context, tail: Arc<Mutex<Vec<String>>>| {
        std::thread::spawn(move || {
            // Remotion redraws its progress line with \r: split on both
            let mut buf = BufReader::new(r);
            let mut acc = Vec::new();
            loop {
                let mut b = [0u8; 1];
                match std::io::Read::read(&mut buf, &mut b) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if b[0] == b'\n' || b[0] == b'\r' => {
                        let l = String::from_utf8_lossy(&acc).trim().to_string();
                        acc.clear();
                        if l.is_empty() {
                            continue;
                        }
                        let mut t = tail.lock().unwrap();
                        t.push(l.clone());
                        if t.len() > 12 {
                            t.remove(0);
                        }
                        drop(t);
                        let mut g = state.lock().unwrap();
                        if let (true, Some((n, m))) = (progress, parse_progress(&l)) {
                            g.frac = n as f32 / m.max(1) as f32;
                            g.line = format!("Rendering frame {n} of {m}");
                        } else if !progress || !l.to_lowercase().contains("memory") {
                            g.line = l.chars().take(120).collect();
                        }
                        ctx.request_repaint();
                    }
                    Ok(_) => acc.push(b[0]),
                }
            }
        })
    };
    let h1 = pump(Box::new(out), state.clone(), ctx.clone(), tail.clone());
    let h2 = pump(Box::new(err), state.clone(), ctx.clone(), tail.clone());
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            let _ = (h1.join(), h2.join());
            if !st.success() {
                let t = tail.lock().unwrap().iter().rev().take(3).cloned().collect::<Vec<_>>().join(" | ");
                return Err(format!("the render stopped ({st}): {t}"));
            }
            return Ok(true);
        }
        if state.lock().unwrap().cancel {
            stop(&mut child);
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn run(root: &Path, id: &str, dir: &Path, packet: Option<PathBuf>, format: Format, state: &Shared, ctx: &egui::Context) -> Result<Option<PathBuf>, String> {
    if let Some(m) = missing() {
        return Err(m);
    }
    let input = dir.join("recap_input.json");
    let old = std::fs::read_to_string(&input).ok().map(|s| !has_shot_detail(&s));
    // an input from before the 3D finishes still renders, with the foot and the placement guessed: rebuild it when we can
    if old != Some(false) && (old.is_none() || packet.is_some()) {
        let Some(p) = packet else {
            return Err("This match was built before recap videos: open it again from the league list to rebuild it.".into());
        };
        say(state, ctx, "Preparing the recap from the match data", 0.0);
        let opts = matchhub::BuildOptions { cache_dir: root.join("cache"), online: false, ..Default::default() };
        let o = matchhub::build(&matchhub::Input::Packet(p), &opts, &matchhub::embedded_models(), &mut |_, _| {}).map_err(|e| format!("{e:#}"))?;
        matchhub::recap::write(&o.m, &o.a, &o.theme, None, dir).map_err(|e| e.to_string())?;
    }
    // the portraits come in at render time, so a photo fetched after the match was built is used too
    let mut props = input.clone();
    if let Some(mut v) = std::fs::read(&input).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
        let known = matchhub::recap::add_looks(&mut v) + matchhub::recap::add_portraits(&mut v, &root.join("portraits"));
        // a look made in the character designer wins over both
        if known + matchhub::characters::apply(&mut v, &matchhub::characters::load(root)) > 0 {
            props = dir.join("recap_props.json");
            std::fs::write(&props, v.to_string()).map_err(|e| e.to_string())?;
        }
    }
    render(root, id, &props, format.composition(), format, state, ctx)
}

/// The packages of the video project, fetched by npm the first time; false when cancelled.
pub(crate) fn install_tools(video: &Path, state: &Shared, ctx: &egui::Context) -> Result<bool, String> {
    if video.join("node_modules").join("@remotion").is_dir() {
        return Ok(true);
    }
    if !say(state, ctx, "Installing the video tools (first time only, a few minutes)", 0.0) {
        return Ok(false);
    }
    let mut c = Command::new(node_tool("npm", std::env::consts::OS));
    c.args(["ci", "--no-audit", "--no-fund"]).current_dir(video);
    run_child(c, state, ctx, false)
}

/// Renders one composition of the video project with `props` into `<data>/videos`.
fn render(root: &Path, id: &str, props: &Path, composition: &str, format: Format, state: &Shared, ctx: &egui::Context) -> Result<Option<PathBuf>, String> {
    let video = video_dir().ok_or("The video project is not next to the app.")?;
    let os = std::env::consts::OS;
    if !install_tools(&video, state, ctx)? {
        return Ok(None);
    }
    let out = out_path(root, id, format);
    std::fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
    if !say(state, ctx, "Opening the renderer", 0.0) {
        return Ok(None);
    }
    let mut c = Command::new(node_tool("npx", os));
    c.args(["remotion", "render", "src/index.ts", composition])
        .arg(&out)
        .arg(format!("--props={}", props.display()))
        .args(["--gl=angle", "--timeout=240000", "--concurrency=50%"])
        .current_dir(&video);
    if let Some(ch) = chrome() {
        c.arg("--chrome-mode=chrome-for-testing").arg(format!("--browser-executable={}", ch.display()));
    }
    if !run_child(c, state, ctx, true)? {
        let _ = std::fs::remove_file(&out);
        return Ok(None);
    }
    Ok(Some(out))
}

/// Opens the finished video in the system's player.
pub fn play(path: &Path) -> bool {
    let mut c = match std::env::consts::OS {
        "windows" => {
            let mut c = Command::new("cmd");
            c.args(["/C", "start", ""]).arg(path);
            c
        }
        "macos" => {
            let mut c = Command::new("open");
            c.arg(path);
            c
        }
        _ => {
            let mut c = Command::new("xdg-open");
            c.arg(path);
            c
        }
    };
    quiet(&mut c);
    c.spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_lines() {
        assert_eq!(parse_progress("Rendered 120/1574, time remaining: 4m 3s"), Some((120, 1574)));
        assert_eq!(parse_progress("Rendered 60/60"), Some((60, 60)));
        assert_eq!(parse_progress("Encoded 48/60"), None);
    }
    #[test]
    fn old_inputs_are_noticed() {
        assert!(has_shot_detail(r#"{"kind":"shot","outcome":"goal","goal_u":0.2}"#));
        assert!(!has_shot_detail(r#"{"kind":"shot","goal":true}"#));
    }
    #[test]
    fn windows_paths() {
        assert_eq!(node_tool("npx", "windows"), "npx.cmd");
        assert_eq!(node_tool("npx", "macos"), "npx");
        let env = |k: &str| match k {
            "ProgramFiles" => Some(r"C:\Program Files".to_string()),
            "LOCALAPPDATA" => Some(r"C:\Users\me\AppData\Local".to_string()),
            _ => None,
        };
        let c = chrome_candidates("windows", &env);
        assert!(c[0].ends_with("chrome.exe") && c[0].starts_with(r"C:\Program Files"));
        assert!(c.iter().any(|p| p.ends_with("msedge.exe")));
        let o = out_path(Path::new("/d"), "ws:123", Format::Wide);
        assert!(o.ends_with("ws_123_wide.mp4"));
    }
}
