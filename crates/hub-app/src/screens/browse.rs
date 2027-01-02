//! Onboarding, home, match list, match hub, report, players, compare, settings.

use super::{avatar_disc, one_line};
use super::STEPS;
use crate::library::{self, Source};
use crate::screens::dot8;
use matchhub::catalog::{format_metric, metric_index, percentile, season_unit, ScoutIndex, ScoutPlayerRow, ScoutRole, METRICS};
use crate::style::*;
use matchhub::narrative::Section;
use crate::{App, Screen};
use egui::{Align, Color32, Layout, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};

impl App {
    // ------------------------------------------------------------------ 1 onboarding
    pub fn onboarding(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        backdrop(ui, rect);
        // build the bundled sample in the background so the preview shows a real board
        if self.lib.entries.is_empty() && !self.build.lock().unwrap().running && self.build.lock().unwrap().step.is_empty() {
            self.open_on_done = false;
            library::spawn_build(self.root.clone(), Source::Sample, false, None, None, self.build.clone(), ui.ctx().clone());
        }
        let preview = self.lib.entries.iter().position(|e| e.s.source == "statsbomb").or(if self.lib.entries.is_empty() { None } else { Some(0) });
        ScrollArea::vertical().id_salt("onb").show(ui, |ui| egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)).show(ui, |ui| {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                brand_mark(ui, r);
                ui.add_space(12.0);
                ui.label(RichText::new("DATA HUB · TOP 5 LEAGUES + BVB").font(semi(11.0)).color(TEXT_SECONDARY));
                // the headline gives back size as the text-size setting grows, so its longest word never breaks mid-word
                let k = (1.2 / (text_scale_pct() as f32 / 100.0)).min(1.0);
                ui.label(RichText::new("Every match, read like a broadcast").font(head(46.0 * k)).color(TEXT_PRIMARY));
                ui.add_space(4.0);
                ui.label(RichText::new("31 analysis boards and a written report from one WhoScored match").font(body(15.0)).color(TEXT_SECONDARY));
            });
            ui.add_space(20.0);
            egui::Frame::new().fill(BG_BASE).corner_radius(PANEL_RADIUS).inner_margin(12).stroke(Stroke::new(1.0, BORDER_SUBTLE)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                let h = w * 1130.0 / 1600.0;
                match preview {
                    Some(i) => {
                        self.draw_board(ui, i, "01_xg_flow", w, false, true);
                    }
                    None => {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                        ui.painter().rect_filled(r, CARD_RADIUS as f32, BG_SURFACE);
                        let st = self.build.lock().unwrap().clone();
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("Preparing a sample board… {}", st.step), body(13.0), TEXT_SECONDARY);
                    }
                }
                let cap = preview.map(|i| { let s = &self.lib.entries[i].s; format!("Sample board: xG flow · {} {}–{} {} · {}", s.home, s.score[0], s.score[1], s.away, s.competition) }).unwrap_or_else(|| "Sample board: xG flow".into());
                ui.label(RichText::new(cap).font(body(12.0)).color(TEXT_SECONDARY));
            });
            ui.add_space(16.0);
            section_title(ui, "How the win model works", true);
            ui.label(RichText::new("Every shot is replayed at its expected-goals value thousands of times to price the result, and the live win curve is a transparent heuristic built only from the score, the time left and each side's xG so far. It is not a forecast of any other kind, and every board lists the models, sources and fallbacks behind it.").font(body(15.0)).color(TEXT_SECONDARY));
            ui.add_space(24.0);
            ui.vertical_centered_justified(|ui| {
                if cta(ui, "Get started", true) {
                    self.prefs.onboarded = true;
                    self.save_prefs();
                    self.open_on_done = true;
                    self.go_home();
                }
            });
            ui.add_space(24.0);
        }));
    }

    /// Title, the match input, saved pages, build progress and a failed build: the left half of a wide Home.
    pub(super) fn home_build_panel(&mut self, ui: &mut Ui) {
                let running = self.build.lock().unwrap().running;
                if !cfg!(target_os = "android") {
                    // a computer has Ctrl/Cmd+V: one field over the full width, no Paste button
                    Self::search_box(ui, &mut self.input, "Match ID or WhoScored link", lt());
                } else {
                ui.horizontal_wrapped(|ui| {
                    let pill_w = 92.0 * text_scale_pct() as f32 / 100.0;
                    // narrow screens: the field takes the full row and the Paste pill wraps beneath it
                    let fw = if ui.available_width() < 340.0 { ui.available_width() } else { ui.available_width() - pill_w - 16.0 };
                    ui.add(egui::TextEdit::singleline(&mut self.input).hint_text("e.g. 1650630 or https://www.whoscored.com/Matches/…").desired_width(fw.max(80.0)).align(egui::Align2::LEFT_CENTER).min_size(Vec2::new(0.0, 48.0)).font(body(15.0)));
                    if let Some(t) = self.paste_pill(ui) {
                        self.input = t.trim().to_string();
                    }
                });
                }
                ui.horizontal_wrapped(|ui| {
                    let ok = !self.input.trim().is_empty() && !running;
                    if cta(ui, "Build match", ok) {
                        let s = self.input.trim().to_string();
                        let is_file = std::path::Path::new(&s).exists();
                        if !is_file && !self.prefs.online() {
                            self.toast(ui.ctx(), "Online fetching is off. Set a scrape relay or the personal-use flag in Settings, or import a saved page.");
                        } else {
                            self.open_on_done = true;
                            library::spawn_build(self.root.clone(), Source::WhoScored(s), self.prefs.online(), self.relay(), self.browser(), self.build.clone(), ui.ctx().clone());
                        }
                    }
                    // the sample is for someone who has nothing to look at yet
                    if !(crate::phone() && (self.phone_matches() > 0 || !self.lib.entries.is_empty())) && ghost(ui, "Sample match", lt()) && !running {
                        self.open_on_done = true;
                        library::spawn_build(self.root.clone(), Source::Sample, false, None, None, self.build.clone(), ui.ctx().clone());
                    }
                });
                // saved pages dropped into the import folder
                let imports = self.import_files();
                if !imports.is_empty() {
                    section_title(ui, "Saved pages to import", lt());
                    for f in imports.iter().take(6) {
                        let name = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                        if ui.add(egui::Button::new(RichText::new(format!("⤓  {name}")).font(body(13.0))).min_size(Vec2::new(ui.available_width(), 48.0))).clicked() && !running {
                            self.open_on_done = true;
                            library::spawn_build(self.root.clone(), Source::WhoScored(f.display().to_string()), self.prefs.online(), self.relay(), self.browser(), self.build.clone(), ui.ctx().clone());
                        }
                    }
                } else if !crate::phone() {
                    ui.label(RichText::new("Saved pages in the import folder appear here").font(body(12.0)).color(sub())).on_hover_text(self.import_dir().display().to_string());
                }
                ui.add_space(8.0);
                // a failed build has its own card below: its steps say nothing more
                if self.build.lock().unwrap().running || self.failed.is_none() {
                    self.build_status(ui, lt());
                }
                if let Some((inp, msg)) = self.failed.clone() {
                    let lower = msg.to_lowercase();
                    let blocked = ["blocked", "403", "cloudflare", "bot wall", "429", "too many requests"].iter().any(|k| lower.contains(k));
                    let offline = !blocked && ["could not reach", "dns", "timed out", "network"].iter().any(|k| lower.contains(k));
                    card(lt()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(if blocked { "The site blocked the request" } else if offline { "Could not reach the site" } else { "Build failed" }).font(bold(13.0)).color(if lt() { RATING_LOW } else { RATING_LOW }));
                        ui.label(RichText::new(msg.chars().take(220).collect::<String>()).font(body(12.0)).color(sub()));
                        ui.horizontal(|ui| {
                            if ghost(ui, "Retry", lt()) && !running && !inp.trim().is_empty() {
                                self.failed = None;
                                self.open_on_done = true;
                                library::spawn_build(self.root.clone(), Source::WhoScored(inp.trim().to_string()), self.prefs.online(), self.relay(), self.browser(), self.build.clone(), ui.ctx().clone());
                            }
                            if ghost(ui, "Dismiss", lt()) {
                                self.failed = None;
                            }
                        });
                    });
                }
    }

    // ------------------------------------------------------------------ 2 home
    /// The name of the app with search and settings at the right, for a phone.
    fn home_title(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            // mark, name and buttons share one middle line
            ui.set_min_height(56.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            brand_mark(ui, r);
            let w = ui.available_width() - 2.0 * 56.0;
            ui.allocate_ui_with_layout(Vec2::new(w, 56.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(w);
                // larger text and a narrow phone give size back, so the name is never cut
                let size = 42.0 * (100.0 / text_scale_pct() as f32).min(1.0);
                let whole = ui.painter().layout_no_wrap("Data-Hub".into(), head(size), TEXT_PRIMARY).size().x;
                headline(ui, "Data-Hub", size * (w / whole * 0.98).min(1.0));
            });
            ui.spacing_mut().item_spacing.x = 8.0;
            if icon_button(ui, crate::icon::MAGNIFYING_GLASS, "Search") {
                self.open_search();
            }
            if icon_button(ui, crate::icon::GEAR_SIX, "Settings") {
                self.push(Screen::Settings);
            }
        });
        ui.add_space(4.0);
    }

    pub fn home(&mut self, ui: &mut Ui) {
        if self.class != crate::layout::Class::Compact {
            return self.home_wide(ui);
        }
        ScrollArea::vertical().id_salt("home").show(ui, |ui| {
            ui.set_max_width(ui.available_width()); // wrap to the viewport, never widen it
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
                self.home_title(ui);
                self.weekly_card(ui);
                // matches first: the leagues on this device, and what was opened before
                section_title(ui, "Matches", lt());
                let mut open = None;
                self.league_controls(ui, "home", false);
                ui.add_space(8.0);
                if self.data.league != 0 {
                    self.remote_list(ui, Some(3));
                } else if self.lib.entries.is_empty() {
                    ui.label(RichText::new("Matches you open are kept here").font(body(13.0)).color(sub()));
                } else {
                    for i in 0..self.lib.entries.len().min(3) {
                        let w = ui.available_width() - 42.0;
                        if if i == 0 { self.match_card_featured(ui, i, w) } else { self.match_card(ui, i, w) } {
                            open = Some(i);
                        }
                        ui.add_space(8.0);
                    }
                }
                if let Some(i) = open {
                    self.open_saved(&ui.ctx().clone(), i);
                }
                if (self.data.catalog.is_some() || !self.lib.entries.is_empty()) && ghost(ui, "All matches", lt()) {
                    self.tab(Screen::Matches);
                }
                self.upcoming_strip(ui, None);
                section_title(ui, "Open a match by link", lt());
                self.home_build_panel(ui);
                section_title(ui, "Quick actions", lt());
                // what the bar at the bottom does not hold
                let ncol = 2;
                let items = [(crate::icon::BINOCULARS, "Scout"), (crate::icon::MAGNIFYING_GLASS, "Search"), (crate::icon::SQUARES_FOUR, "Boards"), (crate::icon::GEAR_SIX, "Settings")];
                for chunk in items.chunks(ncol) {
                ui.columns(ncol, |cols| {
                    for (k, (icon, label)) in chunk.iter().enumerate() {
                        let r = card(lt()).show(&mut cols[k], |ui| {
                            ui.vertical_centered(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                crate::icon::paint(ui.painter(), ir.center(), icon, 26.0, false, accent());
                                ui.label(RichText::new(*label).font(semi(12.0)).color(fg()));
                            });
                        });
                        if r.response.interact(Sense::click()).clicked() {
                            match *label {
                                "Search" => self.open_search(),
                                "Boards" => {
                                    if self.lib.entries.is_empty() {
                                        self.toast(cols[k].ctx(), "Build a match first");
                                    } else {
                                        self.open_saved(&cols[k].ctx().clone(), 0)
                                    }
                                }
                                "Scout" => self.push(Screen::Scout),
                                _ => self.push(Screen::Settings),
                            }
                        }
                    }
                });
                }
                ui.add_space(20.0);
            });
        });
    }

    pub fn import_dir(&self) -> std::path::PathBuf {
        #[cfg(target_os = "android")]
        if let Some(p) = self.android.as_ref().and_then(|a| a.external_data_path()) {
            return p.join("import");
        }
        self.root.join("import")
    }

    /// The saved pages in the import folder, listed again every two seconds.
    fn import_files(&mut self) -> std::sync::Arc<Vec<std::path::PathBuf>> {
        if self.now - self.imports.0 > 2.0 {
            self.imports = (self.now, std::sync::Arc::new(self.list_imports()));
        }
        self.imports.1.clone()
    }

    fn list_imports(&self) -> Vec<std::path::PathBuf> {
        let d = self.import_dir();
        let _ = std::fs::create_dir_all(&d);
        let mut v: Vec<std::path::PathBuf> = std::fs::read_dir(&d)
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "html" || x == "htm" || x == "json" || x == "gz").unwrap_or(false)).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    // ------------------------------------------------------------------ match list
    pub fn matches(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Explore", "Matches") {
                self.back();
            }
            let mut open = None;
            let mut del = None;
            self.league_controls(ui, "matches", true);
            ui.add_space(8.0);
            if self.data.league != 0 {
                // league matches from the catalog: downloaded on demand, built on the device
                if self.class != crate::layout::Class::Compact {
                    if self.build.lock().unwrap().running {
                        self.build_status(ui, lt());
                        ui.add_space(8.0);
                    }
                    return self.match_days(ui);
                }
                ScrollArea::vertical().id_salt("remote_matches").show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    if self.build.lock().unwrap().running {
                        self.build_status(ui, lt());
                        ui.add_space(8.0);
                    }
                    self.remote_list(ui, None);
                    ui.add_space(24.0);
                });
                return;
            }
            if self.lib.entries.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No matches yet").font(head(26.0)).color(fg()));
                    ui.label(RichText::new("Build a match from Home or open the sample to see its boards here").font(body(13.0)).color(sub()));
                    ui.add_space(12.0);
                    if cta(ui, "Go to Home", true) {
                        self.go_home();
                    }
                });
                return;
            }
            ScrollArea::vertical().id_salt("matches").auto_shrink([false, true]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - if self.class == crate::layout::Class::Compact { 0.0 } else { 10.0 }); // clear of the scrollbar; wrap to the viewport, never widen it
                let n = self.lib.entries.len();
                let wide = self.class != crate::layout::Class::Compact;
                // a computer window opens with the newest match told in one card, the rest are tickets under it
                let lead = wide && ui.available_width() > 860.0;
                if lead {
                    if self.saved_lead(ui, 0, &mut del) {
                        open = Some(0);
                    }
                    ui.add_space(20.0);
                    if n > 1 {
                        section_title(ui, "Saved before", lt());
                        ui.add_space(8.0);
                    }
                }
                let cols = if wide { crate::layout::columns(ui.available_width(), 300.0, 16.0) } else { 1 };
                let col_w = crate::layout::column_w(ui.available_width(), cols, 16.0);
                let idx: Vec<usize> = (lead as usize..n).collect();
                for row in idx.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        for &i in row {
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                pane_spacing(ui);
                                let a = self.stagger(i);
                                ui.set_opacity(a);
                                let w = col_w - 42.0;
                                if self.match_card(ui, i, w) {
                                    open = Some(i);
                                }
                                ui.horizontal(|ui| {
                                    let s = &self.lib.entries[i].s;
                                    ui.label(RichText::new(if s.competition.is_empty() { format!("{} boards", s.boards.len()) } else { format!("{} · {} boards", s.competition, s.boards.len()) }).font(body(12.0)).color(sub()));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.saved_delete(ui, i, &mut del));
                                });
                            });
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(20.0);
            });
            if let Some(i) = open {
                self.open_saved(&ui.ctx().clone(), i);
            }
            if let Some(i) = del {
                self.relist(|lib| lib.delete(i));
                self.raster.clear();
                self.report_cache = None;
                self.manifest_cache = None;
            }
        });
    }

    /// Taking a saved match away: a bin, and a second tap that confirms; Cancel backs out.
    fn saved_delete(&mut self, ui: &mut Ui, i: usize, del: &mut Option<usize>) {
        if self.confirm_delete == Some(i) {
            if ui.add(egui::Button::new(RichText::new("Delete for good").font(semi(13.0)).color(ON_ACCENT)).fill(RATING_LOW).corner_radius(CONTROL_RADIUS).min_size(Vec2::new(0.0, 40.0))).clicked() {
                *del = Some(i);
                self.confirm_delete = None;
            }
            if ghost(ui, "Cancel", lt()) {
                self.confirm_delete = None;
            }
            return;
        }
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Delete this match");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Delete this match"));
        let t = hover(ui, &resp);
        ui.painter().circle_filled(r.center(), 18.0, alpha(BG_CONTROL, (t * 255.0) as u8));
        crate::icon::paint(ui.painter(), r.center(), crate::icon::TRASH, 18.0, false, mix(RATING_LOW, TEXT_MUTED, (t * 100.0) as u32));
        if resp.clicked() {
            self.confirm_delete = Some(i);
        }
    }

    /// The newest saved match across the page: its lime ticket, what it was about, who did most, and the ways in.
    /// True when it was opened.
    fn saved_lead(&mut self, ui: &mut Ui, i: usize, del: &mut Option<usize>) -> bool {
        let e = self.lib.entries[i].clone();
        let mut open = false;
        let mut go: Option<Screen> = None;
        egui::Frame::new().fill(BG_SURFACE).stroke(Stroke::new(1.0, BORDER_SUBTLE)).corner_radius(PANEL_RADIUS).inner_margin(20).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 32.0;
                let tw = (ui.available_width() * 0.36).clamp(330.0, 440.0);
                ui.vertical(|ui| {
                    ui.set_width(tw);
                    ui.add_space(6.0);
                    open |= self.match_card_featured(ui, i, tw - 42.0);
                });
                ui.vertical(|ui| {
                    pane_spacing(ui);
                    let w = ui.available_width();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if e.s.competition.is_empty() { "Newest saved match" } else { &e.s.competition }).font(body(14.0)).color(TEXT_SECONDARY));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.saved_delete(ui, i, del));
                    });
                    ui.add_space(-6.0);
                    ui.add(egui::Label::new(RichText::new(if e.s.headline.is_empty() { format!("{} v {}", e.s.home, e.s.away) } else { e.s.headline.clone() }).font(head(25.0)).color(TEXT_PRIMARY)).wrap());
                    ui.add_space(10.0);
                    // the players whose touches added most
                    let mut best: Vec<&library::PlayerMeta> = e.s.players.iter().collect();
                    best.sort_by(|a, b| b.vaep.total_cmp(&a.vaep));
                    let k = if w > 700.0 { 4 } else { 3 };
                    let cw = (w - 10.0 * (k - 1) as f32) / k as f32;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for p in best.into_iter().take(k) {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, 64.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &p.name));
                            let t = hover(ui, &resp);
                            ui.painter().rect_filled(r, 16.0, mix(BG_HOVER, BG_CONTROL, (t * 100.0) as u32));
                            let face = self.face_tex(p.id, &p.name);
                            avatar_disc(ui.painter(), egui::pos2(r.left() + 34.0, r.center().y), 24.0, &p.name, face.as_ref(), Stroke::new(1.5, hex(&e.s.colours[p.side])), TEXT_SECONDARY);
                            let nw = cw - 74.0;
                            let short = if ui.painter().layout_no_wrap(p.name.clone(), semi(13.5), TEXT_PRIMARY).size().x > nw { &p.short } else { &p.name };
                            let (a, b) = (one_line(ui, short, semi(13.5), TEXT_PRIMARY, nw), one_line(ui, &format!("VAEP {:.2}", p.vaep), body(12.0), TEXT_SECONDARY, nw));
                            let y = r.center().y - (a.size().y + b.size().y) / 2.0;
                            let h = a.size().y;
                            ui.painter().galley(egui::pos2(r.left() + 66.0, y), a, TEXT_PRIMARY);
                            ui.painter().galley(egui::pos2(r.left() + 66.0, y + h), b, TEXT_SECONDARY);
                            if resp.clicked() {
                                go = Some(Screen::Player { m: i, id: p.id });
                            }
                        }
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if cta(ui, "Open match", true) {
                            open = true;
                        }
                        if ghost(ui, "Match report", lt()) {
                            go = Some(Screen::Report(i));
                        }
                        if ghost(ui, "Players", lt()) {
                            go = Some(Screen::Players(i));
                        }
                        ui.label(RichText::new(format!("{} boards", e.s.boards.len())).font(body(12.0)).color(TEXT_MUTED));
                    });
                });
            });
        });
        if let Some(s) = go {
            self.push(s);
        }
        open
    }

    // ------------------------------------------------------------------ 2b opening a catalog match
    /// A catalog match that is being built after the tap: its progress, or a readable failure with Retry.
    pub fn opening(&mut self, ui: &mut Ui, id: &str) {
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Read the", "Match report") {
                self.opening = None;
                self.build_error = None;
                self.back();
            }
            let (title, line) = match self.opening.as_ref() {
                Some(m) => (
                    format!("{} v {}", m.home, m.away),
                    format!("{} · {} {}–{} {}", short_date(&m.date), m.home_short, m.score[0], m.score[1], m.away_short),
                ),
                None => (id.to_string(), String::new()),
            };
            ScrollArea::vertical().id_salt("opening").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(18.0);
                ui.label(RichText::new(title).font(head(30.0)).color(TEXT_PRIMARY));
                if !line.is_empty() {
                    ui.label(RichText::new(line).font(body(13.0)).color(TEXT_SECONDARY));
                }
                ui.add_space(14.0);
                match self.build_error.clone() {
                    Some(e) => {
                        card(true).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("This report could not be built").font(head(22.0)).color(TEXT_PRIMARY));
                            ui.add_space(6.0);
                            ui.label(RichText::new(e.chars().take(600).collect::<String>()).font(body(13.0)).color(TEXT_SECONDARY));
                            ui.add_space(12.0);
                            if cta(ui, "Retry", true) {
                                if let Some(m) = self.opening.clone() {
                                    let store = self.data.store.dir.clone();
                                    let remote = self.data_remote();
                                    self.start_match_build(ui.ctx(), &m, store, remote);
                                }
                            }
                            ui.add_space(6.0);
                            if ghost(ui, "Back to matches", true) {
                                self.opening = None;
                                self.build_error = None;
                                self.back();
                            }
                        });
                    }
                    None => {
                        let running = self.build.lock().unwrap().running;
                        card(true).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(if running { "Building the report…" } else { "Waiting for the build…" }).font(head(22.0)).color(TEXT_PRIMARY));
                            ui.add_space(4.0);
                            ui.label(RichText::new("The match data is here: the boards are drawn on this device. The viewer opens as soon as the first boards are ready.").font(body(12.0)).color(TEXT_SECONDARY));
                            ui.add_space(10.0);
                            self.build_status(ui, true);
                        });
                    }
                }
                ui.add_space(18.0);
            });
        });
    }

    // ------------------------------------------------------------------ 5 report
    pub fn report(&mut self, ui: &mut Ui, m: usize) {
        // a full computer window reads in two columns across the page; a smaller one keeps a single text column
        if self.class == crate::layout::Class::Wide {
            return self.report_inner(ui, m);
        }
        self.in_column(ui, 780.0, |s, ui| s.report_inner(ui, m));
    }

    fn report_inner(&mut self, ui: &mut Ui, m: usize) {
        if self.report_cache.as_ref().map(|r| r.0) != Some(m) {
            let p = self.lib.entries[m].dir.join("report.json");
            match std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str(&s).ok()) {
                Some(r) => self.report_cache = Some((m, std::sync::Arc::new(r))),
                None => {
                    self.toast(ui.ctx(), "Report missing for this match");
                    self.back();
                    return;
                }
            }
        }
        let rep = self.report_cache.as_ref().unwrap().1.clone();
        let e = self.lib.entries[m].clone();
        // team colours never colour text: names in the report read in the text colour
        let (hc, ac) = (fg(), fg());
        let wide = self.class == crate::layout::Class::Wide;
        let mut open: Option<String> = None;
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 4)).show(ui, |ui| {
            if top_bar(ui, "Read the", "Match report") {
                self.back();
            }
            ScrollArea::vertical().id_salt("report").show(ui, |ui| {
                ui.set_max_width(ui.available_width()); // wrap to the viewport, never widen it
                ui.label(RichText::new(&rep.headline).font(head(34.0)).color(fg()));
                rich_paragraph(ui, &rep.standfirst, &e.s.home, &e.s.away, hc, ac, 16.0);
                ui.add_space(8.0);
                self.momentum_strip(ui, m, if wide { 120.0 } else { 84.0 });
                ui.add_space(8.0);
                if wide {
                    // the sections run down the left column, then the right; the guide closes the page the same way
                    let (guide, main): (Vec<&Section>, Vec<&Section>) = rep.sections.iter().partition(|s| s.title == GUIDE);
                    let cut = balance(&main.iter().map(|s| 160 + s.paragraphs.iter().map(|p| p.len() + 30).sum::<usize>()).collect::<Vec<_>>());
                    two_columns(ui, |ui, side| {
                        for sec in if side == 0 { &main[..cut] } else { &main[cut..] } {
                            section_head(ui, &sec.title);
                            section_text(ui, &sec.paragraphs, &e.s, 15.0);
                            section_boards(ui, sec, &e.s, &mut open);
                        }
                    });
                    for sec in guide {
                        section_head(ui, &sec.title);
                        let cut = balance(&sec.paragraphs.iter().map(|p| p.len() + 30).collect::<Vec<_>>());
                        two_columns(ui, |ui, side| section_text(ui, if side == 0 { &sec.paragraphs[..cut] } else { &sec.paragraphs[cut..] }, &e.s, 13.0));
                        section_boards(ui, sec, &e.s, &mut open);
                    }
                } else {
                    for sec in &rep.sections {
                        section_head(ui, &sec.title);
                        section_text(ui, &sec.paragraphs, &e.s, if sec.title == GUIDE { 13.0 } else { 15.0 });
                        section_boards(ui, sec, &e.s, &mut open);
                    }
                }
                ui.add_space(32.0);
            });
        });
        if let Some(b) = open {
            self.push(Screen::Viewer { m, board: b });
        }
    }

    // ------------------------------------------------------------------ 6 players
    pub fn players(&mut self, ui: &mut Ui, m: usize) {
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Explore", "Players") {
                self.back();
            }
            // two tabs must both stay visible: the long labels give way to short ones at large text or on narrow screens
            let short = ui.available_width() < 360.0 || text_scale_pct() > 125;
            if let Some(i) = tab_row(ui, if short { &["Squad", "Scout"] } else { &["Match squad", "League scout"] }, self.data.scout_on as usize) {
                self.data.scout_on = i == 1;
            }
            if self.data.scout_on {
                ScrollArea::vertical().id_salt("players_scout").show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    self.scout_view(ui);
                    ui.add_space(24.0);
                });
                return;
            }
            ScrollArea::vertical().id_salt("players").auto_shrink([false, true]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - if self.class == crate::layout::Class::Compact { 0.0 } else { 10.0 }); // clear of the scrollbar; wrap to the viewport, never widen it
                if self.class == crate::layout::Class::Compact {
                    for side in 0..2 {
                        self.players_side(ui, m, side);
                    }
                } else {
                    // a computer window: the two squads side by side
                    let w = (ui.available_width() - 32.0) / 2.0;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 32.0;
                        for side in 0..2 {
                            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
                                ui.set_width(w);
                                pane_spacing(ui);
                                self.players_side(ui, m, side);
                            });
                        }
                    });
                }
                ui.add_space(20.0);
            });
        });
    }

    /// One squad of a match: team name, then a card per player (most minutes first).
    fn players_side(&mut self, ui: &mut Ui, m: usize, side: usize) {
        let e = self.lib.entries[m].clone();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        dot8(ui, hex(&e.s.colours[side]));
                        ui.label(RichText::new(if side == 0 { e.s.home.clone() } else { e.s.away.clone() }).font(head(22.0)).color(TEXT_PRIMARY));
                    });
                    let mut ps: Vec<&library::PlayerMeta> = e.s.players.iter().filter(|p| p.side == side).collect();
                    ps.sort_by(|a, b| b.minutes.partial_cmp(&a.minutes).unwrap());
                    for (k, p) in ps.into_iter().enumerate() {
                        let a = self.stagger(k);
                        let face = self.face_tex(p.id, &p.name);
                        ui.set_opacity(1.0);
                        let r = glass().show(ui, |ui| {
                            ui.set_opacity(a);
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                // the number stands beside the portrait, never on the face
                                let (nr, _) = ui.allocate_exact_size(Vec2::new(22.0, 52.0), Sense::hover());
                                let (rr, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                                let q = ui.painter();
                                q.text(nr.center(), egui::Align2::CENTER_CENTER, p.shirt.to_string(), fig(14.0), TEXT_MUTED);
                                avatar_disc(q, rr.center(), 26.0, &p.name, face.as_ref(), Stroke::new(1.0, BORDER_SUBTLE), TEXT_SECONDARY);
                                // text column takes what is left after the value; on narrow screens the value moves under the text
                                let v = p.vaep;
                                let value = RichText::new(format!("{} {:+.2}", if v >= 0.0 { crate::icon::CARET_UP } else { crate::icon::CARET_DOWN }, v)).font(fig(19.0)).color(if v >= 0.0 { accent() } else { RATING_LOW });
                                let reserve = 96.0 * text_scale_pct() as f32 / 100.0;
                                let narrow = ui.available_width() - reserve < 170.0;
                                let col_w = if narrow { ui.available_width() } else { ui.available_width() - reserve };
                                ui.allocate_ui_with_layout(Vec2::new(col_w, 40.0), Layout::top_down(Align::Min), |ui| {
                                    ui.set_max_width(col_w);
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(&p.name).font(semi(15.0)).color(TEXT_PRIMARY));
                                    ui.label(RichText::new(format!("{} · {:.0} min · {} touches · {} {}", p.role, p.minutes, p.touches, p.shots, if p.shots == 1 { "shot" } else { "shots" })).font(body(12.0)).color(TEXT_SECONDARY));
                                    if narrow {
                                        ui.label(value.clone());
                                    }
                                });
                                if !narrow {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(value);
                                    });
                                }
                            });
                        });
                        let resp = r.response.interact(Sense::click());
                        press_overlay(ui, &resp, 16.0, true);
                        if resp.clicked() {
                            self.push(Screen::Player { m, id: p.id });
                        }
                    }
    }

    pub fn player(&mut self, ui: &mut Ui, m: usize, id: u64) {
        self.in_column(ui, 1280.0, |s, ui| s.player_inner(ui, m, id));
    }

    fn player_inner(&mut self, ui: &mut Ui, m: usize, id: u64) {
        let e = self.lib.entries[m].clone();
        let Some(p) = e.s.players.iter().find(|p| p.id == id).cloned() else {
            self.back();
            return;
        };
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Player", &p.short) {
                self.back();
            }
            ScrollArea::vertical().id_salt("player").show(ui, |ui| {
                ui.set_max_width(ui.available_width()); // wrap to the viewport, never widen it
                // name, scoreboard, key figures and sections all live in the card itself: shown once
                if p.role == "Goalkeeper" {
                    if ghost(ui, "Open goalkeeper goal frames", true) {
                        self.push(Screen::Viewer { m, board: "22_goalkeeper_frames".into() });
                    }
                }
                if ghost(ui, "Compare player", true) {
                    self.open_player_compare(m, &p);
                }
                let w = ui.available_width();
                let path = self.scene_path(m, &p.board);
                let open = match self.scenes.get(&path) {
                    Some(sc) if w >= 820.0 => {
                        let crests = self.crest_ids(ui.ctx(), m);
                        crate::screens::card_columns(ui, &sc, crests)
                    }
                    _ => self.draw_board(ui, m, &p.board, w, false, true).clicked(),
                };
                if open {
                    self.push(Screen::Viewer { m, board: p.board.clone() });
                }
                ui.label(RichText::new("Click the card to open it full screen and inspect each wedge").font(body(12.0)).color(TEXT_SECONDARY));
                ui.add_space(20.0);
            });
        });
    }

    // ------------------------------------------------------------------ 7 compare
    pub fn compare_screen(&mut self, ui: &mut Ui) {
        let teams: Vec<(usize, usize, String)> = self.lib.entries.iter().enumerate().flat_map(|(i, e)| (0..2).map(move |s| (i, s, format!("{} ({} {}–{} {}, {})", if s == 0 { &e.s.home } else { &e.s.away }, e.s.home_short, e.s.score[0], e.s.score[1], e.s.away_short, short_date(&e.s.date))))).collect();
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Side by side", "Compare") {
                self.back();
            }
            if teams.len() < 2 && !self.compare.season_mode {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Nothing to compare yet").font(head(26.0)).color(TEXT_PRIMARY));
                    ui.label(RichText::new("Compare needs one built match: it lines up its two teams side by side").font(body(13.0)).color(TEXT_SECONDARY));
                    ui.add_space(12.0);
                    if cta(ui, "Go to Home", true) {
                        self.go_home();
                    }
                    if ghost(ui, "Compare seasons instead", true) {
                        self.compare.season_mode = true;
                    }
                });
                return;
            }
            if self.compare.left.is_none() && teams.len() >= 2 {
                self.compare.left = Some((teams[0].0, teams[0].1));
                self.compare.right = Some((teams[1].0, teams[1].1));
            }
            ScrollArea::vertical().id_salt("compare_screen").show(ui, |ui| {
                ui.set_max_width(ui.available_width()); // wrap to the viewport, never widen it
                // two columns need the room: a turned phone and a small window stack them
                let narrow = self.class == crate::layout::Class::Compact || ui.available_width() < 760.0;
                let active = if self.compare.players_mode { 2 } else if self.compare.season_mode { 1 } else { 0 };
                if let Some(i) = tab_row(ui, &["Match", "Season", "Players"], active) {
                    self.compare.players_mode = i == 2;
                    self.compare.season_mode = i == 1;
                }
                if self.compare.season_mode && !self.compare.players_mode {
                    self.compare_season(ui);
                    return;
                }
                if teams.len() < 2 && !self.compare.players_mode {
                    ui.add_space(24.0);
                    ui.label(RichText::new("Match mode needs one built match: it lines up its two teams side by side").font(body(13.0)).color(TEXT_SECONDARY));
                    return;
                }
                if self.compare.players_mode {
                    if narrow {
                        if let Some(pair) = self.compare_players(ui) {
                            self.compare_bars(ui, &pair);
                        }
                    } else {
                        // a computer window: pickers, header and radar on the left, the bars on the right
                        let gap = 32.0;
                        let w = (ui.available_width() - gap) / 2.0;
                        let mut pair = None;
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
                                ui.set_width(w);
                                pane_spacing(ui);
                                pair = self.compare_players(ui);
                            });
                            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
                                ui.set_width(w);
                                pane_spacing(ui);
                                if let Some(p) = &pair {
                                    self.compare_bars(ui, p);
                                }
                            });
                        });
                    }
                    return;
                }
                if !narrow {
                    // a computer window: the pickers on the left, the comparison on the right, no swipe
                    self.compare.ran = true;
                    let (left_w, gap) = (320.0, 28.0);
                    let right_w = ui.available_width() - left_w - gap;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(left_w);
                            pane_spacing(ui);
                            self.compare_team_pickers(ui, &teams);
                        });
                        ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(right_w);
                            pane_spacing(ui);
                            self.compare_team_results(ui);
                        });
                    });
                    ui.add_space(20.0);
                    return;
                }
                self.compare_team_pickers(ui, &teams);
                self.compare.ran = true;
                self.compare_team_results(ui);
                ui.add_space(20.0);
            });
        });
    }

    /// Teams compare: the two team pickers and the metric group chips.
    /// Names of the two sides of a comparison: text-primary, an 8px series dot (A left, B right) as the only
    /// colour beside the name, and the club crest when the sides are clubs. Team colours never colour text.
    pub(crate) fn versus_header(&mut self, ui: &mut Ui, left: &str, right: &str, size: f32, marks: Marks) {
        if self.class == crate::layout::Class::Compact {
            return self.versus_header_phone(ui, [left, right], marks);
        }
        let w = ui.available_width() - 28.0;
        let cs = match marks {
            Marks::Clubs(..) => size * 1.3,
            Marks::Players(..) => size * 2.8,
        };
        let extra = cs + 6.0;
        let width = |ui: &Ui, t: &str, k: f32| ui.painter().layout_no_wrap(t.to_string(), head(size * k), TEXT_PRIMARY).size().x;
        let total = width(ui, left, 1.0) + width(ui, right, 1.0) + 16.0 + 40.0 + 2.0 * extra;
        let k = if total > w { (w / total).clamp(0.55, 1.0) } else { 1.0 };
        let h = ui.painter().layout_no_wrap("Ag".to_string(), head(size * k), TEXT_PRIMARY).size().y.max(cs);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h + 4.0), Sense::hover());
        let cy = rect.top() + h / 2.0;
        let p = ui.painter().clone();
        p.circle_filled(egui::pos2(rect.left() + 4.0, cy), 4.0, series_a());
        p.circle_filled(egui::pos2(rect.right() - 4.0, cy), 4.0, series_b());
        let ty = cy - p.layout_no_wrap("Ag".to_string(), head(size * k), TEXT_PRIMARY).size().y / 2.0;
        p.text(egui::pos2(rect.left() + 16.0 + extra, ty), egui::Align2::LEFT_TOP, left, head(size * k), TEXT_PRIMARY);
        p.text(egui::pos2(rect.right() - 16.0 - extra, ty), egui::Align2::RIGHT_TOP, right, head(size * k), TEXT_PRIMARY);
        let at = [rect.left() + 14.0 + cs / 2.0, rect.right() - 14.0 - cs / 2.0].map(|x| egui::pos2(x, cy));
        match marks {
            Marks::Clubs(l, r) => {
                for (c, club) in at.into_iter().zip([l, r]) {
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(c, Vec2::splat(cs))));
                    self.club_crest(&mut c, club, cs);
                }
            }
            Marks::Players(l, r) => {
                for (c, (id, name)) in at.into_iter().zip([l, r]) {
                    self.avatar(ui, c, cs, id, name);
                }
            }
        }
    }

    /// The two sides on a phone: each half has its mark over its name, so long names keep their size.
    fn versus_header_phone(&mut self, ui: &mut Ui, names: [&str; 2], marks: Marks) {
        let k = text_scale_pct() as f32 / 100.0;
        let (w, cs) = (ui.available_width(), 52.0);
        let half = (w - 24.0) / 2.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, cs + 12.0 + 30.0 * k), Sense::hover());
        let p = ui.painter().clone();
        p.text(egui::pos2(rect.center().x, rect.top() + cs / 2.0), egui::Align2::CENTER_CENTER, "v", body(15.0), TEXT_MUTED);
        for side in 0..2 {
            let cx = if side == 0 { rect.left() + half / 2.0 } else { rect.right() - half / 2.0 };
            let c = egui::pos2(cx, rect.top() + cs / 2.0);
            match &marks {
                Marks::Clubs(l, r) => {
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(c, Vec2::splat(cs))));
                    self.club_crest(&mut c, if side == 0 { l } else { r }, cs);
                }
                Marks::Players(l, r) => {
                    let (id, name) = if side == 0 { *l } else { *r };
                    self.avatar(ui, c, cs, id, name);
                }
            }
            let g = one_line(ui, names[side], head(20.0), TEXT_PRIMARY, half - 16.0);
            let x = cx - (g.size().x + 16.0) / 2.0;
            let y = rect.top() + cs + 8.0;
            p.circle_filled(egui::pos2(x + 4.0, y + g.size().y / 2.0), 4.0, if side == 0 { series_a() } else { series_b() });
            p.galley(egui::pos2(x + 16.0, y), g, TEXT_PRIMARY);
        }
    }

    fn compare_team_pickers(&mut self, ui: &mut Ui, teams: &[(usize, usize, String)]) {
                set_pair(self.one_match_pair());
                for (k, label) in [(0, "Left team"), (1, "Right team")] {
                    let cur = if k == 0 { self.compare.left } else { self.compare.right };
                    let cur_label = teams.iter().find(|t| Some((t.0, t.1)) == cur).map(|t| t.2.clone()).unwrap_or_default();
                    ui.label(RichText::new(label).font(bold(12.0)).color(TEXT_SECONDARY));
                    ui.horizontal(|ui| {
                    series_dot(ui, if k == 0 { series_a() } else { series_b() });
                    egui::ComboBox::from_id_salt(("cmp", k)).truncate().selected_text(RichText::new(&cur_label).color(TEXT_PRIMARY)).width(ui.available_width()).show_ui(ui, |ui| {
                        for t in teams {
                            let sel = Some((t.0, t.1)) == cur;
                            if ui.selectable_label(sel, &t.2).clicked() {
                                if k == 0 {
                                    self.compare.left = Some((t.0, t.1));
                                } else {
                                    self.compare.right = Some((t.0, t.1));
                                }
                                self.compare.ran = false;
                                self.compare.swipe = 0.0;
                            }
                        }
                    });
                    });
                }
                if self.class == crate::layout::Class::Compact {
                    let on = self.compare.groups;
                    if let Some(i) = chip_row(ui, "compare_groups", &["Attack", "Passing", "Pressing", "Defence"], &|i| on[i]) {
                        self.compare.groups[i] = !on[i];
                    }
                } else {
                for pair in [[(0, "Attack"), (1, "Passing")], [(2, "Pressing"), (3, "Defence")]] {
                    ui.horizontal(|ui| {
                        for (i, g) in pair {
                            if chip(ui, g, self.compare.groups[i], true) {
                                self.compare.groups[i] = !self.compare.groups[i];
                            }
                        }
                    });
                }
                }
                set_pair(None);
    }

    /// The colours of the match page when both picks are the two sides of one match.
    fn one_match_pair(&self) -> Option<[Color32; 2]> {
        let (l, r) = (self.compare.left?, self.compare.right?);
        let s = &self.lib.entries.get(l.0)?.s;
        (l.0 == r.0 && l.1 != r.1).then(|| [hex(&s.colours[l.1]), hex(&s.colours[r.1])])
    }

    /// Teams compare: the head-to-head rows, bands and shot maps of the picked teams.
    fn compare_team_results(&mut self, ui: &mut Ui) {
                let (Some(l), Some(r)) = (self.compare.left, self.compare.right) else { return };
                let pair = self.one_match_pair();
                set_pair(pair);
                let (el, er) = (self.lib.entries[l.0].clone(), self.lib.entries[r.0].clone());
                let (tl, tr) = (&el.s.teams[l.1], &er.s.teams[r.1]);
                ui.add_space(8.0);
                let phone = self.class == crate::layout::Class::Compact;
                if !phone {
                    ui.set_max_width(ui.available_width() - 26.0);
                }
                self.versus_header(ui, &tl.name, &tr.name, 22.0, Marks::Clubs(&el.s.teams[l.1].name, &er.s.teams[r.1].name));
                ui.horizontal(|ui| {
                    result_badge(ui, tl.goals as u32, tr.goals as u32);
                    ui.add_space((ui.available_width() - 28.0 - if phone { 8.0 } else { 26.0 }).max(0.0));
                    result_badge(ui, tr.goals as u32, tl.goals as u32);
                });
                let pv = self.ppda_variant();
                let ratio = |x: (usize, usize)| format!("{}/{}", x.0, x.1);
                let mut rows: Vec<(&str, String, String, f64, f64, Option<&str>)> = vec![];
                if self.compare.groups[0] {
                    rows.push(("Goals", tl.goals.to_string(), tr.goals.to_string(), tl.goals as f64, tr.goals as f64, None));
                    // the headline xG, and beside it our own model's figure when they differ in origin
                    let src = if !tl.xg_from.is_empty() { tl.xg_from.as_str() } else { tr.xg_from.as_str() };
                    if src.is_empty() {
                        rows.push(("xG", format!("{:.2}", tl.xg), format!("{:.2}", tr.xg), tl.xg, tr.xg, None));
                    } else {
                        rows.push((if src.contains("Sofa") { "xG · SofaScore" } else { "xG · source" }, format!("{:.2}", tl.xg), format!("{:.2}", tr.xg), tl.xg, tr.xg, Some("the source's own xG, as published")));
                        rows.push(("xG · our model", format!("{:.2}", tl.xg_model), format!("{:.2}", tr.xg_model), tl.xg_model, tr.xg_model, Some("in-house logistic model trained on StatsBomb Open Data")));
                    }
                    rows.extend([
                        ("xGOT", format!("{:.2}", tl.xgot), format!("{:.2}", tr.xgot), tl.xgot, tr.xgot, None),
                        ("Shots", tl.shots.to_string(), tr.shots.to_string(), tl.shots as f64, tr.shots as f64, None),
                        ("Big chances", tl.big_chances.to_string(), tr.big_chances.to_string(), tl.big_chances as f64, tr.big_chances as f64, Some("big chance = Opta big chance or npxG ≥ 0.12")),
                        ("Box entries", tl.box_entries.to_string(), tr.box_entries.to_string(), tl.box_entries as f64, tr.box_entries as f64, Some("completed pass/carry into the box, corners excluded")),
                    ]);
                }
                if self.compare.groups[1] {
                    rows.extend([
                        ("Pass xT", format!("{:.2}", tl.pass_xt), format!("{:.2}", tr.pass_xt), tl.pass_xt, tr.pass_xt, None),
                        ("Progressive passes", tl.progressive.to_string(), tr.progressive.to_string(), tl.progressive as f64, tr.progressive as f64, None),
                        ("Line-breaking", ratio(tl.line_breaking), ratio(tr.line_breaking), tl.line_breaking.0 as f64, tr.line_breaking.0 as f64, Some("event-only approximation")),
                        ("Field tilt %", format!("{:.1}", tl.field_tilt * 100.0), format!("{:.1}", tr.field_tilt * 100.0), tl.field_tilt, tr.field_tilt, None),
                    ]);
                }
                if self.compare.groups[2] {
                    let f = |v: Option<f64>| v.map(|x| format!("{x:.2}")).unwrap_or("–".into());
                    rows.extend([
                        ("PPDA", f(tl.ppda_for(pv)), f(tr.ppda_for(pv)), 1.0 / tl.ppda_for(pv).unwrap_or(99.0), 1.0 / tr.ppda_for(pv).unwrap_or(99.0), None),
                        ("High regains", tl.high_regains.to_string(), tr.high_regains.to_string(), tl.high_regains as f64, tr.high_regains as f64, Some("open-play win in the attacking 40%")),
                        ("Counterpress", ratio(tl.counterpress), ratio(tr.counterpress), tl.counterpress.0 as f64, tr.counterpress.0 as f64, Some("regain within 5 s of losing the ball")),
                        ("Transitions", tl.transitions.to_string(), tr.transitions.to_string(), tl.transitions as f64, tr.transitions as f64, Some("open-play regain, ≥20 m / final third / shot within 12 s")),
                    ]);
                }
                if self.compare.groups[3] {
                    rows.extend([
                        ("Tackles", tl.tackles.to_string(), tr.tackles.to_string(), tl.tackles as f64, tr.tackles as f64, None),
                        ("Interceptions", tl.interceptions.to_string(), tr.interceptions.to_string(), tl.interceptions as f64, tr.interceptions as f64, None),
                        ("Blocks", tl.blocks.to_string(), tr.blocks.to_string(), tl.blocks as f64, tr.blocks as f64, None),
                        ("Clearances", tl.clearances.to_string(), tr.clearances.to_string(), tl.clearances as f64, tr.clearances as f64, None),
                        ("Recoveries", tl.recoveries.to_string(), tr.recoveries.to_string(), tl.recoveries as f64, tr.recoveries as f64, None),
                        ("Aerials won", ratio(tl.aerials), ratio(tr.aerials), tl.aerials.0 as f64, tr.aerials.0 as f64, None),
                    ]);
                }
                // a wide window sets the rows in two columns, so the whole comparison and the shot maps stand together
                let w = ui.available_width();
                let cols = if w >= 860.0 { 2 } else { 1 };
                let cw = crate::layout::column_w(w, cols, 40.0);
                for chunk in rows.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 40.0;
                        for (label, a, b, fa, fb, def) in chunk {
                            let tip = matchhub::definitions::tooltip(label, pv).or_else(|| def.map(|d| d.to_string()));
                            compare_row(ui, cw, label, [a, b], [*fa, *fb], tip);
                        }
                    });
                }
                if self.compare.groups[2] {
                    let band = |v: Option<f64>| match v {
                        Some(v) if v < 8.0 => "High press, PPDA under 8",
                        Some(v) if v <= 12.0 => "Medium press, PPDA 8 to 12",
                        Some(_) => "Low press, PPDA over 12",
                        None => "No data",
                    };
                    ui.columns(2, |c| {
                        c[0].label(RichText::new(band(tl.ppda_for(pv))).font(bold(12.0)).color(TEXT_SECONDARY));
                        c[1].with_layout(Layout::right_to_left(Align::Min), |ui| ui.label(RichText::new(band(tr.ppda_for(pv))).font(bold(12.0)).color(TEXT_SECONDARY)));
                    });
                }
                section_title(ui, if phone { "Shot maps" } else { "Shot maps side by side" }, true);
                // a phone shows them one under the other, large enough to read
                let w = if phone { ui.available_width() } else { (ui.available_width() - 10.0) / 2.0 };
                let lay = if phone { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Center) };
                ui.with_layout(lay, |ui| {
                    for (slot, (mi, si)) in [l, r].into_iter().enumerate() {
                        let id = format!("07_shot_map_{}", if si == 0 { "home" } else { "away" });
                        // two sides of one match keep their colours; any other pair takes the series: A left, B right
                        if self.draw_board_mode(ui, mi, &id, w, true, false, pair.is_none().then_some((si, slot))).clicked() {
                            self.push(Screen::Viewer { m: mi, board: id });
                        }
                    }
                });
                if !phone && ghost(ui, "Reset", true) {
                    self.compare.ran = false;
                    self.compare.swipe = 0.0;
                }
        set_pair(None);
        ui.add_space(20.0);
    }

    fn open_player_compare(&mut self, m: usize, p: &library::PlayerMeta) {
        let e = self.lib.entries[m].clone();
        // opponent: same role on the other side first, then that side's most-used player
        let opp = e.s.players.iter().filter(|q| q.side != p.side).max_by(|a, b| (a.role == p.role).cmp(&(b.role == p.role)).then(a.minutes.total_cmp(&b.minutes))).map(|q| q.id);
        self.compare.players_mode = true;
        self.compare.pl_left = Some((m, p.id));
        self.compare.pl_right = opp.map(|id| (m, id));
        self.push(Screen::Compare);
    }

    /// Two players side by side: pickers, a dual profile radar and grouped comparison bars.
    /// The pickers, header and radar; returns what the bars need.
    fn compare_players(&mut self, ui: &mut Ui) -> Option<CmpPair> {
        use super::scout::SCOUT_KEY;
        let ix = self.data.index.clone();
        let all: Vec<(usize, library::PlayerMeta)> = self.lib.entries.iter().enumerate().flat_map(|(m, e)| e.s.players.iter().map(move |p| (m, p.clone()))).collect();
        // a pick is a built-match player (match index, player id) or a scouting-index player (SCOUT_KEY, id)
        let find = |key: Option<(usize, u64)>| -> Option<CmpSrc> {
            let (m, id) = key?;
            if m == SCOUT_KEY {
                return ix.as_ref()?.find(id).cloned().map(CmpSrc::Scout);
            }
            all.iter().find(|(mi, p)| *mi == m && p.id == id).map(|(mi, p)| CmpSrc::Match(*mi, p.clone()))
        };
        // defaults: the most-used player on each side
        let top = |side: usize| all.iter().filter(|(_, p)| p.side == side).max_by(|a, b| a.1.minutes.total_cmp(&b.1.minutes)).map(|(m, p)| (*m, p.id));
        if find(self.compare.pl_left).is_none() {
            self.compare.pl_left = top(0);
        }
        if find(self.compare.pl_right).is_none() {
            self.compare.pl_right = top(1);
        }
        // league players: found by name or club, then offered in the pickers
        let mut scout_hits: Vec<ScoutPlayerRow> = vec![];
        if let Some(ixr) = &ix {
            ui.label(RichText::new("Search league players").font(bold(12.0)).color(TEXT_SECONDARY));
            Self::search_box(ui, &mut self.data.c_query, "Name or club", lt());
            let q = self.data.c_query.trim().to_lowercase();
            if q.len() >= 2 {
                let mut hits: Vec<&ScoutPlayerRow> = ixr.players.iter().filter(|p| p.name.to_lowercase().contains(&q) || p.team.to_lowercase().contains(&q)).collect();
                hits.sort_by(|a, b| b.minutes.partial_cmp(&a.minutes).unwrap());
                scout_hits = hits.into_iter().take(25).cloned().collect();
            }
            ui.add_space(8.0);
        }
        let label_of = |s: &CmpSrc| match s {
            CmpSrc::Match(_, p) => format!("#{} {} · {} ({:.0}')", p.shirt, p.name, p.role, p.minutes),
            CmpSrc::Scout(r) => format!("{} · {} · {} ({:.0}')", r.short, r.team, role_text(r.role), r.minutes),
        };
        for (k, title) in [(0usize, "Left player"), (1, "Right player")] {
            let cur = if k == 0 { self.compare.pl_left } else { self.compare.pl_right };
            let cur_p = find(cur);
            let text = cur_p.as_ref().map(&label_of).unwrap_or_default();
            ui.label(RichText::new(title).font(bold(12.0)).color(TEXT_SECONDARY));
            ui.horizontal(|ui| {
            series_dot(ui, if k == 0 { series_a() } else { series_b() });
            egui::ComboBox::from_id_salt(("cmpp", k)).truncate().selected_text(RichText::new(text).color(TEXT_PRIMARY)).width(ui.available_width()).show_ui(ui, |ui| {
                for (m, p) in &all {
                    let key = Some((*m, p.id));
                    if ui.selectable_label(key == cur, label_of(&CmpSrc::Match(*m, p.clone()))).clicked() {
                        if k == 0 { self.compare.pl_left = key } else { self.compare.pl_right = key }
                    }
                }
                for r in &scout_hits {
                    let key = Some((SCOUT_KEY, r.id));
                    if ui.selectable_label(key == cur, label_of(&CmpSrc::Scout(r.clone()))).clicked() {
                        if k == 0 { self.compare.pl_left = key } else { self.compare.pl_right = key }
                    }
                }
            });
            });
        }
        let (Some(l), Some(r)) = (find(self.compare.pl_left), find(self.compare.pl_right)) else { return None };
        // series by position: A is the left player, B the right one, whatever the team
        let (cl, cr) = (series_a(), series_b());
        let (pl, pr) = (CmpP::new(&l), CmpP::new(&r));
        ui.add_space(8.0);
        self.versus_header(ui, &pl.short, &pr.short, 20.0, Marks::Players(l.who(), r.who()));
        // radar: role percentiles of the season pool when there is a scouting index, else per 90 on a shared scale
        let (fa, fb, pct_mode) = match &ix {
            Some(ixr) => (pl.fractions(ixr), pr.fractions(ixr), true),
            None => {
                let (va, vb) = (pl.axis_values(), pr.axis_values());
                let max: Vec<f64> = (0..8).map(|i| if i == 4 { 1.0 } else { va[i].max(vb[i]).max(1e-9) }).collect();
                let f = |v: [f64; 8]| -> [f64; 8] { std::array::from_fn(|i| (v[i] / max[i]).clamp(0.0, 1.0)) };
                (f(va), f(vb), false)
            }
        };
        section_title(ui, if pct_mode { "Role percentile per 90" } else { "Profile per 90 minutes" }, true);
        dual_radar(ui, std::array::from_fn(|i| RADAR[i].0), [&format!("{} · {}", pl.short, pl.role_text), &format!("{} · {}", pr.short, pr.role_text)], fa, fb, cl, cr);
        Some(CmpPair { l, r, pl, pr })
    }

    /// Players compare: the three groups of opposing bars.
    fn compare_bars(&mut self, ui: &mut Ui, pair: &CmpPair) {
        let (l, r, pl, pr) = (&pair.l, &pair.r, &pair.pl, &pair.pr);
        let both_match = matches!((l, r), (CmpSrc::Match(..), CmpSrc::Match(..)));
        if !both_match {
            ui.label(RichText::new("All figures are per 90 minutes").font(body(12.0)).color(TEXT_SECONDARY));
        }
        let groups = ["Attacking & Shooting", "Passing & Progression", "Involvement & Defending"];
        for (g, name) in groups.iter().enumerate() {
            section_title(ui, name, true);
            let rows = match (l, r) {
                (CmpSrc::Match(_, a), CmpSrc::Match(_, b)) => group_rows(a, b, g),
                _ => group_rows_per90(&pl.vals, &pr.vals, g),
            };
            for (label, a, b, fa, fb) in rows {
                compare_row(ui, ui.available_width(), label, [&a, &b], [fa, fb], matchhub::definitions::tooltip(label, self.ppda_variant()));
            }
        }
        ui.add_space(20.0);
    }

    // ------------------------------------------------------------------ 8 settings
    pub fn settings(&mut self, ui: &mut Ui) {
        self.in_column(ui, 820.0, |s, ui| s.settings_inner(ui));
    }

    fn settings_inner(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 4)).show(ui, |ui| {
            if top_bar(ui, "Data Hub", "Settings") {
                self.back();
            }
            ScrollArea::vertical().id_salt("settings").show(ui, |ui| {
                ui.set_max_width(ui.available_width()); // wrap to the viewport, never widen it
                let labels = if ui.available_width() < 420.0 { ["Look", "Data", "Storage"] } else { ["Look and motion", "Match data", "Storage and sources"] };
                if let Some(i) = tab_row(ui, &labels, self.settings_tab) {
                    self.settings_tab = i;
                }
                match self.settings_tab {
                    0 => {
                        #[cfg(not(target_os = "android"))]
                        {
                            section_title(ui, "Interface size", lt());
                            card(lt()).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    for pct in [0u32, 100, 125, 150, 175, 200] {
                                        let label = if pct == 0 { "Fit the window".to_string() } else { format!("{pct}%") };
                                        if chip(ui, &label, self.prefs.ui_scale == pct, lt()) {
                                            self.prefs.ui_scale = pct;
                                            self.save_prefs();
                                        }
                                    }
                                });
                                ui.label(RichText::new("Enlarges the whole app. Fit the window follows the size of the window, so a large monitor is filled without tiny text.").font(body(12.0)).color(sub()));
                            });
                        }
                        section_title(ui, "Text size", lt());
                        card(lt()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                for pct in [0u32, 100, 115, 130, 150] {
                                    let label = if pct == 0 { format!("System ({}%)", self.sys_text_scale) } else { format!("{pct}%") };
                                    if chip(ui, &label, self.prefs.text_scale == pct, lt()) {
                                        self.prefs.text_scale = pct;
                                        self.save_prefs();
                                    }
                                }
                            });
                            ui.label(RichText::new(if cfg!(target_os = "android") { "System follows Android's font size. Applies to every screen; boards keep their own type and zoom with pinch." } else { "Text only. Applies to every screen; boards keep their own type." }).font(body(12.0)).color(sub()));
                        });
                        section_title(ui, "Motion", lt());
                        card(lt()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let mut v = self.prefs.reduced_motion;
                            if switch(ui, &mut v, "Reduce motion (no entrance animations on boards and lists)") {
                                self.prefs.reduced_motion = v;
                                self.save_prefs();
                            }
                        });
                        section_title(ui, "Pressing", lt());
                        self.ppda_card(ui);
                    }
                    1 => {
                        section_title(ui, "League data", lt());
                        self.league_data_card(ui);
                        self.crest_card(ui);
                        self.portrait_card(ui);
                        self.history_card(ui);
                        section_title(ui, "Personal use", lt());
                        card(lt()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            // on a phone every fetch starts with a press of its own button, there is nothing to allow here
                            let mut v = self.prefs.personal_fetch;
                            if !crate::phone() && switch(ui, &mut v, "Allow fetching from WhoScored, FotMob and SofaScore") {
                                self.prefs.personal_fetch = v;
                                self.save_prefs();
                            }
                            ui.label(RichText::new("These sites' terms generally prohibit automated scraping and redistribution. Keep this for personal use, one polite request per match, cached afterwards.").font(body(12.0)).color(sub()));
                        });
                        if !crate::phone() {
                        section_title(ui, "Scrape relay (GitHub Actions)", lt());
                        card(lt()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("WhoScored blocks plain requests, so links are scraped by a headless browser in your repository's scrape-whoscored workflow (built on ricardoherediaj/football-analytics-tutorials). The app reads finished matches from the repo and, with a token, starts the run itself.").font(body(12.0)).color(sub()));
                            ui.label(RichText::new("Repository (owner/name)").font(semi(13.0)));
                            ui.horizontal_wrapped(|ui| {
                                let pill_w = if cfg!(target_os = "android") { 92.0 * text_scale_pct() as f32 / 100.0 } else { 0.0 };
                                let fw = if ui.available_width() < 340.0 { ui.available_width() } else { ui.available_width() - pill_w - 8.0 };
                                let rr = ui.add(egui::TextEdit::singleline(&mut self.prefs.relay_repo).desired_width(fw.max(80.0)).align(egui::Align2::LEFT_CENTER).margin(egui::Margin::symmetric(16, 0)).min_size(Vec2::new(0.0, 48.0)));
                                if rr.gained_focus() {
                                    rr.scroll_to_me(Some(Align::Center));
                                }
                                if rr.lost_focus() {
                                    self.save_prefs();
                                }
                                if let Some(t) = self.paste_pill(ui) {
                                    // accept a pasted GitHub link: keep owner/name
                                    let t = t.trim().trim_end_matches('/').trim_end_matches(".git");
                                    let t = t.split("github.com/").last().unwrap_or(t);
                                    self.prefs.relay_repo = t.split('/').take(2).collect::<Vec<_>>().join("/");
                                    self.save_prefs();
                                }
                            });
                            ui.label(RichText::new("Token (fine-grained: Actions read/write + Contents read on that repo only)").font(semi(13.0)));
                            ui.horizontal_wrapped(|ui| {
                                let pill_w = if cfg!(target_os = "android") { 92.0 * text_scale_pct() as f32 / 100.0 } else { 0.0 };
                                let fw = if ui.available_width() < 340.0 { ui.available_width() } else { ui.available_width() - pill_w - 96.0 };
                                let r = ui.add(egui::TextEdit::singleline(&mut self.prefs.relay_token).password(!self.show_token).desired_width(fw.max(60.0)).align(egui::Align2::LEFT_CENTER).margin(egui::Margin::symmetric(16, 0)).min_size(Vec2::new(0.0, 48.0)));
                                if r.gained_focus() {
                                    r.scroll_to_me(Some(Align::Center));
                                }
                                if r.lost_focus() {
                                    self.save_prefs();
                                }
                                if let Some(t) = self.paste_pill(ui) {
                                    self.prefs.relay_token = t.trim().to_string();
                                    self.save_prefs();
                                }
                                if chip(ui, if self.show_token { "Hide" } else { "Show" }, false, lt()) {
                                    self.show_token = !self.show_token;
                                }
                            });
                            ui.label(RichText::new("Stored only in this app's private storage, never in the repository. Without a token the app still reads matches you scrape by hand (Actions > scrape-whoscored > Run workflow).").font(body(12.0)).color(sub()));
                            if ghost(ui, "Save relay", lt()) {
                                self.save_prefs();
                                self.toast(ui.ctx(), if self.prefs.relay().is_some() { "Relay saved" } else { "Relay disabled (enter owner/name)" });
                            }
                        });
                        }
                    }
                    _ => {
                        if crate::phone() {
                            self.phone_storage(ui);
                        }
                        section_title(ui, "Reports and cache", lt());
                        let cache = self.root.join("cache");
                        let mdir = self.root.join("matches");
                        ui.label(format!("Cache {:.1} MB · Reports {:.1} MB", library::dir_size_soon(&cache) as f64 / 1e6, library::dir_size_soon(&mdir) as f64 / 1e6));
                        ui.horizontal_wrapped(|ui| {
                            if ghost(ui, "Clear cache", lt()) {
                                let _ = std::fs::remove_dir_all(&cache);
                                self.toast(ui.ctx(), "Cache cleared");
                            }
                            let armed = self.confirm_delete == Some(usize::MAX);
                            if armed && ghost(ui, "Keep them", lt()) {
                                self.confirm_delete = None;
                            }
                            let wipe = ui.add(egui::Button::new(RichText::new(if armed { "Delete for good" } else { "Delete all reports" }).font(semi(13.0)).color(if armed { ON_ACCENT } else { RATING_LOW })).fill(if armed { RATING_LOW } else { BG_CONTROL }).corner_radius(PILL_RADIUS).min_size(Vec2::new(0.0, 48.0))).clicked();
                            if wipe && !armed {
                                self.confirm_delete = Some(usize::MAX);
                            } else if wipe {
                                self.confirm_delete = None;
                                let _ = std::fs::remove_dir_all(&mdir);
                                self.relist(|lib| lib.reload());
                                self.raster.clear();
                                self.report_cache = None;
                                self.toast(ui.ctx(), "All reports deleted. The downloaded matches are still here.");
                            }
                        });
                        if !crate::phone() {
                        section_title(ui, "Theme overrides (theme_overrides.toml)", lt());
                        ui.add(egui::TextEdit::multiline(&mut self.theme_text).font(egui::TextStyle::Monospace).desired_rows(10).desired_width(f32::INFINITY));
                        if ghost(ui, "Save overrides", lt()) {
                            match toml_check(&self.theme_text) {
                                Ok(()) => {
                                    let _ = std::fs::write(self.root.join("theme_overrides.toml"), &self.theme_text);
                                    self.toast(ui.ctx(), "Saved. Applies to the next build.");
                                }
                                Err(e) => self.toast(ui.ctx(), &format!("Invalid TOML: {e}")),
                            }
                        }
                        }
                        section_title(ui, "Data sources", lt());
                        for (n, d) in [
                            ("Opta via WhoScored", "Primary event stream: every on-ball event with coordinates and qualifiers."),
                            ("FotMob · SofaScore", "Team colours, crests, per-shot xG and xGOT (best effort, recorded as fallbacks)."),
                            ("Transfermarkt", "Squad master data where available; ages come from WhoScored."),
                            ("StatsBomb Open Data", "Training data for the in-house xG, xGOT, xT and VAEP models. Attributed on those boards."),
                            ("ClubElo · football-data.co.uk · Understat", "Context and calibration sources supported by the pipeline."),
                        ] {
                            ui.label(RichText::new(n).font(semi(13.0)).color(fg()));
                            ui.label(RichText::new(d).font(body(12.0)).color(sub()));
                        }
                        // notes for whoever works on the app: a phone leaves them out
                        if !crate::phone() {
                        section_title(ui, "Fallback notes (latest match)", lt());
                        if let Some(e) = self.lib.entries.first() {
                            for f in e.s.fallbacks.iter().chain(e.s.theme_decisions.iter()) {
                                ui.label(RichText::new(format!("• {f}")).font(body(12.0)).color(sub()));
                            }
                        }
                        section_title(ui, "Metric version log", lt());
                        ui.label(RichText::new(format!("App metric_version {}", matchhub::METRIC_VERSION)).font(body(12.0)));
                        for e in &self.lib.entries {
                            ui.label(RichText::new(format!("{} v {} · metric {} · built {}", e.s.home, e.s.away, e.s.metric_version, &e.s.built_at[..16.min(e.s.built_at.len())])).font(body(12.0)).color(sub()));
                        }
                        ui.label(RichText::new(format!("Import folder: {}", self.import_dir().display())).font(body(12.0)).color(sub()));
                        }
                    }
                }
                ui.add_space(32.0);
            });
        });
    }
}

