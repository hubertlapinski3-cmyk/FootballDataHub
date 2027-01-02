//! League browser (catalog matches) and the cross-league player scout.

use super::one_line;
use crate::Screen;
use crate::data::{COLUMNS, COLUMNS_WIDE};
use crate::library::{self, PacketJob, Source};
use crate::local_ingest;
use crate::style::*;
use crate::App;
use egui::{Layout, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use matchhub::catalog::*;
use std::sync::Arc;

/// Leaderboard geometry (points): fixed so the sticky name column and the scrolling figures line up.
const ROW_H: f32 = 56.0;
const NAME_W: f32 = 150.0;
const CELL_W: f32 = 76.0;

/// Colour of the season wedges and the average-position disc.
fn accent_hex() -> String {
    format!("#{:02X}{:02X}{:02X}", accent().r(), accent().g(), accent().b())
}

/// "FW" badge colours stay in the neutral ramp: the role is a label, not a team.
fn role_label(r: Option<ScoutRole>) -> &'static str {
    r.map(|r| r.label()).unwrap_or("–")
}

impl App {
    // ------------------------------------------------------------------ league browser

    /// Pill strip: Saved, All 5 and the Top 5 leagues. It wraps onto a second row on a desktop
    /// window, so no league is ever half visible; a phone keeps one row that scrolls sideways.
    pub fn league_strip(&mut self, ui: &mut Ui, id: &str) {
        let mut labels: Vec<&str> = vec!["Saved", "All 5"];
        labels.extend(League::TOP5.iter().map(|l| l.pill()));
        if self.class == crate::layout::Class::Compact {
            let cur = self.data.league;
            if let Some(i) = chip_row(ui, id, &labels, &|i| i == cur) {
                self.data.league = i;
            }
            return;
        }
        let mut hit = None;
        let mut pills = |ui: &mut Ui| {
            for (i, l) in labels.iter().enumerate() {
                if chip(ui, l, self.data.league == i, lt()) {
                    hit = Some(i);
                }
            }
        };
        {
            // the strip wraps on the width the screen had before its table wide-typed the row
            let w = ui.available_width();
            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w);
                ui.set_max_width(w);
                ui.horizontal_wrapped(|ui| pills(ui));
            });
        }
        drop(pills);
        if let Some(i) = hit {
            self.data.league = i;
        }
    }

    /// One field on every screen: charcoal pill with a hairline, white for what is typed, muted for the hint.
    /// The `dark` flag is kept so the call sites read as they did; there is no second palette any more.
    pub(crate) fn search_box(ui: &mut Ui, text: &mut String, hint: &str, _dark: bool) {
        let w = ui.available_width();
        let (ink, muted) = (TEXT_PRIMARY, TEXT_MUTED);
        egui::Frame::new().fill(BG_SURFACE).stroke(Stroke::new(1.0, BORDER_SUBTLE)).corner_radius(PILL_RADIUS).inner_margin(egui::Margin::symmetric(16, 0)).show(ui, |ui| {
            ui.set_width(w - 32.0);
            ui.add_sized([w - 32.0, 48.0], egui::TextEdit::singleline(text).hint_text(RichText::new(hint).color(muted)).frame(egui::Frame::NONE).text_color(ink).font(body(15.0)).align(egui::Align2::LEFT_CENTER));
        });
    }

    /// Search box plus the pill strip (shared by Matches and Home).
    pub fn league_controls(&mut self, ui: &mut Ui, id: &str, with_search: bool) {
        self.league_strip(ui, id);
        if with_search && self.data.league != 0 {
            ui.add_space(8.0);
            let w = ui.available_width();
            let query = &mut self.data.query;
            super::hub::seg(ui, if w > 700.0 { 420.0 } else { w }, 48.0, Layout::top_down(egui::Align::Min), |ui| Self::search_box(ui, query, "Team", lt()));
        }
    }

    /// Opens a saved match. A report without the desktop boards is built again when its packet is on this device;
    /// otherwise it opens as it is, with the phone boards.
    pub fn open_saved(&mut self, ctx: &egui::Context, i: usize) {
        let s = &self.lib.entries[i].s;
        if !s.wide_boards && !self.build.lock().unwrap().running {
            let m = self.data.catalog.as_ref().and_then(|c| c.leagues.iter().flat_map(|l| &l.matches).find(|m| m.id == s.id).cloned());
            if let Some(m) = m.filter(|m| self.data.store.packet_file(m).is_some()) {
                return self.open_remote(ctx, &m);
            }
        }
        self.push(Screen::Hub(i));
    }

    /// Opens a catalog match: the saved report when it is fresh, otherwise builds it in the background
    /// from its packet and opens the hub when the boards are ready.
    pub fn open_remote(&mut self, ctx: &egui::Context, m: &CatalogMatch) {
        let store = self.data.store.dir.clone();
        let packet = self.data.store.packet_file(m);
        let stamp = packet.as_deref().map(library::packet_stamp).unwrap_or_default();
        if let Some(i) = self.lib.entries.iter().position(|e| e.s.id == m.id) {
            if !stamp.is_empty() && self.lib.entries[i].s.packet_stamp == stamp && self.lib.entries[i].s.wide_boards {
                self.push(Screen::Hub(i));
                return;
            }
        }
        if self.build.lock().unwrap().running {
            self.toast(ctx, "Another match is still building");
            return;
        }
        let remote = self.data_remote().filter(|_| !crate::phone());
        if packet.is_none() && remote.is_none() {
            self.toast(ctx, if crate::phone() { "This match is not on the phone any more: fetch matches again" } else { "This match is not downloaded yet: set the repository under Settings" });
            return;
        }
        self.start_match_build(ctx, m, store, remote);
    }

    /// Builds one catalog match from its packet on a worker thread; the Opening screen shows the progress.
    pub fn start_match_build(&mut self, ctx: &egui::Context, m: &CatalogMatch, store: std::path::PathBuf, remote: Option<Remote>) {
        self.opening = Some(m.clone());
        self.build_error = None;
        self.open_on_done = true;
        self.push(Screen::Opening(m.id.clone()));
        let job = PacketJob { remote, entry: m.clone(), store };
        library::spawn_build(self.root.clone(), Source::Packet(Box::new(job)), false, None, None, self.build.clone(), ctx.clone());
    }

    /// One catalog match as a ticket. Returns true when tapped.
    fn remote_card(&mut self, ui: &mut Ui, l: &LeagueCatalog, m: &CatalogMatch, width: f32, tone: Tone) -> bool {
        let comp = League::from_slug(&l.slug).map(|x| x.pill()).unwrap_or(&l.name).to_string();
        self.catalog_ticket(ui, &comp, m, width, tone)
    }

    /// The ticket of a catalog match: competition on the left, whether it is on this device on the right.
    pub(crate) fn catalog_ticket(&mut self, ui: &mut Ui, comp: &str, m: &CatalogMatch, width: f32, tone: Tone) -> bool {
        let saved = self.lib.entries.iter().any(|e| e.s.id == m.id);
        let st = self.build.lock().unwrap().clone();
        let building = st.running && st.target.as_deref() == Some(m.id.as_str());
        let state = if saved { "Ready" } else if self.data.mode == crate::data::MODE_MAC { "Open" } else { "Download" };
        let t = super::Ticket {
            home: &m.home,
            away: &m.away,
            crests: self.club_crests(&ui.ctx().clone(), &m.home, &m.away),
            score: Some([m.score[0] as u32, m.score[1] as u32]),
            over: &short_date(&m.date),
            left: (&comp, String::new()),
            right: (state, String::new()),
            tone,
            progress: building.then(|| (st.frac, super::step_text(&st.step, &st.detail).to_string())),
        };
        super::ticket(ui, width, &t).clicked()
    }

    /// The catalog matches of the current league filter as cards (at most `limit`).
    pub fn remote_list(&mut self, ui: &mut Ui, limit: Option<usize>) {
        let Some(f) = self.data.league_filter() else { return };
        let ctx = ui.ctx().clone();
        let (running, err) = {
            let j = self.data.task.lock().unwrap();
            (j.running, j.error.clone())
        };
        let Some(cat) = self.data.catalog.clone() else {
            if running {
                ui.label(RichText::new("Loading league data…").font(body(13.0)).color(sub()));
            } else {
                ui.label(RichText::new(err.filter(|_| !(crate::phone() && limit.is_some())).unwrap_or_else(|| if crate::phone() { "No league matches on this phone yet" } else { "League data has not been published yet" }.into())).font(body(13.0)).color(sub()));
                // on Home the card above has the button already
                if !(crate::phone() && limit.is_some()) && ghost(ui, if crate::phone() { "Fetch matches" } else { "Try again" }, lt()) {
                    self.refresh_data(&ctx);
                }
            }
            return;
        };
        let rows = cat.matches(f, &self.data.query);
        // sixty at a time; the count goes with the filter it was raised for
        let more = ui.scope_id().with(("remote_more", self.data.league, &self.data.query));
        let page = ui.data(|d| d.get_temp::<usize>(more)).unwrap_or(60);
        let shown = limit.unwrap_or(page).min(rows.len());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} · season {}", many(rows.len(), "league match"), cat.season)).font(body(12.0)).color(sub()));
            if running {
                ui.label(RichText::new("· updating").font(body(12.0)).color(sub()));
            }
        });
        if let Some(e) = err.as_ref().filter(|_| !(crate::phone() && limit.is_some())) {
            ui.label(RichText::new(e.chars().take(160).collect::<String>()).font(body(12.0)).color(sub()));
        }
        let mut open: Option<CatalogMatch> = None;
        let cols = if self.class == crate::layout::Class::Compact { 1 } else { crate::layout::columns(ui.available_width(), 280.0, 16.0) };
        let w = crate::layout::column_w(ui.available_width(), cols, 16.0);
        let list: Vec<_> = rows.iter().take(shown).collect();
        for (ri, row) in list.chunks(cols).enumerate() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for (ci, (l, m)) in row.iter().enumerate() {
                    if self.remote_card(ui, l, m, w, Tone::at(ri * cols + ci, cols)) {
                        open = Some((*m).clone());
                    }
                }
            });
            ui.add_space(8.0);
        }
        if limit.is_none() && shown < rows.len() && ghost(ui, &format!("Show more ({} left)", rows.len() - shown), lt()) {
            ui.data_mut(|d| d.insert_temp(more, page + 60));
        }
        if rows.is_empty() {
            ui.label(RichText::new("Nothing matches this filter").font(body(13.0)).color(sub()));
        }
        if let Some(m) = open {
            self.open_remote(&ctx, &m);
        }
    }

    // ------------------------------------------------------------------ weekly update and season files

    /// Progress of the running data task, with Cancel.
    fn task_progress(&mut self, ui: &mut Ui, t: &crate::data::Task) {
        ui.label(RichText::new(match t.kind.as_str() {
            "weekly update" => "Weekly update",
            "season files" => "Downloading season files",
            "all matches" => "Downloading all matches",
            "setup" => "Setting up",
            crate::phone_ingest::KIND => "Fetching from WhoScored on this phone",
            other => other,
        }).font(bold(13.0)).color(accent()));
        if !t.label.is_empty() {
            ui.add(egui::Label::new(RichText::new(&t.label).font(body(12.0)).color(sub())).truncate());
        }
        let frac = if t.total > 0 { t.done as f32 / t.total as f32 } else { 0.0 };
        ui.add(egui::ProgressBar::new(frac).fill(accent()).desired_height(6.0));
        if t.total > 0 {
            ui.label(RichText::new(format!("{} of {}", t.done, t.total)).font(body(12.0)).color(sub()));
        }
        if t.kind == crate::phone_ingest::KIND {
            ui.label(RichText::new("Keep the app open: the screen stays on, and Android pauses the job when you leave. New matches appear as they arrive.").font(body(12.0)).color(sub()));
            if t.cancel {
                ui.label(RichText::new("Stopping after this page…").font(body(12.0)).color(sub()));
            } else if ghost(ui, "Stop", lt()) {
                self.data.task.lock().unwrap().cancel = true;
            }
            return;
        }
        if ghost(ui, "Cancel", lt()) {
            self.data.task.lock().unwrap().cancel = true;
            matchhub::cancel::request();
        }
    }

    /// Home: the Tuesday update when it is due, its progress while it runs, and what the last one fetched.
    pub fn weekly_card(&mut self, ui: &mut Ui) {
        if crate::phone() {
            return self.phone_card(ui);
        }
        let t = self.data.task.lock().unwrap().clone();
        let due = self.weekly_due();
        let last = self.last_weekly();
        if !t.running && !due && t.summary.is_none() && last.is_none() {
            return;
        }
        let ctx = ui.ctx().clone();
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if t.running {
                self.task_progress(ui, &t);
            } else if due {
                ui.label(RichText::new("New weekend results").font(bold(13.0)).color(accent()));
                ui.label(RichText::new("Pull the Top 5 league matches played since your last update, plus any Champions League ties for the BVB tab. Champions League matches stay out of the league percentiles.").font(body(13.0)).color(fg()));
                if cta(ui, "Pull weekend matches", true) {
                    self.start_weekly(&ctx);
                }
            } else {
                ui.label(RichText::new("Weekend results").font(bold(13.0)).color(accent()));
                let when = last.map(|d| d.format("%a %-d %b").to_string()).unwrap_or_else(|| "never".into());
                ui.label(RichText::new(format!("Last pull {when}")).font(body(13.0)).color(fg()));
                if let Some(s) = &t.summary {
                    ui.label(RichText::new(s).font(body(12.0)).color(sub()));
                }
                ui.label(RichText::new("Next one is due on Tuesday").font(body(12.0)).color(sub()));
            }
            if let Some(e) = &t.error {
                ui.label(RichText::new(e.chars().take(200).collect::<String>()).font(body(12.0)).color(sub()));
            }
        });
    }

    /// The phone's own fetch: which leagues, how far back, the button, and how it is going.
    pub fn phone_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let t = self.data.task.lock().unwrap().clone();
        let have = self.phone_matches();
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if t.running {
                self.task_progress(ui, &t);
                return;
            }
            ui.label(RichText::new(match have {
                0 => "Get matches from WhoScored".to_string(),
                n => format!("{} on this phone", many(n, "league match")),
            }).font(semi(16.0)).color(fg()));
            let last = self.last_weekly().map(|d| format!("Last complete fetch {}. ", d.format("%a %-d %b"))).unwrap_or_default();
            ui.label(RichText::new(match have {
                0 => "The phone opens the match pages itself, newest first, and builds the reports.".to_string(),
                _ => format!("{last}Only new matches are downloaded."),
            }).font(body(13.0)).color(sub()));
            // which leagues and how far back: open for the first fetch, folded away afterwards
            let id = ui.scope_id().with("fetch_options");
            let mut open = have == 0 || ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            ui.add_space(4.0);
            let mut go = false;
            if have > 0 {
                ui.horizontal_wrapped(|ui| {
                    go = cta(ui, "Fetch new matches", true);
                    if ghost(ui, if open { "Close" } else { "Options" }, lt()) {
                        open = !open;
                        ui.data_mut(|d| d.insert_temp(id, open));
                    }
                });
            }
            if open {
                ui.label(RichText::new("Leagues").font(bold(12.0)).color(sub()));
                let all = matchhub::leagues::enabled();
                let mut picked: Vec<String> = crate::phone_ingest::chosen(&self.prefs.phone_leagues).into_iter().map(|l| l.slug).collect();
                let mut changed = false;
                let labels: Vec<(String, &str)> = all.iter().filter_map(|l| League::from_slug(&l.slug).map(|x| (l.slug.clone(), x.pill()))).collect();
                let names: Vec<&str> = labels.iter().map(|l| l.1).collect();
                // the last one stays: a run needs a league
                if let Some(i) = chip_row_on(ui, "phone_leagues", &names, &|i| picked.contains(&labels[i].0), BG_SURFACE) {
                    let slug = &labels[i].0;
                    if !picked.contains(slug) {
                        picked.push(slug.clone());
                        changed = true;
                    } else if picked.len() > 1 {
                        picked.retain(|s| s != slug);
                        changed = true;
                    }
                }
                if changed {
                    self.prefs.phone_leagues = if picked.len() == all.len() { vec![] } else { picked };
                    self.save_prefs();
                }
                ui.horizontal(|ui| {
                    for (recent, label) in [(false, "Whole season"), (true, "Last month")] {
                        if chip(ui, label, self.prefs.phone_recent == recent, lt()) && self.prefs.phone_recent != recent {
                            self.prefs.phone_recent = recent;
                            self.save_prefs();
                        }
                    }
                });
            }
            if have == 0 && !self.prefs.phone_recent {
                ui.label(RichText::new("A whole season of all five leagues is several hundred pages: use Wi-Fi and a charger. You can stop at any time and go on later.").font(body(12.0)).color(sub()));
            }
            if have == 0 {
                go = cta(ui, "Fetch matches", true);
            }
            if go {
                self.start_phone_fetch(&ctx);
            }
            if let Some(s) = &t.summary {
                ui.label(RichText::new(s).font(body(12.0)).color(sub()));
            }
            if let Some(e) = &t.error {
                ui.label(RichText::new(e.chars().take(300).collect::<String>()).font(body(12.0)).color(RATING_LOW));
            }
        });
    }

    /// Settings: where league data comes from and the buttons that fetch it.
    /// Settings card: import the box scores of past seasons (2000-01 onward) from football-data.co.uk.
    pub fn history_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let st = self.history_job.lock().unwrap().clone();
        if st.finished {
            self.history_job.lock().unwrap().finished = false;
            self.load_fresh(&ctx, false);
        }
        let seasons = self.data.all_seasons().len();
        ui.add_space(12.0);
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Historical seasons").font(bold(13.0)).color(accent()));
            ui.label(RichText::new("Final scores, half-time scores, shots, corners, fouls and cards of past seasons, from 2000-01, for the Top 5 leagues the source covers. League tables and team seasons then work across seasons; xG, PPDA and field tilt stay empty where no event data exists.").font(body(12.0)).color(sub()));
            ui.label(RichText::new(format!("{} in the tables", many(seasons, "season"))).font(semi(13.0)).color(fg()));
            if st.running {
                ui.add(egui::ProgressBar::new(if st.total > 0 { st.done as f32 / st.total as f32 } else { 0.0 }).fill(accent()).desired_height(6.0));
                ui.label(RichText::new(format!("Importing {} · {} of {} files", st.label, st.done, st.total)).font(body(12.0)).color(sub()));
                if ghost(ui, "Stop", lt()) {
                    self.history_job.lock().unwrap().cancel = true;
                }
                return;
            }
            if let Some(s) = &st.summary {
                ui.label(RichText::new(s).font(body(12.0)).color(sub()));
            }
            if let Some(e) = &st.error {
                ui.label(RichText::new(e.chars().take(240).collect::<String>()).font(body(12.0)).color(RATING_LOW));
            }
            if cta(ui, "Import history", true) {
                let last = crate::history_fetch::season_start_year(self.data.today());
                crate::history_fetch::spawn(crate::data::store_dir(&self.root, &self.data.mode), last, &self.history_job, &ctx);
            }
        });
    }

    /// Settings card: which public PPDA definition the numbers follow.
    pub fn ppda_card(&mut self, ui: &mut Ui) {
        use matchhub::derive::metrics::PpdaVariant;
        let cur = self.ppda_variant();
        ui.add_space(12.0);
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("PPDA definition").font(bold(13.0)).color(accent()));
            ui.label(RichText::new("PPDA divides opponent passes by your defensive actions in the pressing zone. Public definitions differ in which passes count, so the two never compare with each other.").font(body(12.0)).color(sub()));
            ui.horizontal(|ui| {
                for v in PpdaVariant::ALL {
                    if chip(ui, v.name(), v == cur, lt()) && v != cur {
                        self.prefs.ppda_variant = v.key().to_string();
                        self.save_prefs();
                        crate::library::set_ppda_variant(v);
                    }
                }
            });
            let now = self.ppda_variant();
            ui.label(RichText::new(format!("Active: {}.", now.label())).font(semi(13.0)).color(fg()));
            ui.label(RichText::new("Numbers on screen follow this choice at once. The footer of the PPDA boards names the definition a match was built with; matches built from now on use this one.").font(body(12.0)).color(sub()));
        });
    }

    /// Settings card under the league data card: fetch the club crests of the catalog (Transfermarkt images).
    pub fn crest_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let st = self.crest_job.lock().unwrap().clone();
        let on_device = matchhub::crests::count(&crate::crest_fetch::crest_dir(&self.root));
        ui.add_space(12.0);
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Club crests").font(bold(13.0)).color(accent()));
            ui.label(RichText::new("Missing crests download by themselves when the app starts, straight from Transfermarkt. A club without a crest shows a shield.").font(body(12.0)).color(sub()));
            ui.label(RichText::new(format!("{} on this device", many(on_device, "crest"))).font(semi(13.0)).color(fg()));
            if st.running {
                ui.add(egui::ProgressBar::new(0.0).animate(true).desired_height(6.0).fill(accent()));
                ui.label(RichText::new(format!("Fetching crests: {} clubs checked{}", st.clubs, if st.line.is_empty() { String::new() } else { format!(" · {}", st.line) })).font(body(12.0)).color(sub()));
                return;
            }
            if let Some(s) = &st.summary {
                ui.label(RichText::new(s).font(body(12.0)).color(sub()));
            }
            if let Some(e) = &st.error {
                ui.label(RichText::new(e.chars().take(240).collect::<String>()).font(body(12.0)).color(RATING_LOW));
            }
            if cta(ui, "Fetch crests", true) {
                crate::crest_fetch::spawn(&self.root, &self.data.mode, &self.crest_job, &ctx);
            }
        });
    }

    /// Settings card under the crests: player portraits, with the switch that keeps them off this device.
    pub fn portrait_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let (running, done, total, line, summary) = {
            let g = self.portrait_job.lock().unwrap();
            (g.running, g.done, g.total, g.line.clone(), g.summary.clone())
        };
        ui.add_space(12.0);
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Player portraits").font(bold(13.0)).color(accent()));
            ui.label(RichText::new("Pictures from TheSportsDB, Transfermarkt and Wikimedia Commons, your built matches and Dortmund first, one request every two seconds while the app is open. A player without a picture, or without a certain match, shows initials. The pictures stay on this device.").font(body(12.0)).color(sub()));
            let mut on = self.prefs.portraits;
            if switch(ui, &mut on, "Fetch player portraits") {
                self.prefs.portraits = on;
                self.portraits_for = None;
                self.portrait_job.lock().unwrap().stop = !on;
                self.save_prefs();
            }
            ui.label(RichText::new(format!("{} on this device", many(self.faces.count(), "portrait"))).font(semi(13.0)).color(fg()));
            if running {
                ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_height(6.0).fill(accent()));
                ui.label(RichText::new(format!("{done} of {total} · {line}")).font(body(12.0)).color(sub()));
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            } else if let Some(s) = summary {
                ui.label(RichText::new(s).font(body(12.0)).color(sub()));
            }
        });
    }

    pub fn league_data_card(&mut self, ui: &mut Ui) {
        if crate::phone() {
            return self.phone_card(ui);
        }
        let ctx = ui.ctx().clone();
        let t = self.data.task.lock().unwrap().clone();
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            #[cfg(not(target_os = "android"))]
            {
                ui.label(RichText::new("Source").font(bold(12.0)).color(sub()));
                ui.horizontal(|ui| {
                    for (mode, label) in [(crate::data::MODE_DOWNLOAD, "Download"), (crate::data::MODE_MAC, format!("Fetch on this {}", local_ingest::COMPUTER).as_str())] {
                        if chip(ui, label, self.data.mode == mode, lt()) && self.data.mode != mode && !t.running {
                            self.prefs.data_mode = mode.to_string();
                            self.save_prefs();
                            self.data.switch_mode(mode);
                        }
                    }
                });
            }
            let mac = self.data.mode == crate::data::MODE_MAC;
            let players = self.data.index.as_ref().map(|i| i.players.len()).unwrap_or(0);
            let matches = self.data.count_line().unwrap_or_else(|| "No matches yet".into());
            ui.label(RichText::new(if mac {
                format!("This {} fetches WhoScored with the Chrome that is installed, once a week or whenever you press the button. Everything stays in the app's data folder.", local_ingest::COMPUTER)
            } else {
                "League data is collected every night by the job in your repository, which publishes a catalog of the Top 5 leagues and the Champions League (for the BVB tab) plus a season scouting index to the data-catalog branch. This device only downloads it: the repository is filled in above, so just add your GitHub token under Scrape relay. To use matches fetched on this computer, pick the other source.".to_string()
            }).font(body(12.0)).color(sub()));
            ui.label(RichText::new(format!("{matches} · {}", many(players, "league player"))).font(semi(13.0)).color(fg()));
            if t.running {
                self.task_progress(ui, &t);
                return;
            }
            if let Some(s) = &t.summary {
                ui.label(RichText::new(s).font(body(12.0)).color(sub()));
            }
            if let Some(e) = &t.error {
                ui.label(RichText::new(e.chars().take(240).collect::<String>()).font(body(12.0)).color(sub()));
            }
            if mac {
                let st = crate::local_ingest::status_soon(&self.root);
                ui.label(RichText::new(&st.message).font(body(12.0)).color(sub()));
                if !st.ready && st.chrome && st.scripts.is_some() && ghost(ui, "Set up", lt()) {
                    let Some(task) = ({
                        let mut g = self.data.task.lock().unwrap();
                        if g.running { None } else { *g = crate::data::Task { running: true, kind: "setup".into(), ..Default::default() }; Some(self.data.task.clone()) }
                    }) else { return };
                    let (root, c2) = (self.root.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let r = crate::local_ingest::setup(&root, &task, &c2);
                        let mut g = task.lock().unwrap();
                        g.running = false;
                        match r {
                            Ok(()) => g.summary = Some("Setup finished".into()),
                            Err(e) => g.error = Some(format!("{e:#}")),
                        }
                        c2.request_repaint();
                    });
                }
                if st.ready && cta(ui, "Fetch new matches now", true) {
                    self.start_weekly(&ctx);
                }
            } else {
                // on a computer the update and its two larger sisters stand on one line
                let jobs = |s: &mut App, ui: &mut Ui| {
                    if cta(ui, "Update now (new matches)", true) {
                        s.start_weekly(&ctx);
                    }
                    if ghost(ui, "Download season files", lt()) {
                        s.refresh_data(&ctx);
                    }
                    if s.data.catalog.is_some() && ghost(ui, "Download all matches", lt()) {
                        s.download_all(&ctx);
                    }
                };
                if ui.available_width() >= 560.0 {
                    ui.horizontal(|ui| jobs(self, ui));
                } else {
                    jobs(self, ui);
                }
            }
            let last = self.last_weekly().map(|d| d.format("%a %-d %b %Y").to_string()).unwrap_or_else(|| "never".into());
            ui.label(RichText::new(format!("Last weekly update: {last}")).font(body(12.0)).color(sub()));
        });
    }

    // ------------------------------------------------------------------ league scout

    pub fn scout_screen(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Explore", "Scout") {
                self.back();
            }
            ScrollArea::vertical().id_salt("scout").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                self.scout_view(ui);
                ui.add_space(24.0);
            });
        });
    }

    fn scout_chips(ui: &mut Ui, id: &str, labels: &[&str], cur: &mut usize) {
        let now = *cur;
        if let Some(i) = chip_row(ui, id, labels, &|i| i == now) {
            *cur = i;
        }
    }

    /// Filters and the sortable leaderboard.
    pub fn scout_view(&mut self, ui: &mut Ui) {
        if self.class != crate::layout::Class::Compact {
            return self.scout_view_wide(ui);
        }
        let Some(ix) = self.data.scout_index() else {
            ui.add_space(24.0);
            ui.label(RichText::new("No scouting data yet").font(head(26.0)).color(TEXT_PRIMARY));
            let running = self.data.task.lock().unwrap().running;
            let err = self.data.task.lock().unwrap().error.clone();
            ui.label(RichText::new(if running { "Loading…".to_string() } else { err.unwrap_or_else(|| if crate::phone() { "Fetch matches first: the season figures are made from them" } else { "The nightly job has not published a scouting index yet" }.into()) }).font(body(13.0)).color(TEXT_SECONDARY));
            if !running && ghost(ui, if crate::phone() { "Fetch matches" } else { "Try again" }, true) {
                let ctx = ui.ctx().clone();
                self.refresh_data(&ctx);
            }
            return;
        };
        let mut league_labels: Vec<&str> = vec!["All 5"];
        league_labels.extend(League::TOP5.iter().map(|l| l.pill()));
        let mut role_labels: Vec<&str> = vec!["All"];
        role_labels.extend(ScoutRole::ALL.iter().map(|r| r.label()));
        let min_labels: Vec<String> = self.data.minutes().iter().map(|m| format!("{m:.0}'")).collect();
        let min_refs: Vec<&str> = min_labels.iter().map(|s| s.as_str()).collect();

        ui.add_space(4.0);
        Self::search_box(ui, &mut self.data.s_query, "Player or club", true);
        ui.add_space(8.0);
        ui.label(RichText::new("League").font(bold(12.0)).color(TEXT_SECONDARY));
        Self::scout_chips(ui, "league", &league_labels, &mut self.data.s_league);
        ui.label(RichText::new("Role").font(bold(12.0)).color(TEXT_SECONDARY));
        Self::scout_chips(ui, "role", &role_labels, &mut self.data.s_role);
        ui.label(RichText::new("Minimum minutes").font(bold(12.0)).color(TEXT_SECONDARY));
        Self::scout_chips(ui, "min", &min_refs, &mut self.data.s_min);

        let rows = self.data.leaderboard_order();
        let total = rows.len();
        ui.add_space(8.0);
        ui.label(RichText::new(format!("{} · {} · per 90", many(total, "player"), ix.season)).font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(8.0);
        if rows.is_empty() {
            ui.label(RichText::new("No players match these filters").font(body(13.0)).color(TEXT_PRIMARY));
            return;
        }
        let shown = self.data.s_rows.min(total);
        // table geometry grows with the text size so names, clubs and badges never collide
        let k = (text_scale_pct() as f32 / 100.0).max(1.0);
        let (row_h, name_w, cell_w) = (ROW_H * k, NAME_W * k.sqrt(), CELL_W * k.sqrt());
        let (bw, bh) = (30.0 * k, 18.0 * k);
        let mut open: Option<u64> = None;
        let mut sort_to: Option<usize> = None;
        // header: the sticky name cell, then the sortable figure columns
        // the league stands under the name with the club, so the figures begin at once
        let min_w = 56.0 * k.sqrt();
        let right_w = min_w + cell_w * COLUMNS.len() as f32;
        // two parts placed by hand at the same top edge, so the sticky name column and the scrolling
        // figures stay on the same row lines whatever the scroll area adds around itself
        let top_left = ui.cursor().min;
        let avail_w = ui.available_width();
        let total_h = 40.0 + shown as f32 * row_h;
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(top_left, Vec2::new(name_w, total_h))));
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(top_left.x + name_w, top_left.y), Vec2::new((avail_w - name_w).max(60.0), total_h + 24.0))));
        {
            let ui = &mut lui;
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.vertical(|ui| {
                ui.set_width(name_w);
                let (r, _) = ui.allocate_exact_size(Vec2::new(name_w, 40.0), Sense::hover());
                ui.painter().text(egui::pos2(r.left() + 4.0, r.center().y), egui::Align2::LEFT_CENTER, "Player", semi(12.0), TEXT_SECONDARY);
                for (zi, p) in rows.iter().take(shown).map(|i| &ix.players[*i]).enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(name_w, row_h), Sense::click());
                    zebra(ui, r, zi);
                    let pt = ui.painter();
                    pt.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
                    let g = one_line(ui, &p.short, semi(13.0), TEXT_PRIMARY, name_w - bw - 10.0);
                    pt.galley(egui::pos2(r.left() + 4.0, r.top() + row_h * 0.12), g, TEXT_PRIMARY);
                    let lg = League::from_slug(&p.league).map(|l| l.pill()).unwrap_or("");
                    let under = if self.data.s_league == 0 && !lg.is_empty() { format!("{} · {lg}", p.team) } else { p.team.clone() };
                    let g2 = one_line(ui, &under, body(11.0), TEXT_SECONDARY, name_w - 8.0);
                    pt.galley(egui::pos2(r.left() + 4.0, r.top() + row_h * 0.56), g2, TEXT_SECONDARY);
                    // role badge
                    let br = egui::Rect::from_min_size(egui::pos2(r.right() - bw - 4.0, r.top() + row_h * 0.14), Vec2::new(bw, bh));
                    pt.rect_filled(br, bh / 2.0, BG_SIDEBAR);
                    pt.text(br.center(), egui::Align2::CENTER_CENTER, role_label(p.role), semi(11.0), accent());
                    if resp.clicked() {
                        open = Some(p.id);
                    }
                }
            });
        }
        {
            let ui = &mut rui;
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::horizontal().id_salt("scout_table").content_margin(egui::Margin::ZERO).auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(min_w, 40.0), Sense::hover());
                        ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, "Min", semi(12.0), TEXT_SECONDARY);
                        for (k, (head_label, _)) in COLUMNS.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(cell_w, 40.0), Sense::click());
                            let on = self.data.s_sort == k;
                            let arrow = if on { if self.data.s_desc { crate::icon::CARET_DOWN } else { crate::icon::CARET_UP } } else { "" };
                            ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{head_label}{arrow}"), semi(12.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                            if on {
                                // the signature tick marks what is current: here, the column the table is sorted by
                                ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.right() - 24.0, r.bottom() - 2.0), Vec2::new(16.0, 2.0)), 1.0, accent());
                            }
                            if resp.clicked() {
                                sort_to = Some(k);
                            }
                        }
                    });
                    for (zi, p) in rows.iter().take(shown).map(|i| &ix.players[*i]).enumerate() {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(min_w, row_h), Sense::click());
                            zebra(ui, egui::Rect::from_min_size(r.min, Vec2::new(right_w, row_h)), zi);
                            ui.painter().line_segment([r.left_bottom(), egui::pos2(r.left() + right_w, r.bottom())], Stroke::new(1.0, BORDER_SUBTLE));
                            ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{:.0}", p.minutes), fig(15.0), TEXT_PRIMARY);
                            if resp.clicked() {
                                open = Some(p.id);
                            }
                            for (k2, (_head_label, metric)) in COLUMNS.iter().enumerate() {
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(cell_w, row_h), Sense::click());
                                let pt = ui.painter();
                                pt.text(egui::pos2(r.right() - 8.0, r.top() + row_h * 0.36), egui::Align2::RIGHT_CENTER, format_metric(metric, p.value(metric)), fig(15.0), TEXT_PRIMARY);
                                // one percentile badge leads (the first metric); the rest are quiet meta text
                                let pc = p.percentile_of(metric);
                                if k2 == 0 {
                                    let br = egui::Rect::from_min_size(egui::pos2(r.right() - 8.0 - 32.0 * k, r.top() + row_h * 0.62), Vec2::new(32.0 * k, 16.0 * k));
                                    pt.rect_filled(br, crate::style::TAG_RADIUS as f32 * k, alpha(rating_col(pc), 38));
                                    pt.text(br.center(), egui::Align2::CENTER_CENTER, format!("{pc:.0}"), semi(11.0), rating_col(pc));
                                } else {
                                    pt.text(egui::pos2(r.right() - 8.0, r.top() + row_h * 0.76), egui::Align2::RIGHT_CENTER, format!("{pc:.0}"), semi(11.0), TEXT_MUTED);
                                }
                                if resp.clicked() {
                                    open = Some(p.id);
                                }
                            }
                        });
                    }
                });
            });
        }
        ui.allocate_rect(egui::Rect::from_min_size(top_left, Vec2::new(avail_w, total_h)), Sense::hover());
        if shown < total {
            ui.add_space(8.0);
            if ghost(ui, &format!("Show more ({} left)", total - shown), true) {
                self.data.s_rows += 40;
            }
        }
        if let Some(k) = sort_to {
            if self.data.s_sort == k {
                self.data.s_desc = !self.data.s_desc;
            } else {
                self.data.s_sort = k;
                self.data.s_desc = true;
            }
        }
        if let Some(id) = open {
            self.push(Screen::ScoutPlayer(id));
        }
    }

    /// League scout on a computer: filters in a panel on the left, every column of the leaderboard on the right.
    fn scout_view_wide(&mut self, ui: &mut Ui) {
        let Some(ix) = self.data.scout_index() else {
            ui.add_space(24.0);
            ui.label(RichText::new("No scouting data yet").font(head(26.0)).color(TEXT_PRIMARY));
            let (running, err) = {
                let t = self.data.task.lock().unwrap();
                (t.running, t.error.clone())
            };
            ui.label(RichText::new(if running { "Loading…".to_string() } else { err.unwrap_or_else(|| if crate::phone() { "Fetch matches first: the season figures are made from them" } else { "The nightly job has not published a scouting index yet, or this computer has not fetched one" }.into()) }).font(body(13.0)).color(TEXT_SECONDARY));
            if !running && ghost(ui, if crate::phone() { "Fetch matches" } else { "Try again" }, true) {
                let ctx = ui.ctx().clone();
                self.refresh_data(&ctx);
            }
            return;
        };
        let mut league_labels: Vec<&str> = vec!["All 5"];
        league_labels.extend(League::TOP5.iter().map(|l| l.pill()));
        let mut role_labels: Vec<&str> = vec!["All"];
        role_labels.extend(ScoutRole::ALL.iter().map(|r| r.label()));
        let min_labels: Vec<String> = self.data.minutes().iter().map(|m| format!("{m:.0}'")).collect();
        let min_refs: Vec<&str> = min_labels.iter().map(|s| s.as_str()).collect();
        let mut open: Option<u64> = None;
        let mut sort_to: Option<usize> = None;
        // filters in two rows above the table: search, role and minutes, then the league strip
        ui.horizontal(|ui| {
            let tight = ui.available_width() < 1040.0;
            ui.spacing_mut().item_spacing.x = if tight { 8.0 } else { 16.0 };
            ui.allocate_ui_with_layout(Vec2::new(if tight { 200.0 } else { 300.0 }, 48.0), Layout::top_down(egui::Align::Min), |ui| {
                Self::search_box(ui, &mut self.data.s_query, "Player or club", true);
            });
            ScrollArea::horizontal().id_salt("scout_role_row").auto_shrink([true, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, l) in role_labels.iter().enumerate() {
                        if chip(ui, l, self.data.s_role == i, true) {
                            self.data.s_role = i;
                        }
                    }
                    ui.add_space(if tight { 4.0 } else { 16.0 });
                    ui.label(RichText::new("Minutes").font(bold(12.0)).color(TEXT_SECONDARY));
                    for (i, l) in min_refs.iter().enumerate() {
                        if chip(ui, l, self.data.s_min == i, true) {
                            self.data.s_min = i;
                        }
                    }
                });
            });
        });
        Self::scout_chips(ui, "league", &league_labels, &mut self.data.s_league);
        let h = ui.available_height();
        let table_w = ui.available_width();
        let rows = self.data.leaderboard_order();
        let total = rows.len();
        ui.label(RichText::new(format!("{} · {} · per 90", many(total, "player"), ix.season)).font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(6.0);
        if rows.is_empty() {
            ui.label(RichText::new("No players match these filters").font(body(13.0)).color(TEXT_PRIMARY));
        } else {
            // as many figure columns as fit at a readable width; the rest of the room goes to names and clubs
            let (fixed, metric_w) = (220.0 + 170.0 + 130.0 + 64.0, 112.0);
            let n = (((table_w - fixed) / metric_w).floor() as usize).clamp(2, COLUMNS_WIDE.len());
            let cols = &COLUMNS_WIDE[..n];
            let extra = (table_w - fixed - metric_w * n as f32).max(0.0);
            let mut widths: Vec<f32> = vec![220.0 + extra * 0.5, 170.0 + extra * 0.5, 130.0, 64.0];
            widths.extend(std::iter::repeat(metric_w).take(n));
            let (head_h, row_h) = (40.0, 52.0);
            let (hr, _) = ui.allocate_exact_size(Vec2::new(table_w, head_h), Sense::hover());
            let mut x = hr.left();
            for (i, l) in ["Player", "Club", "League", "Min"].iter().enumerate() {
                let right = i == 3;
                ui.painter().text(egui::pos2(if right { x + widths[i] - 8.0 } else { x + 8.0 }, hr.center().y), if right { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER }, *l, semi(12.0), TEXT_SECONDARY);
                x += widths[i];
            }
            for (j, (label, _)) in cols.iter().enumerate() {
                let w = widths[4 + j];
                let cell = egui::Rect::from_min_size(egui::pos2(x, hr.top()), Vec2::new(w, head_h));
                let resp = ui.interact(cell, ui.scope_id().with(("sort", j)), Sense::click());
                let on = self.data.s_sort == j;
                let arrow = if on { if self.data.s_desc { crate::icon::CARET_DOWN } else { crate::icon::CARET_UP } } else { "" };
                ui.painter().text(egui::pos2(x + w - 8.0, hr.center().y), egui::Align2::RIGHT_CENTER, format!("{label}{arrow}"), semi(12.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                if resp.clicked() {
                    sort_to = Some(j);
                }
                x += w;
            }
            ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            ScrollArea::vertical().id_salt("scout_rows").max_height((h - 90.0).max(200.0)).show_rows(ui, row_h, total, |ui, range| {
                ui.set_width(table_w);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (zi, p) in rows.iter().map(|i| &ix.players[*i]).enumerate().skip(range.start).take(range.len()) {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(table_w, row_h), Sense::click());
                    zebra(ui, r, zi);
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 0.0, BG_HOVER);
                    }
                    let pt = ui.painter().clone();
                    pt.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
                    let mut x = r.left();
                    // the portrait before the name
                    const AV: f32 = 38.0;
                    let g = one_line(ui, &p.name, semi(14.5), TEXT_PRIMARY, widths[0] - 56.0 - AV);
                    self.avatar(ui, egui::pos2(x + 8.0 + 15.0, r.center().y), (row_h - 8.0).min(30.0), p.id, &p.name);
                    let gw = g.size().x;
                    pt.galley(egui::pos2(x + 8.0 + AV, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                    let br = egui::Rect::from_min_size(egui::pos2(x + 8.0 + AV + gw + 8.0, r.center().y - 9.0), Vec2::new(30.0, 18.0));
                    pt.rect_filled(br, 9.0, BG_CONTROL);
                    pt.text(br.center(), egui::Align2::CENTER_CENTER, role_label(p.role), semi(11.0), accent());
                    if let Some((st, ch)) = self.availability_of(p) {
                        if AV + gw + 8.0 + 30.0 + 8.0 + 70.0 < widths[0] {
                            paint_status(&pt, egui::pos2(br.right() + 6.0, r.center().y), &st, ch);
                        }
                    }
                    x += widths[0];
                    let crest_r = egui::Rect::from_min_size(egui::pos2(x + 8.0, r.center().y - 10.0), Vec2::splat(20.0));
                    {
                        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(crest_r));
                        self.club_crest_in(&mut cui, &p.team, matchhub::crests::country_of_slug(&p.league), 20.0);
                    }
                    let g = one_line(ui, &p.team, body(13.0), TEXT_SECONDARY, widths[1] - 40.0);
                    pt.galley(egui::pos2(x + 34.0, r.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                    x += widths[1];
                    let lg = League::from_slug(&p.league).map(|l| l.pill()).unwrap_or("");
                    let g = one_line(ui, lg, body(13.0), TEXT_SECONDARY, widths[2] - 12.0);
                    pt.galley(egui::pos2(x + 8.0, r.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                    x += widths[2];
                    pt.text(egui::pos2(x + widths[3] - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{:.0}", p.minutes), fig(15.0), TEXT_PRIMARY);
                    x += widths[3];
                    for (j, (_, metric)) in cols.iter().enumerate() {
                        let w = widths[4 + j];
                        let pc = p.percentile_of(metric);
                        // the first metric leads with its percentile badge; the others are quiet numbers
                        let right = if j == 0 {
                            let br = egui::Rect::from_min_size(egui::pos2(x + w - 8.0 - 32.0, r.center().y - 9.0), Vec2::new(32.0, 18.0));
                            pt.rect_filled(br, crate::style::TAG_RADIUS as f32, alpha(rating_col(pc), 38));
                            pt.text(br.center(), egui::Align2::CENTER_CENTER, format!("{pc:.0}"), semi(11.0), rating_col(pc));
                            br.left() - 8.0
                        } else {
                            pt.text(egui::pos2(x + w - 8.0, r.center().y + 7.0), egui::Align2::RIGHT_CENTER, format!("{pc:.0}"), semi(11.0), TEXT_MUTED);
                            x + w - 8.0
                        };
                        pt.text(egui::pos2(right, r.center().y - if j == 0 { 0.0 } else { 6.0 }), egui::Align2::RIGHT_CENTER, format_metric(metric, p.value(metric)), fig(15.0), TEXT_PRIMARY);
                        x += w;
                    }
                    if resp.clicked() {
                        open = Some(p.id);
                    }
                }
            });
        }
        if let Some(j) = sort_to {
            if self.data.s_sort == j {
                self.data.s_desc = !self.data.s_desc;
            } else {
                self.data.s_sort = j;
                self.data.s_desc = true;
            }
        }
        if let Some(id) = open {
            self.push(Screen::ScoutPlayer(id));
        }
    }

    // ------------------------------------------------------------------ one player's season

    pub fn scout_player(&mut self, ui: &mut Ui, id: u64) {
        self.in_column(ui, 1280.0, |s, ui| s.scout_player_inner(ui, id));
    }

    fn scout_player_inner(&mut self, ui: &mut Ui, id: u64) {
        let comp = self.data.scout_competition();
        let Some(ix) = self.data.scout_index() else {
            self.back();
            return;
        };
        let Some(row) = ix.find(id).cloned() else {
            self.back();
            return;
        };
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Player", &row.name) {
                self.back();
            }
            ScrollArea::vertical().id_salt("scout_player").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                let narrow = ui.available_width() < 560.0;
                if narrow && ghost(ui, "Compare player", true) {
                    self.compare_scout_player(&ix, &row);
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                    self.avatar(ui, r.center(), 72.0, row.id, &row.name);
                    self.club_crest_in(ui, &row.team, matchhub::crests::country_of_slug(&row.league), 44.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&row.team).font(head(19.0)).color(TEXT_PRIMARY));
                        ui.label(RichText::new(League::from_slug(&row.league).map(|l| l.name()).unwrap_or(&row.league)).font(body(12.0)).color(TEXT_SECONDARY));
                        // free licences ask for the name of the photographer
                        if let Some((who, lic)) = self.faces.find(row.id, &row.name).and_then(|p| p.author.as_ref().zip(p.licence.as_ref())) {
                            ui.label(RichText::new(format!("Photo: {who}, {lic}, Wikimedia Commons, cropped")).font(body(11.0)).color(TEXT_MUTED));
                        }
                    });
                    if !narrow {
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if ghost(ui, "Compare player", true) {
                                self.compare_scout_player(&ix, &row);
                            }
                        });
                    }
                });
                if let Some((st, ch)) = self.availability_of(&row) {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        status_badge(ui, &st, ch);
                        if let Some(n) = self.data.feeds.as_ref().and_then(|f| f.availability(row.id, &row.name, &matchhub::entities::entities().club_key(&row.team, Some("England")))).map(|a| a.news.clone()).filter(|n| !n.is_empty()) {
                            ui.add(egui::Label::new(RichText::new(n).font(body(12.0)).color(TEXT_SECONDARY)).truncate());
                        }
                    });
                }
                ui.add_space(8.0);
                let sc: Arc<matchhub::render::svg::Scene> = self.data.scout_scene(comp, &ix, &row, &accent_hex());
                let w = ui.available_width();
                if w >= 820.0 {
                    super::card_columns(ui, &sc, [None, None]);
                    ui.add_space(24.0);
                    return;
                }
                let (rect, _) = ui.allocate_exact_size(Vec2::new(w, w * sc.h / sc.w), Sense::hover());
                let tile = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                crate::scene::paint(&tile, rect, &sc, &crate::scene::PaintOpts { anim: None, hidden: None, selected: None, thumb: false, crests: [None, None] });
                ui.painter().rect_stroke(rect, CARD_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
                ui.add_space(24.0);
            });
        });
    }

    /// Opens Compare in Players mode with this scout player on the left and the strongest same-role
    /// player of another league on the right.
    pub fn compare_scout_player(&mut self, ix: &ScoutIndex, row: &ScoutPlayerRow) {
        let rival = ix.players.iter().filter(|p| p.id != row.id && p.role == row.role && p.league != row.league && p.minutes >= ix.pool_minutes).max_by(|a, b| a.minutes.partial_cmp(&b.minutes).unwrap()).map(|p| p.id);
        self.compare.players_mode = true;
        self.compare.pl_left = Some((SCOUT_KEY, row.id));
        self.compare.pl_right = rival.map(|id| (SCOUT_KEY, id));
        self.push(Screen::Compare);
    }
}

/// Match index used in the Compare selection for players that come from the scouting index.
pub const SCOUT_KEY: usize = usize::MAX;
