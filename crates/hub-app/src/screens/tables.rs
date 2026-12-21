//! League tables, team season pages and the season mode of Compare, from the stored team rows.

use super::browse::{dual_radar, pill_bars, series_dot};
use super::*;
use crate::layout::{self, Class};
use egui::{Rect, ScrollArea};
use matchhub::catalog::{League, TeamMatchRow};
use matchhub::tables::{self, TableRow};

const RANK_W: f32 = 36.0;
const CLUB_W: f32 = 232.0;
const COL_W: f32 = 56.0;
const ROW_H: f32 = 44.0;

fn hex_of(c: Color32) -> String {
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

    fn no_team_data(&mut self, ui: &mut Ui) {
        ui.add_space(24.0);
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("No team data yet").font(head(22.0)).color(TEXT_PRIMARY));
            ui.label(RichText::new("League tables and team seasons are built from the season files. Download them again in Settings > League data: the nightly job now publishes team_matches.json next to the catalog.").font(body(13.0)).color(TEXT_SECONDARY));
            if ghost(ui, "Open Settings", true) {
                self.tab(Screen::Settings);
            }
        });
    }

    /// One combo box for the season: the seasons that have rows, newest first (history from 2000-01).
    fn season_picker(&mut self, ui: &mut Ui, t: &matchhub::catalog::TeamMatches) {
        let seasons = t.seasons();
        if seasons.len() < 2 {
            return;
        }
        let cur = self.data.season();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Season").font(bold(12.0)).color(TEXT_SECONDARY));
            egui::ComboBox::from_id_salt("table_season").selected_text(RichText::new(&cur).color(TEXT_PRIMARY)).height(320.0).show_ui(ui, |ui| {
                for s in &seasons {
                    if ui.selectable_label(*s == cur, s).clicked() {
                        self.data.t_season = if *s == t.season { String::new() } else { s.clone() };
                    }
                }
            });
            if cur != t.season {
                ui.label(RichText::new("History: box scores only, from the football-data.co.uk season files").font(body(12.0)).color(TEXT_SECONDARY));
            }
        });
        ui.add_space(6.0);
    }

    // ------------------------------------------------------------------ league table

    pub fn table_screen(&mut self, ui: &mut Ui) {
        self.in_column(ui, 1280.0, |s, ui| s.table_inner(ui));
    }

    fn table_inner(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| {
            if top_bar(ui, "League", "Tables") {
                self.back();
            }
            let Some(t) = self.team_data() else {
                return self.no_team_data(ui);
            };
            ScrollArea::vertical().id_salt("league_table").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                self.season_picker(ui, &t);
                // competition pills: one row that scrolls sideways
                ScrollArea::horizontal().id_salt("table_pills").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, l) in League::TOP5.iter().enumerate() {
                            if chip(ui, l.pill(), self.data.t_league == i, true) {
                                self.data.t_league = i;
                                self.data.t_sort = usize::MAX;
                            }
                        }
                    });
                });
                let slug = League::TOP5[self.data.t_league.min(League::TOP5.len() - 1)].slug();
                let pv = self.ppda_variant();
                let season = self.data.season();
                let mut rows = tables::table(&t.rows, &season, slug, pv.idx());
                let rank: std::collections::HashMap<String, usize> = rows.iter().enumerate().map(|(i, r)| (r.team.clone(), i + 1)).collect();
                let box_only = rows.iter().all(|r| !r.has_events());
                // a column whose every cell would read a dash is hidden, not drawn: eight box columns always,
                // the five event columns only when some club in this season has event data
                let visible: Vec<usize> = (0..tables::COLUMNS.len()).filter(|k| *k < 8 || !box_only).collect();
                if self.data.t_sort != usize::MAX && visible.contains(&self.data.t_sort) {
                    tables::sort(&mut rows, self.data.t_sort, self.data.t_desc);
                }
                ui.label(RichText::new(format!("{} · season {} · {} clubs · 3 points a win, 1 a draw{}", competition_name(slug), season, rows.len(), if box_only { " · box scores only: xG, PPDA and field tilt need event data, so their columns are hidden".to_string() } else { format!(" · PPDA and tilt are means over matches with event data ({})", pv.name()) })).font(body(12.0)).color(TEXT_SECONDARY));
                ui.add_space(6.0);
                if rows.is_empty() {
                    ui.label(RichText::new("No matches of this competition in this season yet").font(body(13.0)).color(TEXT_SECONDARY));
                    return;
                }
                // Frozen rank + club column on the left; the stat columns scroll left–right under a
                // swipe hint instead of cramping or clipping on a phone (scout-table pattern).
                let club_w = if ui.available_width() < 560.0 { 176.0 } else { CLUB_W };
                let left_w = RANK_W + club_w;
                let avail_w = ui.available_width();
                // the stat columns share the room a wide window leaves, so the table ends where the page does
                let col_w = ((avail_w - left_w) / visible.len() as f32).max(COL_W);
                let stats_w = col_w * visible.len() as f32;
                let mut open: Option<String> = None;
                if left_w + stats_w > avail_w + 0.5 {
                    ui.label(RichText::new(if self.class == Class::Compact { "Swipe the stats sideways — club stays put" } else { "Scroll the stats sideways, the club stays put" }).font(body(11.0)).color(TEXT_MUTED));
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
                            p.text(egui::pos2(r.left() + RANK_W - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, rank.get(&row.team).copied().unwrap_or(0).to_string(), body(13.0), TEXT_SECONDARY);
                            let crest_r = Rect::from_min_size(egui::pos2(r.left() + RANK_W + 4.0, r.center().y - 13.0), Vec2::splat(26.0));
                            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(crest_r));
                            self.club_crest_in(&mut cui, &row.team, matchhub::crests::country_of_slug(slug), 26.0);
                            let g = super::one_line(ui, &row.team, semi(14.5), TEXT_PRIMARY, club_w - 46.0);
                            p.galley(egui::pos2(r.left() + RANK_W + 38.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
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
                    ScrollArea::horizontal().id_salt("table_x").content_margin(egui::Margin::ZERO).auto_shrink([false, true]).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(stats_w);
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for k in visible.iter().copied() {
                                    let name = tables::COLUMNS[k];
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(col_w, 40.0), Sense::click());
                                    let on = self.data.t_sort == k;
                                    let arrow = if on { if self.data.t_desc { " ▼" } else { " ▲" } } else { "" };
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
                                for (pos, k) in visible.iter().copied().enumerate() {
                                    let x = r.left() + col_w * (pos as f32 + 1.0) - 8.0;
                                    let (txt, col) = match k {
                                        8..=12 if !row.has_events() => (row.text(k), TEXT_SECONDARY),
                                        6 | 10 => (row.text(k), if row.value(k) > 0.0 { RATING_HIGH } else if row.value(k) < 0.0 { RATING_LOW } else { TEXT_PRIMARY }),
                                        7 => (row.text(k), ACCENT),
                                        _ => (row.text(k), TEXT_PRIMARY),
                                    };
                                    p.text(egui::pos2(x, r.center().y), egui::Align2::RIGHT_CENTER, txt, if k == 7 { head(19.0) } else { body(13.0) }, col);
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
        let cols = layout::columns(w, 150.0, 10.0);
        let cw = (w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
        for chunk in cards.chunks(cols.max(1)) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (label, value, sub) in chunk {
                    ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                        card(true).show(ui, |ui| {
                            ui.set_width(cw - 42.0);
                            ui.label(RichText::new(label).font(semi(11.5)).color(TEXT_SECONDARY));
                            ui.label(RichText::new(value).font(head(26.0)).color(TEXT_PRIMARY));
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
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| {
            if top_bar(ui, &format!("{} · {}", competition_name(league), self.data.season()), team) {
                self.back();
            }
            let Some(t) = self.team_data() else {
                return self.no_team_data(ui);
            };
            let pv = self.ppda_variant();
            let season = self.data.season();
            let Some(p) = tables::profile(&t.rows, &season, league, team, pv.idx()) else {
                return self.no_team_data(ui);
            };
            let log: Vec<TeamMatchRow> = tables::match_log(&t.rows, &season, league, team).into_iter().cloned().collect();
            let table = tables::table(&t.rows, &season, league, pv.idx());
            let place = table.iter().position(|r| r.team == team).map(|i| i + 1).unwrap_or(0);
            ScrollArea::vertical().id_salt(("team_season", team.to_string())).show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    self.club_crest_in(ui, team, matchhub::crests::country_of_slug(league), 56.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(if place > 0 { format!("{place}{} OF {}", ordinal(place).to_uppercase(), table.len()) } else { "–".into() }).font(head(30.0)).color(TEXT_PRIMARY));
                        ui.label(RichText::new(format!("{} · {} points", competition_name(league), p.pts)).font(body(13.0)).color(TEXT_SECONDARY));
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
            ("Goals".to_string(), format!("{}-{}", p.gf, p.ga), format!("goal difference {:+}", p.gd())),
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
        let cols = [("Date", 104.0), ("", 40.0), ("Opponent", (w - 104.0 - 40.0 - 36.0 - 64.0 - 118.0).max(120.0)), ("", 36.0), ("Score", 64.0), ("xG", 118.0)];
        let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
        let mut x = hr.left();
        for (name, cw) in cols {
            ui.painter().text(egui::pos2(x + 8.0, hr.center().y), egui::Align2::LEFT_CENTER, name, semi(12.0), TEXT_SECONDARY);
            x += cw;
        }
        for (i, r) in log.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
            zebra(ui, rect, i);
            let pt = ui.painter().clone();
            let mut x = rect.left();
            pt.text(egui::pos2(x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, &r.date, body(13.0), TEXT_SECONDARY);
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
            pt.text(egui::pos2(x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, format!("{}-{}", r.gf, r.ga), head(15.0), TEXT_PRIMARY);
            x += cols[4].1;
            pt.text(egui::pos2(x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, if r.has_events() { format!("{:.1}-{:.1}", r.xg, r.xga) } else { "—".to_string() }, body(13.0), TEXT_SECONDARY);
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
        let wide = self.class != Class::Compact;
        let (left_w, gap) = (320.0, 28.0);
        let label = |c: &(String, String)| format!("{} · {}", c.1, competition_name(&c.0));
        let pick = |me: &mut App, ui: &mut Ui, k: usize| {
            ui.label(RichText::new(if k == 0 { "Left club" } else { "Right club" }).font(bold(12.0)).color(TEXT_SECONDARY));
            ui.horizontal(|ui| {
                series_dot(ui, if k == 0 { series_a() } else { series_b() });
                let cur = if k == 0 { me.compare.s_left.clone() } else { me.compare.s_right.clone() }.unwrap();
                egui::ComboBox::from_id_salt(("cmp_season", k)).selected_text(RichText::new(label(&cur)).color(TEXT_PRIMARY)).width(ui.available_width()).height(360.0).show_ui(ui, |ui| {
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
            let (Some(a), Some(b)) = (tables::profile(&t.rows, &season, &l.0, &l.1, pv.idx()), tables::profile(&t.rows, &season, &r.0, &r.1, pv.idx())) else { return };
            ui.add_space(8.0);
            ui.set_max_width(ui.available_width() - 6.0);
            me.versus_header(ui, &l.1, &r.1, 22.0, Some((&l.1, &r.1)));
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} played · {} pts", a.mp, a.pts)).font(body(12.0)).color(TEXT_SECONDARY));
                ui.add_space((ui.available_width() - 200.0).max(0.0));
                ui.label(RichText::new(format!("{} played · {} pts", b.mp, b.pts)).font(body(12.0)).color(TEXT_SECONDARY));
            });
            for (label, ta, tb, fa, fb, key) in season_rows(&a, &b) {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 26.0, 40.0), Sense::hover());
                let p = ui.painter();
                let mid = rect.center().x;
                p.text(egui::pos2(rect.left(), rect.center().y), egui::Align2::LEFT_CENTER, &ta, head(19.0), TEXT_PRIMARY);
                p.text(egui::pos2(rect.right(), rect.center().y), egui::Align2::RIGHT_CENTER, &tb, head(19.0), TEXT_PRIMARY);
                p.text(egui::pos2(mid, rect.top() + 10.0), egui::Align2::CENTER_CENTER, label, semi(11.5), TEXT_SECONDARY);
                pill_bars(p, rect, rect.top() + 22.0, fa, fb);
                if let Some(k) = key {
                    if let Some(tip) = matchhub::definitions::tooltip(k, pv) {
                        resp.on_hover_text(tip);
                    }
                    if k == "PPDA" || k == "Field tilt %" {
                        if let Some(d) = matchhub::definitions::line(k, pv) {
                            definition_chip(ui, &d, true);
                        }
                    }
                }
            }
            // radar: rank among every club with rows, per axis
            let every: Vec<[Option<f64>; 8]> = clubs.iter().filter_map(|c| tables::profile(&t.rows, &season, &c.0, &c.1, pv.idx())).map(|p| radar_axes(&p)).collect();
            let frac = |t: &TableRow| -> [f64; 8] {
                let me = radar_axes(t);
                // an axis the club has no data for stays empty; the others rank among the clubs that have it
                std::array::from_fn(|i| me[i].map(|v| tables::percentile(v, &every.iter().filter_map(|e| e[i]).collect::<Vec<f64>>(), true) / 100.0).unwrap_or(0.0))
            };
            section_title(ui, "Season profile against every club", true);
            dual_radar(ui, RADAR_LABELS, [&l.1, &r.1], frac(&a), frac(&b), series_a(), series_b());
            // aggregate boards, one per club, in its series colour
            section_title(ui, "Season boards", true);
            let w = (ui.available_width() - 10.0) / 2.0;
            let scenes: Vec<_> = [(&l, series_a()), (&r, series_b())].into_iter().map(|(c, col)| me.data.team_boards(&season, &c.0, &c.1, &hex_of(col))).collect();
            ui.horizontal_top(|ui| {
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
