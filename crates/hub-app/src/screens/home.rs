//! Home on a computer: the newest match up front, the last results, what comes next, the table and the
//! players in form, each a click from its own screen. Building a match from a link is one quiet card.

use super::{avatar_disc, one_line, seg};
use crate::style::*;
use crate::{App, Screen};
use egui::{Align, Layout, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use matchhub::catalog::{CatalogMatch, League, LeagueFilter};
use std::sync::Arc;

/// Height of one match row in the lists.
pub(super) const MATCH_ROW: f32 = 52.0;
const DAY_ROW: f32 = 44.0;

impl App {
    pub(super) fn home_wide(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().id_salt("home_wide").show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            self.home_head(ui);
            ui.add_space(12.0);
            let w = ui.available_width();
            if w >= 900.0 {
                let gap = 16.0;
                let right_w = (w * 0.34).clamp(320.0, 460.0);
                let left_w = w - right_w - gap;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (cw, left) in [(left_w, true), (right_w, false)] {
                        ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(cw);
                            pane_spacing(ui);
                            ui.set_max_width(cw);
                            if left {
                                self.home_main(ui);
                            } else {
                                self.weekly_card(ui);
                                ui.add_space(12.0);
                                self.home_table(ui);
                                ui.add_space(12.0);
                                self.home_form(ui);
                                ui.add_space(12.0);
                                self.home_build_card(ui);
                            }
                        });
                    }
                });
            } else {
                self.weekly_card(ui);
                self.home_main(ui);
                ui.add_space(12.0);
                self.home_table(ui);
                ui.add_space(12.0);
                self.home_form(ui);
                ui.add_space(12.0);
                self.home_build_card(ui);
            }
            ui.add_space(24.0);
        });
    }

    /// Where the season stands, and the way to everything: the search field.
    fn home_head(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let w = ui.available_width();
            let find_w = (w * 0.36).clamp(220.0, 420.0);
            seg(ui, w - find_w - 16.0, 64.0, Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new("Home").font(head(42.0)).color(TEXT_PRIMARY)).truncate());
                if let Some(c) = &self.data.catalog {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(format!("Season {}", c.season)).font(body(13.0)).color(TEXT_SECONDARY)).truncate());
                }
            });
            seg(ui, find_w, 64.0, Layout::left_to_right(Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(find_w, 44.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Search"));
                let t = hover(ui, &resp);
                let p = ui.painter();
                p.rect(r, 22.0, mix(BG_CONTROL, BG_SURFACE, (t * 100.0) as u32), Stroke::new(1.0, mix(ACCENT, BORDER_SUBTLE, (t * 60.0) as u32)), egui::StrokeKind::Inside);
                lens(p, egui::pos2(r.left() + 22.0, r.center().y), TEXT_SECONDARY);
                let keys = r.width() > 300.0;
                let g = one_line(ui, "Find a match, club or player", body(13.0), TEXT_SECONDARY, r.width() - if keys { 116.0 } else { 56.0 });
                p.galley(egui::pos2(r.left() + 40.0, r.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                if keys {
                    p.text(egui::pos2(r.right() - 16.0, r.center().y), egui::Align2::RIGHT_CENTER, if cfg!(target_os = "macos") { "Cmd K" } else { "Ctrl K" }, semi(11.0), TEXT_MUTED);
                }
                if resp.clicked() {
                    self.open_search();
                }
            });
        });
    }

    fn home_main(&mut self, ui: &mut Ui) {
        if !self.lib.entries.is_empty() {
            self.home_hero(ui);
            ui.add_space(4.0);
        }
        self.home_results(ui);
        self.upcoming_strip(ui, None);
    }

    /// The match looked at last: its score, its story, and the way back in.
    fn home_hero(&mut self, ui: &mut Ui) {
        let e = self.lib.entries[0].clone();
        let s = &e.s;
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 210.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} v {}", s.home, s.away)));
        let t = hover(ui, &resp);
        let p = ui.painter().clone();
        let rad = PANEL_RADIUS as f32;
        // black ink on lime, the one loud card of the screen
        p.rect_filled(r, rad, mix(ACCENT_HOVER, ACCENT, (t * 100.0) as u32));
        let (ink, quiet) = (ON_PRIMARY, mix(ON_PRIMARY, ACCENT, 72));
        let x = r.left() + 28.0;
        let over = format!("Latest report · {} · {}", if s.competition.is_empty() { "Match" } else { &s.competition }, day_text(&s.date, self.data.today()));
        p.galley(egui::pos2(x, r.top() + 22.0), one_line(ui, &over, semi(12.0), quiet, w - 56.0), quiet);
        // both sides as two lines of a score sheet
        let k = text_scale_pct() as f32 / 100.0;
        let size = 38.0 * k.min(1.15);
        let score_x = r.left() + (w * 0.60).min(w - 230.0);
        for side in [0usize, 1] {
            let y = r.top() + 70.0 + side as f32 * 50.0;
            let cr = Rect::from_center_size(egui::pos2(x + 20.0, y), Vec2::splat(40.0));
            self.crest(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), 0, side, 40.0);
            let name = if side == 0 { &s.home } else { &s.away };
            let g = one_line(ui, name, head(size), ink, score_x - x - 110.0);
            p.galley(egui::pos2(x + 54.0, y - g.size().y / 2.0), g, ink);
            let lost = s.score[side] < s.score[1 - side];
            p.text(egui::pos2(score_x, y), egui::Align2::RIGHT_CENTER, s.score[side].to_string(), head(size + 6.0), if lost { quiet } else { ink });
        }
        let line = one_line(ui, &s.headline, body(13.0), ink, w - 210.0);
        p.galley(egui::pos2(x, r.bottom() - 26.0 - line.size().y / 2.0 - 4.0), line, ink);
        // the course of the match as a small wave on the right
        let wave = Rect::from_min_max(egui::pos2(score_x + 34.0, r.top() + 50.0), egui::pos2(r.right() - 28.0, r.top() + 144.0));
        let n = s.momentum[0].len();
        if wave.width() > 80.0 && n > 1 {
            let top = s.momentum.iter().flatten().cloned().fold(0.01f32, f32::max);
            let step = (n / 45).max(1);
            let bars = n.div_ceil(step);
            let bw = wave.width() / bars as f32;
            for (b, i) in (0..n).step_by(step).enumerate() {
                let v = s.momentum[0][i] - s.momentum[1][i];
                let h = (v.abs() / top).min(1.0) * wave.height() / 2.0;
                let bx = wave.left() + b as f32 * bw;
                let (y0, y1) = if v >= 0.0 { (wave.center().y - h, wave.center().y) } else { (wave.center().y, wave.center().y + h) };
                p.rect_filled(Rect::from_min_max(egui::pos2(bx, y0), egui::pos2(bx + bw * 0.62, y1.max(y0 + 1.0))), 1.0, if v >= 0.0 { ink } else { quiet });
            }
        }
        let go = Rect::from_center_size(egui::pos2(r.right() - 28.0 - 66.0, r.bottom() - 32.0), Vec2::new(132.0, 38.0));
        p.rect_filled(go, 19.0, ON_PRIMARY);
        p.text(go.center(), egui::Align2::CENTER_CENTER, "Open match", semi(13.0), ACCENT);
        if resp.clicked() {
            self.open_saved(&ui.ctx().clone(), 0);
        }
    }

    /// The last results of the five leagues, one line each.
    fn home_results(&mut self, ui: &mut Ui) {
        let Some(cat) = self.data.catalog.clone() else {
            if !self.lib.entries.is_empty() {
                return;
            }
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("No league data yet").font(semi(15.0)).color(TEXT_PRIMARY));
                ui.label(RichText::new("Settings has the button that fetches the matches of the five leagues.").font(body(13.0)).color(TEXT_SECONDARY));
                if cta(ui, "Open Settings", true) {
                    self.tab(Screen::Settings);
                }
            });
            return;
        };
        let rows = self.data.match_list(1, "");
        if rows.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let mut open: Option<CatalogMatch> = None;
        let mut all = false;
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            card_head(ui, "Latest results", "All matches", &mut all);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut day = String::new();
            for (l, m) in rows.iter().take(8).map(|(l, m)| (&cat.leagues[*l], &cat.leagues[*l].matches[*m])) {
                if m.date != day {
                    day = m.date.clone();
                    ui.add_space(6.0);
                    ui.label(RichText::new(day_text(&m.date, self.data.today())).font(semi(12.0)).color(TEXT_MUTED));
                    ui.add_space(2.0);
                }
                let w = ui.available_width();
                if self.match_row(ui, &l.slug, m, w) {
                    open = Some(m.clone());
                }
            }
        });
        if all {
            self.data.league = 1;
            self.data.query.clear();
            self.tab(Screen::Matches);
        }
        if let Some(m) = open {
            self.open_remote(&ui.ctx().clone(), &m);
        }
    }

    /// One match on one line: home and crest, the score, crest and away; its league on the left where there is
    /// room, and how far a running build is on the right.
    pub(super) fn match_row(&mut self, ui: &mut Ui, slug: &str, m: &CatalogMatch, w: f32) -> bool {
        let k = text_scale_pct() as f32 / 100.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, MATCH_ROW - 4.0), Sense::click());
        if !ui.is_rect_visible(r) {
            return false;
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} v {}", m.home, m.away)));
        let t = hover(ui, &resp);
        let p = ui.painter().clone();
        if t > 0.0 {
            p.rect_filled(r.expand2(Vec2::new(8.0, 0.0)), 14.0, alpha(BG_CONTROL, (t * 255.0) as u8));
        }
        let cy = r.center().y;
        // one league on its own does not need its name on every line
        let tag_w = if w > 620.0 && !(matches!(self.screen(), Screen::Matches) && self.data.league > 1) { 128.0 * k } else { 0.0 };
        if tag_w > 0.0 {
            let l = League::from_slug(slug).map(|l| l.pill()).unwrap_or(slug);
            p.galley(egui::pos2(r.left(), cy - 8.0 * k), one_line(ui, l, body(12.0), TEXT_MUTED, tag_w - 12.0), TEXT_MUTED);
        }
        let state_w = if w > 620.0 { 56.0 } else { 0.0 };
        let mid = r.left() + tag_w + (w - tag_w - state_w) / 2.0;
        let score_w = 58.0 * k;
        let plate = Rect::from_center_size(egui::pos2(mid, cy), Vec2::new(score_w, 30.0 * k));
        p.rect_filled(plate, 10.0, mix(BG_LIFT, BG_CONTROL, (t * 100.0) as u32));
        let won = [m.score[0] > m.score[1], m.score[1] > m.score[0]];
        p.text(plate.center(), egui::Align2::CENTER_CENTER, format!("{} – {}", m.score[0], m.score[1]), fig(17.0), TEXT_PRIMARY);
        let half = (w - tag_w - state_w) / 2.0 - score_w / 2.0 - 46.0;
        let hint = matchhub::crests::country_of_slug(slug);
        for side in [0usize, 1] {
            let (name, short) = if side == 0 { (&m.home, &m.home_short) } else { (&m.away, &m.away_short) };
            let out = if side == 0 { -1.0 } else { 1.0 };
            let cr = Rect::from_center_size(egui::pos2(mid + out * (score_w / 2.0 + 24.0), cy), Vec2::splat(26.0));
            self.club_crest_in(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), name, hint, 26.0);
            let col = if won[1 - side] { TEXT_SECONDARY } else { TEXT_PRIMARY };
            let font = if won[side] { semi(14.0) } else { body(14.0) };
            let full = p.layout_no_wrap(name.clone(), font.clone(), col);
            let g = if full.size().x <= half || short.chars().count() < 5 { one_line(ui, name, font, col, half.max(20.0)) } else { one_line(ui, short, font, col, half.max(20.0)) };
            let x = if side == 0 { cr.left() - 10.0 - g.size().x } else { cr.right() + 10.0 };
            p.galley(egui::pos2(x, cy - g.size().y / 2.0), g, col);
        }
        if state_w > 0.0 {
            let st = self.build.lock().unwrap();
            let building = st.running && st.target.as_deref() == Some(m.id.as_str());
            let frac = st.frac;
            drop(st);
            let at = egui::pos2(r.right(), cy);
            if building {
                p.text(at, egui::Align2::RIGHT_CENTER, format!("{:.0}%", frac * 100.0), semi(12.0), ACCENT);
            } else if self.lib.entries.iter().any(|e| e.s.id == m.id) {
                p.text(at, egui::Align2::RIGHT_CENTER, "Report", semi(12.0), ACCENT);
            } else if t > 0.0 {
                p.text(at, egui::Align2::RIGHT_CENTER, "Open", semi(12.0), alpha(TEXT_SECONDARY, (t * 255.0) as u8));
            }
        }
        resp.clicked()
    }

    /// Every match of the chosen leagues by day, newest first; only the lines in view are drawn.
    pub(super) fn match_days(&mut self, ui: &mut Ui) {
        let (Some(_), Some(cat)) = (self.data.league_filter(), self.data.catalog.clone()) else { return self.remote_list(ui, None) };
        let list = self.data.match_list(self.data.league, &self.data.query);
        let rows: Vec<_> = list.iter().map(|(l, m)| (&cat.leagues[*l], &cat.leagues[*l].matches[*m])).collect();
        let busy = self.data.task.lock().unwrap().running;
        ui.label(RichText::new(format!("{}, season {}{}", many(rows.len(), "league match"), cat.season, if busy { ", updating" } else { "" })).font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(4.0);
        if rows.is_empty() {
            ui.label(RichText::new("No match fits this filter").font(body(13.0)).color(TEXT_SECONDARY));
            return;
        }
        enum Line {
            Day(usize, usize),
            /// Two days of one match each, side by side.
            Twins(usize),
            Pair(usize, usize),
        }
        let w = ui.available_width() - 20.0;
        let cols = if w >= 1040.0 { 2 } else { 1 };
        // days with their matches in pairs, and where each line starts
        let mut lines: Vec<(f32, Line)> = vec![];
        let (mut y, mut i) = (0.0, 0);
        while i < rows.len() {
            let same = |i: usize| rows[i.min(rows.len())..].iter().take_while(|r| r.1.date == rows[i].1.date).count();
            let n = same(i);
            if cols == 2 && n == 1 && same(i + 1) == 1 {
                lines.push((y, Line::Twins(i)));
                y += DAY_ROW + MATCH_ROW;
                i += 2;
                continue;
            }
            lines.push((y, Line::Day(i, n)));
            y += DAY_ROW;
            for a in (i..i + n).step_by(cols) {
                lines.push((y, Line::Pair(a, cols.min(i + n - a))));
                y += MATCH_ROW;
            }
            i += n;
        }
        let mut open: Option<CatalogMatch> = None;
        ScrollArea::vertical().id_salt(("match_days", self.data.league)).auto_shrink([false, false]).show_viewport(ui, |ui, view| {
            ui.set_height(y + 24.0);
            let top = ui.max_rect().min;
            let first = lines.partition_point(|l| l.0 < view.top() - DAY_ROW - MATCH_ROW);
            for (ly, line) in lines[first..].iter().take_while(|l| l.0 < view.bottom()) {
                let gap = 40.0;
                let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
                let today = self.data.today();
                let day = |ui: &Ui, a: usize, n: usize, x: f32, end: f32| {
                    let at = egui::pos2(x, top.y + ly + DAY_ROW - 14.0);
                    let g = ui.painter().layout_no_wrap(day_text(&rows[a].1.date, today), semi(14.0), TEXT_PRIMARY);
                    let gw = g.size().x;
                    ui.painter().galley(at - Vec2::new(0.0, g.size().y / 2.0), g, TEXT_PRIMARY);
                    ui.painter().text(at + Vec2::new(gw + 10.0, 0.0), egui::Align2::LEFT_CENTER, n.to_string(), body(12.0), TEXT_MUTED);
                    ui.painter().line_segment([at + Vec2::new(gw + 34.0, 0.0), egui::pos2(end, at.y)], Stroke::new(1.0, BORDER_SUBTLE));
                };
                match *line {
                    Line::Day(a, n) => day(ui, a, n, top.x, top.x + w),
                    Line::Twins(a) => {
                        for c in 0..2 {
                            let x = top.x + c as f32 * (cw + gap);
                            day(ui, a + c, 1, x, x + cw);
                            let (l, m) = rows[a + c];
                            let r = Rect::from_min_size(egui::pos2(x + 8.0, top.y + ly + DAY_ROW), Vec2::new(cw - 16.0, MATCH_ROW));
                            let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(&m.id));
                            if self.match_row(&mut cell, &l.slug, m, cw - 16.0) {
                                open = Some(m.clone());
                            }
                        }
                    }
                    Line::Pair(a, n) => {
                        for c in 0..n {
                            let (l, m) = rows[a + c];
                            let r = Rect::from_min_size(egui::pos2(top.x + c as f32 * (cw + gap) + 8.0, top.y + ly), Vec2::new(cw - 16.0, MATCH_ROW));
                            let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(&m.id));
                            if self.match_row(&mut cell, &l.slug, m, cw - 16.0) {
                                open = Some(m.clone());
                            }
                        }
                    }
                }
            }
        });
        if let Some(m) = open {
            self.open_remote(&ui.ctx().clone(), &m);
        }
    }

    /// The top of a league table; the pills choose the league, a line opens the club.
    fn home_table(&mut self, ui: &mut Ui) {
        if self.data.team_rows.is_none() {
            return;
        }
        let mut full = false;
        let mut open = None;
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            card_head(ui, "Table", "Full table", &mut full);
            ui.add_space(4.0);
            let labels: Vec<&str> = if ui.available_width() > 430.0 { vec!["England", "Spain", "Germany", "Italy", "France"] } else { vec!["ENG", "ESP", "GER", "ITA", "FRA"] };
            let order = [League::TOP5.iter().position(|l| l.slug() == "premier-league"), League::TOP5.iter().position(|l| l.slug() == "la-liga"), League::TOP5.iter().position(|l| l.slug() == "bundesliga"), League::TOP5.iter().position(|l| l.slug() == "serie-a"), League::TOP5.iter().position(|l| l.slug() == "ligue-1")];
            let cur = order.iter().position(|o| *o == Some(self.data.t_league)).unwrap_or(0);
            if let Some(i) = tab_row(ui, &labels, cur).and_then(|i| order[i]) {
                self.data.t_league = i;
                self.data.t_sort = usize::MAX;
            }
            ui.add_space(6.0);
            let league = League::TOP5[self.data.t_league.min(League::TOP5.len() - 1)];
            let season = self.data.team_rows.as_ref().map(|t| t.season.clone()).unwrap_or_default();
            let rows = self.data.table(&season, league.slug(), self.ppda_variant().idx());
            if rows.is_empty() {
                ui.label(RichText::new("No matches of this league yet").font(body(13.0)).color(TEXT_SECONDARY));
                return;
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            let (h, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
            for (x, t) in [(96.0, "P"), (52.0, "GD"), (4.0, "Pts")] {
                ui.painter().text(egui::pos2(h.right() - x, h.center().y), egui::Align2::RIGHT_CENTER, t, body(11.0), TEXT_MUTED);
            }
            for (i, t) in rows.iter().take(8).enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 38.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &t.team));
                let hv = hover(ui, &resp);
                let p = ui.painter().clone();
                p.rect_filled(r.expand2(Vec2::new(8.0, 0.0)), 12.0, alpha(BG_CONTROL, (hv * 255.0) as u8));
                let y = r.center().y;
                p.text(egui::pos2(r.left() + 16.0, y), egui::Align2::RIGHT_CENTER, (i + 1).to_string(), body(12.0), TEXT_MUTED);
                let cr = Rect::from_center_size(egui::pos2(r.left() + 38.0, y), Vec2::splat(24.0));
                self.club_crest_in(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), &t.team, matchhub::crests::country_of_slug(league.slug()), 24.0);
                let g = one_line(ui, &t.team, semi(13.0), TEXT_PRIMARY, w - 190.0);
                p.galley(egui::pos2(r.left() + 58.0, y - g.size().y / 2.0), g, TEXT_PRIMARY);
                p.text(egui::pos2(r.right() - 96.0, y), egui::Align2::RIGHT_CENTER, t.mp.to_string(), body(12.0), TEXT_SECONDARY);
                p.text(egui::pos2(r.right() - 52.0, y), egui::Align2::RIGHT_CENTER, if t.gd() == 0 { "0".into() } else { format!("{:+}", t.gd()) }, body(12.0), TEXT_SECONDARY);
                p.text(egui::pos2(r.right() - 4.0, y), egui::Align2::RIGHT_CENTER, t.pts.to_string(), fig(17.0), if i == 0 { ACCENT } else { TEXT_PRIMARY });
                if resp.clicked() {
                    open = Some((league.slug().to_string(), t.team.clone()));
                }
            }
        });
        if full {
            self.data.t_season.clear();
            self.tab(Screen::Table);
        }
        if let Some((league, team)) = open {
            self.data.t_season.clear();
            self.push(Screen::Team { league, team });
        }
    }

    /// The players whose touches were worth the most this season.
    fn home_form(&mut self, ui: &mut Ui) {
        let Some(ix) = self.data.index.clone() else { return };
        let key = Arc::as_ptr(&ix) as usize;
        if self.form.0 != key {
            let floor = crate::data::MINUTES[1];
            let mut v: Vec<(usize, f32)> = ix.players.iter().enumerate().filter(|(_, p)| p.minutes >= floor && LeagueFilter::All.matches(&p.league)).map(|(i, p)| (i, p.value("VAEP") as f32)).filter(|x| x.1.is_finite()).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            v.truncate(5);
            self.form = (key, v);
        }
        let top = self.form.1.clone();
        if top.is_empty() {
            return;
        }
        let mut all = false;
        let mut open = None;
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            card_head(ui, "Players of the season", "Scout", &mut all);
            ui.label(RichText::new("VAEP per 90 minutes: what every touch added").font(body(12.0)).color(TEXT_MUTED));
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let best = top[0].1.max(1e-3);
            for (i, v) in &top {
                let pl = &ix.players[*i];
                let w = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &pl.name));
                let hv = hover(ui, &resp);
                let p = ui.painter().clone();
                p.rect_filled(r.expand2(Vec2::new(8.0, 0.0)), 12.0, alpha(BG_CONTROL, (hv * 255.0) as u8));
                let cr = Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), Vec2::splat(28.0));
                match self.face_tex(pl.id, &pl.name) {
                    Some(f) => avatar_disc(&p, cr.center(), 17.0, &pl.name, Some(&f), Stroke::new(1.0, BORDER_SUBTLE), TEXT_SECONDARY),
                    None => self.club_crest_in(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), &pl.team, matchhub::crests::country_of_slug(&pl.league), 28.0),
                }
                let nw = w * 0.55 - 40.0;
                let (a, b) = (one_line(ui, &pl.name, semi(13.0), TEXT_PRIMARY, nw), one_line(ui, &pl.team, body(12.0), TEXT_SECONDARY, nw));
                let y = r.center().y - (a.size().y + b.size().y) / 2.0;
                let ah = a.size().y;
                p.galley(egui::pos2(r.left() + 38.0, y), a, TEXT_PRIMARY);
                p.galley(egui::pos2(r.left() + 38.0, y + ah), b, TEXT_SECONDARY);
                let bar = Rect::from_min_max(egui::pos2(r.left() + w * 0.56, r.center().y - 3.0), egui::pos2(r.right() - 52.0, r.center().y + 3.0));
                p.rect_filled(bar, 3.0, BG_CONTROL);
                p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * (v / best).clamp(0.0, 1.0), 6.0)), 3.0, ACCENT);
                p.text(egui::pos2(r.right() - 4.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{v:.2}"), fig(16.0), TEXT_PRIMARY);
                if resp.clicked() {
                    open = Some(pl.id);
                }
            }
        });
        if all {
            self.tab(Screen::Scout);
        }
        if let Some(id) = open {
            self.push(Screen::ScoutPlayer(id));
        }
    }

    /// A match from a link or a saved page: the field, the button, and whatever is under way.
    fn home_build_card(&mut self, ui: &mut Ui) {
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Build another match").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(4.0);
            self.home_build_panel(ui);
        });
    }
}

