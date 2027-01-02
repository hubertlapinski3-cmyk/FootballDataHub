//! Runs every screen headlessly through egui (no GPU) in empty and populated states.
use hub_app::{App, Screen};

fn run(app: &mut App, ctx: &egui::Context, frames: usize) {
    for _ in 0..frames {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(412.0, 915.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
    }
}

#[test]
fn empty_library_screens_do_not_panic() {
    let dir = std::env::temp_dir().join(format!("datahub_smoke_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    for s in [Screen::Home, Screen::Matches, Screen::Compare, Screen::Creator, Screen::Settings] {
        app.stack = vec![Screen::Home, s];
        run(&mut app, &ctx, 3);
    }
    // stale indices must not panic
    app.stack = vec![Screen::Home, Screen::Hub(7)];
    run(&mut app, &ctx, 2);
    assert_eq!(app.screen(), Screen::Home);
    // and closes an open sheet before the board under it
    let board = Screen::Viewer { m: 0, board: "10_pass_network_home_h1".into() };
    app.push(board.clone());
    app.viewer.show_export = true;
    app.back();
    assert!(!app.viewer.show_export && app.screen() == board);
    app.back();
    assert_eq!(app.screen(), Screen::Home);
}

#[test]
fn built_match_screens_and_back_navigation() {
    let dir = std::env::temp_dir().join(format!("datahub_smoke_b_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    hub_app::library::build_match(&dir, hub_app::library::Source::Sample, false, None, None, Default::default()).unwrap();
    app.lib.reload();
    let e = &app.lib.entries[0].s;
    assert_eq!(e.score, [2, 1]);
    assert!(e.boards.len() >= 39, "boards: {}", e.boards.len());
    let pid = e.players[0].id;
    let screens = vec![Screen::Hub(0), Screen::Viewer { m: 0, board: "10_pass_network_home_h1".into() }, Screen::Report(0), Screen::Players(0), Screen::Player { m: 0, id: pid }, Screen::Compare, Screen::Onboarding];
    for s in screens {
        app.stack = vec![Screen::Home, s];
        run(&mut app, &ctx, 3);
    }
    // a match that is built again while it is open stays on its page
    app.stack = vec![Screen::Home, Screen::Hub(0)];
    run(&mut app, &ctx, 2);
    app.hub_tab = hub_app::screens::HubTab::Boards;
    std::sync::Arc::make_mut(&mut app.lib.entries[0]).s.built_at.push('0');
    run(&mut app, &ctx, 2);
    assert!(app.hub_tab == hub_app::screens::HubTab::Boards);
    // Android back button pops the stack
    app.stack = vec![Screen::Home, Screen::Hub(0)];
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(412.0, 915.0))),
        events: vec![egui::Event::Key { key: egui::Key::BrowserBack, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
    assert_eq!(app.screen(), Screen::Home);
}

/// Mouse on the character designer, at the size of a computer window: a new character, another haircut, undo.
#[test]
fn a_character_is_designed_and_saved() {
    let dir = std::env::temp_dir().join(format!("datahub_smoke_designer_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    app.prefs.reduced_motion = true;
    let mut time = 1.0;
    let mut step = |app: &mut App, size: [f32; 2], events: Vec<egui::Event>| {
        time += 0.5;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())), time: Some(time), events, ..Default::default() };
        ctx.run_ui(input, |ui| app.frame(ui)).textures_delta.clear();
    };
    let desk = [1600.0, 900.0];
    app.stack = vec![Screen::Home, Screen::Designer];
    step(&mut app, desk, vec![]);
    let file = dir.join("characters.json");
    assert!(!file.exists(), "looking at the page saves nothing");
    let mut click = |app: &mut App, x: f32, y: f32| {
        let pos = egui::pos2(x, y);
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        step(app, desk, vec![egui::Event::PointerMoved(pos)]);
        step(app, desk, vec![button(true)]);
        step(app, desk, vec![button(false)]);
        step(app, desk, vec![]);
    };
    click(&mut app, 546.0, 124.0); // New
    assert_eq!((app.designer.all.len(), app.designer.at), (2, 1));
    click(&mut app, 1141.0, 778.0); // the third haircut
    let hair = |app: &App| app.designer.all[1].look["hair"].as_str().unwrap().to_string();
    assert_eq!(hair(&app), "waves");
    let saved = matchhub::characters::load(&dir);
    assert_eq!(saved, app.designer.all);
    click(&mut app, 1490.0, 205.0); // undo
    assert_eq!(hair(&app), "quiff");
    assert_eq!(matchhub::characters::load(&dir), app.designer.all);
    // every page of it, on every kind of window
    for size in [[320.0, 640.0], [412.0, 915.0], [900.0, 800.0], [1280.0, 780.0], [1706.0, 918.0]] {
        for tab in 0..5 {
            app.designer.tab = tab;
            step(&mut app, size, vec![]);
            step(&mut app, size, vec![]);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
