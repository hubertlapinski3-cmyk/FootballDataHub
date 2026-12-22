//! Geometric layout audit of every board in the phone (portrait) layout.
//!
//! Builds the bundled sample match, takes each of its boards after `portrait::reflow`, and checks
//! every text run of the reflowed scene (640 px wide):
//!   1. no text box leaves the phone column (x < 8 or x > 632),
//!   2. no two text boxes overlap by more than 2 px in both directions,
//!   3. no text is smaller than 11.5 px after scaling.

use matchhub::render::svg::{text_w, Prim, Scene};
use std::path::PathBuf;

#[derive(Debug)]
struct Violation {
    board: String,
    what: String,
}

/// The bundled sample laid out as StatsBomb open data (events are gzipped in the assets).
fn sample_root(tag: &str) -> PathBuf {
    use std::io::Read;
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-app/assets/sample");
    let root = std::env::temp_dir().join(format!("datahub_layout_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["matches/55", "events", "lineups"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    std::fs::copy(src.join("matches/55/282.json"), root.join("matches/55/282.json")).unwrap();
    std::fs::copy(src.join("lineups/3943043.json"), root.join("lineups/3943043.json")).unwrap();
    let mut events = vec![];
    flate2::read::GzDecoder::new(std::fs::File::open(src.join("events/3943043.json.gz")).unwrap()).read_to_end(&mut events).unwrap();
    std::fs::write(root.join("events/3943043.json"), events).unwrap();
    root
}

/// Text box in scene space, from the same width estimate the reflow uses.
fn text_box(p: &Prim) -> Option<(f32, f32, f32, f32, f32, String)> {
    let Prim::T { x, y, runs, sz, hd, a, .. } = p else { return None };
    let txt: String = runs.iter().map(|r| r.0.as_str()).collect();
    let w = text_w(&txt, *sz as f64, *hd) as f32;
    let (x0, x1) = match a {
        0 => (*x, x + w),
        1 => (x - w / 2.0, x + w / 2.0),
        _ => (x - w, *x),
    };
    Some((x0, y - sz, x1, y + sz * 0.3, *sz, txt))
}

/// A large rectangle with nothing inside it is an empty box (the reflow used to cut panels from their
/// contents). Inside means some other primitive has its anchor point within the rectangle.
fn empty_boxes(board: &str, sc: &Scene, out: &mut Vec<Violation>) {
    let anchor_of = |p: &Prim| -> Option<(f32, f32)> {
        match p {
            Prim::R { x, y, .. } | Prim::C { x, y, .. } | Prim::T { x, y, .. } | Prim::I { x, y, .. } => Some((*x, *y)),
            Prim::L { p, .. } | Prim::P { p, .. } => p.first().map(|q| (q[0], q[1])),
        }
    };
    for (i, p) in sc.prims.iter().enumerate() {
        let Prim::R { x, y, w, h, o, .. } = p else { continue };
        if *w <= 200.0 || *h <= 60.0 || *o < 0.5 {
            continue;
        }
        let inside = sc.prims.iter().enumerate().any(|(j, q)| {
            if i == j {
                return false;
            }
            match anchor_of(q) {
                Some((px, py)) => px >= *x && px <= x + w && py >= *y && py <= y + h,
                None => false,
            }
        });
        if !inside {
            out.push(Violation { board: board.into(), what: format!("empty box {:.0}x{:.0} at y {:.0}", w, h, y) });
        }
    }
}

fn audit(board: &str, sc: &Scene, out: &mut Vec<Violation>) {
    legend_keys(board, sc, out);
    let texts: Vec<(usize, (f32, f32, f32, f32, f32, String))> = sc.prims.iter().enumerate().filter_map(|(i, p)| text_box(p).map(|b| (i, b))).collect();
    for (_, (x0, _, x1, _, sz, txt)) in &texts {
        if *x0 < 8.0 || *x1 > 632.0 {
            out.push(Violation { board: board.into(), what: format!("out of column x {:.0}..{:.0}: {:?}", x0, x1, txt) });
        }
        if *sz < 11.5 {
            out.push(Violation { board: board.into(), what: format!("too small {:.1}: {:?}", sz, txt) });
        }
    }
    for i in 0..texts.len() {
        for j in i + 1..texts.len() {
            let (a, b) = (&texts[i].1, &texts[j].1);
            // one text prim split into several runs is a single object: its runs never overlap each other
            // the text box: one em above the baseline, 0.3 em below (the same box the reflow uses)
            let ox = a.2.min(b.2) - a.0.max(b.0);
            let oy = a.3.min(b.3) - a.1.max(b.1);
            if ox > 2.0 && oy > 2.0 {
                out.push(Violation { board: board.into(), what: format!("overlap {:?} / {:?} ({:.0}x{:.0})", a.5, b.5, ox, oy) });
            }
        }
    }
}

fn shape_box(p: &Prim) -> Option<(f32, f32, f32, f32)> {
    match p {
        Prim::R { x, y, w, h, .. } => Some((*x, *y, x + w, y + h)),
        Prim::C { x, y, r, .. } => Some((x - r, y - r, x + r, y + r)),
        Prim::L { p, .. } | Prim::P { p, .. } if !p.is_empty() => {
            Some(p.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q[0]), b.1.min(q[1]), b.2.max(q[0]), b.3.max(q[1]))))
        }
        _ => None,
    }
}

