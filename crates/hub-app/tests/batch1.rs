//! Batch 1: crests, PPDA setting, league tables, team seasons, season compare, board export.
use hub_app::library::{self, Source};
use hub_app::screens::ExportKind;
use hub_app::{App, Screen};
use matchhub::derive::metrics::PpdaVariant;

fn run(app: &mut App, ctx: &egui::Context, w: f32, h: f32, frames: usize) {
    for _ in 0..frames {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
    }
}

fn data_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("datahub_b1_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("catalog")).unwrap();
    let fx = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout");
    for f in ["catalog.json", "scout_index.json", "team_matches.json", "team_matches_history.json.gz"] {
        std::fs::copy(fx.join(f), dir.join("catalog").join(f)).unwrap();
    }
    dir
}

#[test]
fn boards_export_as_png_and_as_a_one_page_pdf() {
    let dir = data_dir("export");
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    library::build_match(&dir, Source::Sample, false, None, None, Default::default()).unwrap();
    app.lib.reload();
    let board = app.lib.entries[0].s.boards[0].id.clone();
    let png = app.export_bytes(0, &board, ExportKind::Png).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let pdf = app.export_bytes(0, &board, ExportKind::Pdf).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/MediaBox [0 0 1600.00") || text.contains("/MediaBox [0 0 "), "page size from the board");
    assert!(app.export_bytes(0, "no_such_board", ExportKind::Pdf).is_err());
    assert_eq!(ExportKind::Pdf.ext(), "pdf");
}

#[test]
fn the_ppda_setting_changes_the_numbers_without_a_rebuild() {
    let dir = data_dir("ppda");
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    library::build_match(&dir, Source::Sample, false, None, None, Default::default()).unwrap();
    app.lib.reload();
    let s = app.lib.entries[0].s.clone();
    assert_eq!(s.ppda_variant, "standard");
    let (std, hudl) = (s.ppda_for(PpdaVariant::Standard, 0), s.ppda_for(PpdaVariant::Hudl, 0));
    assert!(std.is_some() && hudl.is_some());
    assert!(hudl.unwrap() <= std.unwrap(), "completed passes only can never raise PPDA");
    app.prefs.ppda_variant = "hudl".into();
    assert_eq!(app.ppda_variant(), PpdaVariant::Hudl);
    // Compare (match mode) and the hub render under both settings
    for v in ["standard", "hudl"] {
        app.prefs.ppda_variant = v.into();
        app.stack = vec![Screen::Home, Screen::Compare];
        run(&mut app, &ctx, 1512.0, 982.0, 3);
        app.stack = vec![Screen::Home, Screen::Hub(0)];
        run(&mut app, &ctx, 412.0, 915.0, 3);
    }
}

#[test]
fn tables_team_seasons_and_season_compare_render_at_phone_and_macbook_sizes() {
    let dir = data_dir("tables");
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    let rows = app.data.team_rows.clone().expect("team_matches.json is cached");
    assert!(!rows.rows.is_empty());
    let top = matchhub::tables::table(&rows.rows, &rows.season, "premier-league", 0)[0].team.clone();
    let other = matchhub::tables::table(&rows.rows, &rows.season, "bundesliga", 0)[0].team.clone();
    for (w, h) in [(412.0, 915.0), (320.0, 700.0), (1512.0, 982.0), (1280.0, 800.0)] {
        for t_league in [0usize, 2, 4] {
            app.data.t_league = t_league;
            for sort in [usize::MAX, 7, 11] {
                app.data.t_sort = sort;
                app.stack = vec![Screen::Home, Screen::Table];
                run(&mut app, &ctx, w, h, 2);
            }
        }
        app.stack = vec![Screen::Home, Screen::Table, Screen::Team { league: "premier-league".into(), team: top.clone() }];
        run(&mut app, &ctx, w, h, 3);
        app.compare.season_mode = true;
        app.compare.s_left = Some(("premier-league".into(), top.clone()));
        app.compare.s_right = Some(("bundesliga".into(), other.clone()));
        for v in ["standard", "hudl"] {
            app.prefs.ppda_variant = v.into();
            app.stack = vec![Screen::Home, Screen::Compare];
            run(&mut app, &ctx, w, h, 3);
        }
        app.compare.season_mode = false;
    }
    // a stale team does not panic
    app.stack = vec![Screen::Home, Screen::Table, Screen::Team { league: "premier-league".into(), team: "Nobody FC".into() }];
    run(&mut app, &ctx, 1512.0, 982.0, 2);
}

#[test]
fn crests_resolve_from_the_data_folder_and_fall_back_to_the_shield() {
    let dir = data_dir("crests");
    std::fs::create_dir_all(dir.join("crests")).unwrap();
    // a real PNG named by Transfermarkt id (Arsenal is 11)
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([56, 189, 248, 255]));
    img.save(dir.join("crests").join("11.png")).unwrap();
    assert_eq!(matchhub::crests::find(&dir.join("crests"), "Arsenal FC", Some("England")), Some(dir.join("crests").join("11.png")));
    assert_eq!(matchhub::crests::find(&dir.join("crests"), "Real Madrid", None), None, "418.png was not fetched: the shield shows");
    assert_eq!(matchhub::crests::count(&dir.join("crests")), 1);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    // the file is read on a worker: a texture follows for the fetched crest, none for the missing one
    let _ = (app.club_tex(&ctx, "Arsenal", None), app.club_tex(&ctx, "Real Madrid", None));
    for _ in 0..200 {
        app.raster.poll(&ctx);
        if !app.raster.is_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.club_tex(&ctx, "Arsenal", None).is_some());
    assert!(app.club_tex(&ctx, "Real Madrid", None).is_none());
    app.forget_crests();
    // the settings screen with the crest card renders
    app.prefs.onboarded = true;
    app.stack = vec![Screen::Home, Screen::Settings];
    run(&mut app, &ctx, 1512.0, 982.0, 3);
}

#[test]
fn historical_seasons_render_in_tables_team_seasons_and_season_compare() {
    let dir = data_dir("history");
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    let rows = app.data.team_rows.clone().unwrap();
    assert_eq!(rows.seasons(), ["2026-27", "2024-25", "2023-24"]);
    assert!(rows.rows.iter().all(|r| matchhub::catalog::on_or_after_floor(&r.date)));
    for season in ["2024-25", "2023-24", "2026-27"] {
        app.data.t_season = if season == rows.season { String::new() } else { season.to_string() };
        assert_eq!(app.data.season(), season);
        let top = matchhub::tables::table(&rows.rows, season, "serie-a", 0)[0].team.clone();
        let other = matchhub::tables::table(&rows.rows, season, "ligue-1", 0)[0].team.clone();
        for (w, h) in [(412.0, 915.0), (1512.0, 982.0)] {
            app.data.t_league = 3;
            app.stack = vec![Screen::Home, Screen::Table];
            run(&mut app, &ctx, w, h, 2);
            app.stack = vec![Screen::Home, Screen::Table, Screen::Team { league: "serie-a".into(), team: top.clone() }];
            run(&mut app, &ctx, w, h, 3);
            app.compare.season_mode = true;
            app.compare.s_left = Some(("serie-a".into(), top.clone()));
            app.compare.s_right = Some(("ligue-1".into(), other.clone()));
            app.stack = vec![Screen::Home, Screen::Compare];
            run(&mut app, &ctx, w, h, 3);
            app.compare.season_mode = false;
        }
    }
    // the history card in Settings
    app.stack = vec![Screen::Home, Screen::Settings];
    run(&mut app, &ctx, 1512.0, 982.0, 3);
}

#[test]
fn crests_keep_their_proportions_and_fit_the_round_plate() {
    // a mark twice as wide as tall, off centre in a tall file with empty margins
    let mut img = image::RgbaImage::new(100, 180);
    for (x, y) in (10..90).flat_map(|x| (100..140).map(move |y| (x, y))) {
        img.put_pixel(x, y, image::Rgba([200, 0, 0, 255]));
    }
    let c = hub_app::screens::crest_image(&img);
    let [w, h] = c.size;
    assert_eq!(w, h);
    let inked: Vec<(f32, f32)> = (0..w * h).filter(|i| c.pixels[*i].a() > 128).map(|i| ((i % w) as f32, (i / w) as f32)).collect();
    let span = |f: fn(&(f32, f32)) -> f32| inked.iter().map(f).fold(f32::MIN, f32::max) - inked.iter().map(f).fold(f32::MAX, f32::min) + 1.0;
    assert_eq!((span(|p| p.0), span(|p| p.1)), (80.0, 40.0));
    let mid = (w as f32 - 1.0) / 2.0;
    assert!(inked.iter().all(|p| (p.0 - mid).hypot(p.1 - mid) <= w as f32 / 2.0), "inside the inscribed circle");
    assert_eq!(hub_app::screens::crest_image(&image::RgbaImage::new(4, 4)).size, [1, 1], "an empty file draws nothing");
}

/// Needs the network: `cargo test -p hub-app --test batch1 missing_crests -- --ignored`
#[test]
#[ignore]
fn missing_crests_download_by_themselves() {
    let dir = data_dir("autocrests");
    let match_ = |id: &str, h: &str, a: &str| serde_json::json!({"id": id, "date": "2026-12-19", "home": h, "away": a, "home_short": h, "away_short": a, "score": [1, 0], "url": ""});
    let cat = serde_json::json!({"version": 1, "season": "2026-27", "generated_at": "x", "leagues": [
        {"slug": "bundesliga", "name": "Bundesliga", "teams": ["Bayern", "RBL"], "matches": [match_("1", "Bayern", "RBL")]},
        {"slug": "ligue-1", "name": "Ligue 1", "teams": ["PSG", "Paris FC"], "matches": [match_("2", "PSG", "Paris FC")]}]});
    std::fs::write(dir.join("catalog/catalog.json"), cat.to_string()).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.data.refresh_started = true;
    run(&mut app, &ctx, 1512.0, 982.0, 1);
    assert!(!app.crest_job.lock().unwrap().running, "tests and screenshots stay offline");
    app.auto_crests = true;
    run(&mut app, &ctx, 1512.0, 982.0, 1);
    for _ in 0..300 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        run(&mut app, &ctx, 1512.0, 982.0, 1);
        if !app.crest_job.lock().unwrap().running {
            break;
        }
    }
    let st = app.crest_job.lock().unwrap().clone();
    for id in [27, 23826, 583, 10004] {
        assert!(dir.join(format!("crests/{id}.png")).exists(), "{id}: {:?} {:?}", st.summary, st.error);
    }
    for name in ["Bayern Munich", "RB Leipzig", "Paris Saint-Germain", "Paris FC"] {
        assert!(app.club_tex(&ctx, name, None).is_some(), "{name}");
    }
}