impl App {
    /// What the phone's own fetch keeps, league by league, with a way to let one go.
    fn phone_storage(&mut self, ui: &mut Ui) {
        use matchhub::catalog::League;
        section_title(ui, "Downloaded matches", lt());
        let dir = self.root.join("ingest");
        let counts: Vec<(League, usize)> = self.data.catalog.as_ref().map(|c| c.leagues.iter().filter_map(|l| League::from_slug(&l.slug).map(|x| (x, l.matches.len()))).filter(|x| x.1 > 0).collect()).unwrap_or_default();
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let n: usize = counts.iter().map(|c| c.1).sum();
            ui.label(RichText::new(format!("{} in all competitions · {:.0} MB", many(n, "match"), library::dir_size_soon(&dir) as f64 / 1e6)).font(semi(15.0)).color(fg()));
            ui.label(RichText::new("Reports, tables, Scout and Fantasy are made from these. An app update keeps them.").font(body(12.0)).color(sub()));
            for (l, n) in &counts {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(l.name()).font(body(13.0)).color(fg()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(n.to_string()).font(fig(16.0)).color(fg())));
                });
            }
        });
    }
}

fn toml_check(s: &str) -> Result<(), String> {
    // lightweight validation through the core's TOML parser
    matchhub::theme::parse_overrides(s).map(|_| ()).map_err(|e| e.to_string())
}

