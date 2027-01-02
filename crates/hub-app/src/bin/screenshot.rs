//! Headless screenshot harness: runs the real App UI through egui without a GPU
//! and rasterises the tessellated meshes in software. Used to verify every screen.
//!
//! usage: screenshot <data_dir> <out_dir> [whoscored_file]

use egui::epaint::{ClippedPrimitive, ImageDelta, Primitive};
use egui::{Color32, ImageData, Pos2, RawInput, Rect, TextureId, Vec2};
use hub_app::library::{self, Source};
use hub_app::{App, Screen};
use std::collections::HashMap;
use std::path::PathBuf;

struct Tex {
    w: usize,
    h: usize,
    px: Vec<Color32>,
}

fn apply_delta(texs: &mut HashMap<TextureId, Tex>, id: TextureId, d: &ImageDelta) {
    let img = match &d.image {
        ImageData::Color(c) => c.clone(),
    };
    let (w, h) = (img.size[0], img.size[1]);
    match d.pos {
        None => {
            texs.insert(id, Tex { w, h, px: img.pixels.clone() });
        }
        Some([x0, y0]) => {
            if let Some(t) = texs.get_mut(&id) {
                for y in 0..h {
                    for x in 0..w {
                        let (tx, ty) = (x0 + x, y0 + y);
                        if tx < t.w && ty < t.h {
                            t.px[ty * t.w + tx] = img.pixels[y * w + x];
                        }
                    }
                }
            }
        }
    }
}