/// Legend keys: a small shape just left of a label on its line is that label's key. It must keep a
/// clear gap before its own label and must not sit on any other label.
fn legend_keys(board: &str, sc: &Scene, out: &mut Vec<Violation>) {
    let texts: Vec<(usize, (f32, f32, f32, f32, f32, String))> = sc.prims.iter().enumerate().filter_map(|(i, p)| text_box(p).map(|b| (i, b))).collect();
    // (label index, key box) for every label with a small shape just left of it
    let mut keyed: Vec<(usize, (f32, f32, f32, f32), f32)> = vec![];
    for (ti, (pi, (x0, y0, _, y1, _, _))) in texts.iter().enumerate() {
        // numbers centred on dots are not legend labels
        if matches!(sc.prims[*pi], Prim::T { a, .. } if a != 0) {
            continue;
        }
        let base = *y1 - (*y1 - *y0) * 0.3 / 1.3;
        for q in &sc.prims {
            let Some((bx0, by0, bx1, by1)) = shape_box(q) else { continue };
            if matches!(q, Prim::C { sw, f, .. } | Prim::R { sw, f, .. } | Prim::P { sw, f, .. } if *sw > 0.2 && f != "none") {
                continue;
            }
            let (cy, bw, bh) = ((by0 + by1) / 2.0, bx1 - bx0, by1 - by0);
            if bw > 30.0 || bh > if matches!(q, Prim::R { .. }) { 18.0 } else { 24.0 } || bx1 > *x0 + 8.0 || bx0 < *x0 - 40.0 || cy < base - 18.0 || cy > base + 6.0 {
                continue;
            }
            keyed.push((ti, (bx0, by0, bx1, by1), base));
        }
    }
    // a legend is a row of two or more keyed labels; a single dot beside a name is a data label
    for &(ti, (bx0, by0, bx1, by1), base) in &keyed {
        if keyed.iter().filter(|k| k.0 != ti && (k.2 - base).abs() <= 4.0).count() < 1 {
            continue;
        }
        let (x0, txt) = (texts[ti].1 .0, &texts[ti].1 .5);
        if x0 - bx1 < 7.9 {
            out.push(Violation { board: board.into(), what: format!("legend key {:.1}px from {:?}", x0 - bx1, txt) });
        }
        for (tj, (_, (a0, a1, a2, a3, _, other))) in texts.iter().enumerate() {
            if tj != ti && bx1.min(*a2) - bx0.max(*a0) > 1.0 && by1.min(*a3) - by0.max(*a1) > 1.0 {
                out.push(Violation { board: board.into(), what: format!("legend key of {:?} sits on {:?}", txt, other) });
            }
        }
    }
}

