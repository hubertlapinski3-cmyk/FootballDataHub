pub mod boards1;
pub mod boards2;
pub mod boards3;
pub mod frame;
pub mod pdf;
pub mod pitch;
pub mod scout;
pub mod team;
pub mod portrait;
pub mod svg;

use crate::model::Side;
use crate::store::TeamMatchRow;
use anyhow::Result;
use frame::Ctx;
use serde::Serialize;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Serialize)]
pub struct Board {
    pub id: String,
    pub title: String,
    pub section: String,
    pub how: String,
    pub width: f64,
    pub height: f64,
    #[serde(skip)]
    pub svg: String,
    /// JSON vector scene for native, interactive rendering in the app
    #[serde(skip)]
    pub scene: String,
    /// The same board as it was drawn, 1600 px landscape, for a computer window (empty when `scene` is already the
    /// only layout, as on the player cards)
    #[serde(skip)]
    pub wide_scene: String,
    /// Feeds whose events this board draws (empty when it has nothing to draw).
    #[serde(default)]
    pub sources: Vec<String>,
    /// True when the data this board needs is absent: the app hides it instead of showing zeros.
    #[serde(default)]
    pub empty: bool,
}

impl Board {
    pub fn new(id: &str, title: &str, s: svg::Svg) -> Board {
        let how = s.how.clone();
        // phone layout: pitch-and-panel boards are recomposed into one portrait column; a computer window
        // draws the landscape original
        let portrait = portrait::reflow(&s.scene);
        let (w, h) = match &portrait {
            Some(p) => (p.w as f64, p.h as f64),
            None => (s.w, s.h),
        };
        let scene = serde_json::to_string(portrait.as_ref().unwrap_or(&s.scene)).unwrap_or_default();
        let wide_scene = if portrait.is_some() { serde_json::to_string(&s.scene).unwrap_or_default() } else { String::new() };
        Board { id: id.to_string(), title: title.to_string(), section: section_of(id).into(), how, width: w, height: h, svg: s.finish(crate::theme::BG), scene, wide_scene, sources: vec![], empty: false }
    }
}

pub fn section_of(id: &str) -> &'static str {
    let n: u32 = id.get(0..2).and_then(|x| x.parse().ok()).unwrap_or(0);
    match n {
        1 | 2 | 6 | 7 | 24 => "Chances and goals",
        5 | 8 | 9 | 10 | 21 | 26 => "Creation and progression",
        11 | 12 | 13 | 14 | 18 | 19 | 23 | 25 => "Territory and defence",
        3 | 4 | 15 | 16 | 20 | 27 | 28 => "Match state and simulation",
        29 | 30 => "Context",
        _ => "Players",
    }
}

/// Every board for a match, in report order.
pub fn all_boards(c: &Ctx, store: &[TeamMatchRow]) -> Vec<Board> {
    use boards1::*;
    use boards2::*;
    use boards3::*;
    let mut v = vec![xg_flow(c)];
    v.extend(goal_origins(c));
    v.push(win_probability(c));
    v.push(set_pieces(c));
    v.push(corridors(c));
    v.push(shot_anatomy(c));
    for s in Side::both() {
        v.push(shot_map(c, s));
    }
    for s in Side::both() {
        v.push(box_entries(c, s));
    }
    for s in Side::both() {
        v.push(passing_by_third(c, s));
    }
    for s in Side::both() {
        v.push(pass_network(c, s, 1));
        v.push(pass_network(c, s, 2));
    }
    for s in Side::both() {
        v.push(defensive_activity(c, s));
    }
    for s in Side::both() {
        v.push(high_regains(c, s));
    }
    v.push(high_turnovers(c));
    v.push(ppda_timeline(c));
    v.push(momentum(c));
    v.push(game_state(c));
    v.push(vaep(c));
    v.push(zones(c));
    v.push(transitions(c));
    v.push(match_stats(c));
    for s in Side::both() {
        v.push(xt_heatmap(c, s));
    }
    v.push(gk_frames(c));
    v.push(height_length(c));
    v.push(chance_vs_finishing(c));
    v.push(press_triggers(c));
    v.push(progression_scatter(c));
    v.push(funnel(c));
    v.push(entry_routes(c));
    let comp: Vec<TeamMatchRow> = store.iter().filter(|r| r.competition == c.m.competition && r.metric_version == crate::METRIC_VERSION).cloned().collect();
    v.push(context_territory(c, &comp));
    v.push(context_pressing(c, &comp));
    let mut ps: Vec<&crate::derive::metrics::PlayerStats> = c.a.players.iter().filter(|p| p.minutes >= 1.0).collect();
    ps.sort_by(|a, b| (a.side.map(|s| s.idx()), a.shirt).cmp(&(b.side.map(|s| s.idx()), b.shirt)));
    for p in ps {
        v.push(player_card(c, p));
    }
    // Which feeds each board draws on, and whether it has anything to draw at all.
    for b in v.iter_mut() {
        let (sources, empty) = coverage(c.m, &b.id);
        b.sources = sources;
        b.empty = empty;
    }
    v
}