/// A card's title with a quiet link at its right end.
pub(super) fn card_head(ui: &mut Ui, title: &str, link: &str, hit: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(semi(15.0)).color(TEXT_PRIMARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let g = ui.painter().layout_no_wrap(link.to_string(), semi(12.0), TEXT_SECONDARY);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 14.0, 24.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, link));
            let t = hover(ui, &resp);
            let col = mix(ACCENT, TEXT_SECONDARY, (t * 100.0) as u32);
            ui.painter().galley_with_override_text_color(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, col);
            crate::icon::paint(ui.painter(), egui::pos2(r.right() - 5.0 + 2.0 * t, r.center().y), crate::icon::CARET_RIGHT, 12.0, false, col);
            if resp.clicked() {
                *hit = true;
            }
        });
    });
}

/// A magnifying glass.
pub(super) fn lens(p: &egui::Painter, c: egui::Pos2, col: egui::Color32) {
    crate::icon::paint(p, c, crate::icon::MAGNIFYING_GLASS, 18.0, false, col);
}

/// "Today", "Yesterday", else "Saturday 29 November"; the year only when it is not the current season's.
pub(super) fn day_text(date: &str, today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let Ok(d) = chrono::NaiveDate::parse_from_str(date.get(..10).unwrap_or(date), "%Y-%m-%d") else { return date.to_string() };
    match (today - d).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=300 => d.format("%A %-d %B").to_string(),
        _ => format!("{} {}", d.format("%-d %B"), d.year()),
    }
}

#[cfg(test)]
mod tests {
    use super::day_text;

    #[test]
    fn days_read_like_days() {
        let t = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(day_text("2026-12-01", t), "Today");
        assert_eq!(day_text("2026-11-30", t), "Yesterday");
        assert_eq!(day_text("2026-11-28", t), "Saturday 28 November");
        assert_eq!(day_text("2024-07-14", t), "14 July 2024");
        assert_eq!(day_text("soon", t), "soon");
    }
}
