//! The Android version's own fetch, end to end without a browser: pages in, league data and an openable match out.

use chrono::NaiveDate;
use hub_app::{data, phone_ingest};
use matchhub::catalog::{CatalogStore, LeagueFilter};
use matchhub::harvest::Page;
use serde_json::{json, Value};

/// Answers every match page with the same saved match under its own number.
struct Site {
    url: String,
    looks: u32,
    feed: Value,
    opened: usize,
}

impl Page for Site {
    fn open(&mut self, url: &str) -> anyhow::Result<()> {
        self.url = url.into();
        self.looks = 0;
        self.opened += url.contains("/Matches/") as usize;
        Ok(())
    }
    fn eval(&mut self, s: &str) -> anyhow::Result<Value> {
        let game = self.url.contains("/Matches/");
        if s.contains("/tournamentsfeed/") {
            let sep = s.contains("d=202609");
            self.feed = json!({ "status": 200, "body": if sep { "[[2000001,1,'Saturday, Sep 12 2026','15:30'],[2000002,1,'Sunday, Sep 13 2026','15:30']]" } else { "[]" } });
            return Ok(json!(1));
        }
        if s == "window.__hubFeed" {
            return Ok(self.feed.clone());
        }
        if s.contains("readyState") {
            self.looks += 1;
            return Ok(json!({ "old": self.looks == 1, "state": "complete", "match": game, "links": if game { 0 } else { 2 } }));
        }
        if game && s.contains("return s[i].text") {
            return Ok(json!(format!("args = {{ matchCentreData: {} }}", include_str!("../../hub-core/tests/fixtures/whoscored_match.json"))));
        }
        Ok(json!(""))
    }
    fn failure(&mut self) -> Option<String> {
        None
    }
    fn token(&mut self) -> Option<String> {
        None
    }
    fn desktop(&mut self, _: bool) {}
    fn ask(&mut self, _: Option<&str>) {}
    fn dismissed(&mut self) -> bool {
        false
    }
    fn wait(&mut self, _: u64) {}
}