/// Builds every board of the sample once and returns the reflowed scenes.
fn sample_scenes(tag: &str) -> Vec<(String, Scene)> {
    let dir = std::env::temp_dir().join(format!("datahub_layout_{}_{tag}_out", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let models = matchhub::embedded_models();
    let opts = matchhub::BuildOptions { cache_dir: dir.clone(), online: false, ..Default::default() };
    let input = matchhub::Input::StatsBomb(sample_root(tag), 3943043);
    let mut noop = |_: &str, _: f32| {};
    let out = matchhub::build(&input, &opts, &models, &mut noop).expect("sample builds");
    let _ = std::fs::remove_dir_all(&dir);
    out.boards.iter().map(|b| (b.id.clone(), serde_json::from_str(&b.scene).unwrap_or_else(|e| panic!("{}: scene json: {e}", b.id)))).collect()
}

/// Known open item: large panels whose contents were dropped or moved by label de-collision.
#[test]
fn no_empty_panels_on_any_board() {
    let mut v = vec![];
    for (id, sc) in sample_scenes("panels") {
        empty_boxes(&id, &sc, &mut v);
    }
    assert!(v.is_empty(), "empty panels: {:?}", v.iter().map(|x| format!("{} {}", x.board, x.what)).collect::<Vec<_>>());
}

#[test]
fn every_board_is_clear_on_the_phone_column() {
    let dir = std::env::temp_dir().join(format!("datahub_layout_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let models = matchhub::embedded_models();
    let opts = matchhub::BuildOptions { cache_dir: dir.clone(), online: false, ..Default::default() };
    let input = matchhub::Input::StatsBomb(sample_root("final"), 3943043);
    let mut noop = |_: &str, _: f32| {};
    let out = matchhub::build(&input, &opts, &models, &mut noop).expect("sample builds");
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(out.boards.len(), 68, "the sample has 68 boards (31 sections of boards, players included)");
    let mut violations = vec![];
    let mut count = 0;
    for b in &out.boards {
        let sc: Scene = serde_json::from_str(&b.scene).unwrap_or_else(|e| panic!("{}: scene json: {e}", b.id));
        assert!((sc.w - 640.0).abs() < 0.5, "{} is not in the 640 px phone column (w = {})", b.id, sc.w);
        audit(&b.id, &sc, &mut violations);
        count += 1;
    }
    assert_eq!(count, 68);
    if !violations.is_empty() {
        let mut by_board: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for v in &violations {
            by_board.entry(v.board.clone()).or_default().push(v.what.clone());
        }
        let report: String = by_board.iter().map(|(b, w)| format!("{b}:\n  {}\n", w.join("\n  "))).collect();
        std::fs::write(std::env::temp_dir().join("datahub_layout_report.txt"), &report).ok();
        panic!("{} layout violations on {} boards:\n{report}", violations.len(), by_board.len());
    }
}



/// The desktop layout: every match board also keeps its 1600 px landscape original, with its text on the canvas and
/// the reading note clear of the panels. Player cards are a portrait design of their own.
#[test]
fn every_match_board_has_a_desktop_layout() {
    let dir = std::env::temp_dir().join(format!("datahub_layout_{}_wide_out", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let opts = matchhub::BuildOptions { cache_dir: dir.clone(), online: false, ..Default::default() };
    let input = matchhub::Input::StatsBomb(sample_root("wide"), 3943043);
    let out = matchhub::build(&input, &opts, &matchhub::embedded_models(), &mut |_: &str, _: f32| {}).expect("sample builds");
    let _ = std::fs::remove_dir_all(&dir);
    let mut bad = vec![];
    for b in &out.boards {
        if b.id.starts_with("31_player_") {
            assert!(b.wide_scene.is_empty(), "{} has one layout", b.id);
            continue;
        }
        let sc: Scene = serde_json::from_str(&b.wide_scene).unwrap_or_else(|e| panic!("{}: desktop scene json: {e}", b.id));
        assert!(sc.w == 1600.0 && sc.h < sc.w, "{} is landscape: {} x {}", b.id, sc.w, sc.h);
        for (i, p) in sc.prims.iter().enumerate() {
            let Prim::T { x, y, runs, sz, a, .. } = p else { continue };
            let txt: String = runs.iter().map(|r| r.0.as_str()).collect();
            let w = text_w(&txt, *sz as f64, false) as f32;
            let left = match a { 1 => x - w / 2.0, 2 => x - w, _ => *x };
            if left < 0.0 || left + w > sc.w + 8.0 || *y > sc.h {
                bad.push(format!("{}: '{txt}' leaves the canvas", b.id));
            }
            if sc.footer_start > 0 && i >= sc.footer_start {
                for q in &sc.prims[..sc.footer_start] {
                    if let Prim::R { x: rx, y: ry, w: rw, h: rh, .. } = q {
                        if *rh > 100.0 && left < rx + rw && left + w > *rx && y - sz < ry + rh && *y > *ry {
                            bad.push(format!("{}: the reading note touches a panel", b.id));
                        }
                    }
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