/// Paragraph with team names in team colours and numbers highlighted in deep violet.
pub fn rich_paragraph(ui: &mut Ui, text: &str, home: &str, away: &str, hc: Color32, ac: Color32, size: f32) {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    // body prose follows the theme (Print ink on paper, Paper on Darkroom); numbers use the emerald accent
    let base = TextFormat { font_id: body(size), color: fg(), line_height: Some(size * 1.5), ..Default::default() };
    let num_col = fg();
    let mut rest = text;
    while !rest.is_empty() {
        let hit = [(home, hc), (away, ac)].iter().filter(|(n, _)| !n.is_empty()).filter_map(|(n, c)| rest.find(*n).map(|i| (i, *n, *c))).min_by_key(|x| x.0);
        let (seg, team) = match hit {
            Some((i, n, c)) => (&rest[..i], Some((n, c))),
            None => (rest, None),
        };
        for tok in seg.split_inclusive(' ') {
            let numeric = tok.chars().any(|c| c.is_ascii_digit());
            let fmt = if numeric { TextFormat { font_id: bold(size), color: num_col, ..base.clone() } } else { base.clone() };
            job.append(tok, 0.0, fmt);
        }
        match team {
            Some((n, c)) => {
                job.append(n, 0.0, TextFormat { font_id: bold(size), color: c, ..base.clone() });
                rest = &rest[seg.len() + n.len()..];
            }
            None => rest = "",
        }
    }
    ui.label(job);
}