#[test]
fn matches_go_from_the_page_to_the_catalog_and_are_not_fetched_twice() {
    let root = std::env::temp_dir().join(format!("datahub_phone_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let day = NaiveDate::from_ymd_opt(2026, 9, 20).unwrap();
    let go = |site: &mut Site| {
        let task = data::SharedTask::default();
        let o = phone_ingest::run(&root, site, "https://ws", phone_ingest::chosen(&["bundesliga".into()]), None, day, &task, &|| {}).unwrap();
        assert!(o.complete, "{:?}", o.error);
        o.summary
    };
    let new = || Site { url: String::new(), looks: 0, feed: Value::Null, opened: 0 };
    let mut site = new();
    assert!(go(&mut site).starts_with("2 new matches"));
    let store = CatalogStore::new(&data::store_dir(&root, data::MODE_MAC));
    let cat = store.load_catalog().unwrap();
    let list = cat.matches(LeagueFilter::All, "");
    assert_eq!(list.len(), 2);
    // the hub opens a match from this file, without any network
    assert!(list.iter().all(|(_, m)| store.packet_file(m).is_some()));
    assert!(store.load_scout().is_some() && store.load_team_matches_all().is_some());
    let mut again = new();
    assert!(go(&mut again).starts_with("0 new matches · 2 already here"));
    assert_eq!(again.opened, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_empty_choice_is_every_league() {
    assert_eq!(phone_ingest::chosen(&[]).len(), 5);
    assert_eq!(phone_ingest::chosen(&["serie-a".into()])[0].name, "Serie A");
    assert_eq!(phone_ingest::span(5400.0), "about 1 h 30 min left");
}

/// What used to need "clear app data": one cut off file among good ones, and lists a killed fetch left behind.
#[test]
fn damaged_and_interrupted_downloads_heal_without_fetching_the_rest_again() {
    let root = std::env::temp_dir().join(format!("datahub_heal_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let day = NaiveDate::from_ymd_opt(2026, 9, 20).unwrap();
    let go = || {
        let mut site = Site { url: String::new(), looks: 0, feed: Value::Null, opened: 0 };
        let o = phone_ingest::run(&root, &mut site, "https://ws", phone_ingest::chosen(&["bundesliga".into()]), None, day, &data::SharedTask::default(), &|| {}).unwrap();
        assert!(o.complete, "{:?}", o.error);
        site.opened
    };
    let store = CatalogStore::new(&data::store_dir(&root, data::MODE_MAC));
    let listed = || store.load_catalog().map(|c| c.matches(LeagueFilter::All, "").len()).unwrap_or(0);
    assert_eq!(go(), 2);
    assert_eq!(listed(), 2);
    let out = root.join("ingest/data");
    let cut = |rel: &str| {
        let b = std::fs::read(root.join("ingest").join(rel)).unwrap();
        std::fs::write(root.join("ingest").join(rel), &b[..b.len() / 2]).unwrap();
    };
    let (rows, packet, raw) = ("data/rows/bundesliga/ws-2000001.json", "data/matches/bundesliga/ws-2000001.json.gz", "raw/bundesliga/2000001.json.gz");
    // the row file alone: made again from its packet, at the start of the app
    cut(rows);
    assert!(phone_ingest::repair(&root).unwrap());
    assert_eq!(listed(), 2);
    assert!(!phone_ingest::repair(&root).unwrap(), "nothing left to do");
    // row file and packet: built from the raw file, no page is opened
    cut(rows);
    cut(packet);
    assert_eq!(go(), 0);
    assert_eq!(listed(), 2);
    // all three: only this match is fetched again
    cut(rows);
    cut(packet);
    cut(raw);
    assert_eq!(go(), 1);
    assert_eq!(listed(), 2);
    // closed before the lists were written
    for f in ["catalog.json", "scout_index.json", "team_matches.json", "player_seasons.json"] {
        std::fs::remove_file(out.join(f)).unwrap();
    }
    assert!(phone_ingest::repair(&root).unwrap());
    assert_eq!(listed(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

/// Tables > Players and Charts draw with the sample season, in every mode, and after the files were read again.
#[test]
fn player_tables_and_charts_draw() {
    let root = std::env::temp_dir().join(format!("datahub_players_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("catalog")).unwrap();
    for f in ["catalog.json", "scout_index.json", "scout_index_champions-league.json", "team_matches.json"] {
        std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout").join(f), root.join("catalog").join(f)).unwrap();
    }
    let ctx = egui::Context::default();
    let mut app = hub_app::App::new(&ctx, root.clone());
    app.data.refresh_started = true;
    app.data.switch_mode("download");
    app.data.refresh_started = true;
    app.stack = vec![hub_app::Screen::Table];
    let draw = |app: &mut hub_app::App, w: f32| {
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| app.frame(ui));
            out.textures_delta.clear();
        }
    };
    // no player file here: the scouting indexes stand in, the Champions League apart from the leagues
    let t = app.data.players.clone().unwrap();
    assert!(t.players.iter().any(|p| p.league == "champions-league") && t.players.iter().any(|p| p.league == "bundesliga"));
    for w in [412.0, 1400.0] {
        for page in [1, 2] {
            for league in ["", "bundesliga", "champions-league", "no-such-league"] {
                for per90 in [false, true] {
                    app.data.p_ui.page = page;
                    app.data.p_ui.league = league.into();
                    app.data.p_ui.per90 = per90;
                    draw(&mut app, w);
                }
            }
        }
    }
    let few = std::sync::Arc::make_mut(app.data.players.as_mut().unwrap());
    few.players.truncate(1);
    draw(&mut app, 412.0);
    app.data.reload();
    draw(&mut app, 412.0);
    let _ = std::fs::remove_dir_all(&root);
}
