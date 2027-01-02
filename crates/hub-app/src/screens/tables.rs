//! League tables, team season pages and the season mode of Compare, from the stored team rows.

use super::browse::{compare_row, dual_radar, series_dot};
use super::*;
use crate::layout::{self, Class};
use egui::{Rect, ScrollArea};
use matchhub::catalog::{League, TeamMatchRow};
use matchhub::tables::{self, TableRow};

const RANK_W: f32 = 36.0;
const CLUB_W: f32 = 232.0;
const COL_W: f32 = 56.0;
const ROW_H: f32 = 44.0;

pub(super) fn hex_of(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

fn competition_name(slug: &str) -> &str {
    League::from_slug(slug).map(|l| l.name()).unwrap_or(slug)
}

/// Competition slugs in app order (the Top 5 leagues).
fn slugs() -> Vec<&'static str> {
    League::TOP5.iter().map(|l| l.slug()).collect()
}

/// Per-game figures of a club for the season comparison: label, text, bar value (bigger bar = better), definition key.
/// Event-only figures read a dash, and draw no bar, for a club whose season has no event data.
type SeasonRow = (&'static str, String, String, f64, f64, Option<&'static str>);

fn season_rows(a: &TableRow, b: &TableRow) -> Vec<SeasonRow> {
    let g = |t: &TableRow, v: f64| t.per_game(v);
    let ge = |t: &TableRow, v: f64| t.per_event_game(v);
    let inv = |x: f64| 1.0 / x.max(0.05);
    let dash = || "—".to_string();
    let (xa, xb) = (ge(a, a.xgd()), ge(b, b.xgd()));
    let lo = if a.has_events() && b.has_events() { xa.min(xb) } else { 0.0 };
    // an event figure of a club without events: dash and an empty bar
    let ev = |t: &TableRow, text: String, bar: f64| if t.has_events() { (text, bar) } else { (dash(), 0.0) };
    let pair = |fa: (String, f64), fb: (String, f64)| (fa.0, fb.0, fa.1, fb.1);
    let mut rows: Vec<SeasonRow> = vec![
        ("Points per game", format!("{:.2}", g(a, a.pts as f64)), format!("{:.2}", g(b, b.pts as f64)), g(a, a.pts as f64) + 0.01, g(b, b.pts as f64) + 0.01, None),
        ("Goals per game", format!("{:.2}", g(a, a.gf as f64)), format!("{:.2}", g(b, b.gf as f64)), g(a, a.gf as f64) + 0.01, g(b, b.gf as f64) + 0.01, None),
        ("Goals against per game", format!("{:.2}", g(a, a.ga as f64)), format!("{:.2}", g(b, b.ga as f64)), inv(g(a, a.ga as f64)), inv(g(b, b.ga as f64)), None),
    ];
    let mut push = |label: &'static str, key: Option<&'static str>, fa: (String, f64), fb: (String, f64)| {
        let (ta, tb, ba, bb) = pair(fa, fb);
        rows.push((label, ta, tb, ba, bb, key));
    };
    push("xG per game", Some("xG"), ev(a, format!("{:.2}", ge(a, a.xg)), ge(a, a.xg) + 0.01), ev(b, format!("{:.2}", ge(b, b.xg)), ge(b, b.xg) + 0.01));
    push("xG against per game", Some("xG"), ev(a, format!("{:.2}", ge(a, a.xga)), inv(ge(a, a.xga))), ev(b, format!("{:.2}", ge(b, b.xga)), inv(ge(b, b.xga))));
    push("xG difference per game", Some("xG"), ev(a, format!("{:+.2}", xa), xa - lo + 0.3), ev(b, format!("{:+.2}", xb), xb - lo + 0.3));
    push("PPDA", Some("PPDA"), ev(a, a.ppda.map(|p| format!("{p:.1}")).unwrap_or_else(dash), inv(a.ppda.unwrap_or(99.0))), ev(b, b.ppda.map(|p| format!("{p:.1}")).unwrap_or_else(dash), inv(b.ppda.unwrap_or(99.0))));
    push("Field tilt %", Some("Field tilt %"), ev(a, format!("{:.0}", a.tilt * 100.0), a.tilt + 0.01), ev(b, format!("{:.0}", b.tilt * 100.0), b.tilt + 0.01));
    // box-score figures, where both clubs have them
    if a.box_matches > 0 && b.box_matches > 0 {
        let per = |t: &TableRow, v: u32| v as f64 / t.box_matches as f64;
        push("Shots per game", None, (format!("{:.1}", per(a, a.shots)), per(a, a.shots) + 0.01), (format!("{:.1}", per(b, b.shots)), per(b, b.shots) + 0.01));
        push("Corners per game", None, (format!("{:.1}", per(a, a.corners)), per(a, a.corners) + 0.01), (format!("{:.1}", per(b, b.corners)), per(b, b.corners) + 0.01));
    }
    rows
}