/// Feeds behind a board's data and whether it is empty. Boards are grouped by what they need:
/// shots, passes, defensive actions, or any event at all.
fn coverage(m: &crate::model::Match, id: &str) -> (Vec<String>, bool) {
    use crate::model::Kind;
    let n: u32 = id.get(0..2).and_then(|x| x.parse().ok()).unwrap_or(0);
    let kinds: &[Kind] = match n {
        1 | 2 | 6 | 7 | 24 => &[Kind::Shot],
        5 | 8 | 9 | 10 | 17 | 21 | 26 | 27 | 28 | 31 => &[Kind::Pass],
        11 | 12 | 13 | 14 | 18 | 19 | 23 | 25 => &[Kind::Tackle, Kind::Interception, Kind::Block, Kind::Clearance, Kind::Recovery, Kind::Aerial, Kind::Challenge],
        _ => &[],
    };
    let picked: Vec<&crate::model::Event> = if kinds.is_empty() {
        m.events.iter().collect()
    } else {
        m.events.iter().filter(|e| kinds.contains(&e.kind)).collect()
    };
    let mut sources: Vec<String> = vec![];
    for e in &picked {
        let s = if e.source.is_empty() { "whoscored" } else { e.source.as_str() };
        if !sources.iter().any(|x| x == s) {
            sources.push(s.to_string());
        }
    }
    (sources, picked.is_empty())
}

fn fontdb() -> &'static std::sync::Arc<resvg::usvg::fontdb::Database> {
    static DB: OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        for (data, _) in crate::fonts::FONTS {
            db.load_font_data(data.to_vec());
        }
        db.set_sans_serif_family("Inter");
        std::sync::Arc::new(db)
    })
}

/// Rasterise an SVG string to RGBA pixels at the given scale.
pub fn rasterize(svg: &str, scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb = fontdb().clone();
    let tree = resvg::usvg::Tree::from_str(svg, &opt)?;
    let size = tree.size();
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h).ok_or_else(|| anyhow::anyhow!("pixmap"))?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    // demultiply for consumers expecting straight alpha
    let data = pm.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    Ok((w, h, data))
}

pub fn save_png(svg: &str, path: &Path, scale: f32) -> Result<()> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb = fontdb().clone();
    let tree = resvg::usvg::Tree::from_str(svg, &opt)?;
    let size = tree.size();
    let mut pm = resvg::tiny_skia::Pixmap::new((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32).ok_or_else(|| anyhow::anyhow!("pixmap"))?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    pm.save_png(path)?;
    Ok(())
}

pub fn crest_data_uri(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mime = if bytes.starts_with(b"\x89PNG") { "image/png" } else if bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") { "image/svg+xml" } else { "image/jpeg" };
    Some(format!("data:{mime};base64,{}", svg::base64(&bytes)))
}
