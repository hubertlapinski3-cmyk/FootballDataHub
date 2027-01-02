//! Text at 150%. The size is one global, so this is the only test of its process.
use hub_app::{library, App, Screen};

#[test]
fn larger_text_reaches_the_hints_at_once_and_leaves_club_names_whole() {
    let dir = std::env::temp_dir().join(format!("datahub_large_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    hub_app::pretend_phone(true);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, dir.clone());
    app.prefs.onboarded = true;
    library::build_match(&dir, library::Source::Sample, false, None, None, Default::default()).unwrap();
    app.lib.reload();
    let s = &mut std::sync::Arc::make_mut(&mut app.lib.entries[0]).s;
    (s.home, s.home_short) = ("Union Berlin".into(), "Union Berlin".into());
    app.stack = vec![Screen::Home, Screen::Hub(0)];
    // a text box takes its hint from the style
    let hint = |ctx: &egui::Context| ctx.global_style().text_styles[&egui::TextStyle::Body].size;
    let frame = |app: &mut App, w: f32| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 915.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
        let text: Vec<String> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
        (hint(&ctx), text)
    };
    app.prefs.text_scale = 100;
    let normal = frame(&mut app, 540.0).0;
    app.prefs.text_scale = 150;
    for w in [360.0, 412.0, 540.0, 600.0, 700.0] {
        let (size, text) = frame(&mut app, w);
        assert!((size - normal * 1.5).abs() < 0.01, "{size} after {normal}");
        assert!(text.iter().any(|t| t == "Union Berlin") && !text.iter().any(|t| t.starts_with("Uni") && t.ends_with('…')), "{w}: {text:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