#[allow(dead_code)]
fn unused(_: [&str; 6]) {
    let _ = STEPS;
}

/// One-line scope / metric badge for a hub card: who and what the board covers.
/// Two names facing each other across the row: left-aligned and right-aligned inside the content width
/// less the scrollbar gutter, shrunk together when they would meet.
/// An 8px solid dot in a series colour, placed inline.
pub(crate) fn series_dot(ui: &mut Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 48.0), Sense::hover());
    ui.painter().circle_filled(egui::pos2(r.center().x, r.top() + 24.0), 4.0, col);
}

/// One figure of a comparison: its name in the middle, a bar growing outward on each side, the two values at the
/// ends with the better one bright. The definition is in the tooltip. A narrow column puts the name above the bars.
pub(crate) fn compare_row(ui: &mut Ui, w: f32, label: &str, text: [&str; 2], v: [f64; 2], tip: Option<String>) {
    let k = text_scale_pct() as f32 / 100.0;
    let slim = w < 460.0 * k;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, if slim { 50.0 } else { 38.0 } * k), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let t = hover(ui, &resp);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect.expand2(Vec2::new(8.0, 0.0)), 12.0, alpha(BG_CONTROL, (t * 160.0) as u8));
    }
    let (label_w, value_w) = (if slim { 6.0 } else { 178.0 * k }, 62.0 * k);
    let y = if slim { rect.bottom() - 14.0 * k } else { rect.center().y };
    p.text(egui::pos2(rect.center().x, if slim { rect.top() + 12.0 * k } else { y }), egui::Align2::CENTER_CENTER, label, semi(12.5), TEXT_SECONDARY);
    let top = v[0].max(v[1]).max(1e-9);
    let long = (w - label_w) / 2.0 - value_w;
    for side in [0usize, 1] {
        let out = if side == 0 { -1.0 } else { 1.0 };
        let x0 = rect.center().x + out * label_w / 2.0;
        let bar = |len: f32| egui::Rect::from_two_pos(egui::pos2(x0, y - 4.0), egui::pos2(x0 + out * len, y + 4.0));
        p.rect_filled(bar(long), 4.0, BG_SURFACE);
        let len = long * (v[side].max(0.0) / top) as f32;
        if len > 1.0 {
            p.rect_filled(bar(len.max(8.0)), 4.0, if side == 0 { series_a() } else { series_b() });
        }
        let ahead = v[side] >= v[1 - side];
        let (x, al) = if side == 0 { (rect.left(), egui::Align2::LEFT_CENTER) } else { (rect.right(), egui::Align2::RIGHT_CENTER) };
        p.text(egui::pos2(x, y), al, text[side], fig(18.0), if ahead { TEXT_PRIMARY } else { TEXT_MUTED });
    }
    if let Some(t) = tip {
        resp.on_hover_text(t);
    }
}

