//! The Fantasy screens, headless, on the bundled official snapshot without any match data.
use hub_app::{App, Screen};
use matchhub::fantasy::Pos;

fn run(app: &mut App, ctx: &egui::Context, w: f32, frames: usize) {
    for _ in 0..frames {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 860.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
    }
}

fn app(tag: &str) -> (App, egui::Context) {
    let dir = std::env::temp_dir().join(format!("datahub_fantasyui_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("catalog")).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir);
    app.prefs.onboarded = true;
    app.data.refresh_started = true;
    app.fantasy.plan_wait = true;
    app.fantasy.clock = Some("2027-01-02T12:00:00Z".parse().unwrap());
    app.fantasy_set(vec![], Default::default(), 0);
    app.stack = vec![Screen::Home, Screen::Fantasy];
    run(&mut app, &ctx, 412.0, 2);
    (app, ctx)
}

fn id(app: &App, name: &str) -> u64 {
    app.fantasy.rated.iter().find(|p| p.name.ends_with(name)).unwrap_or_else(|| panic!("{name}")).id
}

#[test]
fn every_fantasy_page_draws_at_phone_and_desktop_width() {
    let (mut app, ctx) = app("pages");
    assert_eq!(app.fantasy.rated.len(), 566);
    for w in [320.0, 412.0, 1400.0] {
        for tab in 0..4 {
            app.fantasy.tab = tab;
            run(&mut app, &ctx, w, 2);
        }
        app.fantasy.tab = 0;
        app.fantasy.past = Some(14);
        run(&mut app, &ctx, w, 2);
        app.fantasy.past = None;
        app.fantasy.tab = 1;
        for sort in 0..hub_app::screens::MARKET_SORTS.len() {
            app.fantasy.market.sort = sort;
            run(&mut app, &ctx, w, 1);
        }
        app.fantasy.market.open = true;
        run(&mut app, &ctx, w, 2);
        for name in ["Karius", "Kane"] {
            app.fantasy.selected = Some(id(&app, name));
            run(&mut app, &ctx, w, 2);
            // back closes the player, then the filter, and only then the screen
            app.back();
            assert!(app.fantasy.selected.is_none() && app.stack.last() == Some(&Screen::Fantasy));
        }
        app.back();
        assert!(!app.fantasy.market.open && app.stack.last() == Some(&Screen::Fantasy));
    }
    app.back();
    assert_eq!(app.stack.last(), Some(&Screen::Home));
}

#[test]
fn transfers_stay_a_draft_until_they_are_confirmed() {
    let (mut app, _) = app("draft");
    let before = app.fantasy.keep.clone();
    assert_eq!(before.squad.len(), 15);
    let (out, kimmich, kane, diaz) = (id(&app, "Eggestein"), id(&app, "Kimmich"), id(&app, "Kane"), id(&app, "Díaz"));
    // fifteen already
    app.fantasy_trade(kimmich);
    assert!(app.fantasy.keep.draft.is_none());
    app.fantasy_trade(out);
    // fourteen cannot be confirmed
    app.fantasy_confirm();
    assert_eq!(app.fantasy.keep.squad, before.squad);
    // the official app marks him as out
    app.fantasy_trade(kane);
    assert_eq!(app.fantasy_draft().len(), 14);
    app.fantasy_trade(kimmich);
    app.fantasy_confirm();
    let k = &app.fantasy.keep;
    assert!(app.fantasy.keep.draft.is_none() && k.squad.len() == 15 && k.squad.contains(&kimmich) && !k.squad.contains(&out));
    assert!(k.xi.len() == 11 && k.xi.contains(&kimmich), "he takes the place of the one who left");
    assert_eq!(k.stars, before.stars);
    // 27.94M are left: a second one for 27.63M fits once a forward has gone
    app.fantasy_trade(id(&app, "Campbell"));
    app.fantasy_trade(diaz);
    assert!(app.fantasy_draft().contains(&diaz));
    // selling and buying back is no transfer
    app.fantasy_trade(diaz);
    app.fantasy_trade(id(&app, "Campbell"));
    assert!(app.fantasy.keep.draft.is_none());
}

#[test]
fn a_change_of_places_keeps_the_formation_legal_and_each_line_has_one_star() {
    let (mut app, _) = app("sub");
    let xi = app.fantasy.keep.xi.clone();
    // a goalkeeper cannot make way for a midfielder
    app.fantasy_sub(id(&app, "Banzuzi"));
    app.fantasy_sub(id(&app, "Karius"));
    assert_eq!(app.fantasy.keep.xi, xi);
    app.fantasy_sub(id(&app, "Banzuzi"));
    app.fantasy_sub(id(&app, "Eggestein"));
    assert!(app.fantasy.keep.xi.contains(&id(&app, "Banzuzi")) && app.fantasy.keep.xi.len() == 11);
    app.fantasy_star(id(&app, "Banzuzi"));
    let stars = &app.fantasy.keep.stars;
    let pos: Vec<Pos> = stars.iter().map(|s| app.fantasy.rated.iter().find(|p| p.id == *s).unwrap().pos).collect();
    assert!(stars.len() == 3 && stars.contains(&id(&app, "Banzuzi")) && !stars.contains(&id(&app, "Maza")), "{pos:?}");
}

#[test]
fn a_squad_that_is_not_full_still_stands_on_the_pitch() {
    let (mut app, ctx) = app("partial");
    app.fantasy.keep.squad.truncate(5);
    for w in [320.0, 1400.0] {
        run(&mut app, &ctx, w, 2);
    }
    app.fantasy.keep.squad.clear();
    run(&mut app, &ctx, 412.0, 2);
}

#[test]
fn a_draft_survives_a_restart_and_a_sold_player_who_is_out_can_come_back() {
    let (mut app, ctx) = app("restart");
    let before = app.fantasy.keep.squad.clone();
    let karius = id(&app, "Karius");
    app.fantasy.rated.iter_mut().find(|p| p.id == karius).unwrap().official.as_mut().unwrap().unavailable = true;
    app.fantasy_trade(karius);
    assert_eq!(app.fantasy_draft().len(), 14);
    let mut again = App::new(&ctx, app.root.clone());
    again.prefs.onboarded = true;
    again.data.refresh_started = true;
    again.fantasy.clock = app.fantasy.clock;
    again.fantasy_set(vec![], Default::default(), 0);
    again.stack = vec![Screen::Home, Screen::Fantasy];
    run(&mut again, &ctx, 412.0, 2);
    assert!(again.fantasy_draft().len() == 14 && again.fantasy.keep.squad == before);
    app.fantasy_trade(karius);
    assert!(app.fantasy.keep.draft.is_none(), "the official mark must not keep him from his own squad");
    // a player bought this minute is known by name at once: the ids change when match data comes or goes
    app.fantasy_trade(karius);
    let new = app.fantasy.rated.iter().find(|p| p.pos == Pos::GK && p.id != karius && !p.unavailable() && !before.contains(&p.id) && p.price_m.is_some_and(|v| v < 5.0)).unwrap();
    let (new, name) = (new.id, new.name.clone());
    app.fantasy_trade(new);
    let saved = matchhub::fantasy::Keep::load(&app.fantasy_path());
    assert!(saved.draft.unwrap().contains(&new) && saved.names[&new] == name);
}

#[test]
fn matches_fetched_while_the_app_is_open_reach_fantasy() {
    let dir = std::env::temp_dir().join(format!("datahub_fantasyui_{}_fetched", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("catalog")).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    app.data.refresh_started = true;
    app.stack = vec![Screen::Home, Screen::Fantasy];
    run(&mut app, &ctx, 412.0, 2);
    assert_eq!(app.fantasy.load.lock().unwrap().matches, 0);
    // a fetch of a whole season runs for hours: what it has so far counts already
    app.data.task.lock().unwrap().running = true;
    let fx = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout");
    std::fs::copy(fx.join("catalog.json"), dir.join("catalog/catalog.json")).unwrap();
    assert!(app.watch_data_now(&ctx));
    let url = app.data.catalog.as_ref().unwrap().league("bundesliga").unwrap().matches[0].url.clone();
    let packet = dir.join("catalog").join(url);
    std::fs::create_dir_all(packet.parent().unwrap()).unwrap();
    std::fs::copy(fx.join("sample_packet.json.gz"), packet).unwrap();
    for _ in 0..200 {
        run(&mut app, &ctx, 412.0, 1);
        if app.fantasy.load.lock().unwrap().matches == 1 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the new match was not read");
}

#[test]
fn a_newer_price_list_is_taken_without_a_restart_and_leaves_the_squad_alone() {
    let (mut app, ctx) = app("newer");
    app.fantasy_trade(id(&app, "Eggestein"));
    app.fantasy_trade(id(&app, "Kimmich"));
    app.fantasy_confirm();
    let squad = app.fantasy.keep.squad.clone();
    std::fs::create_dir_all(app.import_dir()).unwrap();
    std::fs::write(app.import_dir().join("fantasy-prices-2027-01-05.csv"), matchhub::fantasy_official::PRICES.1).unwrap();
    app.tab(Screen::Home);
    run(&mut app, &ctx, 412.0, 1);
    app.now += 1.0;
    app.tab(Screen::Fantasy);
    run(&mut app, &ctx, 412.0, 2);
    assert_eq!(app.fantasy.sheet.as_ref().unwrap().captured.to_string(), "2027-01-05");
    assert_eq!(app.fantasy.keep.squad, squad);
}

#[test]
fn the_same_fifteen_keep_their_value_and_the_official_team_clears_the_note() {
    let (mut app, ctx) = app("value");
    let text = |app: &mut App, w: f32| -> Vec<String> {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 3000.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, v: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => v.push(t.galley.text().to_string()),
                egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        let mut v = vec![];
        out.shapes.iter().for_each(|s| walk(&s.shape, &mut v));
        v
    };
    assert!(text(&mut app, 412.0).iter().any(|t| t == "144.05M"));
    app.fantasy_optimize_xi();
    let t = text(&mut app, 412.0);
    assert!(t.iter().any(|t| t == "144.05M") && t.iter().any(|t| t == "39.18M"), "{t:?}");
    assert!(app.fantasy.note.is_some());
    app.fantasy_star(id(&app, "Karius"));
    assert!(app.fantasy.note.is_none(), "its points were those of other Stars");
    // whoever is out is refused on his own page too, with the reason
    for (name, why) in [("Kane", "marked unavailable"), ("Olise", "6 MID at most"), ("Díaz", "15 players already")] {
        app.fantasy.selected = Some(id(&app, name));
        let t = text(&mut app, 320.0);
        assert!(t.iter().any(|t| t == "Buy") && t.iter().any(|t| t.contains(why)), "{name}: {t:?}");
    }
}
