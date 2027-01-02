//! League browser, league scout and cross-league compare, headless, against the bundled multi-league
//! fixture (synthetic clubs and players; no network).
use hub_app::{data::COLUMNS, screens::SCOUT_KEY, App, Screen};
use chrono::NaiveDate;
use matchhub::catalog::*;

fn run(app: &mut App, ctx: &egui::Context, w: f32, frames: usize) {
    for _ in 0..frames {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 915.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
    }
}

fn app_with_fixture(tag: &str) -> (App, egui::Context) {
    let dir = std::env::temp_dir().join(format!("datahub_scoutui_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("catalog")).unwrap();
    let fx = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout");
    for f in ["catalog.json", "scout_index.json", "scout_index_champions-league.json"] {
        std::fs::copy(fx.join(f), dir.join("catalog").join(f)).unwrap();
    }
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir);
    app.prefs.onboarded = true;
    app.data.refresh_started = true; // never touch the network in tests
    (app, ctx)
}

#[test]
fn cached_files_load_at_start_and_filters_narrow_the_leaderboard() {
    let (mut app, _ctx) = app_with_fixture("filters");
    assert!(app.data.catalog.is_some() && app.data.index.is_some());
    let all = app.data.leaderboard().len();
    assert!(all > 100);
    // role, league and minutes filters
    app.data.s_role = 1; // FW (first of ScoutRole::ALL)
    let fw = app.data.leaderboard();
    assert!(!fw.is_empty() && fw.iter().all(|p| p.role == Some(ScoutRole::FW)));
    let fw_n = fw.len();
    app.data.s_league = 0; // All 5
    assert!(app.data.leaderboard().iter().all(|p| League::from_slug(&p.league).unwrap().top5()), "dormant leagues are not offered");
    app.data.s_league = 3; // Bundesliga (0 All 5, then Top 5)
    assert!(!app.data.leaderboard().is_empty() && app.data.leaderboard().iter().all(|p| p.league == "bundesliga"));
    app.data.s_league = 0;
    app.data.s_min = 2; // 900'
    assert!(app.data.leaderboard().len() <= fw_n && app.data.leaderboard().iter().all(|p| p.minutes >= 900.0));
    app.data.s_min = 0;
    // sorting: every column, both directions
    for k in 0..COLUMNS.len() {
        app.data.s_sort = k;
        app.data.s_desc = true;
        let v: Vec<f64> = app.data.leaderboard().iter().map(|p| p.value(COLUMNS[k].1)).collect();
        assert!(v.windows(2).all(|w| w[0] >= w[1]), "{} descending", COLUMNS[k].0);
        app.data.s_desc = false;
        let v: Vec<f64> = app.data.leaderboard().iter().map(|p| p.value(COLUMNS[k].1)).collect();
        assert!(v.windows(2).all(|w| w[0] <= w[1]), "{} ascending", COLUMNS[k].0);
    }
    // search by club
    let team = app.data.leaderboard()[0].team.clone();
    app.data.s_query = team.to_uppercase();
    assert!(app.data.leaderboard().iter().all(|p| p.team == team));
}

#[test]
fn league_pills_scout_and_season_card_screens_render_at_phone_and_compact_widths() {
    let (mut app, ctx) = app_with_fixture("screens");
    let ix = app.data.index.clone().unwrap();
    let fw = ix.players.iter().filter(|p| p.role == Some(ScoutRole::FW) && p.minutes >= 270.0).map(|p| p.id).take(2).collect::<Vec<_>>();
    for w in [412.0, 320.0] {
        for (league, label) in [(0usize, "saved"), (1, "all"), (3, "one")] {
            app.data.league = league;
            for s in [Screen::Home, Screen::Matches] {
                app.stack = vec![Screen::Home, s];
                run(&mut app, &ctx, w, 3);
            }
            let _ = label;
        }
        app.data.league = 0;
        app.data.scout_on = true;
        app.stack = vec![Screen::Home, Screen::Scout];
        run(&mut app, &ctx, w, 3);
        app.stack = vec![Screen::Home, Screen::ScoutPlayer(fw[0])];
        run(&mut app, &ctx, w, 3);
        // cross-league compare of two league players
        app.compare.players_mode = true;
        app.compare.pl_left = Some((SCOUT_KEY, fw[0]));
        app.compare.pl_right = Some((SCOUT_KEY, fw[1]));
        app.stack = vec![Screen::Home, Screen::Compare];
        run(&mut app, &ctx, w, 3);
    }
    // an unknown player id goes back instead of panicking
    app.stack = vec![Screen::Home, Screen::ScoutPlayer(1)];
    run(&mut app, &ctx, 412.0, 2);
    assert_eq!(app.screen(), Screen::Home);
}

#[test]
fn opening_a_remote_match_without_a_repository_says_so_and_does_not_start_a_job() {
    let (mut app, ctx) = app_with_fixture("remote");
    app.prefs.relay_repo = String::new();
    let m = app.data.catalog.clone().unwrap().leagues[0].matches[0].clone();
    app.open_remote(&ctx, &m);
    assert!(!app.build.lock().unwrap().running);
    assert!(app.toast.is_some());
}

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn top5_scope_and_the_champions_league_only_for_bvb() {
    let (mut app, ctx) = app_with_fixture("ucl");
    // only the Champions League index is loaded apart; Europa/Conference are dormant
    assert_eq!(app.data.euro_index.len(), 1);
    assert!(app.data.euro_index.contains_key(&League::ChampionsLeague));
    // "All 5" matches are Top 5 only, even though the cached catalog holds dormant/UEFA leagues
    app.data.league = 1;
    let cat = app.data.catalog.clone().unwrap();
    let m = cat.matches(app.data.league_filter().unwrap(), "");
    assert!(!m.is_empty() && m.iter().all(|(l, _)| League::from_slug(&l.slug).unwrap().top5()));
    // each Top 5 pill shows its own league (0 Saved, 1 All 5, then Top 5)
    for (k, comp) in League::TOP5.iter().enumerate() {
        app.data.league = 2 + k;
        let m = cat.matches(app.data.league_filter().unwrap(), "");
        assert!(!m.is_empty() && m.iter().all(|(l, _)| l.slug == comp.slug()), "{comp:?}");
    }
    app.data.league = 0;
    // scout leaderboard is Top 5 only
    assert!(app.data.leaderboard().iter().all(|p| League::from_slug(&p.league).unwrap().top5()));
    assert!(app.data.scout_competition().is_none());
    // the BVB tab renders at phone and wide widths (empty state here: fixture has no Dortmund)
    for w in [412.0, 1512.0] {
        app.stack = vec![Screen::Home, Screen::Bvb];
        run(&mut app, &ctx, w, 3);
        assert_eq!(app.screen(), Screen::Bvb);
    }
}

#[test]
fn the_tuesday_update_is_offered_once_a_week_and_screens_render_in_both_sources() {
    let (mut app, ctx) = app_with_fixture("weekly");
    // Tuesday 2026-12-01, last update the Tuesday before: due
    app.prefs.relay_repo = "owner/repo".into();
    app.data.today = Some(day("2026-12-01"));
    app.prefs.last_weekly = "2026-11-24".into();
    assert!(app.weekly_due());
    for w in [412.0, 320.0] {
        app.stack = vec![Screen::Home];
        run(&mut app, &ctx, w, 3);
        app.stack = vec![Screen::Home, Screen::Settings];
        run(&mut app, &ctx, w, 3);
    }
    // recording the update: not due again until next Tuesday
    app.prefs.last_weekly = "2026-12-01".into();
    assert!(!app.weekly_due());
    app.data.today = Some(day("2026-12-05"));
    assert!(!app.weekly_due());
    app.data.today = Some(day("2026-12-08"));
    assert!(app.weekly_due());
    // no repository: nothing to offer
    app.prefs.relay_repo = String::new();
    assert!(!app.weekly_due());
    // the other source: a Mac without the one-time setup is not offered the update either, and Settings still renders
    app.prefs.relay_repo = "owner/repo".into();
    app.prefs.data_mode = "mac".into();
    app.data.switch_mode("mac");
    assert!(app.data.store.dir.ends_with("ingest/data"));
    assert!(!app.weekly_due(), "setup has not run");
    app.stack = vec![Screen::Home, Screen::Settings];
    run(&mut app, &ctx, 412.0, 3);
    app.stack = vec![Screen::Home];
    run(&mut app, &ctx, 412.0, 3);
}

#[test]
fn the_weekly_download_refreshes_fetches_only_new_matches_and_counts_ucl_apart() {
    let dir = std::env::temp_dir().join(format!("datahub_weekly_dl_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = CatalogStore::new(&dir);
    let fx = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout");
    let cat: Catalog = serde_json::from_slice(&std::fs::read(fx.join("catalog.json")).unwrap()).unwrap();
    let packet = std::fs::read(fx.join("sample_packet.json.gz")).unwrap();
    // pretend today is the Tuesday after the newest match of the catalog, last update a week earlier
    let newest = cat.leagues.iter().flat_map(|l| l.matches.iter()).map(|m| m.date.clone()).max().unwrap();
    let today = hub_app::data::next_tuesday_after(day(&newest[..10]));
    let last = Some(today - chrono::Duration::days(7));
    let expect = hub_core_weekly(&cat, today, last);
    assert!(expect.0 > 0 || expect.1.iter().sum::<usize>() > 0, "the fixture has matches in the window");
    let mut refreshed = 0;
    let mut asked: Vec<String> = vec![];
    let mut progress_calls = 0;
    let sum = hub_app::data::weekly_download(
        &store,
        &mut || {
            refreshed += 1;
            Ok((cat.clone(), None))
        },
        &mut |rel| {
            asked.push(rel.to_string());
            Ok(packet.clone())
        },
        today,
        last,
        &mut |_, _, _| {
            progress_calls += 1;
            true
        },
    )
    .unwrap();
    assert_eq!(refreshed, 1);
    assert_eq!((sum.league, sum.european, sum.failed), (expect.0, expect.1, 0));
    assert_eq!(asked.len(), expect.0 + expect.1.iter().sum::<usize>());
    assert!(asked.iter().all(|r| r.starts_with("matches/")) && progress_calls > 0);
    let line = sum.line();
    assert!(line.contains("league matches"));
    // only the Champions League is counted apart now, named either way; dormant UEFA leagues never appear
    assert!(line.contains("Champions League"), "{line}");
    assert!(!line.contains("Europa League") && !line.contains("Conference League"), "{line}");
    assert_eq!(sum.european[1..], [0, 0]);
    // running it again fetches nothing: everything is on the device
    let mut again = 0;
    let sum2 = hub_app::data::weekly_download(&store, &mut || Ok((cat.clone(), None)), &mut |_| { again += 1; Ok(packet.clone()) }, today, last, &mut |_, _, _| true).unwrap();
    assert_eq!(again, 0);
    assert_eq!((sum2.league, sum2.european), (0, [0; 3]));
}

fn hub_core_weekly(cat: &Catalog, today: NaiveDate, last: Option<NaiveDate>) -> (usize, [usize; 3]) {
    let b = matchhub::catalog::weekly::new_matches(cat, today, last, &|_| false);
    (b.league.len(), [0, 1, 2].map(|i| b.european_of(League::EUROPEAN[i]).len()))
}

#[test]
fn fetch_on_this_mac_reports_what_is_missing_and_builds_the_fetch_command() {
    let dir = std::env::temp_dir().join(format!("datahub_localingest_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let scripts = dir.join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(scripts.join("ingest_leagues.py"), "").unwrap();
    // SAFETY: tests in this file do not read this variable concurrently with other writers
    unsafe { std::env::set_var("DATAHUB_SCRIPTS", &scripts) };
    let st = hub_app::local_ingest::status(&dir);
    assert!(!st.ready && st.python.is_none(), "no environment yet: {}", st.message);
    assert!(st.message.contains("setup"));
    let venv = hub_app::local_ingest::venv_python(&dir);
    std::fs::create_dir_all(venv.parent().unwrap()).unwrap();
    std::fs::write(&venv, "").unwrap();
    std::fs::create_dir_all(dir.join("fat/src")).unwrap();
    let st = hub_app::local_ingest::status(&dir);
    assert_eq!(st.ready, hub_app::local_ingest::chrome_installed());
    let (python, args, src) = hub_app::local_ingest::fetch_command(&dir, &scripts, true);
    assert!(python == venv && python.ends_with(if cfg!(windows) { "ingest-venv/Scripts/python.exe" } else { "ingest-venv/bin/python" }) && src.ends_with("fat/src"));
    for want in ["--league", "all", "--channel", "chrome", "--backfill", "--out"] {
        assert!(args.iter().any(|a| a == want), "{want} in {args:?}");
    }
    assert!(args[0].ends_with("ingest_leagues.py") && args.iter().any(|a| std::path::Path::new(a).ends_with("ingest/raw")));
}

fn run_size(app: &mut App, ctx: &egui::Context, w: f32, h: f32, frames: usize) {
    for _ in 0..frames {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
    }
}

#[test]
fn every_screen_renders_at_macbook_window_sizes_and_picks_the_right_class() {
    use hub_app::layout::Class;
    let (mut app, ctx) = app_with_fixture("macbook");
    hub_app::library::build_match(&app.root, hub_app::library::Source::Sample, false, None, None, Default::default()).unwrap();
    app.lib.reload();
    app.prefs.relay_repo = "owner/repo".into();
    app.data.today = Some(day("2026-12-01"));
    app.prefs.last_weekly = "2026-11-24".into();
    let ix = app.data.index.clone().unwrap();
    let fw = ix.players.iter().find(|p| p.role == Some(ScoutRole::FW) && p.minutes >= 270.0).unwrap().id;
    let pid = app.lib.entries[0].s.players[0].id;
    // the default scaled windows of the 14, 16, 13 and 15 inch MacBook Pro, a half-width window, a phone
    for (w, h, class) in [(1512.0, 982.0, Class::Wide), (1728.0, 1117.0, Class::Wide), (1280.0, 800.0, Class::Wide), (1440.0, 900.0, Class::Wide), (900.0, 700.0, Class::Regular), (412.0, 915.0, Class::Compact)] {
        let screens = vec![Screen::Home, Screen::Matches, Screen::Scout, Screen::Compare, Screen::Settings, Screen::Hub(0), Screen::Report(0), Screen::Players(0), Screen::Player { m: 0, id: pid }, Screen::Viewer { m: 0, board: "08_box_entries_home".into() }, Screen::ScoutPlayer(fw)];
        for s in screens {
            app.stack = vec![Screen::Home, s.clone()];
            run_size(&mut app, &ctx, w, h, 3);
            assert_eq!(app.class, class, "{w}x{h} {s:?}");
        }
        // league strips (All 5 and Top 5 pills), both compare modes
        for league in [1usize, 2, 4, 6] {
            app.data.league = league;
            app.stack = vec![Screen::Home, Screen::Matches];
            run_size(&mut app, &ctx, w, h, 2);
        }
        app.data.league = 0;
        app.data.s_league = 3; // Bundesliga
        app.stack = vec![Screen::Home, Screen::Scout];
        run_size(&mut app, &ctx, w, h, 2);
        app.data.s_league = 0;
        for players in [false, true] {
            app.compare.players_mode = players;
            app.compare.pl_left = Some((SCOUT_KEY, fw));
            app.stack = vec![Screen::Home, Screen::Compare];
            run_size(&mut app, &ctx, w, h, 2);
        }
    }
}

/// A report saved before the desktop boards existed is built again when it is opened, from the packet on the device.
#[test]
fn a_saved_report_without_desktop_boards_is_built_again_on_open() {
    let (mut app, ctx) = app_with_fixture("wide");
    let packet = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout/sample_packet.json.gz");
    let mut m = app.data.catalog.clone().unwrap().leagues[0].matches[0].clone();
    // the catalog row names the match the packet holds
    m.id = read_packet(&packet).unwrap().id;
    let cat = std::sync::Arc::make_mut(app.data.catalog.as_mut().unwrap());
    cat.leagues[0].matches[0].id = m.id.clone();
    let dst = app.root.join("catalog").join(&m.url);
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    std::fs::copy(&packet, &dst).unwrap();
    let wait = |app: &mut App| {
        for _ in 0..1200 {
            if !app.build.lock().unwrap().running {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        run(app, &ctx, 1512.0, 3);
    };
    app.open_remote(&ctx, &m);
    wait(&mut app);
    assert_eq!(app.screen(), Screen::Hub(0));
    assert!(app.lib.entries[0].s.wide_boards);
    // turn it into a report of the old kind
    let dir = app.lib.entries[0].dir.clone();
    let text = std::fs::read_to_string(dir.join("summary.json")).unwrap();
    std::fs::write(dir.join("summary.json"), text.replace("\"wide_boards\":true", "\"wide_boards\":false")).unwrap();
    let board = dir.join("boards/20_match_statistics.wide.scene.json");
    std::fs::remove_file(&board).unwrap();
    app.lib.reload();
    app.stack = vec![Screen::Home];
    app.open_saved(&ctx, 0);
    assert!(matches!(app.screen(), Screen::Opening(_)), "it is built first");
    wait(&mut app);
    assert_eq!(app.screen(), Screen::Hub(0));
    assert!(board.exists() && app.lib.entries[0].s.wide_boards);
    // now it opens at once, and without its packet an old report still opens as it is
    app.stack = vec![Screen::Home];
    app.open_saved(&ctx, 0);
    assert_eq!(app.screen(), Screen::Hub(0));
    std::fs::write(dir.join("summary.json"), text.replace("\"wide_boards\":true", "\"wide_boards\":false")).unwrap();
    std::fs::remove_file(&dst).unwrap();
    app.lib.reload();
    app.stack = vec![Screen::Home];
    app.open_saved(&ctx, 0);
    assert_eq!(app.screen(), Screen::Hub(0));
}

#[test]
fn tables_open_on_a_league_that_has_matches_and_counts_say_what_they_count() {
    let (mut app, ctx) = app_with_fixture("tables_open");
    assert_eq!(app.data.count_line().unwrap(), "50 league matches · 8 Champions League · 36 other");
    let fx = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout/team_matches.json");
    let mut t: TeamMatches = serde_json::from_slice(&std::fs::read(fx).unwrap()).unwrap();
    t.rows.retain(|r| r.league == "bundesliga");
    std::fs::write(app.data.store.dir.join("team_matches.json"), serde_json::to_vec(&t).unwrap()).unwrap();
    app.data.reload();
    assert_eq!(League::TOP5[app.data.t_league], League::Bundesliga);
    // a league the person chose stays, matches or not
    app.data.t_league = 0;
    app.data.reload();
    assert_eq!(app.data.t_league, 0);
    app.stack = vec![Screen::Home, Screen::Table];
    run(&mut app, &ctx, 412.0, 2);
}
