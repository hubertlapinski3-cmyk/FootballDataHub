//! Fantasy: scouting for the 2026/27 Official Bundesliga Fantasy Manager. Filters, the three Star player picks, the Best
//! Buys table, a point-source breakdown of the selected player and the squad drawer with the automatic eleven.

use super::*;
use crate::layout::Class;
use egui::{CornerRadius, Rect, ScrollArea};
use matchhub::fantasy::{self as fx, Keep, Next, Panel, PlayerSeason, Pos, Src, Strength};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const SORTS: [&str; 6] = ["Buy Score", "Pts / 90", "Floor / 90", "Ceiling / 90", "Value / €M", "Total Pts"];

/// The season of every Bundesliga player from the stored matches.
#[derive(Default)]
pub struct Loaded {
    pub running: bool,
    pub version: u32,
    pub matches: usize,
    pub players: Vec<PlayerSeason>,
    pub strengths: BTreeMap<String, Strength>,
    pub error: Option<String>,
}

pub struct FantasyUi {
    /// 0 ALL, then GK, DEF, MID, FOR
    pub pos: usize,
    pub club: Option<String>,
    pub min_minutes: f32,
    pub sort: usize,
    pub desc: bool,
    pub selected: Option<u64>,
    pub keep: Keep,
    pub keep_loaded: bool,
    pub load: Arc<Mutex<Loaded>>,
    started: bool,
    /// players rated against the feeds and filters: rebuilt when the stamp changes
    pub rated: Vec<PlayerSeason>,
    stamp: (u32, String, i32),
}

impl Default for FantasyUi {
    fn default() -> Self {
        FantasyUi { pos: 0, club: None, min_minutes: 450.0, sort: 0, desc: true, selected: None, keep: Keep::default(), keep_loaded: false, load: Default::default(), started: false, rated: vec![], stamp: (u32::MAX, String::new(), -1) }
    }
}

fn sort_value(p: &PlayerSeason, sort: usize) -> f64 {
    match sort {
        0 => p.buy_score as f64,
        1 => p.pts_90,
        2 => p.floor_pts_90,
        3 => p.ceiling_pts_90,
        4 => p.value_per_m.unwrap_or(-1.0),
        _ => p.total as f64,
    }
}

/// The three-letter tag of a club for the next-opponent badges: `BVB (H)`.
fn tag(n: &Next) -> String {
    let t: String = n.opponent.split_whitespace().filter(|w| w.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false)).map(|w| w.chars().take(1).collect::<String>()).collect::<String>().to_uppercase();
    let t = if t.chars().count() >= 2 { t.chars().take(3).collect::<String>() } else { n.opponent.chars().take(3).collect::<String>().to_uppercase() };
    format!("{t} {}", if n.home { "H" } else { "A" })
}

fn pos_pill(ui: &mut Ui, pos: Pos) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(38.0, 18.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(BUTTON_RADIUS), if is_dark() { BG_SIDEBAR } else { LIGHT_SIDEBAR });
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, pos.label(), semi(10.5), accent());
}

impl App {
    pub fn fantasy_path(&self) -> std::path::PathBuf {
        crate::data::store_dir(&self.root, &self.data.mode).join("fantasy.json")
    }

    fn fantasy_save(&self) {
        let _ = self.fantasy.keep.save(&self.fantasy_path());
    }

    /// Hands the season to the screen (the harness and tests set it directly).
    pub fn fantasy_set(&mut self, players: Vec<PlayerSeason>, strengths: BTreeMap<String, Strength>, matches: usize) {
        let mut l = self.fantasy.load.lock().unwrap();
        l.players = players;
        l.strengths = strengths;
        l.matches = matches;
        l.version += 1;
        l.running = false;
        self.fantasy.started = true;
    }