/// Both sides of a players comparison, ready for the bars.
struct CmpPair {
    l: CmpSrc,
    r: CmpSrc,
    pl: CmpP,
    pr: CmpP,
}

/// What stands beside the names of a comparison.
pub(crate) enum Marks<'a> {
    Clubs(&'a str, &'a str),
    /// id and full name
    Players((u64, &'a str), (u64, &'a str)),
}

impl CmpSrc {
    fn who(&self) -> (u64, &str) {
        match self {
            CmpSrc::Match(_, p) => (p.id, &p.name),
            CmpSrc::Scout(r) => (r.id, &r.name),
        }
    }
}

/// A player in Compare: from a built match, or a season line of the scouting index.
#[derive(Clone)]
#[allow(dead_code)] // the match index identifies the source when picked
enum CmpSrc {
    Match(usize, library::PlayerMeta),
    Scout(ScoutPlayerRow),
}

fn role_text(r: Option<ScoutRole>) -> &'static str {
    r.map(|r| r.label()).unwrap_or("–")
}

/// Radar axes: (name on the radar, metric in the scouting index).
const RADAR: [(&str, &str); 8] = [("Goals", "Goals"), ("xG", "xG"), ("xA", "Inferred xA"), ("Shots", "Shots"), ("Pass %", "Completion"), ("Prog. actions", "Progressive actions"), ("Def. actions", "Defensive actions"), ("VAEP", "VAEP")];

