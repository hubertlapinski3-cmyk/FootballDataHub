//! Frame-time bench: runs the real `App` without a window on a season-sized catalog and prints, per screen,
//! the first frame after opening it, the median and slowest frame while scrolling, and whether it repaints when idle.
//!
//! usage: cargo run --release -p hub-app --example perf -- <data_dir with a built match> [matches]

use egui::{Event, Pos2, RawInput, Rect, Vec2};
use hub_app::{App, Screen, ViewerState};
use matchhub::catalog::League;
use std::sync::Arc;
use std::time::Instant;

struct Bench {
    ctx: egui::Context,
    app: App,
    time: f64,
}

impl Bench {
    /// One 60 Hz frame: milliseconds spent in the interface, in tessellation, the triangles, and the wish to repaint.
    fn frame(&mut self, events: Vec<Event>) -> (f64, f64, usize, bool) {
        self.time += 1.0 / 60.0;
        let k = 1.5;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(2560.0 / k, 1377.0 / k))), time: Some(self.time), events, ..Default::default() };
        self.ctx.set_pixels_per_point(k);
        let app = &mut self.app;
        let t = Instant::now();
        let out = self.ctx.run_ui(input, |ui| app.frame(ui));
        let ui_ms = t.elapsed().as_secs_f64() * 1e3;
        let again = out.viewport_output.values().any(|v| v.repaint_delay.as_millis() < 100);
        let t = Instant::now();
        let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let tes = t.elapsed().as_secs_f64() * 1e3;
        let tris = prims.iter().map(|p| if let egui::epaint::Primitive::Mesh(m) = &p.primitive { m.indices.len() / 3 } else { 0 }).sum();
        (ui_ms, tes, tris, again)
    }

    fn screen(&mut self, name: &str, s: Screen) {
        self.app.stack = vec![Screen::Home];
        for _ in 0..70 {
            self.frame(vec![]);
        }
        self.app.push(s);
        let first = self.frame(vec![]);
        let mut open = vec![];
        for _ in 0..60 {
            open.push(self.frame(vec![]));
        }
        let (mut idle, mut waits) = (0, 0);
        while idle < 40 {
            idle += 1;
            waits += self.frame(vec![]).3 as usize;
        }
        self.frame(vec![Event::PointerMoved(Pos2::new(900.0, 600.0))]);
        let mut v = vec![];
        for i in 0..120 {
            let d = if i < 90 { -40.0 } else { 120.0 };
            v.push(self.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, d), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown }]));
        }
        let tris = v.iter().map(|x| x.2).max().unwrap_or(0);
        let mut total: Vec<f64> = v.iter().map(|x| x.0 + x.1).collect();
        total.sort_by(f64::total_cmp);
        let worst_open = open.iter().map(|x| x.0 + x.1).fold(0.0, f64::max);
        println!("{name:<16} first {:>7.1} ms   opening max {:>6.1}   scroll median {:>6.2}   p95 {:>6.2}   max {:>6.1}   {:>7} tris   idle repaints {waits}/40", first.0 + first.1, worst_open, total[60], total[114], total[119], tris);
    }
}

/// A stand-in crest of the size Transfermarkt serves, so the first look at a club costs what it costs on a real device.
fn crest_file(root: &std::path::Path, club: &str) {
    let Some(id) = matchhub::crests::tm_id(club, None) else { return };
    let p = matchhub::crests::path(&root.join("crests"), id);
    if p.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(root.join("crests"));
    let img = image::RgbaImage::from_fn(420, 560, |x, y| {
        let d = ((x as f32 - 210.0) / 190.0).hypot((y as f32 - 280.0) / 260.0);
        if d < 1.0 { image::Rgba([(id * 37 % 200) as u8, (x % 256) as u8, (y % 256) as u8, 255]) } else { image::Rgba([0, 0, 0, 0]) }
    });
    let _ = img.save(p);
}