/// A club's eight radar fractions: its rank among every club with rows, each axis oriented so that bigger is better.
/// An event axis of a club without events is empty (0), not ranked.
fn radar_axes(t: &TableRow) -> [Option<f64>; 8] {
    let e = |v: f64| t.has_events().then_some(v);
    [e(t.per_event_game(t.xg)), e(-t.per_event_game(t.xga)), Some(t.per_game(t.gf as f64)), Some(-t.per_game(t.ga as f64)), Some(t.per_game(t.pts as f64)), e(-t.ppda.unwrap_or(30.0)), e(t.tilt), e(t.per_event_game(t.xgd()))]
}

const RADAR_LABELS: [&str; 8] = ["xG", "xG against", "Goals", "Conceded", "Points", "Pressing", "Tilt", "xG diff."];

impl App {
    fn team_data(&self) -> Option<std::sync::Arc<matchhub::catalog::TeamMatches>> {
        self.data.team_rows.clone().filter(|t| !t.rows.is_empty())
    }

    pub(super) fn no_team_data(&mut self, ui: &mut Ui) {
        ui.add_space(24.0);
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("No team data yet").font(head(22.0)).color(TEXT_PRIMARY));
            ui.label(RichText::new(if crate::phone() { "League tables and team seasons are made from the matches on this phone. Fetch some from Home or Settings." } else { "League tables and team seasons are built from the season files. Download them again in Settings > League data: the nightly job now publishes team_matches.json next to the catalog." }).font(body(13.0)).color(TEXT_SECONDARY));
            if ghost(ui, "Open Settings", true) {
                self.tab(Screen::Settings);
            }
        });
    }

    /// One combo box for the season: the seasons that have rows, newest first (history from 2000-01).
    fn season_picker(&mut self, ui: &mut Ui, t: &matchhub::catalog::TeamMatches) {
        let seasons = self.data.all_seasons();
        if seasons.len() < 2 {
            return;
        }
        let cur = self.data.season();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Season").font(bold(12.0)).color(TEXT_SECONDARY));
            egui::ComboBox::from_id_salt("table_season").selected_text(RichText::new(&cur).color(TEXT_PRIMARY)).height(320.0).show_ui(ui, |ui| {
                for s in seasons.iter() {
                    if ui.selectable_label(*s == cur, s).clicked() {
                        self.data.t_season = if *s == t.season { String::new() } else { s.clone() };
                    }
                }
            });
            if cur != t.season && self.class != Class::Compact {
                ui.label(RichText::new("History: box scores only, from the football-data.co.uk season files").font(body(12.0)).color(TEXT_SECONDARY));
            }
        });
        // on a phone the note takes a line of its own: in the row it would widen the page
        if cur != t.season && self.class == Class::Compact {
            ui.label(RichText::new("Past season: results and box scores only, from football-data.co.uk").font(body(12.0)).color(TEXT_SECONDARY));
        }
        ui.add_space(6.0);
    }

    // ------------------------------------------------------------------ league table

    pub fn table_screen(&mut self, ui: &mut Ui) {
        self.in_column(ui, 1280.0, |s, ui| s.table_inner(ui));
    }

    fn table_inner(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "League", "Tables") {
                self.back();
            }
            ui.add_space(4.0);
            if let Some(i) = tab_row(ui, &["Clubs", "Players", "Charts"], self.data.p_ui.page) {
                self.data.p_ui.page = i;
            }
            ui.add_space(4.0);
            if self.data.p_ui.page > 0 {
                return self.player_stats_page(ui);
            }
            let Some(t) = self.team_data() else {
                return self.no_team_data(ui);
            };
            ScrollArea::vertical().id_salt("league_table").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                self.season_picker(ui, &t);
                // competition pills: one row that scrolls sideways
                let pills: Vec<&str> = League::TOP5.iter().map(|l| l.pill()).collect();
                let cur = self.data.t_league;
                if let Some(i) = chip_row(ui, "table_pills", &pills, &|i| i == cur) {
                    self.data.t_league = i;
                    self.data.t_sort = usize::MAX;
                }
                let slug = League::TOP5[self.data.t_league.min(League::TOP5.len() - 1)].slug();
                let pv = self.ppda_variant();
                let season = self.data.season();
                let mut rows = (*self.data.table(&season, slug, pv.idx())).clone();
                let rank: std::collections::HashMap<String, usize> = rows.iter().enumerate().map(|(i, r)| (r.team.clone(), i + 1)).collect();
                let box_only = rows.iter().all(|r| !r.has_events());
                // a column whose every cell would read a dash is hidden, not drawn: eight box columns always,
                // the five event columns only when some club in this season has event data
                let mut visible: Vec<usize> = (0..tables::COLUMNS.len()).filter(|k| *k < 8 || !box_only).collect();
                let phone = self.class == Class::Compact;
                if phone {
                    // what a table is read for comes first: points, played, goal difference; the rest is a swipe away
                    visible.sort_by_key(|k| [7usize, 0, 6].iter().position(|x| x == k).unwrap_or(3 + k));
                }
                if self.data.t_sort != usize::MAX && visible.contains(&self.data.t_sort) {
                    tables::sort(&mut rows, self.data.t_sort, self.data.t_desc);
                }
                let about = if phone { format!("{} · {season} · {}{}", competition_name(slug), many(rows.len(), "club"), if box_only { " · no event data, so no xG or PPDA" } else { "" }) } else { format!("{} · season {} · {} · 3 points a win, 1 a draw{}", competition_name(slug), season, many(rows.len(), "club"), if box_only { " · box scores only: xG, PPDA and field tilt need event data, so their columns are hidden".to_string() } else { format!(" · PPDA and tilt are means over matches with event data ({})", pv.name()) }) };
                ui.label(RichText::new(about).font(body(12.0)).color(TEXT_SECONDARY));
                ui.add_space(6.0);
                if rows.is_empty() {
                    ui.label(RichText::new("No matches of this competition in this season yet").font(body(13.0)).color(TEXT_SECONDARY));
                    return;
                }
                // Frozen rank + club column on the left; the stat columns scroll left–right under a
                // swipe hint instead of cramping or clipping on a phone (scout-table pattern).
                let rank_w = if phone { 28.0 } else { RANK_W };
                let club_w = if phone { (ui.available_width() * 0.42).clamp(136.0, CLUB_W) } else { CLUB_W };
                let left_w = rank_w + club_w;
                let avail_w = ui.available_width();
                // the stat columns share the room a wide window leaves, so the table ends where the page does
                let shared = (avail_w - left_w) / visible.len() as f32;
                let col_ws: Vec<f32> = visible.iter().map(|k| shared.max(if !phone { COL_W } else if *k < 8 { 42.0 } else { 58.0 })).collect();
                let stats_w: f32 = col_ws.iter().sum();
                let mut open: Option<String> = None;
                if left_w + stats_w > avail_w + 0.5 {
                    ui.label(RichText::new(if self.class == Class::Compact { "Swipe the figures sideways for more" } else { "Scroll the stats sideways, the club stays put" }).font(body(11.0)).color(TEXT_MUTED));
                    ui.add_space(4.0);
                }
                let top_left = ui.cursor().min;
                let total_h = 41.0 + rows.len() as f32 * ROW_H;
                let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(top_left, Vec2::new(left_w, total_h))));
                let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(top_left.x + left_w, top_left.y), Vec2::new((avail_w - left_w).max(60.0), total_h + 24.0))));
                {
                    let ui = &mut lui;
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(left_w, 40.0), Sense::hover());
                        ui.painter().text(egui::pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, "CLUB", semi(12.0), TEXT_SECONDARY);
                        let (hr, _) = ui.allocate_exact_size(Vec2::new(left_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(hr, 0.0, BORDER_SUBTLE);
                        for (i, row) in rows.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(left_w, ROW_H), Sense::click());
                            zebra(ui, r, i);
                            if resp.hovered() {
                                ui.painter().rect_filled(r, 0.0, BG_HOVER);
                            }
                            let p = ui.painter().clone();
                            p.text(egui::pos2(r.left() + rank_w - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, rank.get(&row.team).copied().unwrap_or(0).to_string(), body(13.0), TEXT_SECONDARY);
                            let crest_r = Rect::from_min_size(egui::pos2(r.left() + rank_w + 4.0, r.center().y - 13.0), Vec2::splat(26.0));
                            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(crest_r));
                            self.club_crest_in(&mut cui, &row.team, matchhub::crests::country_of_slug(slug), 26.0);
                            let g = super::one_line(ui, &row.team, semi(14.5), TEXT_PRIMARY, club_w - 46.0);
                            p.galley(egui::pos2(r.left() + rank_w + 38.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                            // hairline where the frozen column meets the scrolling stats
                            p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
                            if resp.clicked() {
                                open = Some(row.team.clone());
                            }
                        }
                    });
                }
                {
                    let ui = &mut rui;
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    sideways(ui, "table_x").content_margin(egui::Margin::ZERO).auto_shrink([false, true]).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(stats_w);
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            // top-aligned at the height of its own cells: a plain row is at least a touch
                            // target high and pushed the figures below their clubs
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().interact_size.y = 0.0;
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (k, col_w) in visible.iter().copied().zip(col_ws.iter().copied()) {
                                    let name = tables::COLUMNS[k];
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(col_w, 40.0), Sense::click());
                                    let on = self.data.t_sort == k;
                                    let arrow = if on { if self.data.t_desc { crate::icon::CARET_DOWN } else { crate::icon::CARET_UP } } else { "" };
                                    ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{name}{arrow}"), semi(12.0), if on { ACCENT } else { TEXT_SECONDARY });
                                    if on {
                                        ui.painter().rect_filled(Rect::from_min_size(egui::pos2(r.right() - 24.0, r.bottom() - 2.0), Vec2::new(16.0, 2.0)), 1.0, ACCENT);
                                    }
                                    if resp.clicked() {
                                        if on {
                                            self.data.t_desc = !self.data.t_desc;
                                        } else {
                                            self.data.t_sort = k;
                                            // PPDA is best when low; everything else when high
                                            self.data.t_desc = k != 11;
                                        }
                                    }
                                }
                            });
                            let (hr, _) = ui.allocate_exact_size(Vec2::new(stats_w, 1.0), Sense::hover());
                            ui.painter().rect_filled(hr, 0.0, BORDER_SUBTLE);
                            for (i, row) in rows.iter().enumerate() {
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(stats_w, ROW_H), Sense::click());
                                zebra(ui, r, i);
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, 0.0, BG_HOVER);
                                }
                                let p = ui.painter().clone();
                                let mut right = r.left();
                                for (k, col_w) in visible.iter().copied().zip(col_ws.iter().copied()) {
                                    right += col_w;
                                    let x = right - 8.0;
                                    let (txt, col) = match k {
                                        8..=12 if !row.has_events() => (row.text(k), TEXT_SECONDARY),
                                        6 | 10 => (row.text(k), if row.value(k) > 0.0 { RATING_HIGH } else if row.value(k) < 0.0 { RATING_LOW } else { TEXT_PRIMARY }),
                                        7 => (row.text(k), ACCENT),
                                        _ => (row.text(k), TEXT_PRIMARY),
                                    };
                                    p.text(egui::pos2(x, r.center().y), egui::Align2::RIGHT_CENTER, txt, if k == 7 { fig(19.0) } else { body(13.0) }, col);
                                }
                                if resp.clicked() {
                                    open = Some(row.team.clone());
                                }
                            }
                        });
                    });
                }
                ui.allocate_rect(Rect::from_min_size(top_left, Vec2::new(avail_w, total_h)), Sense::hover());
                if let Some(team) = open {
                    self.push(Screen::Team { league: slug.to_string(), team });
                }
                ui.add_space(20.0);
            });
        });
    }

    // ------------------------------------------------------------------ team season

    fn stat_cards(&mut self, ui: &mut Ui, cards: &[(String, String, String)]) {
        let w = ui.available_width();
        // full rows only: six cards stand as three and three, not four and two
        let most = layout::columns(w, 150.0, 10.0).max(1);
        let cols = (1..=most).rev().find(|c| cards.len() % c == 0 && *c > 1).unwrap_or(most);
        let cw = (w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
        for chunk in cards.chunks(cols.max(1)) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (label, value, sub) in chunk {
                    ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                        card(true).show(ui, |ui| {
                            ui.set_width(cw - 42.0);
                            ui.label(RichText::new(label).font(semi(11.5)).color(TEXT_SECONDARY));
                            ui.label(RichText::new(value).font(fig(26.0)).color(TEXT_PRIMARY));
                            ui.label(RichText::new(sub).font(body(12.0)).color(TEXT_SECONDARY));
                        });
                    });
                }
            });
            ui.add_space(10.0);
        }
    }

    pub fn team_screen(&mut self, ui: &mut Ui, league: &str, team: &str) {
        let (league, team) = (league.to_string(), team.to_string());
        self.in_column(ui, 1360.0, |s, ui| s.team_inner(ui, &league, &team));
    }

    fn team_inner(&mut self, ui: &mut Ui, league: &str, team: &str) {
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, &format!("{} · {}", competition_name(league), self.data.season()), team) {
                self.back();
            }
            let Some(t) = self.team_data() else {
                return self.no_team_data(ui);
            };
            let pv = self.ppda_variant();
            let season = self.data.season();
            let Some(p) = self.data.profile(&season, league, team, pv.idx()) else {
                return self.no_team_data(ui);
            };
            let log = self.data.team_log(&t, &season, league, team);
            let table = self.data.table(&season, league, pv.idx());
            let place = table.iter().position(|r| r.team == team).map(|i| i + 1).unwrap_or(0);
            ScrollArea::vertical().id_salt(("team_season", team.to_string())).show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    self.club_crest_in(ui, team, matchhub::crests::country_of_slug(league), 56.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(if place > 0 { format!("{place}{} of {}", ordinal(place), table.len()) } else { "–".into() }).font(head(30.0)).color(TEXT_PRIMARY));
                        ui.label(RichText::new(format!("{} · {}", competition_name(league), many(p.pts as usize, "point"))).font(body(13.0)).color(TEXT_SECONDARY));
                    });
                });
                if let Some(club) = self.club_of(league, team) {
                    self.upcoming_strip(ui, Some(&club));
                }
                ui.add_space(12.0);
                let w = ui.available_width();
                let wide = self.class != Class::Compact && w >= 1000.0;
                let boards_w = 640.0_f32.min(w * 0.46).max(420.0);
                let left_w = if wide { w - boards_w - 28.0 } else { w };
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 28.0;
                    ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(left_w);
                        pane_spacing(ui);
                        self.team_summary(ui, &p, &log);
                        if !wide {
                            ui.add_space(16.0);
                            self.team_boards_view(ui, league, team, accent());
                        }
                    });
                    if wide {
                        ui.allocate_ui_with_layout(Vec2::new(boards_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(boards_w);
                            pane_spacing(ui);
                            self.team_boards_view(ui, league, team, accent());
                        });
                    }
                });
                ui.add_space(24.0);
            });
        });
    }

    fn team_summary(&mut self, ui: &mut Ui, p: &TableRow, log: &[TeamMatchRow]) {
        let pv = self.ppda_variant();
        let cards = vec![
            ("Points".to_string(), p.pts.to_string(), format!("{:.2} per game · {} played", p.per_game(p.pts as f64), p.mp)),
            ("Record".to_string(), format!("{}-{}-{}", p.w, p.d, p.l), "won, drawn, lost".to_string()),
            ("Goals".to_string(), format!("{}-{}", p.gf, p.ga), format!("goal difference {}", signed(p.gd() as i64))),
            if p.has_events() { ("xG difference".to_string(), format!("{:+.1}", p.xgd()), format!("{:.1} for, {:.1} against", p.xg, p.xga)) } else { ("xG difference".to_string(), "—".to_string(), "needs event data".to_string()) },
            ("PPDA".to_string(), if p.has_events() { p.ppda.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into()) } else { "—".into() }, if p.has_events() { pv.name().to_string() } else { "needs event data".to_string() }),
            if p.has_events() { ("Field tilt".to_string(), format!("{:.0}%", p.tilt * 100.0), "share of final-third passes".to_string()) } else { ("Field tilt".to_string(), "—".to_string(), "needs event data".to_string()) },
        ];
        let mut cards = cards;
        if p.box_matches > 0 {
            cards.push(("Shots".to_string(), format!("{:.1}", p.shots as f64 / p.box_matches as f64), format!("per game, {:.1} on target", p.shots_on_target as f64 / p.box_matches as f64)));
            cards.push(("Corners".to_string(), format!("{:.1}", p.corners as f64 / p.box_matches as f64), "per game".to_string()));
        }
        ui.label(RichText::new("Season results").font(body(20.0)).color(TEXT_SECONDARY));
        ui.add_space(4.0);
        outcome_tiles(ui, p.w as u32, p.d as u32, p.l as u32);
        ui.add_space(12.0);
        self.stat_cards(ui, &cards);
        ui.add_space(6.0);
        section_title(ui, "Match log", true);
        // zebra rows: date, result, opponent, venue, score, xG for and against
        let w = ui.available_width();
        let phone = self.class == Class::Compact;
        // on a phone the xG stands under the score, and the columns grow less than the text: the club keeps its name
        let k = (text_scale_pct() as f32 / 100.0).min(if phone { 1.15 } else { 1.5 });
        let [dw, vw, sw, xw] = if phone { [58.0 * k, 24.0, 64.0 * k, 0.0] } else { [104.0, 36.0, 64.0, 118.0] };
        let cell = |ui: &Ui, text: &str, font, col, at: egui::Pos2, max: f32| {
            let g = super::one_line(ui, text, font, col, max);
            ui.painter().galley(at - Vec2::new(0.0, g.size().y / 2.0), g, col);
        };
        let cols = [("Date", dw), ("", 40.0), ("Opponent", (w - dw - 40.0 - vw - sw - xw).max(if phone { 64.0 } else { 120.0 })), ("", vw), (if phone { "Score, xG" } else { "Score" }, sw), (if phone { "" } else { "xG" }, xw)];
        let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
        let mut x = hr.left();
        for (name, cw) in cols {
            cell(ui, name, semi(12.0), TEXT_SECONDARY, egui::pos2(x + 8.0, hr.center().y), cw - 6.0);
            x += cw;
        }
        for (i, r) in log.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, if phone { 48.0 * k } else { 40.0 }), Sense::hover());
            zebra(ui, rect, i);
            let pt = ui.painter().clone();
            let mut x = rect.left();
            let day = short_date(&r.date);
            cell(ui, if phone { day.rsplit_once(' ').map_or("", |d| d.0) } else { &day }, body(13.0), TEXT_SECONDARY, egui::pos2(x + 8.0, rect.center().y), dw - 8.0);
            x += cols[0].1;
            let badge = Rect::from_min_size(egui::pos2(x + 6.0, rect.center().y - 11.0), Vec2::new(28.0, 22.0));
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(badge));
            result_badge(&mut bui, r.gf, r.ga);
            x += cols[1].1;
            let crest_r = Rect::from_min_size(egui::pos2(x + 6.0, rect.center().y - 10.0), Vec2::splat(20.0));
            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(crest_r));
            self.club_crest(&mut cui, &r.opp, 20.0);
            let g = super::one_line(ui, &r.opp, semi(13.0), TEXT_PRIMARY, cols[2].1 - 40.0);
            pt.galley(egui::pos2(x + 32.0, rect.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
            x += cols[2].1;
            pt.text(egui::pos2(x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, if r.home { "H" } else { "A" }, semi(12.0), TEXT_SECONDARY);
            x += cols[3].1;
            let up = if phone { 9.0 * k } else { 0.0 };
            cell(ui, &format!("{}-{}", r.gf, r.ga), fig(15.0), TEXT_PRIMARY, egui::pos2(x + 8.0, rect.center().y - up), sw - 8.0);
            x += if phone { 0.0 } else { sw };
            let xg = if r.has_events() { format!("{:.1}-{:.1}", r.xg, r.xga) } else { "—".to_string() };
            cell(ui, &xg, body(if phone { 12.0 } else { 13.0 }), TEXT_SECONDARY, egui::pos2(x + 8.0, rect.center().y + up), if phone { sw } else { xw } - 8.0);
        }
    }

    fn team_boards_view(&mut self, ui: &mut Ui, league: &str, team: &str, col: Color32) {
        let season = self.data.season();
        let Some(sc) = self.data.team_boards(&season, league, team, &hex_of(col)) else { return };
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, w * sc.h / sc.w), Sense::hover());
        let tile = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        crate::scene::paint(&tile, rect, &sc, &crate::scene::PaintOpts { anim: None, hidden: None, selected: None, thumb: false, crests: [None, None] });
        ui.painter().rect_stroke(rect, CARD_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
    }

    // ------------------------------------------------------------------ season compare

    /// Compare, Season mode: two clubs' season profiles side by side, with the same pill bars, radar and boards.
    pub fn compare_season(&mut self, ui: &mut Ui) {
        let Some(t) = self.team_data() else {
            return self.no_team_data(ui);
        };
        let season = self.data.season();
        let clubs = tables::clubs(&t.rows, &season, &slugs());
        if clubs.len() < 2 {
            return self.no_team_data(ui);
        }
        if self.compare.s_left.is_none() || !clubs.contains(self.compare.s_left.as_ref().unwrap()) {
            self.compare.s_left = Some(clubs[0].clone());
        }
        if self.compare.s_right.is_none() || !clubs.contains(self.compare.s_right.as_ref().unwrap()) {
            self.compare.s_right = Some(clubs[1].clone());
        }
        let pv = self.ppda_variant();
        self.season_picker(ui, &t);
        let wide = self.class != Class::Compact && ui.available_width() >= 760.0;
        let (left_w, gap) = (320.0, 28.0);
        let label = |c: &(String, String)| format!("{} · {}", c.1, competition_name(&c.0));
        let pick = |me: &mut App, ui: &mut Ui, k: usize| {
            ui.label(RichText::new(if k == 0 { "Left club" } else { "Right club" }).font(bold(12.0)).color(TEXT_SECONDARY));
            ui.horizontal(|ui| {
                series_dot(ui, if k == 0 { series_a() } else { series_b() });
                let cur = if k == 0 { me.compare.s_left.clone() } else { me.compare.s_right.clone() }.unwrap();
                egui::ComboBox::from_id_salt(("cmp_season", k)).truncate().selected_text(RichText::new(label(&cur)).color(TEXT_PRIMARY)).width(ui.available_width()).height(360.0).show_ui(ui, |ui| {
                    for c in &clubs {
                        if ui.selectable_label(*c == cur, label(c)).clicked() {
                            if k == 0 { me.compare.s_left = Some(c.clone()) } else { me.compare.s_right = Some(c.clone()) }
                        }
                    }
                });
            });
        };
        let season_body = |me: &mut App, ui: &mut Ui| {
            let (l, r) = (me.compare.s_left.clone().unwrap(), me.compare.s_right.clone().unwrap());
            let (Some(a), Some(b)) = (me.data.profile(&season, &l.0, &l.1, pv.idx()), me.data.profile(&season, &r.0, &r.1, pv.idx())) else { return };
            ui.add_space(8.0);
            if me.class != Class::Compact {
                ui.set_max_width(ui.available_width() - 6.0);
            }
            me.versus_header(ui, &l.1, &r.1, 22.0, super::browse::Marks::Clubs(&l.1, &r.1));
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} played · {} pts", a.mp, a.pts)).font(body(12.0)).color(TEXT_SECONDARY));
                ui.add_space((ui.available_width() - 200.0).max(0.0));
                ui.label(RichText::new(format!("{} played · {} pts", b.mp, b.pts)).font(body(12.0)).color(TEXT_SECONDARY));
            });
            for (label, ta, tb, fa, fb, key) in season_rows(&a, &b) {
                compare_row(ui, ui.available_width(), label, [&ta, &tb], [fa, fb], key.and_then(|k| matchhub::definitions::tooltip(k, pv)));
            }
            // radar: rank among every club with rows, per axis
            let every: Vec<[Option<f64>; 8]> = clubs.iter().filter_map(|c| me.data.profile(&season, &c.0, &c.1, pv.idx())).map(|p| radar_axes(&p)).collect();
            let frac = |t: &TableRow| -> [f64; 8] {
                let me = radar_axes(t);
                // an axis the club has no data for stays empty; the others rank among the clubs that have it
                std::array::from_fn(|i| me[i].map(|v| tables::percentile(v, &every.iter().filter_map(|e| e[i]).collect::<Vec<f64>>(), true) / 100.0).unwrap_or(0.0))
            };
            section_title(ui, "Season profile against every club", true);
            dual_radar(ui, RADAR_LABELS, [&l.1, &r.1], frac(&a), frac(&b), series_a(), series_b());
            // aggregate boards, one per club, in its series colour
            section_title(ui, "Season boards", true);
            let phone = me.class == Class::Compact;
            let w = if phone { ui.available_width() } else { (ui.available_width() - 10.0) / 2.0 };
            let scenes: Vec<_> = [(&l, series_a()), (&r, series_b())].into_iter().map(|(c, col)| me.data.team_boards(&season, &c.0, &c.1, &hex_of(col))).collect();
            let lay = if phone { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Min) };
            ui.with_layout(lay, |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for sc in scenes.into_iter().flatten() {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, w * sc.h / sc.w), Sense::hover());
                    let tile = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    crate::scene::paint(&tile, rect, &sc, &crate::scene::PaintOpts { anim: None, hidden: None, selected: None, thumb: false, crests: [None, None] });
                    ui.painter().rect_stroke(rect, CARD_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
                }
            });
            ui.add_space(20.0);
        };
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left_w);
                    pane_spacing(ui);
                    pick(self, ui, 0);
                    pick(self, ui, 1);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Season figures per game, from every match of the club in the competition. Bars grow toward the better side; PPDA and goals against count lower as better.").font(body(12.0)).color(TEXT_SECONDARY));
                });
                let right_w = ui.available_width() - gap;
                ui.allocate_ui_with_layout(Vec2::new(right_w.max(300.0), 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(right_w.max(300.0));
                    pane_spacing(ui);
                    season_body(self, ui);
                });
            });
        } else {
            pick(self, ui, 0);
            pick(self, ui, 1);
            season_body(self, ui);
        }
    }
}

fn ordinal(n: usize) -> &'static str {
    match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}