/// Match totals of a match player, aligned with `METRICS` (what the match summary carries; the rest is 0).
fn match_totals(p: &library::PlayerMeta) -> Vec<f64> {
    let e = p.extra.clone().unwrap_or_default();
    METRICS
        .iter()
        .map(|(l, _)| match *l {
            "Goals" => p.goals as f64,
            "Shots" => p.shots as f64,
            "xG" => p.xg,
            "Inferred xA" => p.xa,
            "xGChain" => e.xgchain,
            "Box entries" => e.box_entries as f64,
            "Final-third receptions" => e.ft_receptions as f64,
            "Touches" => p.touches as f64,
            "Passes" => e.passes as f64,
            "Completion" => e.pass_pct,
            "Progressive actions" => e.prog_passes as f64,
            "Line-breaking passes" => e.line_breaks as f64,
            "Positive xT" => e.positive_xt,
            "Take-ons won" => e.take_ons_won as f64,
            "Recoveries" => e.recoveries as f64,
            "Aerials won" => e.aerials_won as f64,
            "Defensive actions" => e.def_actions as f64,
            "VAEP" => p.vaep,
            _ => 0.0,
        })
        .collect()
}

/// One side of a comparison in season units (per 90 for counts), whatever its source.
struct CmpP {
    /// stored role percentiles of the radar axes, for season rows; None for an index written before every
    /// player got one (below the pool floor it holds a flat 50)
    pct: Option<[f64; 8]>,
    short: String,
    role_text: String,
    role: ScoutRole,
    vals: Vec<f64>,
}