/// The fixture grown to a whole season: `n` league matches between real clubs and about 2,500 players.
fn grow(app: &mut App, n: usize) {
    let clubs: [(&str, [&str; 8]); 5] = [
        ("premier-league", ["Arsenal", "Liverpool", "Chelsea", "Everton", "Fulham", "Brentford", "Newcastle United", "Tottenham Hotspur"]),
        ("la-liga", ["Real Madrid", "Barcelona", "Sevilla", "Valencia", "Getafe", "Villarreal", "Real Betis", "Girona"]),
        ("bundesliga", ["Borussia Dortmund", "Bayern Munich", "RB Leipzig", "Bayer Leverkusen", "Freiburg", "Union Berlin", "Mainz 05", "Augsburg"]),
        ("serie-a", ["Inter", "Juventus", "AC Milan", "Napoli", "Roma", "Lazio", "Torino", "Udinese"]),
        ("ligue-1", ["Paris Saint-Germain", "Marseille", "Lyon", "Monaco", "Lille", "Nice", "Rennes", "Lens"]),
    ];
    if let Some(c) = app.data.catalog.as_mut() {
        let c = Arc::make_mut(c);
        for (slug, names) in clubs {
            let Some(l) = c.leagues.iter_mut().find(|l| l.slug == slug) else { continue };
            let base = l.matches[0].clone();
            l.matches = (0..n / 5)
                .map(|i| {
                    let mut m = base.clone();
                    m.id = format!("{slug}-{i}");
                    m.home = names[i % 8].into();
                    m.away = names[(i * 3 + 1 + i / 8) % 8].into();
                    m.date = format!("2026-{:02}-{:02}", 8 + i / 40, 1 + i % 28);
                    m
                })
                .collect();
            for t in names {
                crest_file(&app.root, t);
            }
            l.teams = names.iter().map(|s| s.to_string()).collect();
        }
    }
    if let Some(t) = app.data.team_rows.as_mut() {
        // an imported history: about 25 seasons of five leagues, two rows a match
        let t = Arc::make_mut(t);
        let base = t.rows.clone();
        for y in 0..25 {
            for r in base.iter().cycle().take(3600) {
                let mut r = r.clone();
                r.season = format!("{}-{:02}", 2000 + y, (y + 1) % 100);
                t.rows.push(r);
            }
        }
    }
    if let Some(ix) = app.data.index.as_mut() {
        let ix = Arc::make_mut(ix);
        let base = ix.players.clone();
        let mut id = 10_000_000;
        while ix.players.len() < 2500 {
            for p in &base {
                let mut p = p.clone();
                id += 1;
                p.id = id;
                // a real season row carries a few hundred action positions
                p.actions = (0..300).map(|k| [(k % 100) as f32, (k * 7 % 100) as f32]).collect();
                ix.players.push(p);
            }
        }
    }
}

fn main() {
    let mut a = std::env::args().skip(1);
    let root = std::path::PathBuf::from(a.next().expect("data dir"));
    let n = a.next().and_then(|v| v.parse().ok()).unwrap_or(743);
    let ctx = egui::Context::default();
    let t = Instant::now();
    let mut app = App::new(&ctx, root);
    println!("start {:.0} ms, {} built matches", t.elapsed().as_secs_f64() * 1e3, app.lib.entries.len());
    app.data.refresh_started = true;
    app.prefs.last_weekly = "2026-11-24".into();
    app.data.today = chrono::NaiveDate::from_ymd_opt(2026, 12, 1);
    grow(&mut app, n);
    let mut b = Bench { ctx, app, time: 100.0 };
    let only = std::env::var("ONLY").unwrap_or_default();
    let board = |id: &str| Screen::Viewer { m: 0, board: id.into() };
    let team = Screen::Team { league: League::TOP5[0].slug().into(), team: b.app.data.team_rows.as_ref().and_then(|t| t.rows.iter().find(|r| r.league == "premier-league").map(|r| r.team.clone())).unwrap_or_default() };
    b.app.data.league = 1;
    for (name, s) in [("Home", Screen::Settings), ("Matches", Screen::Matches), ("Hub", Screen::Hub(0)), ("Hub again", Screen::Hub(0)), ("Shot map", board("07_shot_map_home")), ("Pass network", board("10_pass_network_home_h1")), ("Report", Screen::Report(0)), ("Scout", Screen::Scout), ("Tables", Screen::Table), ("Team", team), ("BVB", Screen::Bvb), ("Fantasy", Screen::Fantasy), ("Compare", Screen::Compare), ("Settings", Screen::Settings)] {
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        b.app.viewer = ViewerState::fresh(b.time);
        b.screen(name, if name == "Home" { Screen::Home } else { s });
    }
}
