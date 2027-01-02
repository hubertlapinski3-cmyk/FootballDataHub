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
    assert!(app.fantasy.draft.is_none());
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
    assert!(app.fantasy.draft.is_none() && k.squad.len() == 15 && k.squad.contains(&kimmich) && !k.squad.contains(&out));
    assert!(k.xi.len() == 11 && k.xi.contains(&kimmich), "he takes the place of the one who left");
    assert_eq!(k.stars, before.stars);
    // 27.94M are left: a second one for 27.63M fits once a forward has gone
    app.fantasy_trade(id(&app, "Campbell"));
    app.fantasy_trade(diaz);
    assert!(app.fantasy_draft().contains(&diaz));
    // selling and buying back is no transfer
    app.fantasy_trade(diaz);
    app.fantasy_trade(id(&app, "Campbell"));
    assert!(app.fantasy.draft.is_none());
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