fn sample(t: &Tex, u: f32, v: f32) -> [f32; 4] {
    let x = (u * t.w as f32 - 0.5).clamp(0.0, (t.w - 1) as f32);
    let y = (v * t.h as f32 - 0.5).clamp(0.0, (t.h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(t.w - 1), (y0 + 1).min(t.h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let g = |xx: usize, yy: usize| {
        let c = t.px[yy * t.w + xx];
        [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32]
    };
    let (a, b, c, d) = (g(x0, y0), g(x1, y0), g(x0, y1), g(x1, y1));
    let mut o = [0.0; 4];
    for i in 0..4 {
        o[i] = (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy;
    }
    o
}

fn raster(prims: &[ClippedPrimitive], texs: &HashMap<TextureId, Tex>, w: usize, h: usize, ppp: f32) -> Vec<u8> {
    let mut buf = vec![[0.0f32; 4]; w * h];
    for cp in prims {
        let Primitive::Mesh(mesh) = &cp.primitive else { continue };
        let Some(tex) = texs.get(&mesh.texture_id) else { continue };
        let clip = Rect::from_min_max(cp.clip_rect.min * ppp, cp.clip_rect.max * ppp);
        for tri in mesh.indices.chunks(3) {
            let v = [&mesh.vertices[tri[0] as usize], &mesh.vertices[tri[1] as usize], &mesh.vertices[tri[2] as usize]];
            let p: Vec<Pos2> = v.iter().map(|x| (x.pos.to_vec2() * ppp).to_pos2()).collect();
            let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
            if area.abs() < 1e-6 {
                continue;
            }
            let minx = p.iter().map(|q| q.x).fold(f32::MAX, f32::min).max(clip.min.x).max(0.0).floor() as i32;
            let maxx = p.iter().map(|q| q.x).fold(f32::MIN, f32::max).min(clip.max.x).min(w as f32).ceil() as i32;
            let miny = p.iter().map(|q| q.y).fold(f32::MAX, f32::min).max(clip.min.y).max(0.0).floor() as i32;
            let maxy = p.iter().map(|q| q.y).fold(f32::MIN, f32::max).min(clip.max.y).min(h as f32).ceil() as i32;
            for y in miny..maxy {
                for x in minx..maxx {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = ((p[1].x - px) * (p[2].y - py) - (p[2].x - px) * (p[1].y - py)) / area;
                    let w1 = ((p[2].x - px) * (p[0].y - py) - (p[0].x - px) * (p[2].y - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x;
                    let vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                    let s = sample(tex, u, vv);
                    let mut c = [0.0f32; 4];
                    for i in 0..4 {
                        let vc = [v[0].color, v[1].color, v[2].color].map(|k| [k.r(), k.g(), k.b(), k.a()][i] as f32);
                        let col = w0 * vc[0] + w1 * vc[1] + w2 * vc[2];
                        c[i] = col / 255.0 * s[i] / 255.0; // premultiplied * premultiplied
                    }
                    let d = &mut buf[y as usize * w + x as usize];
                    for i in 0..4 {
                        d[i] = c[i] + d[i] * (1.0 - c[3]);
                    }
                }
            }
        }
    }
    buf.iter().flat_map(|c| {
        let a = c[3].max(1e-6);
        [(c[0] / a.max(1.0) * 255.0).min(255.0) as u8, (c[1] / a.max(1.0) * 255.0).min(255.0) as u8, (c[2] / a.max(1.0) * 255.0).min(255.0) as u8, 255]
    }).collect()
}

struct Harness {
    time: f64,
    ctx: egui::Context,
    app: App,
    texs: HashMap<TextureId, Tex>,
    size: Vec2,
    ppp: f32,
}

impl Harness {
    fn step(&mut self, events: Vec<egui::Event>) -> Vec<ClippedPrimitive> {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        self.ctx.set_pixels_per_point(self.ppp);
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.frame(ui));
        for (id, ds) in &out.textures_delta.set {
            for d in ds.iter() {
                apply_delta(&mut self.texs, *id, d);
            }
        }
        for id in &out.textures_delta.free {
            self.texs.remove(id);
        }
        out.textures_delta.clear();
        self.ctx.tessellate(out.shapes, out.pixels_per_point)
    }
    /// Run frames until background rasterisation settles, then capture.
    fn shot(&mut self, path: &str, scroll: f32) {
        for _ in 0..3 {
            self.step(vec![]);
        }
        for _ in 0..200 {
            self.step(vec![]);
            if !self.app.raster.is_pending() && !self.app.hub_pending() && !self.app.scenes.is_pending() && !self.app.creator.pending() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if scroll != 0.0 {
            self.step(vec![egui::Event::PointerMoved(Pos2::new(200.0, 500.0))]);
            for _ in 0..6 {
                self.step(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, -scroll / 6.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown }]);
            }
            for _ in 0..200 {
                self.step(vec![]);
                if !self.app.raster.is_pending() && !self.app.hub_pending() && !self.app.scenes.is_pending() && !self.app.creator.pending() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        let prims = self.step(vec![]);
        let (w, h) = ((self.size.x * self.ppp) as usize, (self.size.y * self.ppp) as usize);
        let px = raster(&prims, &self.texs, w, h, self.ppp);
        image::save_buffer(path, &px, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
        eprintln!("wrote {path}");
    }
}

/// The other two pages of the hub: a goal replay stopped just before the ball goes in, and the board gallery.
fn hub_pages(h: &mut Harness, o: &dyn Fn(&str) -> String) {
    h.app.hub_tab = hub_app::screens::HubTab::Goals;
    let t = h.app.hub_data.as_ref().and_then(|d| d.2.get()).and_then(|d| d.plays.first()).map(|p| p.hit_t - 0.1).unwrap_or(0.0);
    h.app.goal_play.t = t;
    h.app.goal_play.playing = false;
    h.shot(&o("3c_hub_goals.png"), 0.0);
    h.app.hub_tab = hub_app::screens::HubTab::Boards;
    h.shot(&o("3d_hub_boards.png"), 0.0);
    h.app.hub_tab = hub_app::screens::HubTab::Overview;
    if let Ok(want) = std::env::var("SHOT_STATS") {
        stats_pages(h, o, &want);
    }
}

/// Every view of the stats board (SHOT_STATS=1, or a list of view keys).
fn stats_pages(h: &mut Harness, o: &dyn Fn(&str) -> String, want: &str) {
    let Some(d) = h.app.hub_data.as_ref().and_then(|d| d.2.get()) else { return };
    let keys: Vec<&'static str> = d.stats.views.iter().map(|v| v.key).filter(|k| want == "1" || want.split(',').any(|w| w == *k)).collect();
    h.app.hub_tab = hub_app::screens::HubTab::Boards;
    for (i, k) in keys.into_iter().enumerate() {
        h.app.stats.open(k);
        h.shot(&o(&format!("stats_{i:02}_{k}.png")), 0.0);
    }
    // one team, the time line at the hour, the pointer on the middle of the board
    h.app.stats.open(if want == "1" { "defending" } else { "shots" });
    h.app.stats.side = Some(0);
    h.app.stats.t = Some(60.0);
    h.step(vec![]);
    if let Some(r) = h.app.stats.board {
        h.step(vec![egui::Event::PointerMoved(r.center())]);
    }
    h.shot(&o("stats_99_minute_60.png"), 0.0);
    h.app.stats.reset();
    h.app.hub_tab = hub_app::screens::HubTab::Overview;
}

/// The action creator: a step chosen, a player chosen, the teams and the video page.
fn creator_pages(h: &mut Harness, o: &dyn Fn(&str) -> String) {
    use hub_app::screens::Sel;
    h.app.stack = vec![Screen::Home, Screen::Creator];
    h.step(vec![]);
    h.app.creator.sel = Sel::Step(4);
    h.app.creator.t = 1.9;
    h.shot(&o("30_creator_shot.png"), 0.0);
    h.app.creator.sel = Sel::Player("h10".into());
    h.app.creator.t = 0.0;
    h.shot(&o("31_creator_player.png"), 0.0);
    h.app.creator.tab = 1;
    h.shot(&o("32_creator_teams.png"), 0.0);
    h.app.creator.tab = 2;
    h.shot(&o("33_creator_video.png"), 0.0);
}

/// SHOT_FANTASY=1: Fantasy with the bundled official snapshot. The match data behind it is invented (the event counts follow
/// the official average of each player), so the projections in these pictures are for the layout only.
fn fantasy_pages(h: &mut Harness, o: &dyn Fn(&str) -> String) {
    use matchhub::fantasy::{self as fx, Src};
    use matchhub::fantasy_official as fo;
    let sheet = fo::PriceSheet::bundled().unwrap();
    let none = fx::PlayerSeason { id: 0, name: String::new(), short: String::new(), team: String::new(), club: String::new(), pos: fx::Pos::MID, matches: 0, minutes: 0.0, tally: [0; Src::COUNT], extras: fx::Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: 0.0, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: 0.0, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: fx::Evidence::Events, model: None };
    let mut players = vec![];
    for (i, r) in sheet.rows.iter().enumerate().filter(|(i, r)| i % 9 != 4 && !r.club.is_empty() && r.appearances(14).is_some_and(|n| n > 0)) {
        let n = r.appearances(14).unwrap();
        let k = (r.avg.unwrap() / 25).max(0) as u32;
        let mut t: fx::Tally = [0; Src::COUNT];
        for (s, v) in [(Src::PlayingTime, 1), (Src::Recovery, 2 + k / 2), (Src::GroundDuel, 2 + k / 3), (Src::FinalThirdPass, 6 + 2 * k), (Src::MiddleThirdPass, 12 + k), (Src::MisplacedPass, 5), (Src::AerialWon, 1 + k / 4), (Src::AerialLost, 1), (Src::GoalConceded, 1)] {
            t[s as usize] = n * v;
        }
        let att = matches!(r.pos, fx::Pos::MID | fx::Pos::FOR) as u32;
        t[Src::ShotOnTarget as usize] = att * n * k / 8;
        t[Src::Goal as usize] = att * n * k / 30;
        t[Src::DirectAssist as usize] = att * n * k / 40;
        t[Src::CleanSheet as usize] = (1 - att) * n / 4;
        let short = r.name.split_whitespace().last().unwrap().to_string();
        let mut p = fx::PlayerSeason { id: 500_000 + i as u64, name: r.name.clone(), short, team: r.club.clone(), club: fo::club_key(&r.club), pos: r.pos, matches: n, minutes: n as f64 * (55.0 + (i % 5) as f64 * 8.0), tally: t, xg: t[Src::Goal as usize] as f64 * 0.9, xa: t[Src::DirectAssist as usize] as f64 * 1.1, ..none.clone() };
        let per = fx::points_of(&p.tally, p.pos) as f64 / n as f64;
        p.log = (0..n.min(5)).map(|j| (format!("2026-12-{:02}", j + 1), (per * (0.8 + 0.1 * ((j as usize + i) % 5) as f64)) as i32)).collect();
        players.push(p);
    }
    let clubs: std::collections::BTreeSet<String> = players.iter().map(|p| p.club.clone()).collect();
    let strengths = clubs.iter().enumerate().map(|(i, c)| (c.clone(), fx::Strength { matches: 14, xg_90: 1.0 + 0.07 * i as f64, xga_90: 2.1 - 0.06 * i as f64 })).collect();
    h.app.data.feeds = None;
    h.app.fantasy.plan_wait = true;
    h.app.fantasy.clock = Some("2027-01-02T12:00:00Z".parse().unwrap());
    h.app.stack = vec![Screen::Home, Screen::Fantasy];
    // nothing but the snapshot: no match on the device yet
    h.app.fantasy_set(vec![], Default::default(), 0);
    h.shot(&o("40_fantasy_no_matches.png"), 0.0);
    h.app.fantasy_set(players, strengths, 126);
    h.shot(&o("41_fantasy_team.png"), 0.0);
    h.shot(&o("41b_fantasy_squad.png"), 800.0);
    let bench = h.app.fantasy.keep.squad.iter().copied().find(|i| !h.app.fantasy.keep.xi.contains(i) && h.app.fantasy.rated.iter().any(|p| p.id == *i && p.pos == fx::Pos::MID)).unwrap();
    h.app.fantasy_sub(bench);
    h.shot(&o("41c_fantasy_substitute.png"), 0.0);
    h.app.fantasy_sub(bench);
    h.app.fantasy.past = Some(13);
    h.shot(&o("41d_fantasy_past.png"), 0.0);
    h.app.fantasy.past = None;
    h.app.fantasy.tab = 1;
    h.shot(&o("42_fantasy_transfers.png"), 0.0);
    h.app.fantasy.market.open = true;
    h.shot(&o("42b_fantasy_filter.png"), 0.0);
    h.shot(&o("42c_fantasy_filter_clubs.png"), 700.0);
    h.app.fantasy.market.open = false;
    let name = |h: &Harness, n: &str| h.app.fantasy.rated.iter().find(|p| p.name.ends_with(n)).unwrap().id;
    let (sold, bought) = (name(h, "Eggestein"), name(h, "Kimmich"));
    h.app.fantasy_trade(sold);
    h.app.fantasy_trade(bought);
    h.shot(&o("42d_fantasy_draft.png"), 0.0);
    h.app.fantasy.tab = 0;
    for n in ["Banzuzi", "Maza"] {
        let id = name(h, n);
        h.app.fantasy_sub(id);
    }
    h.shot(&o("42e_fantasy_team_open.png"), 0.0);
    h.app.fantasy.keep.draft = None;
    h.app.fantasy.selected = h.app.fantasy.keep.stars.get(1).copied();
    h.shot(&o("43_fantasy_player.png"), 0.0);
    h.shot(&o("43b_fantasy_player_lower.png"), 700.0);
    h.app.fantasy.selected = None;
    h.app.fantasy.tab = 2;
    h.app.fantasy.show_sources = true;
    h.shot(&o("44_fantasy_plan.png"), 0.0);
    h.shot(&o("44b_fantasy_plan_lower.png"), 1500.0);
    h.app.fantasy.show_sources = false;
    h.app.fantasy.tab = 3;
    h.shot(&o("45_fantasy_best_buys.png"), 0.0);
    h.shot(&o("45b_fantasy_table.png"), 1900.0);
    // after the deadline the snapshot must look old
    h.app.fantasy.clock = Some("2027-01-09T12:00:00Z".parse().unwrap());
    h.app.fantasy.tab = 0;
    h.shot(&o("47_fantasy_stale.png"), 0.0);
    // no snapshot at all, and no matches either
    h.app.fantasy.sheet = None;
    h.app.fantasy.team_sheet = None;
    h.app.fantasy_set(vec![], Default::default(), 0);
    h.app.fantasy.min_minutes = 451.0;
    h.shot(&o("46_fantasy_empty.png"), 0.0);
}

fn rename_dortmund(app: &mut App) {
    if let Some(cat) = app.data.catalog.as_mut() {
        let cat = std::sync::Arc::make_mut(cat);
        for l in cat.leagues.iter_mut().filter(|l| l.slug == "bundesliga" || l.slug == "champions-league") {
            for t in l.teams.iter_mut() {
                if t == "Alder Rovers" { *t = "Borussia Dortmund".into(); }
            }
            for m in l.matches.iter_mut() {
                if m.home == "Alder Rovers" { m.home = "Borussia Dortmund".into(); m.home_short = "BVB".into(); }
                if m.away == "Alder Rovers" { m.away = "Borussia Dortmund".into(); m.away_short = "BVB".into(); }
            }
        }
    }
    if let Some(tm) = app.data.team_rows.as_mut() {
        let tm = std::sync::Arc::make_mut(tm);
        for r in tm.rows.iter_mut().filter(|r| r.league == "bundesliga" || r.league == "champions-league") {
            if r.team == "Alder Rovers" { r.team = "Borussia Dortmund".into(); }
            if r.opp == "Alder Rovers" { r.opp = "Borussia Dortmund".into(); }
        }
    }
    if let Some(ix) = app.data.index.as_mut() {
        let ix = std::sync::Arc::make_mut(ix);
        for p in ix.players.iter_mut().filter(|p| p.league == "bundesliga") {
            if p.team == "Alder Rovers" { p.team = "Borussia Dortmund".into(); }
        }
    }
}

/// SHOT_PLAYERS=1: Tables > Players and Charts with the sample leagues. The counts the sample lacks are invented.
fn player_pages(h: &mut Harness, o: &dyn Fn(&str) -> String) {
    use matchhub::player_table as pt;
    h.app.data.feeds = None;
    h.app.stack = vec![Screen::Home, Screen::Table];
    h.app.data.p_ui.page = 1;
    h.shot(&o("50_players_old_data.png"), 0.0);
    let ps = std::sync::Arc::make_mut(h.app.data.players.as_mut().unwrap());
    for (i, p) in ps.players.iter_mut().enumerate() {
        let n = p.matches as f32;
        let m = |l: &str| p.sum[matchhub::catalog::metric_index(l).unwrap()];
        let v = ((i * 7) % 5) as f32;
        p.extra = pt::EXTRAS.iter().map(|e| match *e {
            "Assists" => (m("Inferred xA") * (0.6 + 0.2 * v)).round(),
            "Shots on target" => (m("Shots") * 0.35).round().max(m("Goals")),
            "Passes completed" => (m("Passes") * m("Completion")).round(),
            "Take-ons tried" => (m("Take-ons won") * (1.4 + 0.2 * v)).round(),
            "Aerials contested" => (m("Aerials won") * (1.5 + 0.2 * v)).round(),
            "Yellow cards" => (v / 2.0).floor(),
            "Red cards" => (i % 31 == 0) as u32 as f32,
            _ => (n * (0.4 + 0.5 * v)).round(),
        }).collect();
    }
    h.shot(&o("51_players_total.png"), 0.0);
    h.shot(&o("52_players_scrolled.png"), 700.0);
    h.app.data.p_ui.per90 = true;
    h.app.data.p_ui.group = 2;
    h.app.data.p_ui.sort = "Tackles won";
    h.app.data.p_ui.league.clear();
    h.shot(&o("53_players_all_per90.png"), 0.0);
    h.app.data.p_ui.league = "bundesliga".into();
    h.app.data.p_ui.page = 2;
    h.app.data.p_ui.per90 = false;
    let p = h.app.data.players.as_ref().unwrap().players.iter().filter(|p| p.league == "bundesliga").max_by(|a, b| a.sum[2].total_cmp(&b.sum[2])).map(|p| (p.league.clone(), p.id));
    h.app.data.p_ui.picked = p;
    h.shot(&o("54_charts.png"), 0.0);
    h.shot(&o("55_charts_lower.png"), 800.0);
    h.shot(&o("55b_charts_end.png"), 3000.0);
    // as many players as a real league has
    let ps = std::sync::Arc::make_mut(h.app.data.players.as_mut().unwrap());
    let more: Vec<_> = (1..7u64).flat_map(|n| ps.players.iter().filter(|p| p.league == "bundesliga").enumerate().map(move |(i, p)| {
        let mut q = p.clone();
        q.id += n * 1_000_000;
        let k = 0.4 + ((i as u64 * 13 + n * 29) % 37) as f32 / 12.0;
        q.sum.iter_mut().for_each(|v| *v = *v * k);
        q.sum[0] = (q.sum[2] * (0.5 + ((i as u64 + n) % 7) as f32 / 5.0)).round();
        q
    }).collect::<Vec<_>>()).collect();
    ps.players.extend(more);
    h.app.data.p_ui.picked = None;
    h.app.data.p_ui.query = "okafor".into();
    h.shot(&o("55c_charts_dense.png"), -3000.0);
    h.shot(&o("55d_charts_dense.png"), 300.0);
    h.app.data.p_ui.query.clear();
    for (i, (x, y)) in [("Dispossessed", "Progressive actions"), ("Pass completion", "Passes"), ("Goals minus xG", "Shots")].into_iter().enumerate() {
        (h.app.data.p_ui.x, h.app.data.p_ui.y) = (x, y);
        h.shot(&o(&format!("55e_charts_{i}.png")), 300.0);
    }
    (h.app.data.p_ui.x, h.app.data.p_ui.y) = ("xG", "Goals");
    h.app.data.p_ui.league.clear();
    h.app.data.p_ui.per90 = true;
    h.shot(&o("56_charts_leagues.png"), 0.0);
    h.app.data.p_ui.query = "zzz".into();
    h.app.data.p_ui.page = 1;
    h.shot(&o("57_players_none.png"), 0.0);
}

/// SHOT_PHONE=1: the Android version: before the first fetch, while it runs, after a stop, and the screens it has.
fn phone_pages(h: &mut Harness, o: &dyn Fn(&str) -> String) {
    use hub_app::data::Task;
    let shot = |h: &mut Harness, name: &str, t: Task, y: f32| {
        *h.app.data.task.lock().unwrap() = t;
        h.shot(&o(name), y);
    };
    h.app.data.catalog = None;
    h.app.data.index = None;
    h.app.prefs.last_weekly.clear();
    h.app.stack = vec![Screen::Home];
    shot(h, "phone_1_first.png", Task::default(), 0.0);
    h.app.data.reload();
    let running = Task { running: true, kind: hub_app::phone_ingest::KIND.into(), done: 37, total: 412, label: "Bundesliga · 12 Dec · about 48 min left".into(), ..Default::default() };
    shot(h, "phone_2_running.png", running, 0.0);
    let stopped = Task { summary: Some("37 new matches · 120 already here".into()), error: Some("www.whoscored.com blocked the request with Cloudflare's bot check.".into()), ..Default::default() };
    shot(h, "phone_3_stopped.png", stopped, 0.0);
    h.app.settings_tab = 1;
    h.app.stack = vec![Screen::Home, Screen::Settings];
    shot(h, "phone_4_settings.png", Task::default(), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Matches];
    h.app.data.league = 1;
    shot(h, "phone_5_matches.png", Task::default(), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Hub(0)];
    shot(h, "phone_6_hub_end.png", Task::default(), 9000.0);
    h.size = Vec2::new(915.0, 412.0);
    h.app.stack = vec![Screen::Home];
    shot(h, "phone_7_landscape.png", Task::default(), 0.0);
}

fn main() {
    let phone = std::env::var("SHOT_PHONE").is_ok();
    hub_app::pretend_phone(phone);
    let args: Vec<String> = std::env::args().collect();
    let root = PathBuf::from(args.get(1).cloned().unwrap_or("shot_data".into()));
    let out = PathBuf::from(args.get(2).cloned().unwrap_or("shots".into()));
    std::fs::create_dir_all(&out).unwrap();
    let ctx = egui::Context::default();
    // the bundled multi-league fixture stands in for the published catalog and scouting index (no network)
    let store = if phone { "ingest/data" } else { "catalog" };
    std::fs::create_dir_all(root.join(store)).unwrap();
    // a real catalog already on disk wins: the hub needs it to find the packet of a real match
    if !root.join(store).join("catalog.json").exists() {
        std::fs::write(root.join(store).join("catalog.json"), include_bytes!("../../../hub-core/tests/fixtures/scout/catalog.json")).unwrap();
    }
    std::fs::write(root.join(store).join("team_matches.json"), include_bytes!("../../../hub-core/tests/fixtures/scout/team_matches.json")).unwrap();
    std::fs::write(root.join(store).join("team_matches_history.json.gz"), include_bytes!("../../../hub-core/tests/fixtures/scout/team_matches_history.json.gz")).unwrap();
    std::fs::write(root.join(store).join("scout_index.json"), include_bytes!("../../../hub-core/tests/fixtures/scout/scout_index.json")).unwrap();
    std::fs::write(root.join(store).join("scout_index_champions-league.json"), include_bytes!("../../../hub-core/tests/fixtures/scout/scout_index_champions-league.json")).unwrap();
    let mut app = App::new(&ctx, root.clone());
    app.data.refresh_started = true;
    // Tuesday 1 Dec 2026, a week after the last update: the weekly update is due
    app.prefs.relay_repo = "owner/repo".into();
    app.data.today = chrono::NaiveDate::from_ymd_opt(2026, 12, 1);
    app.prefs.last_weekly = "2026-11-24".into();
    if app.lib.entries.is_empty() {
        eprintln!("building sample match…");
        library::build_match(&root, Source::Sample, false, None, None, Default::default()).expect("sample build");
        if let Some(ws) = args.get(3) {
            eprintln!("building WhoScored match…");
            library::build_match(&root, Source::WhoScored(ws.clone()), false, None, None, Default::default()).expect("ws build");
        }
        app.lib.reload();
    }
    // SHOT_PRESET: a MacBook window in points (rendered at 2x, so the PNG has the panel's native pixels):
    // mbp14 1512x982 (3024x1964), mbp16 1728x1117 (3456x2234), mbp13 1280x800 (2560x1600), mbp15 1440x900 (2880x1800)
    let (pw, ph): (Option<f32>, Option<f32>) = match std::env::var("SHOT_PRESET").as_deref() {
        Ok("mbp14") => (Some(1512.0), Some(982.0)),
        Ok("mbp16") => (Some(1728.0), Some(1117.0)),
        Ok("mbp13") => (Some(1280.0), Some(800.0)),
        Ok("mbp15") => (Some(1440.0), Some(900.0)),
        // a maximised window on a 2560 x 1440 monitor at 100 % scaling, enlarged by layout::auto_scale
        Ok("win1440") => (Some(2560.0 / hub_app::layout::auto_scale(2560.0, 1377.0)), Some(1377.0 / hub_app::layout::auto_scale(2560.0, 1377.0))),
        _ => (None, None),
    };
    let w: f32 = pw.unwrap_or_else(|| std::env::var("SHOT_W").ok().and_then(|v| v.parse().ok()).unwrap_or(412.0));
    let shot_h: f32 = ph.unwrap_or_else(|| std::env::var("SHOT_H").ok().and_then(|v| v.parse().ok()).unwrap_or(915.0));
    let mut app = app;
    if let Ok(t) = std::env::var("THEME") {
        app.prefs.theme = t;
    }
    if let Some(t) = std::env::var("TEXT_SCALE").ok().and_then(|v| v.parse().ok()) {
        app.prefs.text_scale = t;
    }
    rename_dortmund(&mut app);
    let mut h = Harness { time: 100.0, ctx, app, texs: HashMap::new(), size: Vec2::new(w, shot_h), ppp: std::env::var("SHOT_PPP").ok().and_then(|v| v.parse().ok()).unwrap_or(if std::env::var("SHOT_PRESET").as_deref() == Ok("win1440") { hub_app::layout::auto_scale(2560.0, 1377.0) } else { 2.0 }) };
    let o = |n: &str| out.join(n).display().to_string();
    // SHOT_MATCH=<id prefix>: shoot that built match instead of the first one
    let sample = match std::env::var("SHOT_MATCH") {
        Ok(id) => h.app.lib.entries.iter().position(|e| e.s.id.starts_with(id.as_str())).unwrap_or(0),
        Err(_) => h.app.lib.entries.iter().position(|e| e.s.source == "statsbomb").unwrap_or(0),
    };

    // BOARDS=id1,id2: render those boards whole (viewer, tall phone window, or the SHOT_PRESET window) and stop
    if let Ok(ids) = std::env::var("BOARDS") {
        for id in ids.split(',') {
            let meta = h.app.lib.entries[sample].s.boards.iter().find(|b| b.id == id).cloned();
            let Some(meta) = meta else { continue };
if pw.is_none() {
                h.size = Vec2::new(412.0, (412.0 * (meta.height / meta.width) as f32 + 300.0).min(4000.0));
            }
            h.app.stack = vec![Screen::Home, Screen::Hub(sample), Screen::Viewer { m: sample, board: id.into() }];
            h.app.viewer = hub_app::ViewerState::fresh(-10.0);
            h.shot(&o(&format!("board_{id}.png")), 0.0);
        }
        return;
    }
    // SHOT_PHONE=all: every screen as the phone shows it; any other value: the fetch
    if phone && std::env::var("SHOT_PHONE").as_deref() != Ok("all") {
        return phone_pages(&mut h, &o);
    }
    // SHOT_ONLY_HUB=1: just the match hub, for design checks against a real packet
    if std::env::var("SHOT_ONLY_HUB").is_ok() {
        h.app.stack = vec![Screen::Home, Screen::Hub(sample)];
        h.shot(&o("3_hub.png"), 0.0);
        h.shot(&o("3b_hub_scrolled.png"), 1500.0);
        hub_pages(&mut h, &o);
        return;
    }
    // SHOT_CLIPS=<recording>: the Match clips card, before, with the moments found, and after cutting them
    #[cfg(not(target_os = "android"))]
    if let Ok(video) = std::env::var("SHOT_CLIPS") {
        use hub_app::match_clips;
        let e = h.app.lib.entries[sample].clone();
        h.app.stack = vec![Screen::Home, Screen::Hub(sample)];
        // tall enough to show the card without scrolling
        h.size.y = 3000.0;
        h.shot(&o("clips_1.png"), 0.0);
        let form = match_clips::Form { match_id: e.s.id.clone(), path: video, ..Default::default() };
        let (job, ctx, root) = (h.app.clips_job.clone(), h.ctx.clone(), h.app.root.clone());
        let wait = || {
            while job.lock().unwrap().running {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        };
        match_clips::find(&mut job.lock().unwrap(), &job, &form, e.dir.join(hub_app::library::PACKET_FILE), &ctx);
        wait();
        h.app.clips_form = form;
        h.shot(&o("clips_2.png"), 0.0);
        match_clips::cut(&mut job.lock().unwrap(), &job, Default::default(), match_clips::out_dir(&root, &e.s.id), &ctx);
        wait();
        h.shot(&o("clips_3.png"), 0.0);
        return;
    }
    // SHOT_CREATOR=1: just the action creator
    if std::env::var("SHOT_FANTASY").is_ok() {
        fantasy_pages(&mut h, &o);
        return;
    }
    if std::env::var("SHOT_PLAYERS").is_ok() {
        player_pages(&mut h, &o);
        return;
    }
    if std::env::var("SHOT_CREATOR").is_ok() {
        creator_pages(&mut h, &o);
        return;
    }
    h.app.stack = vec![Screen::Onboarding];
    h.shot(&o("1_onboarding.png"), 0.0);
    if phone {
        h.app.stack = vec![Screen::Home, Screen::Settings];
        for (tab, name) in ["a_settings_look.png", "b_settings_data.png", "c_settings_storage.png"].into_iter().enumerate() {
            h.app.settings_tab = tab;
            h.shot(&o(name), 0.0);
        }
        h.app.settings_tab = 0;
    }
    h.app.stack = vec![Screen::Home];
    h.shot(&o("2_home.png"), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Hub(sample)];
    h.shot(&o("3_hub.png"), 0.0);
    h.shot(&o("3b_hub_scrolled.png"), 1400.0);
    hub_pages(&mut h, &o);
    h.app.stack = vec![Screen::Home, Screen::Hub(sample), Screen::Viewer { m: sample, board: "08_box_entries_home".into() }];
    h.app.viewer = hub_app::ViewerState::fresh(-10.0);
    h.shot(&o("4_viewer.png"), 0.0);
    // interactive state: tooltip on the biggest shot of the home shot map, one legend layer hidden
    h.app.stack = vec![Screen::Home, Screen::Hub(sample), Screen::Viewer { m: sample, board: "07_shot_map_home".into() }];
    h.app.viewer = hub_app::ViewerState::fresh(-10.0);
    {
        let p = h.app.lib.entries[sample].dir.join("boards").join("07_shot_map_home.scene.json");
        let sc: matchhub::render::svg::Scene = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        let mut best = None;
        for (i, pr) in sc.prims.iter().enumerate() {
            if let matchhub::render::svg::Prim::C { r, t, .. } = pr {
                if *t >= 0 && best.map(|(_, _, br)| *r > br).unwrap_or(true) {
                    best = Some((i, *t, *r));
                }
            }
        }
        if let Some((i, t, _)) = best {
            h.app.viewer.selected = Some((i, t));
        }
        if let Some(l) = sc.layers.iter().position(|x| x == "Blocked") {
            h.app.viewer.hidden.insert(l as i32);
        }
    }
    h.shot(&o("4c_viewer_tooltip.png"), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Hub(sample), Screen::Viewer { m: sample, board: "08_box_entries_home".into() }];
    h.app.viewer = hub_app::ViewerState::fresh(-10.0);
    h.app.viewer.show_manifest = true;
    h.shot(&o("4b_viewer_manifest.png"), 0.0);
    h.app.viewer.show_manifest = false;
    h.app.stack = vec![Screen::Home, Screen::Report(sample)];
    h.shot(&o("5_report.png"), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Players(sample)];
    h.shot(&o("6_players.png"), 0.0);
    let pid = h.app.lib.entries[sample].s.players.iter().max_by(|a, b| a.vaep.partial_cmp(&b.vaep).unwrap()).unwrap().id;
    h.app.stack = vec![Screen::Home, Screen::Player { m: sample, id: pid }];
    h.shot(&o("6b_player.png"), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Compare];
    h.app.compare.left = Some((sample, 0));
    h.app.compare.right = Some((sample, 1));
    h.app.compare.ran = true;
    h.shot(&o("7_compare.png"), 0.0);
    h.app.compare.players_mode = true;
    h.app.compare.pl_left = None;
    h.app.compare.pl_right = None;
    h.shot(&o("7b_compare_players.png"), 0.0);
    h.shot(&o("7c_compare_players_bars.png"), 900.0);
    h.app.compare.players_mode = false;
    // league browser and league scout (fixture data)
    h.app.data.league = 1;
    h.app.stack = vec![Screen::Home, Screen::Matches];
    h.shot(&o("15_matches_leagues.png"), 0.0);
    h.app.open_search();
    h.step(vec![]);
    h.step(vec![egui::Event::Text("north".into())]);
    h.shot(&o("30_search.png"), 0.0);
    h.app.finder.open = false;
    h.app.data.league = 4; // Bundesliga (0 Saved, 1 All 5, then Top 5)
    h.app.stack = vec![Screen::Home, Screen::Matches];
    h.shot(&o("15b_matches_bundesliga.png"), 0.0);
    h.app.data.league = 2;
    h.app.stack = vec![Screen::Home];
    h.shot(&o("16_home_leagues.png"), 1100.0);
    h.app.data.league = 0;
    // pulled feeds: upcoming fixtures of the sample clubs, Premier League difficulty, and a few unavailable players
    // a real catalog may carry no team rows: then these two blocks are skipped instead of panicking
    if h.app.data.team_rows.is_some() && h.app.data.index.is_some() {
    {
        use matchhub::sources::{espn::Fixture, fpl::{FplData, FplFixture, FplPlayer}};
        let tm = h.app.data.team_rows.clone().unwrap();
        let mut clubs: Vec<(String, String, String, String)> = vec![]; // (league, team, club, id)
        for r in tm.rows.iter().filter(|r| r.season == tm.season && r.league == "premier-league") {
            if !clubs.iter().any(|c| c.2 == r.club) {
                clubs.push((r.league.clone(), r.team.clone(), r.club.clone(), format!("{}", 100 + clubs.len())));
            }
        }
        let mut fixtures = vec![];
        let mut fpl = vec![];
        let fdr = [[2u8, 4], [3, 5], [4, 2], [1, 3], [5, 3]];
        for (i, pair) in clubs.chunks(2).take(5).enumerate() {
            if let [a, b] = pair {
                let ko = format!("2026-12-{:02}T{}Z", 5 + i / 2, ["12:30", "15:00", "17:30", "20:00", "16:30"][i % 5]);
                fixtures.push(Fixture { id: format!("{}", 9000 + i), league: "premier-league".into(), competition: "Premier League".into(), kickoff: ko.clone(), home: a.1.clone(), away: b.1.clone(), home_id: a.3.clone(), away_id: b.3.clone(), home_club: a.2.clone(), away_club: b.2.clone() });
                fpl.push(FplFixture { gameweek: Some(15), kickoff: ko, home: a.1.clone(), away: b.1.clone(), home_club: a.2.clone(), away_club: b.2.clone(), home_fdr: fdr[i][0], away_fdr: fdr[i][1] });
            }
        }
        // the four highest-minute Premier League players show a status
        let ix0 = h.app.data.index.clone().unwrap();
        let mut pls: Vec<_> = ix0.players.iter().filter(|p| p.league == "premier-league").collect();
        pls.sort_by(|a, b| b.minutes.partial_cmp(&a.minutes).unwrap());
        let status = [("i", None, "Hamstring injury, expected back in January"), ("s", None, "Suspended for one match"), ("d", Some(50u8), "Knock, 50% chance of playing"), ("i", None, "Ankle injury")];
        let players = pls.iter().zip(status).map(|(p, (st, ch, news))| FplPlayer { name: p.name.clone(), web_name: p.short.clone(), team: p.team.clone(), club: String::new(), status: st.into(), chance: ch, news: news.into(), whoscored: Some(p.id) }).collect();
        h.app.data.feeds = Some(std::sync::Arc::new(matchhub::feeds::Feeds { version: 1, pulled_at: "2026-12-01T08:00:00Z".into(), fixtures, notes: vec![], fpl: Some(FplData { fixtures: fpl, players }), espn_ids: Default::default() }));
    }
    // Fantasy: synthetic Bundesliga players (the sample clubs are invented) and three matchdays of fixtures
    {
        use matchhub::fantasy::{self as fx, Src};
        use matchhub::sources::espn::Fixture;
        let ix0 = h.app.data.index.clone().unwrap();
        let mut teams: Vec<String> = ix0.players.iter().filter(|p| p.league == "bundesliga").map(|p| p.team.clone()).collect();
        teams.sort();
        teams.dedup();
        let club = |t: &str| matchhub::entities::entities().club_key(t, Some("Germany"));
        let mut fixtures = h.app.data.feeds.as_ref().map(|f| f.fixtures.clone()).unwrap_or_default();
        for round in 0..3usize {
            for k in 0..teams.len() / 2 {
                let (a, b) = (&teams[(k + round) % teams.len()], &teams[(teams.len() - 1 - k + round * 2) % teams.len()]);
                if a == b {
                    continue;
                }
                let (a, b) = if round % 2 == 0 { (a, b) } else { (b, a) };
                fixtures.push(Fixture { id: format!("g{round}{k}"), league: "bundesliga".into(), competition: "Bundesliga".into(), kickoff: format!("2026-12-{:02}T{}Z", 5 + round * 7, ["14:30", "17:30", "19:30"][k % 3]), home: a.clone(), away: b.clone(), home_id: String::new(), away_id: String::new(), home_club: club(a), away_club: club(b) });
            }
        }
        fixtures.sort_by(|a, b| a.kickoff.cmp(&b.kickoff));
        let mut feeds = (**h.app.data.feeds.as_ref().unwrap()).clone();
        feeds.fixtures = fixtures;
        h.app.data.feeds = Some(std::sync::Arc::new(feeds));
        let mut players = vec![];
        for (n, p) in ix0.players.iter().filter(|p| p.league == "bundesliga" && p.minutes >= 90.0).enumerate() {
            let pos = match p.role { Some(matchhub::catalog::ScoutRole::GK) => fx::Pos::GK, Some(matchhub::catalog::ScoutRole::CB) | Some(matchhub::catalog::ScoutRole::FB) => fx::Pos::DEF, Some(matchhub::catalog::ScoutRole::FW) | Some(matchhub::catalog::ScoutRole::W) => fx::Pos::FOR, _ => fx::Pos::MID };
            let apps = (p.minutes / 90.0).ceil().max(1.0) as u32 * 3;
            let mut t: fx::Tally = [0; Src::COUNT];
            let k = |a: u64| ((p.id.wrapping_mul(2654435761).wrapping_add(a * 40503)) % 7) as u32;
            t[Src::PlayingTime as usize] = apps;
            t[Src::TeamGoal as usize] = apps * (1 + k(1) / 4);
            t[Src::CleanSheet as usize] = k(2) / 3 + 1;
            t[Src::GoalConceded as usize] = apps + k(3);
            t[Src::Recovery as usize] = apps * (2 + k(4));
            t[Src::GroundDuel as usize] = apps * (1 + k(5) / 2);
            t[Src::FinalThirdPass as usize] = apps * (6 + k(6) * 2);
            t[Src::MiddleThirdPass as usize] = apps * (12 + k(7));
            t[Src::MisplacedPass as usize] = apps * (4 + k(8));
            t[Src::AerialWon as usize] = apps * (k(9) / 2 + 1);
            t[Src::AerialLost as usize] = apps * (k(10) / 3 + 1);
            t[Src::Dribble as usize] = apps * (k(11) / 3);
            t[Src::InterceptBox as usize] = apps * (k(12) / 4);
            t[Src::InterceptOutside as usize] = apps * (k(13) / 3);
            let att = matches!(pos, fx::Pos::FOR | fx::Pos::MID) as u32;
            t[Src::ShotOnTarget as usize] = att * apps * (1 + k(14) / 3) / 2;
            t[Src::ShotOffTarget as usize] = att * apps * (1 + k(15) / 3) / 2;
            t[Src::Goal as usize] = att * (k(16) / 3 + (pos == fx::Pos::FOR) as u32);
            t[Src::DirectAssist as usize] = att * (k(17) / 3);
            t[Src::ShotAssist as usize] = att * apps * (k(18) / 4) / 2;
            t[Src::BigChanceMissed as usize] = att * (k(19) / 3);
            t[Src::Cross as usize] = apps * (k(20) / 3);
            let mut ps = fx::PlayerSeason { id: p.id, name: p.name.clone(), short: p.short.clone(), team: p.team.clone(), club: club(&p.team), pos, matches: apps / 3, minutes: p.minutes as f64 * 3.0, tally: t, extras: fx::Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: 0.0, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: 0.0, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: fx::Evidence::Events, model: None };
            ps.total = fx::points_of(&ps.tally, pos);
            let per = ps.total as f64 / ps.matches.max(1) as f64;
            ps.log = (0..5).map(|i| (format!("2026-1{}-0{}", i / 5, i + 1), (per * (0.7 + 0.15 * ((i as u64 + n as u64) % 5) as f64)) as i32)).collect();
            fx::finish(&mut ps, &fx::EXTRA_POINTS);
            players.push(ps);
        }
        let strengths = teams.iter().enumerate().map(|(i, t)| (club(t), fx::Strength { matches: 10, xg_90: 1.0 + 0.18 * i as f64, xga_90: 2.0 - 0.17 * i as f64 })).collect();
        // two played matchdays with their saved pre-kickoff predictions, for the accuracy card
        let mut lines = vec![];
        let mut snaps = std::collections::BTreeMap::new();
        for (wi, (wk, date, kick)) in [("2026-W47", "2026-11-21", "2026-11-21"), ("2026-W48", "2026-11-28", "2026-11-28")].into_iter().enumerate() {
            let mut preds = vec![];
            for (n, p) in players.iter().enumerate() {
                let e = p.pts_90 * 0.35 * (0.7 + ((p.id + n as u64 + wi as u64 * 2) % 6) as f64 * 0.12);
                let a = (e * (0.4 + ((p.id * 7 + n as u64 * 3 + wi as u64 * 5) % 9) as f64 * 0.17)).round() as i32;
                preds.push(fx::Pred { player: p.id, pos: p.pos, club: p.club.clone(), opponent_club: String::new(), date: date.into(), expected: e, start_prob: 1.0 });
                lines.push(fx::MatchLine { id: p.id, name: p.name.clone(), short: p.short.clone(), team: p.team.clone(), side: matchhub::model::Side::Home, pos: p.pos, minutes: 90.0, date: date.into(), opponent: String::new(), tally: [0; Src::COUNT], extras: fx::Extras::default(), xg: 0.0, xa: 0.0, points: a });
            }
            let mut top: Vec<&fx::Pred> = preds.iter().collect();
            top.sort_by(|a, b| b.expected.partial_cmp(&a.expected).unwrap());
            let pick = |pos: fx::Pos, k: usize| top.iter().filter(|p| p.pos == pos).take(k).map(|p| fx::Member { id: p.player, pos, club: 0, score: p.expected }).collect::<Vec<_>>();
            let members: Vec<fx::Member> = [pick(fx::Pos::GK, 2), pick(fx::Pos::DEF, 5), pick(fx::Pos::MID, 5), pick(fx::Pos::FOR, 3)].concat();
            let l = fx::optimize_xi(&members);
            snaps.insert(wk.to_string(), fx::Snapshot { key: wk.into(), taken_at: format!("{kick}T09:00:00Z"), first_kickoff: kick.into(), preds, xi: l.as_ref().map(|l| l.eleven.ids.clone()).unwrap_or_default(), stars: l.as_ref().map(|l| l.stars.to_vec()).unwrap_or_default(), xi_predicted: l.as_ref().map(|l| l.total).unwrap_or(0.0) });
        }
        h.app.fantasy_set(players, strengths, 60);
        h.app.fantasy_set_history(lines, vec![]);
        h.app.fantasy.predictions = fx::Predictions { snapshots: snaps };
        h.app.fantasy.pred_loaded = true;
        h.app.fantasy.min_minutes = 270.0;
        h.app.fantasy.keep_loaded = true;
        // these clubs and players are invented: no official snapshot, and the day their fixtures lie ahead of
        h.app.fantasy.sheet_loaded = true;
        h.app.fantasy.plan_wait = true;
        h.app.fantasy.clock = Some("2026-12-01T12:00:00Z".parse().unwrap());
        let ids: Vec<u64> = h.app.fantasy.load.lock().unwrap().players.iter().map(|p| p.id).collect();
        for id in ids {
            h.app.fantasy.keep.prices.insert(id, 4.0 + (id % 9) as f32 * 0.6);
        }
        let top: Vec<u64> = h.app.fantasy.load.lock().unwrap().players.iter().take(3).map(|p| p.id).collect();
        h.app.fantasy.keep.shortlist = top.clone();
                h.app.stack = vec![Screen::Home, Screen::Fantasy];
        let _ = std::fs::create_dir_all("/tmp/shots");
        h.shot("/tmp/shots/fantasy_warmup.png", 0.0);
        // the best buy is selected and a squad of shortlisted players fills the drawer
        let mut best: Vec<_> = h.app.fantasy.rated.iter().map(|p| (p.buy_score, p.id, p.pos)).collect();
        best.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        h.app.fantasy.tab = 3;
        h.app.fantasy.keep.shortlist = best.iter().take(4).map(|b| b.1).collect();
        h.app.fantasy.keep.squad = best.iter().take(9).map(|b| b.1).collect();
        h.app.fantasy.keep.stars = best.iter().take(2).map(|b| b.1).collect();
        h.shot(&o("28_fantasy_best_buys.png"), 0.0);
        h.shot(&o("28b_fantasy_table.png"), 1500.0);
        // the planner: the optimal squad, a queued transfer and the scorecard
        h.app.fantasy.keep.squad.clear();
        h.app.fantasy.keep.stars.clear();
        h.app.fantasy_auto_build();
        eprintln!("fantasy note: {:?}", h.app.fantasy.note);
        let sq = h.app.fantasy.keep.squad.clone();
        let out = sq.iter().copied().min_by(|a, b| h.app.fantasy.proj.total(*a).partial_cmp(&h.app.fantasy.proj.total(*b)).unwrap());
        let pos_of = |id: u64| h.app.fantasy.rated.iter().find(|p| p.id == id).map(|p| p.pos);
        let inn = out.and_then(|o| h.app.fantasy.rated.iter().filter(|p| !sq.contains(&p.id) && Some(p.pos) == pos_of(o) && sq.iter().filter(|s| h.app.fantasy.rated.iter().any(|q| q.id == **s && q.team == p.team)).count() < 3).max_by(|a, b| h.app.fantasy.proj.total(a.id).partial_cmp(&h.app.fantasy.proj.total(b.id)).unwrap()).map(|p| p.id));
        if let (Some(o), Some(i)) = (out, inn) {
            h.app.fantasy_trade(o);
            h.app.fantasy_trade(i);
        }
        h.app.fantasy.tab = 2;
        h.shot(&o("29_fantasy_planner_scorecard.png"), 0.0);
        h.shot(&o("29b_fantasy_planner_scorecard_lower.png"), 1500.0);
        h.app.fantasy.tab = 0;
        h.app.fantasy.keep.draft = None;
        h.app.stack = vec![Screen::Home];
    }
    }
    h.app.stack = vec![Screen::Home];
    h.shot(&o("28_home_upcoming.png"), 0.0);
    h.app.data.scout_on = true;
    h.app.stack = vec![Screen::Home, Screen::Players(sample)];
    h.shot(&o("17_players_scout.png"), 0.0);
    h.app.data.s_league = 1; // Premier League: availability badges
    h.shot(&o("29_scout_fpl_status.png"), 0.0);
    h.app.data.s_league = 0;
    h.app.data.s_role = 1; // FW
    h.app.data.s_league = 4; // Bundesliga
    h.shot(&o("17b_scout_filtered.png"), 0.0);
    h.app.data.s_role = 0;
    h.app.data.s_league = 0;
    h.app.data.scout_on = false;
    // a real catalog without a scouting index skips the Scout player and cross-league compare presets
    if let Some(ix) = h.app.data.index.clone() {
    let pick = |league: &str| ix.players.iter().filter(|p| p.league == league && p.role == Some(matchhub::catalog::ScoutRole::FW) && p.minutes >= 270.0).max_by(|a, b| a.xg90().partial_cmp(&b.xg90()).unwrap()).unwrap().id;
    let (ek, pl) = (pick("bundesliga"), pick("premier-league"));
    h.app.stack = vec![Screen::Home, Screen::Players(sample), Screen::ScoutPlayer(ek)];
    h.shot(&o("18_scout_player.png"), 0.0);
    h.shot(&o("18b_scout_player_pitch.png"), 1500.0);
    h.app.compare.players_mode = true;
    h.app.compare.pl_left = Some((usize::MAX, ek));
    h.app.compare.pl_right = Some((usize::MAX, pl));
    h.app.stack = vec![Screen::Home, Screen::Compare];
    h.shot(&o("19_compare_cross_league.png"), -5000.0);
    h.shot(&o("19b_compare_cross_league_bars.png"), 900.0);
    h.app.compare.players_mode = false;
    h.app.compare.pl_left = None;
    h.app.compare.pl_right = None;
    }
    // weekly update: due, running, finished; Champions League apart; both sources in Settings
    h.app.stack = vec![Screen::Home];
    h.shot(&o("20_home_weekly_due.png"), -5000.0);
    {
        let mut t = h.app.data.task.lock().unwrap();
        *t = hub_app::data::Task { running: true, kind: "weekly update".into(), done: 7, total: 19, label: "Harbourside Town v Northgate Athletic".into(), ..Default::default() };
    }
    h.shot(&o("20b_home_weekly_running.png"), -5000.0);
    {
        let mut t = h.app.data.task.lock().unwrap();
        *t = hub_app::data::Task { summary: Some("12 league matches · 3 Champions League".into()), ..Default::default() };
    }
    h.app.prefs.last_weekly = "2026-12-01".into();
    h.shot(&o("20c_home_weekly_done.png"), -5000.0);
    *h.app.data.task.lock().unwrap() = Default::default();
    h.app.settings_tab = 1;
    h.app.stack = vec![Screen::Home, Screen::Settings];
    h.shot(&o("zz_top.png"), -9000.0);
    h.shot(&o("21_settings_league_data.png"), 1020.0);
    h.shot(&o("21c_settings_crests.png"), 700.0);
    // the phone has one source only
    if !phone {
        h.app.data.switch_mode("mac");
        h.shot(&o("zz_top2.png"), -9000.0);
        h.shot(&o("21b_settings_mac_source.png"), 1020.0);
        h.app.data.switch_mode("download");
    }
    rename_dortmund(&mut h.app);
    h.app.stack = vec![Screen::Home, Screen::Bvb];
    h.shot(&o("22_bvb.png"), -5000.0);
    h.shot(&o("22b_bvb_scrolled.png"), 1000.0);
    h.app.data.scout_on = true;
    h.app.data.league = 1; // All 5: the Top-5-only league filter
    h.app.stack = vec![Screen::Home, Screen::Matches];
    h.shot(&o("23_matches_top5.png"), -5000.0);
    h.app.data.league = 0;
    h.app.data.scout_on = false;
    // league tables, a team season and the season comparison
    h.app.data.t_league = 0;
    h.app.stack = vec![Screen::Home, Screen::Table];
    h.shot(&o("24_league_table.png"), 0.0);
    // a past season: box scores only, so the event columns read a dash
    h.app.data.t_season = "2024-25".into();
    h.shot(&o("27_tables_history.png"), 0.0);
    h.app.data.t_season = String::new();
    h.app.data.t_sort = 10; // xGD
    h.app.data.t_desc = true;
    h.shot(&o("24b_league_table_by_xgd.png"), 0.0);
    h.app.data.t_sort = usize::MAX;
    let tm = h.app.data.team_rows.clone().unwrap();
    let top = matchhub::tables::table(&tm.rows, &tm.season, "premier-league", 0)[0].team.clone();
    h.app.stack = vec![Screen::Home, Screen::Table, Screen::Team { league: "premier-league".into(), team: top.clone() }];
    h.shot(&o("25_team_season.png"), 0.0);
    h.shot(&o("25b_team_season_boards.png"), 1200.0);
    let rival = matchhub::tables::table(&tm.rows, &tm.season, "la-liga", 0)[0].team.clone();
    h.app.compare.season_mode = true;
    h.app.compare.s_left = Some(("premier-league".into(), top));
    h.app.compare.s_right = Some(("la-liga".into(), rival));
    h.app.stack = vec![Screen::Home, Screen::Compare];
    h.shot(&o("26_compare_season.png"), 0.0);
    h.shot(&o("26b_compare_season_boards.png"), 1100.0);
    h.app.compare.season_mode = false;
    h.app.settings_tab = 1;
    h.app.stack = vec![Screen::Home, Screen::Settings];
    h.shot(&o("8_settings.png"), 0.0);
    h.app.stack = vec![Screen::Home, Screen::Matches];
    h.shot(&o("9_matches.png"), 0.0);
    // export sheet and the player card in the viewer
    h.app.stack = vec![Screen::Home, Screen::Hub(sample), Screen::Viewer { m: sample, board: h.app.lib.entries[sample].s.players.iter().find(|p| p.id == pid).unwrap().board.clone() }];
    h.app.viewer = hub_app::ViewerState::fresh(-10.0);
    h.shot(&o("10_player_card_viewer.png"), 0.0);
    h.app.viewer.show_export = true;
    h.shot(&o("11_export_sheet.png"), 0.0);
    h.app.viewer.show_export = false;
    h.app.settings_tab = 1;
    h.app.stack = vec![Screen::Home, Screen::Settings];
    h.shot(&o("12_settings_paste.png"), 0.0);
    // a running scrape job and a blocked-page error with Retry
    {
        let mut b = h.app.build.lock().unwrap();
        b.running = true;
        b.step = "ingest".into();
        b.detail = "opening the page in the built-in browser".into();
        b.frac = 0.1;
    }
    h.app.input = "https://fr.whoscored.com/matches/2029131/live/europe-champions-league-2026-2027-arsenal-borussia-dortmund".into();
    h.app.stack = vec![Screen::Home];
    h.shot(&o("13_scraping.png"), 0.0);
    {
        let mut b = h.app.build.lock().unwrap();
        b.running = false;
        b.step = "ingest".into();
        b.detail.clear();
    }
    h.app.failed = Some(("2029131".into(), "www.whoscored.com blocked the request (Cloudflare, HTTP 403). Its protection runs JavaScript that plain HTTP cannot pass. Wait before retrying; repeated requests prolong the block.".into()));
    h.shot(&o("14_scrape_error.png"), 0.0);
}
