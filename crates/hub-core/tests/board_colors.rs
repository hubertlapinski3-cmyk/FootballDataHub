//! Board colour modes: Compare boards recolour a club colour to the series colour of its position.

use matchhub::render::svg::{Anchor, Prim, Svg};
use matchhub::theme::{BoardColorMode, Rgb, CONTRAST_FLOOR, PANEL};

#[test]
fn a_scene_recolours_a_team_colour_to_its_series_slot() {
    let mut s = Svg::new(100.0, 100.0);
    s.rect(0.0, 0.0, 10.0, 10.0, "#C60B1E", "");
    s.circle(5.0, 5.0, 3.0, "#c60b1e", "#FFFFFF", 1.0, "");
    s.t(5.0, 5.0, "x", 10.0, 400, "#C60B1E", Anchor::Start);
    s.rect(20.0, 0.0, 10.0, 10.0, "#00AA00", "");
    let scene = s.scene;
    let right = scene.recoloured("#C60B1E", BoardColorMode::series(1));
    let fills: Vec<String> = right.prims.iter().filter_map(|p| match p { Prim::R { f, .. } | Prim::C { f, .. } => Some(f.clone()), _ => None }).collect();
    assert_eq!(fills, vec!["#F43F5E", "#F43F5E", "#00AA00"]);
    let text_ok = right.prims.iter().any(|p| matches!(p, Prim::T { runs, .. } if runs[0].1 == "#F43F5E"));
    assert!(text_ok);
    // the original is untouched
    assert!(matches!(&scene.prims[0], Prim::R { f, .. } if f == "#C60B1E"));
}

#[test]
fn series_colours_clear_the_contrast_floor_on_the_surface() {
    for slot in 0..2 {
        let c = Rgb::hex(BoardColorMode::series(slot)).unwrap();
        assert!(c.contrast(Rgb::hex(PANEL).unwrap()) >= CONTRAST_FLOOR);
    }
}