impl CmpP {
    fn new(s: &CmpSrc) -> CmpP {
        match s {
            CmpSrc::Scout(r) => CmpP { pct: (!r.est.is_empty()).then(|| std::array::from_fn(|i| r.percentile_of(RADAR[i].1))), short: r.short.clone(), role_text: role_text(r.role).to_string(), role: r.role.unwrap_or(ScoutRole::CM), vals: r.m.iter().map(|v| *v as f64).collect() },
            CmpSrc::Match(_, p) => {
                let role = match p.role.as_str() {
                    "Goalkeeper" => ScoutRole::GK,
                    "Defender" => ScoutRole::CB,
                    "Forward" => ScoutRole::FW,
                    _ => ScoutRole::CM,
                };
                let totals = match_totals(p);
                let vals = totals.iter().enumerate().map(|(i, v)| season_unit(i, *v, p.minutes)).collect();
                CmpP { short: p.short.clone(), role_text: p.role.clone(), role, vals, pct: None }
            }
        }
    }
    fn axis_values(&self) -> [f64; 8] {
        std::array::from_fn(|i| metric_index(RADAR[i].1).map(|k| self.vals[k]).unwrap_or(0.0))
    }
    /// Role percentile of every radar axis against the season pool, as 0..1.
    fn fractions(&self, ix: &ScoutIndex) -> [f64; 8] {
        // a season row already has its percentiles, the same ones its card shows
        if let Some(p) = self.pct {
            return p.map(|x| x / 100.0);
        }
        let v = self.axis_values();
        std::array::from_fn(|i| percentile(v[i], &ix.role_values(self.role, RADAR[i].1, ix.pool_minutes, 20)) / 100.0)
    }
}