    /// Reads the stored Bundesliga packets of the season in the background.
    fn fantasy_start(&mut self, ctx: &egui::Context) {
        if self.fantasy.started {
            return;
        }
        self.fantasy.started = true;
        let Some(cat) = self.data.catalog.clone() else {
            self.fantasy.load.lock().unwrap().error = Some("No league data yet. Pull the weekend matches first.".into());
            return;
        };
        let store = self.data.store.clone();
        let load = self.fantasy.load.clone();
        load.lock().unwrap().running = true;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut ms = vec![];
            if let Some(l) = cat.league("bundesliga") {
                for m in &l.matches {
                    if let Some(p) = store.cached_packet(m) {
                        if let Ok(x) = matchhub::catalog::read_packet(&p) {
                            ms.push(x);
                        }
                    }
                }
            }
            let players = fx::season(&ms);
            let st = fx::strengths(&ms);
            let mut l = load.lock().unwrap();
            l.matches = ms.len();
            l.players = players;
            l.strengths = st;
            l.version += 1;
            l.running = false;
            if ms.is_empty() {
                l.error = Some("No Bundesliga matches on this device yet. Pull the weekend matches to download them.".into());
            }
            ctx.request_repaint();
        });
    }

    /// The next three Bundesliga opponents of every club from the pulled ESPN fixtures.
    fn fantasy_next(&self) -> BTreeMap<String, Vec<Next>> {
        let mut out: BTreeMap<String, Vec<Next>> = BTreeMap::new();
        if let Some(f) = &self.data.feeds {
            for x in f.fixtures.iter().filter(|x| x.league == "bundesliga") {
                let h = out.entry(x.home_club.clone()).or_default();
                if h.len() < 3 {
                    h.push(Next { opponent_club: x.away_club.clone(), opponent: x.away.clone(), home: true });
                }
                let a = out.entry(x.away_club.clone()).or_default();
                if a.len() < 3 {
                    a.push(Next { opponent_club: x.home_club.clone(), opponent: x.home.clone(), home: false });
                }
            }
        }
        out
    }

    fn fantasy_refresh(&mut self) {
        let (version, players, st) = {
            let l = self.fantasy.load.lock().unwrap();
            (l.version, l.players.clone(), l.strengths.clone())
        };
        let stamp = (version, self.data.feeds.as_ref().map(|f| f.pulled_at.clone()).unwrap_or_default(), self.fantasy.min_minutes as i32);
        if stamp != self.fantasy.stamp {
            let mut ps = players;
            fx::rate(&mut ps, &st, &self.fantasy_next(), self.fantasy.min_minutes as f64);
            self.fantasy.rated = ps;
            self.fantasy.stamp = stamp;
        }
        for p in &mut self.fantasy.rated {
            p.price_m = self.fantasy.keep.prices.get(&p.id).copied();
            p.value_per_m = p.price_m.filter(|m| *m > 0.0).map(|m| p.pts_90 / m as f64);
        }
    }

    fn fantasy_next_of(&self, club: &str) -> Vec<Next> {
        self.fantasy_next().remove(club).unwrap_or_default()
    }

    pub fn fantasy_screen(&mut self, ui: &mut Ui) {
        self.in_column(ui, 1360.0, |s, ui| s.fantasy_inner(ui));
    }

    fn fantasy_inner(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if !self.fantasy.keep_loaded {
            self.fantasy.keep = Keep::load(&self.fantasy_path());
            self.fantasy.keep_loaded = true;
        }
        self.fantasy_start(&ctx);
        self.fantasy_refresh();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| {
            if top_bar(ui, "Fantasy", true) {
                self.back();
            }
            let (running, err, matches) = {
                let l = self.fantasy.load.lock().unwrap();
                (l.running, l.error.clone(), l.matches)
            };
            if self.fantasy.rated.is_empty() {
                ui.add_space(12.0);
                let msg = if running { "Reading the Bundesliga matches…".to_string() } else { err.unwrap_or_else(|| "No Bundesliga players yet".into()) };
                ui.label(RichText::new(msg).font(body(14.0)).color(sub()));
                return;
            }
            let wide = self.class != Class::Compact && ui.available_width() >= 1000.0;
            ScrollArea::vertical().id_salt("fantasy").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                self.fantasy_filters(ui);
                ui.label(RichText::new(format!("Official Bundesliga Fantasy Manager 2026/27 · {matches} matches · points follow the position-scaled matrix, a Star scores 1.5x")).font(body(12.0)).color(sub()));
                self.fantasy_stars(ui);
                ui.add_space(12.0);
                let w = ui.available_width();
                let gap = 20.0;
                let side_w = 360.0;
                if wide {
                    let table_w = w - side_w - gap;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(Vec2::new(table_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(table_w);
                            self.fantasy_table(ui, table_w, false);
                        });
                        ui.allocate_ui_with_layout(Vec2::new(side_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(side_w);
                            self.fantasy_side(ui);
                        });
                    });
                } else {
                    self.fantasy_table(ui, w, true);
                    ui.add_space(12.0);
                    self.fantasy_side(ui);
                }
                ui.add_space(24.0);
            });
        });
    }

    fn fantasy_filters(&mut self, ui: &mut Ui) {
        let clubs: Vec<(String, String)> = {
            let mut m: BTreeMap<String, String> = BTreeMap::new();
            for p in &self.fantasy.rated {
                m.entry(p.club.clone()).or_insert_with(|| p.team.clone());
            }
            let mut v: Vec<(String, String)> = m.into_iter().collect();
            v.sort_by(|a, b| a.1.cmp(&b.1));
            v
        };
        ui.horizontal_wrapped(|ui| {
            for (i, l) in ["ALL", "GK", "DEF", "MID", "FOR"].iter().enumerate() {
                if chip(ui, l, self.fantasy.pos == i, true) {
                    self.fantasy.pos = i;
                }
            }
            ui.add_space(8.0);
            let cur = self.fantasy.club.as_ref().and_then(|k| clubs.iter().find(|c| &c.0 == k)).map(|c| c.1.clone()).unwrap_or_else(|| "All clubs".into());
            egui::ComboBox::from_id_salt("fantasy_club").selected_text(cur).width(170.0).show_ui(ui, |ui| {
                if ui.selectable_label(self.fantasy.club.is_none(), "All clubs").clicked() {
                    self.fantasy.club = None;
                }
                for (k, name) in &clubs {
                    if ui.selectable_label(self.fantasy.club.as_ref() == Some(k), name).clicked() {
                        self.fantasy.club = Some(k.clone());
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Min minutes").font(body(12.0)).color(sub()));
            ui.spacing_mut().slider_width = 120.0;
            ui.add(egui::Slider::new(&mut self.fantasy.min_minutes, 0.0..=2000.0).step_by(30.0).fixed_decimals(0));
            ui.add_space(8.0);
            ui.label(RichText::new("Sort").font(body(12.0)).color(sub()));
            egui::ComboBox::from_id_salt("fantasy_sort").selected_text(SORTS[self.fantasy.sort.min(5)]).width(130.0).show_ui(ui, |ui| {
                for (i, l) in SORTS.iter().enumerate() {
                    if ui.selectable_label(self.fantasy.sort == i, *l).clicked() {
                        self.fantasy.sort = i;
                        self.fantasy.desc = true;
                    }
                }
            });
        });
    }

    fn fantasy_stars(&mut self, ui: &mut Ui) {
        let picks: Vec<PlayerSeason> = fx::star_picks(&self.fantasy.rated, self.fantasy.min_minutes as f64).into_iter().cloned().collect();
        if picks.is_empty() {
            return;
        }
        ui.add_space(10.0);
        let w = ui.available_width();
        let cols = crate::layout::columns(w, 250.0, 12.0).min(3);
        let cw = crate::layout::column_w(w, cols, 12.0);
        for chunk in picks.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for p in chunk {
                    let next = self.fantasy_next_of(&p.club);
                    let (card_rect, card_resp) = ui.allocate_exact_size(Vec2::new(cw, 150.0), Sense::click());
                    ui.painter().rect_filled(card_rect, CornerRadius::same(BUTTON_RADIUS), BG_SURFACE);
                    ui.painter().rect_stroke(card_rect, CornerRadius::same(BUTTON_RADIUS), Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
                    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(card_rect.shrink(12.0)).layout(Layout::top_down(Align::Min)));
                    let ui = &mut ui;
                    ui.spacing_mut().interact_size.y = 20.0;
                    ui.spacing_mut().item_spacing.y = 4.0;
                    {
                        ui.set_max_width(cw - 24.0);
                        ui.label(RichText::new(format!("Star player 1.5x · {}", p.pos.label())).font(bold(12.0)).color(accent()));
                        ui.horizontal(|ui| {
                            self.club_crest_in(ui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 36.0);
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(RichText::new(&p.name).font(semi(15.0)).color(TEXT_PRIMARY)).truncate());
                                ui.add(egui::Label::new(RichText::new(&p.team).font(body(12.0)).color(TEXT_SECONDARY)).truncate());
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:.0}", p.star_pts().unwrap_or(0.0))).font(head(24.0)).color(TEXT_PRIMARY));
                            ui.add(egui::Label::new(RichText::new("projected points").font(body(12.0)).color(TEXT_SECONDARY)).truncate());
                        });
                        if let Some(n) = next.first() {
                            let label = format!("{} {}", n.opponent, if n.home { "(H)" } else { "(A)" });
                            ui.add(egui::Label::new(RichText::new(format!("Next: {label}")).font(body(12.0)).color(TEXT_SECONDARY)).truncate());
                        }
                    }
                    if card_resp.clicked() {
                        self.fantasy.selected = Some(p.id);
                    }
                }
            });
            ui.add_space(12.0);
        }
    }

    fn fantasy_visible(&self) -> Vec<PlayerSeason> {
        let f = &self.fantasy;
        let mut v: Vec<PlayerSeason> = f.rated.iter().filter(|p| p.minutes >= f.min_minutes as f64 && (f.pos == 0 || p.pos == Pos::ALL[f.pos - 1]) && f.club.as_ref().map(|c| &p.club == c).unwrap_or(true)).cloned().collect();
        v.sort_by(|a, b| {
            let o = sort_value(a, f.sort).partial_cmp(&sort_value(b, f.sort)).unwrap_or(std::cmp::Ordering::Equal).then(b.id.cmp(&a.id));
            if f.desc { o.reverse() } else { o }
        });
        v
    }

    fn fantasy_table(&mut self, ui: &mut Ui, width: f32, compact: bool) {
        let rows = self.fantasy_visible();
        ui.label(RichText::new("Best Buys").font(bold(15.0)).color(fg()));
        ui.label(RichText::new(format!("{} players · badges are the buy score: season points, the last five matches and the next three opponents", rows.len())).font(body(12.0)).color(sub()));
        ui.add_space(6.0);
        // column widths: player, next 3, pts, floor, ceiling, price, buy score, shortlist
        let cols: Vec<(&str, f32, Option<usize>)> = if compact {
            vec![("Player", (width - 70.0 - 60.0 - 56.0).max(140.0), None), ("Pts / 90", 70.0, Some(1)), ("Buy", 60.0, Some(0)), ("", 56.0, None)]
        } else {
            let fixed = 150.0 + 3.0 * 66.0 + 76.0 + 62.0 + 100.0;
            vec![("Player", (width - fixed).max(190.0), None), ("Next 3", 150.0, None), ("Pts / 90", 66.0, Some(1)), ("Floor", 66.0, Some(2)), ("Ceiling", 66.0, Some(3)), ("€M", 76.0, Some(4)), ("Buy", 62.0, Some(0)), ("", 100.0, None)]
        };
        let total: f32 = cols.iter().map(|c| c.1).sum();
        let mut sort_to: Option<usize> = None;
        let mut open: Option<u64> = None;
        let mut toggle: Option<u64> = None;
        let mut price: Option<(u64, f32)> = None;
        ScrollArea::horizontal().id_salt("fantasy_x").auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (hr, _) = ui.allocate_exact_size(Vec2::new(total, 34.0), Sense::hover());
            let mut x = hr.left();
            for (name, cw, key) in &cols {
                let cell = Rect::from_min_size(egui::pos2(x, hr.top()), Vec2::new(*cw, hr.height()));
                let on = key.map(|k| k == self.fantasy.sort).unwrap_or(false);
                let arrow = if on { if self.fantasy.desc { " ▼" } else { " ▲" } } else { "" };
                let right = *name != "Player" && *name != "Next 3";
                let (pos, al) = if right { (egui::pos2(cell.right() - 8.0, cell.center().y), egui::Align2::RIGHT_CENTER) } else { (egui::pos2(cell.left() + 8.0, cell.center().y), egui::Align2::LEFT_CENTER) };
                ui.painter().text(pos, al, format!("{name}{arrow}"), semi(12.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                if let Some(k) = key {
                    if ui.interact(cell, ui.scope_id().with(("fsort", *k)), Sense::click()).clicked() {
                        sort_to = Some(*k);
                    }
                }
                x += cw;
            }
            ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            for (i, p) in rows.iter().take(60).enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(total, 46.0), Sense::click());
                zebra(ui, r, i);
                let is_sel = self.fantasy.selected == Some(p.id);
                if is_sel {
                    ui.painter().rect_filled(r, 0.0, selected());
                    ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(2.0, r.height())), 0.0, accent());
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 0.0, BG_HOVER);
                }
                if resp.clicked() {
                    open = Some(p.id);
                }
                let pt = ui.painter().clone();
                let mut x = r.left();
                // player: position pill, crest, name
                let mut pill = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 8.0, r.center().y - 9.0), Vec2::new(38.0, 18.0))));
                pos_pill(&mut pill, p.pos);
                let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 52.0, r.center().y - 11.0), Vec2::splat(22.0))));
                self.club_crest_in(&mut cui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 22.0);
                let g = one_line(ui, &p.name, semi(14.0), TEXT_PRIMARY, cols[0].1 - 84.0);
                pt.galley(egui::pos2(x + 80.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                x += cols[0].1;
                let mut ci = 1;
                if !compact {
                    let next = self.fantasy_next_of(&p.club);
                    let mut nx = x + 8.0;
                    for n in next.iter().take(3) {
                        let t = tag(n);
                        let g = pt.layout_no_wrap(t, semi(10.5), TEXT_SECONDARY);
                        let w = g.size().x + 10.0;
                        let br = Rect::from_min_size(egui::pos2(nx, r.center().y - 9.0), Vec2::new(w, 18.0));
                        pt.rect_filled(br, CornerRadius::same(BUTTON_RADIUS), BG_SURFACE);
                        pt.galley(egui::pos2(br.left() + 5.0, br.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                        nx += w + 4.0;
                    }
                    if next.is_empty() {
                        pt.text(egui::pos2(x + 8.0, r.center().y), egui::Align2::LEFT_CENTER, "—", body(13.0), TEXT_SECONDARY);
                    }
                    x += cols[1].1;
                    ci = 2;
                }
                let num = |x: f32, w: f32, v: f64| pt.text(egui::pos2(x + w - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{v:.1}"), head(14.5), TEXT_PRIMARY);
                num(x, cols[ci].1, p.pts_90);
                x += cols[ci].1;
                ci += 1;
                if !compact {
                    num(x, cols[ci].1, p.floor_pts_90);
                    x += cols[ci].1;
                    num(x, cols[ci + 1].1, p.ceiling_pts_90);
                    x += cols[ci + 1].1;
                    // editable price in millions
                    let cell = Rect::from_min_size(egui::pos2(x + 4.0, r.center().y - 14.0), Vec2::new(cols[ci + 2].1 - 8.0, 28.0));
                    let mut v = p.price_m.unwrap_or(0.0);
                    let before = v;
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(cell));
                    c.spacing_mut().interact_size = Vec2::new(10.0, 28.0);
                    c.add_sized(cell.size(), egui::DragValue::new(&mut v).speed(0.1).range(0.0..=30.0).fixed_decimals(1).custom_formatter(|n, _| if n == 0.0 { "—".to_string() } else { format!("{n:.1}") }));
                    if (v - before).abs() > 1e-6 {
                        price = Some((p.id, v));
                    }
                    x += cols[ci + 2].1;
                    ci += 3;
                }
                // buy score badge on a 15% tint of the rating colour
                let bw = cols[ci].1;
                let br = Rect::from_min_size(egui::pos2(x + bw - 8.0 - 36.0, r.center().y - 10.0), Vec2::new(36.0, 20.0));
                let c = rating_col(p.buy_score as f64);
                pt.rect_filled(br, CornerRadius::same(BUTTON_RADIUS), alpha(c, 38));
                pt.text(br.center(), egui::Align2::CENTER_CENTER, p.buy_score.to_string(), bold(12.0), c);
                x += bw;
                let on = self.fantasy.keep.shortlist.contains(&p.id);
                let sb = Rect::from_min_size(egui::pos2(x + 4.0, r.center().y - 14.0), Vec2::new(cols[ci + 1].1 - 8.0, 28.0));
                let label = if compact { if on { "-" } else { "+" } } else if on { "Shortlisted" } else { "+ Shortlist" };
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(sb));
                c.spacing_mut().interact_size = Vec2::new(10.0, 28.0);
                let resp = c.add_sized(sb.size(), egui::Button::new(RichText::new(label).font(semi(11.5)).color(if on { ON_ACCENT } else { fg() })).fill(if on { accent() } else { BG_SURFACE }).stroke(Stroke::new(1.0, if on { accent() } else { BORDER_SUBTLE })).corner_radius(CornerRadius::same(BUTTON_RADIUS)));
                if resp.clicked() {
                    toggle = Some(p.id);
                }
            }
        });
        if let Some(k) = sort_to {
            if self.fantasy.sort == k {
                self.fantasy.desc = !self.fantasy.desc;
            } else {
                self.fantasy.sort = k;
                self.fantasy.desc = true;
            }
        }
        if let Some(id) = open {
            self.fantasy.selected = Some(id);
        }
        if let Some((id, v)) = price {
            if v <= 0.0 {
                self.fantasy.keep.prices.remove(&id);
            } else {
                self.fantasy.keep.prices.insert(id, v);
            }
            self.fantasy_save();
        }
        if let Some(id) = toggle {
            let s = &mut self.fantasy.keep.shortlist;
            match s.iter().position(|x| *x == id) {
                Some(i) => {
                    s.remove(i);
                }
                None => s.push(id),
            }
            self.fantasy_save();
        }
    }

    fn fantasy_side(&mut self, ui: &mut Ui) {
        if let Some(p) = self.fantasy.selected.and_then(|id| self.fantasy.rated.iter().find(|p| p.id == id)).cloned() {
            self.fantasy_breakdown(ui, &p);
            ui.add_space(12.0);
        }
        self.fantasy_squad(ui);
    }

    fn fantasy_breakdown(&mut self, ui: &mut Ui, p: &PlayerSeason) {
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 20.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                self.club_crest_in(ui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 32.0);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&p.name).font(head(17.0)).color(fg())).truncate());
                    ui.horizontal(|ui| {
                        pos_pill(ui, p.pos);
                        ui.label(RichText::new(format!("{} · {} matches · {:.0} min", p.team, p.matches, p.minutes)).font(body(12.0)).color(sub()));
                    });
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} points · {:.1} per 90 · floor {:.1} · ceiling {:.1}", p.total, p.pts_90, p.floor_pts_90, p.ceiling_pts_90)).font(body(12.5)).color(sub()));
            ui.add_space(8.0);
            ui.label(RichText::new("Point sources").font(bold(12.5)).color(accent()));
            let b = fx::breakdown(&p.tally, p.pos);
            let max = b.iter().map(|x| x.1.abs()).max().unwrap_or(1).max(1) as f32;
            for (panel, v) in b {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (lr, _) = ui.allocate_exact_size(Vec2::new(112.0, 20.0), Sense::hover());
                    ui.painter().text(lr.left_center(), egui::Align2::LEFT_CENTER, panel.label(), body(12.5), sub());
                    let (tr, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 48.0).max(40.0), 20.0), Sense::hover());
                    let track = Rect::from_center_size(tr.center(), Vec2::new(tr.width(), 6.0));
                    ui.painter().rect_filled(track, CornerRadius::same(3), BG_SURFACE);
                    let w = track.width() * v.abs() as f32 / max;
                    ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(w, 6.0)), CornerRadius::same(3), if panel == Panel::Deductions { RATING_LOW } else { accent() });
                    let (vr, _) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::hover());
                    ui.painter().text(vr.right_center(), egui::Align2::RIGHT_CENTER, format!("{v:+}"), semi(12.5), fg());
                });
            }
            // the rules behind the numbers, biggest first
            let mut lines: Vec<(&str, u32, i32)> = Src::ALL.iter().filter(|s| p.tally[**s as usize] > 0).map(|s| (s.rule().label, p.tally[*s as usize], p.tally[*s as usize] as i32 * s.rule().pts[p.pos.idx()])).collect();
            lines.sort_by_key(|l| -l.2.abs());
            ui.add_space(6.0);
            for (label, n, pts) in lines.into_iter().take(6) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{label} × {n}")).font(body(12.0)).color(sub()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{pts:+}")).font(semi(12.0)).color(if pts < 0 { RATING_LOW } else { fg() }));
                    });
                });
            }
        });
    }

    fn fantasy_squad(&mut self, ui: &mut Ui) {
        let by_id: BTreeMap<u64, PlayerSeason> = self.fantasy.rated.iter().map(|p| (p.id, p.clone())).collect();
        let squad: Vec<PlayerSeason> = self.fantasy.keep.squad.iter().filter_map(|i| by_id.get(i).cloned()).collect();
        let score = |p: &PlayerSeason| p.proj_next.unwrap_or(if p.matches > 0 { p.pts_90 * p.minutes / p.matches as f64 / 90.0 } else { 0.0 });
        let members: Vec<fx::Member> = squad.iter().map(|p| fx::Member { id: p.id, pos: p.pos, club: 0, score: score(p) }).collect();
        let pairs: Vec<(Pos, &str)> = squad.iter().map(|p| (p.pos, p.team.as_str())).collect();
        let problems = fx::squad_problems(&pairs, true);
        let mut remove: Option<u64> = None;
        let mut star: Option<u64> = None;
        let mut add: Option<u64> = None;
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("Squad & Auto-11").font(bold(14.0)).color(accent()));
            ui.label(RichText::new(format!("{} of {} players · 2 GK, up to 6 DEF, 6 MID and 4 FOR, 3 per club at most", squad.len(), fx::SQUAD_SIZE)).font(body(12.0)).color(sub()));
            if let Some(id) = self.fantasy.selected {
                if !self.fantasy.keep.squad.contains(&id) && by_id.contains_key(&id) && ghost(ui, "Add selected player to squad", lt()) {
                    add = Some(id);
                }
            }
            for p in &squad {
                ui.horizontal(|ui| {
                    pos_pill(ui, p.pos);
                    ui.add(egui::Label::new(RichText::new(&p.short).font(semi(13.0)).color(fg())).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Drop").font(semi(11.0)).color(fg())).fill(BG_SURFACE).corner_radius(CornerRadius::same(BUTTON_RADIUS))).clicked() {
                            remove = Some(p.id);
                        }
                        let on = self.fantasy.keep.stars.contains(&p.id);
                        if ui.add(egui::Button::new(RichText::new("1.5x").font(semi(11.0)).color(if on { ON_ACCENT } else { fg() })).fill(if on { accent() } else { BG_SURFACE }).corner_radius(CornerRadius::same(BUTTON_RADIUS))).clicked() {
                            star = Some(p.id);
                        }
                        ui.label(RichText::new(format!("{:.0}", score(p))).font(body(12.0)).color(sub()));
                    });
                });
            }
            for pr in &problems {
                ui.label(RichText::new(pr).font(body(12.0)).color(RATING_MID));
            }
            if let Some(e) = fx::auto_eleven(&members) {
                ui.add_space(8.0);
                let total = fx::with_stars(&e, &members, &self.fantasy.keep.stars);
                ui.label(RichText::new(format!("Auto-11 · {}-{}-{} · {:.0} projected points", e.formation.0, e.formation.1, e.formation.2, total)).font(bold(13.0)).color(fg()));
                let names: Vec<String> = e.ids.iter().filter_map(|i| by_id.get(i)).map(|p| if self.fantasy.keep.stars.contains(&p.id) { format!("{} (1.5x)", p.short) } else { p.short.clone() }).collect();
                ui.label(RichText::new(names.join(" · ")).font(body(12.0)).color(sub()));
            }
            if squad.is_empty() {
                ui.label(RichText::new("Shortlist players, select one and add it here. Three Stars score 1.5x.").font(body(12.0)).color(sub()));
            }
        });
        let mut changed = false;
        if let Some(id) = add {
            let mut next: Vec<(Pos, String)> = squad.iter().map(|p| (p.pos, p.team.clone())).collect();
            if let Some(p) = by_id.get(&id) {
                next.push((p.pos, p.team.clone()));
                let pairs: Vec<(Pos, &str)> = next.iter().map(|(a, b)| (*a, b.as_str())).collect();
                if fx::squad_problems(&pairs, false).is_empty() {
                    self.fantasy.keep.squad.push(id);
                    changed = true;
                } else {
                    self.toast = Some((fx::squad_problems(&pairs, false).remove(0), self.now + 3.0));
                }
            }
        }
        if let Some(id) = remove {
            self.fantasy.keep.squad.retain(|x| *x != id);
            self.fantasy.keep.stars.retain(|x| *x != id);
            changed = true;
        }
        if let Some(id) = star {
            let s = &mut self.fantasy.keep.stars;
            if let Some(i) = s.iter().position(|x| *x == id) {
                s.remove(i);
            } else if s.len() < 3 {
                s.push(id);
            } else {
                self.toast = Some(("Three Stars at most".into(), self.now + 3.0));
            }
            changed = true;
        }
        if changed {
            self.fantasy_save();
        }
    }
}