pub(crate) fn dual_radar(ui: &mut Ui, labels: [&str; 8], names: [&str; 2], fa: [f64; 8], fb: [f64; 8], ca: Color32, cb: Color32) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let w = ui.available_width();
    let r = ((w * 0.5) - 84.0).clamp(60.0, 110.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 2.0 * (r + 44.0)), Sense::hover());
    let c = rect.center();
    let point = |rad: f32, i: usize| {
        let ang = -FRAC_PI_2 + i as f32 * TAU / 8.0;
        egui::pos2(c.x + rad * ang.cos(), c.y + rad * ang.sin())
    };
    let p = ui.painter();
    for k in 1..=4 {
        let rr = r * k as f32 / 4.0;
        p.add(egui::Shape::closed_line((0..8).map(|i| point(rr, i)).collect(), Stroke::new(1.0, BORDER_SUBTLE)));
    }
    for i in 0..8 {
        p.line_segment([c, point(r, i)], Stroke::new(1.0, BORDER_SUBTLE));
    }
    for (prof, col) in [(fa, ca), (fb, cb)] {
        let poly: Vec<egui::Pos2> = (0..8).map(|i| point(r * prof[i].clamp(0.0, 1.0) as f32, i)).collect();
        // a fan from the centre: a profile with a weak axis is not convex
        let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 60);
        let mut fan = egui::Mesh::default();
        fan.colored_vertex(c, fill);
        for q in &poly {
            fan.colored_vertex(*q, fill);
        }
        for i in 0..8u32 {
            fan.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
        }
        p.add(egui::Shape::mesh(fan));
        p.add(egui::Shape::closed_line(poly, Stroke::new(2.4, col)));
    }
    // axis labels last, on a backing, so no spoke or polygon edge runs through them
    for i in 0..8 {
        let g = p.layout_no_wrap(labels[i].to_string(), semi(11.0), TEXT_SECONDARY);
        let lr = egui::Align2::CENTER_CENTER.anchor_size(point(r + 26.0, i), g.size());
        p.rect_filled(lr.expand(2.0), 4.0, BG_BASE);
        p.galley(lr.min, g, TEXT_SECONDARY);
    }
    ui.horizontal_wrapped(|ui| {
        for (name, col) in [(names[0], ca), (names[1], cb)] {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 6.0, col);
            ui.label(RichText::new(name).font(semi(12.0)).color(TEXT_PRIMARY));
            ui.add_space(12.0);
        }
    });
}

/// Rows of one comparison group from season figures: (label, left text, right text, left value, right value).
fn group_rows_per90(a: &[f64], b: &[f64], g: usize) -> Vec<(&'static str, String, String, f64, f64)> {
    let labels: &[&'static str] = match g {
        0 => &["Goals", "xG", "Shots", "Box entries", "Final-third receptions"],
        1 => &["Passes", "Completion", "Progressive actions", "Line-breaking passes", "Inferred xA", "xGChain"],
        _ => &["Touches", "Take-ons won", "Positive xT", "Recoveries", "Aerials won", "VAEP"],
    };
    labels
        .iter()
        .map(|l| {
            let k = metric_index(l).unwrap_or(0);
            (*l, format_metric(l, a[k]), format_metric(l, b[k]), a[k], b[k])
        })
        .collect()
}

/// Rows of one comparison group: (label, left text, right text, left value, right value).
fn group_rows(a: &library::PlayerMeta, b: &library::PlayerMeta, g: usize) -> Vec<(&'static str, String, String, f64, f64)> {
    let ea = a.extra.clone().unwrap_or_default();
    let eb = b.extra.clone().unwrap_or_default();
    let d2 = |v: f64| format!("{v:.2}");
    let pct = |v: f64| format!("{:.0}%", v * 100.0);
    let ratio = |x: usize, y: usize| format!("{x}/{y}");
    let row = |label: &'static str, sa: String, sb: String, fa: f64, fb: f64| (label, sa, sb, fa, fb);
    match g {
        0 => vec![
            row("Goals", a.goals.to_string(), b.goals.to_string(), a.goals as f64, b.goals as f64),
            row("xG", d2(a.xg), d2(b.xg), a.xg, b.xg),
            row("Shots", a.shots.to_string(), b.shots.to_string(), a.shots as f64, b.shots as f64),
            row("Box entries", ea.box_entries.to_string(), eb.box_entries.to_string(), ea.box_entries as f64, eb.box_entries as f64),
            row("Final-third receptions", ea.ft_receptions.to_string(), eb.ft_receptions.to_string(), ea.ft_receptions as f64, eb.ft_receptions as f64),
        ],
        1 => vec![
            row("Passes", ea.passes.to_string(), eb.passes.to_string(), ea.passes as f64, eb.passes as f64),
            row("Pass %", pct(ea.pass_pct), pct(eb.pass_pct), ea.pass_pct, eb.pass_pct),
            row("Progressive passes", ea.prog_passes.to_string(), eb.prog_passes.to_string(), ea.prog_passes as f64, eb.prog_passes as f64),
            row("Line-breaking passes", ea.line_breaks.to_string(), eb.line_breaks.to_string(), ea.line_breaks as f64, eb.line_breaks as f64),
            row("Inferred xA", d2(a.xa), d2(b.xa), a.xa, b.xa),
            row("xGChain", d2(ea.xgchain), d2(eb.xgchain), ea.xgchain, eb.xgchain),
        ],
        _ => vec![
            row("Touches", a.touches.to_string(), b.touches.to_string(), a.touches as f64, b.touches as f64),
            row("Take-ons won", ea.take_ons_won.to_string(), eb.take_ons_won.to_string(), ea.take_ons_won as f64, eb.take_ons_won as f64),
            row("Positive xT", d2(ea.positive_xt), d2(eb.positive_xt), ea.positive_xt, eb.positive_xt),
            row("Recoveries", ea.recoveries.to_string(), eb.recoveries.to_string(), ea.recoveries as f64, eb.recoveries as f64),
            row("Aerials won", ratio(ea.aerials_won, ea.aerials), ratio(eb.aerials_won, eb.aerials), ea.aerials_won as f64, eb.aerials_won as f64),
            row("VAEP", d2(a.vaep), d2(b.vaep), a.vaep, b.vaep),
        ],
    }
}

/// Report section that lists what every board shows: long, set smaller than the prose.
const GUIDE: &str = "Complete visual guide";

/// Where to split a run of blocks with these heights so that two columns end closest to level.
fn balance(h: &[usize]) -> usize {
    let total: usize = h.iter().sum();
    let mut left = 0;
    let mut best = (usize::MAX, 0);
    for i in 0..=h.len() {
        let taller = left.max(total - left);
        if taller < best.0 {
            best = (taller, i);
        }
        left += h.get(i).copied().unwrap_or(0);
    }
    best.1
}

/// Two equal text columns with a wide gutter; `f` fills column 0, then column 1.
fn two_columns(ui: &mut Ui, mut f: impl FnMut(&mut Ui, usize)) {
    let gap = 48.0;
    let w = crate::layout::column_w(ui.available_width(), 2, gap);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for side in 0..2 {
            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                pane_spacing(ui);
                f(ui, side);
            });
        }
    });
}

fn section_head(ui: &mut Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).font(head(26.0)).color(fg()));
    // section rule: the signature tick, line paint on a chalk hairline
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
    ui.painter().line_segment([egui::pos2(r.left(), r.center().y), egui::pos2(r.right(), r.center().y)], Stroke::new(1.0, BORDER_SUBTLE));
    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y - 1.0), Vec2::new(16.0, 2.0)), 1.0, accent());
}

fn section_text(ui: &mut Ui, paragraphs: &[String], s: &library::Summary, size: f32) {
    for p in paragraphs {
        rich_paragraph(ui, p, &s.home, &s.away, fg(), fg(), size);
    }
}

/// One action per section, the other boards are quiet links: a report is prose with pointers, not a wall of
/// identical pills. `open` receives the board that was clicked.
fn section_boards(ui: &mut Ui, sec: &Section, s: &library::Summary, open: &mut Option<String>) {
    let mut listed: Vec<(&str, &str)> = Vec::new();
    for b in &sec.boards {
        if listed.iter().any(|(id, _)| id == b) {
            continue;
        }
        listed.push((b, s.boards.iter().find(|x| &x.id == b).map(|x| x.title.as_str()).unwrap_or(b)));
    }
    ui.horizontal_wrapped(|ui| {
        if let Some((id, title)) = listed.first() {
            if ghost(ui, &format!("Open board · {title}"), lt()) {
                *open = Some(id.to_string());
            }
        }
        for (id, title) in listed.iter().skip(1) {
            ui.label(RichText::new("·").font(body(13.0)).color(TEXT_MUTED));
            let r = ui.add(egui::Label::new(RichText::new(*title).font(body(13.0)).color(TEXT_SECONDARY)).sense(Sense::click()));
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r.clicked() {
                *open = Some(id.to_string());
            }
        }
    });
}

#[cfg(test)]
mod report_tests {
    #[test]
    fn columns_split_where_they_end_level() {
        assert_eq!(super::balance(&[]), 0);
        assert_eq!(super::balance(&[1, 1, 1, 1]), 2);
        assert_eq!(super::balance(&[5, 1, 1, 1]), 1);
        assert_eq!(super::balance(&[1, 1, 1, 9]), 3);
    }
}
