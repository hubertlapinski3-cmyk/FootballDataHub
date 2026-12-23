//! The match hub: one screen that answers "what happened in this match" in six cards, then lets the eye
//! go to the three pitches on the right.
//!
//! Every figure is read from the built match: `summary.json` (score, xG, PPDA, box entries, goals, players)
//! and `analysis.json` (momentum, box-entry lanes). The three right-hand pitches and the cumulative xG
//! steps are drawn from the match packet, which the data store still holds; when the packet is missing those
//! elements are left out rather than faked.

use super::boards_by_section;
use crate::library;
use crate::style::*;
use crate::{App, Screen};
use egui::{Align, Color32, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use matchhub::model::{Kind, Match, ShotOutcome};
use std::sync::Arc;

/// Everything the hub reads for one match, loaded once and kept beside the built report.
#[derive(Default, Clone)]
pub struct HubData {
    /// `analysis.json`: momentum, the box-entry list with its lanes, the goal chains.
    pub analysis: Option<serde_json::Value>,
    /// the packet: shot positions, xG, entry points, goal-chain coordinates.
    pub packet: Option<Arc<Match>>,
}

impl App {
    /// The hub. Wide windows get two columns; Regular and Compact stack the same cards in one.
    pub fn hub(&mut self, ui: &mut Ui, m: usize) {
        if m >= self.lib.entries.len() {
            self.go_home();
            return;
        }
        self.hub_load(m);
        let e = self.lib.entries[m].clone();
        let s = e.s.clone();
        let top = format!("{} · {}", if s.competition.is_empty() { "Match" } else { &s.competition }, s.date);
        let band = egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 6));
        band.show(ui, |ui| {
            if hub_top_bar(ui, &top, Some("Full match")) {
                self.back();
            }
            ScrollArea::vertical().id_salt("hub").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(12.0);
                let wide = self.class == crate::layout::Class::Wide;
                let has_packet = self.hub_data.as_ref().map(|d| d.1.packet.is_some()).unwrap_or(false);
                // two columns need room for both: a narrow Wide window stacks the same cards instead of
                // pushing the right column off the edge
                let avail = ui.available_width();
                let right_w = (avail * 0.32).clamp(320.0, 392.0);
                let gap = 20.0;
                let left_w = avail - right_w - gap;
                if wide && has_packet && left_w >= 560.0 {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(left_w);
                            pane_spacing(ui);
                            ui.set_max_width(left_w);
                            self.hub_left(ui, m, &e);
                        });
                        ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(right_w);
                            pane_spacing(ui);
                            ui.set_max_width(right_w);
                            self.hub_right(ui, m, &e);
                        });
                    });
                } else {
                    self.hub_left(ui, m, &e);
                    if has_packet {
                        self.hub_right(ui, m, &e);
                    }
                }
                ui.add_space(28.0);
            });
        });
    }

    /// The chip in the header card: the first report section this match has, with its board number.
    fn hub_section_chip(&self, e: &Arc<library::Entry>) -> Option<String> {
        let sections = boards_by_section(e);
        let first = sections.first().map(|(name, _)| name.clone()).filter(|n| !n.is_empty())?;
        Some(format!("{first} · No. 01"))
    }

    /// Load the analysis and the packet of a match once; both are read from disk, nothing is recomputed.
    fn hub_load(&mut self, m: usize) {
        if self.hub_data.as_ref().map(|d| d.0) == Some(m) {
            return;
        }
        let dir = self.lib.entries[m].dir.clone();
        let id = self.lib.entries[m].s.id.clone();
        let analysis = std::fs::read_to_string(dir.join("analysis.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
        let packet = self.hub_packet(&id);
        self.hub_data = Some((m, Arc::new(HubData { analysis, packet })));
    }

    /// The match packet from the data store, when it is still on the device.
    fn hub_packet(&self, id: &str) -> Option<Arc<Match>> {
        let cat = self.data.catalog.clone()?;
        for l in &cat.leagues {
            if let Some(cm) = l.matches.iter().find(|x| x.id == id) {
                let path = self.data.store.cached_packet(cm)?;
                return matchhub::catalog::read_packet(&path).ok().map(Arc::new);
            }
        }
        None
    }

    fn hub_side(&self) -> Arc<HubData> {
        self.hub_data.as_ref().map(|d| d.1.clone()).unwrap_or_default()
    }

    // ---------------------------------------------------------------- left column
    fn hub_left(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let s = e.s.clone();
        self.hub_header(ui, m, e);
        ui.add_space(14.0);
        self.hub_narrative(ui, m, &s);
        ui.add_space(14.0);
        self.hub_metrics(ui, m, &s);
        ui.add_space(14.0);
        self.hub_chart(ui, &s);
        ui.add_space(14.0);
        self.hub_players(ui, m, e);
        #[cfg(not(target_os = "android"))]
        {
            ui.add_space(14.0);
            self.recap_video_card(ui, e);
        }
    }

    /// The recap video: this match as a short: tactics board, then 3D finishes (video/, rendered on this computer).
    #[cfg(not(target_os = "android"))]
    fn recap_video_card(&mut self, ui: &mut Ui, e: &Arc<library::Entry>) {
        use crate::recap_video::{self, Format};
        let ctx = ui.ctx().clone();
        let id = e.s.id.clone();
        let st = self.recap_job.lock().unwrap().clone();
        let mine = st.match_id == id;
        card(false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, "RECAP VIDEO");
            ui.label(RichText::new("This match as a short: each big moment built up on a tactics board, then the finish in 3D with cartoon players, a replay, the celebration, and stadium sound and music. Runs and dives are reconstructed from the event data. It renders on this computer.").font(body(12.0)).color(sub()));
            if mine && st.running {
                ui.add(egui::ProgressBar::new(st.frac).animate(st.frac == 0.0).desired_height(6.0).fill(accent()));
                ui.label(RichText::new(&st.line).font(body(12.0)).color(sub()));
                if ghost(ui, "Cancel", false) {
                    self.recap_job.lock().unwrap().cancel = true;
                }
                return;
            }
            if mine {
                if let Some(err) = &st.error {
                    ui.label(RichText::new(err.chars().take(300).collect::<String>()).font(body(12.0)).color(RATING_LOW));
                }
                if let Some(p) = &st.done {
                    ui.label(RichText::new(format!("Saved {}", p.display())).font(semi(12.0)).color(fg()));
                    ui.horizontal(|ui| {
                        if cta(ui, "Play video", true) {
                            recap_video::play(p);
                        }
                        if ghost(ui, "Show in folder", false) {
                            crate::screens::reveal_in_file_manager(p);
                        }
                    });
                }
            }
            let busy = st.running;
            let mut fmt = if mine { st.format } else { Format::Vertical };
            ui.horizontal(|ui| {
                for (f, label) in [(Format::Vertical, "Vertical 9:16"), (Format::Wide, "Wide 16:9")] {
                    if chip(ui, label, fmt == f, false) && !busy {
                        fmt = f;
                        let mut g = self.recap_job.lock().unwrap();
                        g.format = f;
                        g.match_id = id.clone();
                    }
                }
            });
            if let Some(why) = recap_video::missing_once() {
                ui.label(RichText::new(why).font(body(12.0)).color(sub()));
                return;
            }
            if busy {
                ui.label(RichText::new("Another recap video is rendering.").font(body(12.0)).color(sub()));
            } else if cta(ui, "Make recap video", true) {
                let packet = self.hub_packet_path(&id);
                recap_video::spawn(&self.root, &id, &e.dir, packet, fmt, &self.recap_job, &ctx);
            }
        });
    }

    /// The packet file of a match in the data store, when it is on the device.
    #[cfg(not(target_os = "android"))]
    fn hub_packet_path(&self, id: &str) -> Option<std::path::PathBuf> {
        let cat = self.data.catalog.clone()?;
        cat.leagues.iter().find_map(|l| l.matches.iter().find(|x| x.id == id)).and_then(|cm| self.data.store.cached_packet(cm))
    }

    /// Card 01: crests, the two names in their team colours, the score, and who scored when.
    /// Narrow windows shrink the type and move the section chip to its own row, so both names survive.
    fn hub_header(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let s = e.s.clone();
        let scope_chip = self.hub_section_chip(e);
        let (hc, ac) = (series_a(), series_b());
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.spacing_mut().item_spacing.x = 0.0;
            let narrow = w < 560.0;
            let roomy = w >= 640.0;
            let name_font = head(if narrow { 20.0 } else if roomy { 32.0 } else { 26.0 });
            let row_h = if roomy { 76.0 } else { 52.0 };
            let score_w = ((s.score[0].to_string().len() + s.score[1].to_string().len()) as f32 * if roomy { 26.0 } else { 13.0 } + 42.0).clamp(88.0, 180.0);
            let crest = if narrow { 26.0 } else if roomy { 56.0 } else { 34.0 };
            let dot = if narrow { 8.0 } else { 10.0 };
            // the chip only shares the row when there is room for it beside both names
            let chip_text_w = scope_chip.as_ref().map(|c| c.chars().count() as f32 * 6.4 + 34.0).unwrap_or(0.0);
            let chip_inline = scope_chip.is_some() && w >= 640.0 && (w - chip_text_w.min(w * 0.34) - score_w) * 0.5 >= 132.0;
            let chip_w = if chip_inline { chip_text_w.min(w * 0.34) } else { 0.0 };
            let side_w = ((w - score_w - chip_w) * 0.5).max(0.0);
            // a name that cannot fit even as its short form is truncated by the label, never cropped by the card
            let name = |full: &str, short: &str| -> String {
                if side_w >= 108.0 {
                    full.to_string()
                } else if short.is_empty() {
                    full.to_string()
                } else {
                    short.to_string()
                }
            };
            ui.horizontal(|ui| {
                seg(ui, side_w, row_h, Layout::left_to_right(Align::Center), |ui| {
                    dot_n(ui, dot, hc);
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(name(&s.home, &s.home_short)).font(name_font.clone()).color(hc)).truncate());
                    ui.add_space(6.0);
                    self.crest(ui, m, 0, crest);
                });
                seg(ui, score_w, row_h, Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{}:{}", s.score[0], s.score[1])).font(head(if narrow { 30.0 } else if roomy { 68.0 } else { 40.0 })).color(TEXT_PRIMARY));
                });
                seg(ui, side_w, row_h, Layout::right_to_left(Align::Center), |ui| {
                    // right-to-left, so the name goes in first: crest, dot, name on screen
                    ui.add(egui::Label::new(RichText::new(name(&s.away, &s.away_short)).font(name_font.clone()).color(ac)).truncate());
                    ui.add_space(6.0);
                    dot_n(ui, dot, ac);
                    ui.add_space(6.0);
                    self.crest(ui, m, 1, crest);
                });
                if chip_inline {
                    if let Some(c) = scope_chip.as_deref() {
                        seg(ui, chip_w, row_h, Layout::right_to_left(Align::Center), |ui| pill(ui, c));
                    }
                }
            });
            if !chip_inline {
                if let Some(c) = scope_chip.as_deref() {
                    // its own row under the score, right aligned, so it can never be cut by the card edge
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let cw = (c.chars().count() as f32 * 6.4 + 34.0).min(w);
                        ui.add_space((w - cw).max(0.0));
                        pill(ui, c);
                    });
                }
            }
            if !s.goals.is_empty() {
                // the warm rule between the score and the scorers, the way the mockup sets it
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(w, 10.0), Sense::hover());
                let y = r.center().y;
                ui.painter().line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], Stroke::new(1.0, BORDER_SUBTLE));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    for (side, _min, text) in &s.goals {
                        ui.label(RichText::new(text).font(semi(13.0)).color(if *side == 0 { hc } else { ac }));
                    }
                });
            }
        });
    }

    /// Card 02: the headline, its caption, and the box-entry funnel with the conversion.
    fn hub_narrative(&mut self, ui: &mut Ui, _m: usize, s: &library::Summary) {
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new("Match Narrative & Conversion").font(semi(13.0)).color(TEXT_SECONDARY));
            ui.add_space(6.0);
            let entries = s.teams[0].box_entries;
            let shots = s.teams[0].box_entries_shot;
            let show_funnel = entries > 0;
            let headline = |ui: &mut Ui, width: f32| {
                seg(ui, width, 0.0, Layout::top_down(Align::Min), |ui| {
                    ui.label(RichText::new(&s.headline).font(head(if width < 420.0 { 22.0 } else { 26.0 })).color(TEXT_PRIMARY));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Box entry followed by a shot = shot later in the same possession").font(body(12.0)).color(TEXT_SECONDARY));
                });
            };
            if show_funnel && w >= 620.0 {
                ui.horizontal_top(|ui| {
                    headline(ui, (w * 0.6).max(240.0));
                    let fw = (w - (w * 0.6).max(240.0)).max(200.0);
                    seg(ui, fw, 96.0, Layout::top_down(Align::Min), |ui| funnel(ui, entries, shots));
                });
            } else {
                // narrow: the funnel gets its own full-width row under the headline
                headline(ui, w);
                if show_funnel {
                    ui.add_space(10.0);
                    seg(ui, w, 96.0, Layout::top_down(Align::Min), |ui| funnel(ui, entries, shots));
                }
            }
        });
    }

    /// Card 03: the split metrics, each two values over a proportional two-colour bar.
    /// The grid drops to two cards a row below 600 pt and stacks a card's two values when even that is tight,
    /// so the numbers never share a line they cannot both fit on.
    fn hub_metrics(&mut self, ui: &mut Ui, m: usize, s: &library::Summary) {
        let pv = self.ppda_variant();
        let ppda = [s.ppda_for(pv, 0), s.ppda_for(pv, 1)];
        let poss = [s.teams[0].possession, s.teams[1].possession];
        let mut items: Vec<(&str, [Option<f64>; 2], Box<dyn Fn(f64) -> String>)> = vec![
            ("npxG", [Some(s.npxg[0]), Some(s.npxg[1])], Box::new(|v: f64| format!("{v:.2}"))),
            ("xPts", [Some(s.xpts[0]), Some(s.xpts[1])], Box::new(|v: f64| format!("{v:.1}"))),
        ];
        if ppda.iter().any(|v| v.is_some()) {
            items.push(("PPDA", ppda, Box::new(|v: f64| format!("{v:.1}"))));
        }
        if poss.iter().any(|v| *v > 0.0) {
            items.push(("Possession", [Some(poss[0]), Some(poss[1])], Box::new(|v: f64| format!("{:.0}%", v * 100.0))));
        }
        let _ = m;
        let w = ui.available_width();
        let gap = 12.0;
        let cols = crate::layout::columns(w, 150.0, gap).clamp(1, 4);
        let cw = crate::layout::column_w(w, cols, gap);
        for (row_i, chunk) in items.chunks(cols).enumerate() {
            if row_i > 0 {
                ui.add_space(gap);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, vals, fmt) in chunk {
                    seg(ui, cw, 0.0, Layout::top_down(Align::Min), |ui| {
                        card(false).show(ui, |ui| {
                            let iw = ui.available_width();
                            ui.set_width(iw);
                            pane_spacing(ui);
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.label(RichText::new(*label).font(semi(12.0)).color(TEXT_SECONDARY));
                            ui.add_space(2.0);
                            // measure the two values: they share a line only when both fit with the leader between
                            let (t0, t1) = (vals[0].map(&fmt).unwrap_or_else(|| "–".into()), vals[1].map(&fmt).unwrap_or_else(|| "–".into()));
                            let wid = |s: &str| ui.painter().layout_no_wrap(s.to_string(), fig(22.0), TEXT_PRIMARY).size().x;
                            let stacked = wid(&t0) + wid(&t1) + 16.0 > iw;
                            let value = |ui: &mut Ui, v: Option<f64>, col: Color32, size: f32| {
                                match v {
                                    Some(v) => ui.label(RichText::new(fmt(v)).font(fig(size)).color(col)),
                                    None => ui.label(RichText::new("–").font(fig(size)).color(TEXT_MUTED)),
                                };
                            };
                            if stacked {
                                // home over away: two lines, each one value wide
                                value(ui, vals[0], series_a(), 20.0);
                                value(ui, vals[1], series_b(), 20.0);
                                ui.add_space(6.0);
                            } else {
                                let half = iw * 0.5;
                                let row = ui.horizontal(|ui| {
                                    seg(ui, half, 26.0, Layout::left_to_right(Align::Center), |ui| {
                                        value(ui, vals[0], series_a(), 22.0);
                                    });
                                    seg(ui, iw - half, 26.0, Layout::right_to_left(Align::Center), |ui| {
                                        value(ui, vals[1], series_b(), 22.0);
                                    });
                                });
                                let y = row.response.rect.center().y;
                                ui.painter().line_segment(
                                    [egui::pos2(row.response.rect.left() + half * 0.62, y), egui::pos2(row.response.rect.left() + half * 1.38, y)],
                                    Stroke::new(1.0, BORDER_SUBTLE),
                                );
                                ui.add_space(8.0);
                            }
                            let (br, _) = ui.allocate_exact_size(Vec2::new(iw, 7.0), Sense::hover());
                            let (a, b) = (vals[0].unwrap_or(0.0).max(0.0), vals[1].unwrap_or(0.0).max(0.0));
                            split_bar(ui, br, a, b);
                        });
                    });
                }
            });
        }
    }

    /// Card 04: the momentum wave with the cumulative xG steps over it, goal markers, minute axis.
    fn hub_chart(&mut self, ui: &mut Ui, s: &library::Summary) {
        let d = self.hub_side();
        let has_mom = !s.momentum[0].is_empty();
        let xg = cumulative_xg(d.packet.as_deref());
        if !has_mom && xg.is_none() {
            return;
        }
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.label(RichText::new("Momentum & xG Flow (90')").font(semi(13.0)).color(TEXT_SECONDARY));
            ui.add_space(8.0);
            let h = if w < 520.0 { 176.0 } else { 208.0 };
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let p = ui.painter().clone();
            let axis = 22.0;
            let plot = Rect::from_min_max(r.min, egui::pos2(r.right(), r.bottom() - axis));
            draw_momentum_xg(&p, plot, s, xg.as_ref());
            draw_minute_axis(&p, plot, r.bottom(), s.momentum[0].len());
        });
    }

    /// Card 05: the best player of each side, the report button and the quiet footer links.
    fn hub_players(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let s = e.s.clone();
        let best = [best_player(&s, 0), best_player(&s, 1)];
        let (hc, ac) = (series_a(), series_b());
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new("Top Players & Match Comparison").font(semi(13.0)).color(TEXT_SECONDARY));
            ui.add_space(10.0);
            let narrow = w < 560.0;
            if narrow {
                // one player per line with the action under them: nothing shares a row it cannot fit on
                for p in best.iter().flatten() {
                    player_block(ui, p, if p.side == 0 { hc } else { ac });
                    ui.add_space(6.0);
                }
                if cta(ui, "Open the match report →", true) {
                    self.push(Screen::Report(m));
                }
            } else {
                let act_w = 232.0;
                let players_w = (w - act_w).max(240.0);
                ui.horizontal_top(|ui| {
                    seg(ui, players_w, 0.0, Layout::top_down(Align::Min), |ui| {
                        ui.horizontal(|ui| {
                            for (i, p) in best.iter().enumerate() {
                                if i == 1 {
                                    ui.add_space(8.0);
                                    ui.label(RichText::new("vs").font(body(12.0)).color(TEXT_MUTED));
                                    ui.add_space(8.0);
                                }
                                match p {
                                    Some(p) => player_block(ui, p, if p.side == 0 { hc } else { ac }),
                                    None => {
                                        ui.label(RichText::new("–").font(body(13.0)).color(TEXT_MUTED));
                                    }
                                }
                            }
                        });
                    });
                    seg(ui, w - players_w, 44.0, Layout::right_to_left(Align::Center), |ui| {
                        if cta(ui, "Open the match report →", true) {
                            self.push(Screen::Report(m));
                        }
                    });
                });
            }
            // the footer: the two screens beside this one, and where the numbers came from
            ui.add_space(12.0);
            let (rule, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
            ui.painter().rect_filled(rule, 0.0, BORDER_SUBTLE);
            ui.add_space(8.0);
            let info = if s.fallbacks.is_empty() {
                Some("WhoScored match centre".to_string())
            } else if s.fallbacks.len() == 1 {
                Some("1 source substituted · Info".to_string())
            } else {
                Some(format!("{} sources substituted · Info", s.fallbacks.len()))
            };
            let info_w = info.as_ref().map(|i| (i.chars().count() as f32 * 6.2 + 8.0).min(w * 0.4)).unwrap_or(0.0);
            ui.horizontal(|ui| {
                let links_w = (w - info_w).max(120.0);
                seg(ui, links_w, 30.0, Layout::left_to_right(Align::Center), |ui| {
                    if ghost(ui, "Players of this match", false) {
                        self.push(Screen::Players(m));
                    }
                    ui.add_space(6.0);
                    if ghost(ui, "Compare the two teams", false) {
                        self.compare.left = Some((m, 0));
                        self.compare.right = Some((m, 1));
                        self.compare.players_mode = false;
                        self.push(Screen::Compare);
                    }
                });
                if let Some(i) = info {
                    seg(ui, info_w.max(40.0), 30.0, Layout::right_to_left(Align::Center), |ui| {
                        let note = ui.label(RichText::new(i).font(body(12.0)).color(TEXT_MUTED));
                        if !s.fallbacks.is_empty() {
                            note.on_hover_text(s.fallbacks.join("\n"));
                        }
                    });
                }
            });
        });
    }

    // ---------------------------------------------------------------- right column
    fn hub_right(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let d = self.hub_side();
        let s = e.s.clone();
        self.goal_origins_card(ui, &s, &d);
        ui.add_space(14.0);
        self.shot_anatomy_card(ui, &s, &d);
        ui.add_space(14.0);
        self.box_entries_card(ui, &s, &d);
        let _ = m;
    }

    /// Pitch 1: one arrow per goal, from where the move started to where it finished.
    fn goal_origins_card(&mut self, ui: &mut Ui, s: &library::Summary, d: &HubData) {
        let Some(packet) = d.packet.as_deref() else { return };
        let arrows = goal_arrows(packet, d.analysis.as_ref());
        if arrows.is_empty() {
            return;
        }
        card(false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Goal Origins & Attack Routes").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ui.available_width() * 0.66), Sense::hover());
            pitch(ui, r);
            for (side, from, to) in &arrows {
                let col = if *side == 0 { series_a() } else { series_b() };
                let mx = |x: f64| if *side == 0 { x } else { 105.0 - x };
                arrow(&ui.painter().clone(), to_px(r, mx(from.0), from.1), to_px(r, mx(to.0), to.1), col);
            }
            ui.add_space(8.0);
            let share = lane_split(ui, s, d);
            lane_bands(&ui.painter().clone(), r, share);
        });
    }

    /// Pitch 2: every shot, its area the xG it was worth, a star for the goals.
    fn shot_anatomy_card(&mut self, ui: &mut Ui, s: &library::Summary, d: &HubData) {
        let Some(packet) = d.packet.as_deref() else { return };
        let shots: Vec<(usize, f64, f64, f64, bool)> = packet
            .events
            .iter()
            .filter(|e| e.kind == Kind::Shot && !e.shot.as_ref().map(|x| x.own_goal).unwrap_or(false))
            .map(|e| (e.side as usize, e.x, e.y, e.shot.as_ref().map(|x| x.xg_headline()).unwrap_or(0.0), e.shot.as_ref().map(|x| x.outcome == ShotOutcome::Goal).unwrap_or(false)))
            .collect();
        if shots.is_empty() {
            return;
        }
        card(false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Shot Anatomy & xG Breakdown").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ui.available_width() * 0.66), Sense::hover());
            pitch(ui, r);
            let p = ui.painter().clone();
            for (side, x, y, xg, goal) in &shots {
                // the packet keeps every shot in its own team's frame; mirror the away side so the two
                // colours sit in their own halves of one pitch
                let c = to_px(r, if *side == 0 { *x } else { 105.0 - *x }, *y);
                let col = if *side == 0 { series_a() } else { series_b() };
                let rad = 3.0 + 11.0 * (xg.max(0.0)).sqrt() as f32;
                if *goal {
                    star(&p, c, rad + 3.0, col);
                } else {
                    p.circle_filled(c, rad, alpha(col, 150));
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let (hc, ac) = (series_a(), series_b());
                for (side, col) in [(0usize, hc), (1, ac)] {
                    let n = shots.iter().filter(|x| x.0 == side).count();
                    dot8(ui, col);
                    ui.label(RichText::new(format!("{} · {} shots", if side == 0 { &s.home } else { &s.away }, n)).font(body(12.0)).color(TEXT_SECONDARY));
                    ui.add_space(8.0);
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("area = xG · ★ = goal").font(body(12.0)).color(TEXT_MUTED));
            });
        });
    }

    /// Pitch 3: where each side got into the box, a soft blob per entry.
    fn box_entries_card(&mut self, ui: &mut Ui, s: &library::Summary, d: &HubData) {
        let Some(packet) = d.packet.as_deref() else { return };
        let pts = entry_points(packet, d.analysis.as_ref());
        if pts[0].is_empty() && pts[1].is_empty() {
            return;
        }
        card(false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Penalty Box Entries & Threat").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ui.available_width() * 0.66), Sense::hover());
            pitch(ui, r);
            let p = ui.painter().clone();
            for side in [0usize, 1] {
                let col = if side == 0 { series_a() } else { series_b() };
                for (x, y) in &pts[side] {
                    let c = to_px(r, if side == 0 { *x } else { 105.0 - *x }, *y);
                    for (rad, a) in [(22.0f32, 26u8), (13.0, 34), (6.0, 44)] {
                        p.circle_filled(c, rad, alpha(col, a));
                    }
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let (hc, ac) = (series_a(), series_b());
                for (side, col) in [(0usize, hc), (1, ac)] {
                    dot8(ui, col);
                    ui.label(RichText::new(format!("{} · {} entries", if side == 0 { &s.home } else { &s.away }, s.teams[side].box_entries)).font(body(12.0)).color(TEXT_SECONDARY));
                    ui.add_space(8.0);
                }
            });
        });
    }
}

// ---------------------------------------------------------------- shared bits

/// One slice of a row with an exact width, so a long name or a wide chart can never push the next
/// column off the window: every row is built from these instead of from left-over space.
fn seg(ui: &mut Ui, w: f32, h: f32, layout: Layout, add: impl FnOnce(&mut Ui)) {
    // a slice narrower than nothing is a zero slice: the narrow window hides it instead of panicking
    let w = w.max(0.0);
    ui.allocate_ui_with_layout(Vec2::new(w, h.max(0.0)), layout, |ui| {
        ui.set_width(w);
        ui.set_max_width(w);
        add(ui);
    });
}

/// The hub's top bar: back, "League · date", and the scope pill, on the same black band the app
/// uses everywhere else. Only the hub carries a pill here.
fn hub_top_bar(ui: &mut Ui, title: &str, pill_text: Option<&str>) -> bool {
    let mut back = false;
    let band = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 56.0));
    ui.painter().rect_filled(band, 0.0, BG_BASE);
    ui.horizontal(|ui| {
        ui.set_min_height(56.0);
        if back_button(ui, TEXT_PRIMARY).clicked() {
            back = true;
        }
        let w = ui.available_width();
        let pill_w = pill_text.map(|p| (p.chars().count() as f32 * 6.6 + 34.0).min(260.0)).unwrap_or(0.0);
        ui.spacing_mut().item_spacing.x = 12.0;
        seg(ui, (w - pill_w).max(80.0), 48.0, Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(title).font(head(scale::PAGE)).color(TEXT_PRIMARY)).truncate());
        });
        if let Some(p) = pill_text {
            seg(ui, pill_w.min(w), 48.0, Layout::left_to_right(Align::Center), |ui| pill(ui, p));
        }
    });
    back
}

/// A charcoal pill: the match scope line in the top bar.
fn pill(ui: &mut Ui, text: &str) {
    egui::Frame::new()
        .fill(BG_BASE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(egui::CornerRadius::same(PILL_RADIUS))
        .inner_margin(egui::Margin::symmetric(14, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(text).font(semi(12.0)).color(TEXT_SECONDARY));
        });
}

fn dot8(ui: &mut Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, c);
}

fn dot_n(ui: &mut Ui, size: f32, c: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size + 4.0), Sense::hover());
    ui.painter().circle_filled(r.center(), size * 0.5, c);
}


/// Names shrink to the space the row leaves: full, then the short form, then a cut with an ellipsis.

/// Two values as one bar: the left share in team A's colour, the right share in team B's.
fn split_bar(ui: &Ui, r: Rect, a: f64, b: f64) {
    let total = (a + b).max(1e-9);
    let mid = r.left() + (a / total) as f32 * r.width();
    ui.painter().rect_filled(r, 3.0, BG_BASE);
    ui.painter().rect_filled(Rect::from_min_max(r.min, egui::pos2(mid, r.bottom())), 3.0, series_a());
    ui.painter().rect_filled(Rect::from_min_max(egui::pos2(mid, r.top()), r.max), 3.0, series_b());
}

/// The box-entry funnel: entries in, shots out, the conversion between them.
fn funnel(ui: &mut Ui, entries: usize, shots: usize) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 82.0), Sense::hover());
    let p = ui.painter().clone();
    // the wedge takes whatever width is left between the two labels, never squeezing below 90
    let w = r.width();
    // the left gutter holds "23 / Box entries" and the right one "17 shots / (55% conversion)": both labels
    // are measured, so the wedge starts after the widest of them instead of under it
    let entries_label = p.layout_no_wrap("Box entries".to_string(), body(11.0), TEXT_SECONDARY).size().x;
    let shots_label = p.layout_no_wrap("(100% conversion)".to_string(), body(11.0), TEXT_SECONDARY).size().x;
    let (gutter_l, gutter_r) = (entries_label.max(24.0) + 14.0, shots_label.max(56.0) + 14.0);
    let band = Rect::from_min_size(egui::pos2(r.left() + gutter_l, r.top() + 6.0), Vec2::new((w - gutter_l - gutter_r).max(80.0), r.height() - 12.0));
    let conv = if entries > 0 { shots as f64 / entries as f64 } else { 0.0 };
    // two vertical bands, tall on the entry side and short on the shot side, joined by a mesh
    let left_h = band.height() * 0.9;
    let right_h = band.height() * 0.9 * (conv as f32).clamp(0.15, 1.0);
    let (x0, x1) = (band.left(), band.right());
    let (cy, half) = (band.center().y, band.height() / 2.0);
    let quad = [
        egui::pos2(x0, cy - left_h / 2.0),
        egui::pos2(x1, cy - right_h / 2.0),
        egui::pos2(x1, cy + right_h / 2.0),
        egui::pos2(x0, cy + left_h / 2.0),
    ];
    let mut mesh = egui::Mesh::default();
    let ca = alpha(series_a(), 190);
    let cb = alpha(series_b(), 190);
    for (i, q) in quad.iter().enumerate() {
        let t = i as f32 / 3.0;
        let col = Color32::from_rgb(
            (ca.r() as f32 * (1.0 - t) + cb.r() as f32 * t) as u8,
            (ca.g() as f32 * (1.0 - t) + cb.g() as f32 * t) as u8,
            (ca.b() as f32 * (1.0 - t) + cb.b() as f32 * t) as u8,
        );
        mesh.colored_vertex(*q, col);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    let label = |x: f32, y: f32, t: String, col: Color32, font: egui::FontId, align: egui::Align2| {
        p.text(egui::pos2(x, y), align, t, font, col);
    };
    label(band.left() - 6.0, cy + 4.0, format!("{entries}"), TEXT_PRIMARY, fig(22.0), egui::Align2::RIGHT_CENTER);
    label(band.left() - 6.0, cy + 18.0, "Box entries".to_string(), TEXT_SECONDARY, body(11.0), egui::Align2::RIGHT_CENTER);
    label(band.right() + 8.0, cy - 6.0, format!("{shots} shots"), TEXT_PRIMARY, fig(22.0), egui::Align2::LEFT_CENTER);
    label(band.right() + 8.0, cy + 14.0, format!("({:.0}% conversion)", conv * 100.0), TEXT_SECONDARY, body(11.0), egui::Align2::LEFT_CENTER);
    let _ = half;
}

/// The pitch: outline, halfway line, centre circle, both boxes. Hairlines on black.
fn pitch(ui: &mut Ui, r: Rect) {
    let p = ui.painter().clone();
    let line = Stroke::new(1.0, mix(BG_SIDEBAR, BG_BASE, 30));
    let goal = mix(BG_SIDEBAR, BG_BASE, 22);
    p.rect_filled(r, 8.0, mix(BG_BASE, BG_SURFACE, 60));
    p.rect_stroke(r.shrink(6.0), 4.0, line, egui::StrokeKind::Inside);
    let f = r.shrink(6.0);
    p.line_segment([egui::pos2(f.center().x, f.top()), egui::pos2(f.center().x, f.bottom())], line);
    let cr = (f.height() * 0.14).min(f.width() * 0.2);
    p.circle_stroke(f.center(), cr, line);
    // penalty boxes, each a third of the width deep
    let box_w = f.width() * 0.16;
    let box_h = f.height() * 0.56;
    for left in [true, false] {
        let (x0, x1) = if left { (f.left(), f.left() + box_w) } else { (f.right() - box_w, f.right()) };
        let y0 = f.center().y - box_h / 2.0;
        let y1 = f.center().y + box_h / 2.0;
        p.rect_stroke(Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1)), 2.0, line, egui::StrokeKind::Inside);
        // six-yard box and goal mouth
        let six_w = box_w * 0.42;
        let six_h = box_h * 0.52;
        let (sx0, sx1) = if left { (f.left(), f.left() + six_w) } else { (f.right() - six_w, f.right()) };
        p.rect_stroke(Rect::from_min_max(egui::pos2(sx0, f.center().y - six_h / 2.0), egui::pos2(sx1, f.center().y + six_h / 2.0)), 2.0, Stroke::new(1.0, goal), egui::StrokeKind::Inside);
        let (gx0, gx1) = if left { (f.left(), f.left() + 4.0) } else { (f.right() - 4.0, f.right()) };
        p.rect_filled(Rect::from_min_max(egui::pos2(gx0, f.center().y - six_h * 0.28), egui::pos2(gx1, f.center().y + six_h * 0.28)), 1.0, mix(BG_SIDEBAR, BG_BASE, 30));
    }
}

/// 105 x 68 metres to the pitch rectangle (home attacks right, the way the data is stored).
fn to_px(r: Rect, x: f64, y: f64) -> Pos2 {
    let f = r.shrink(6.0);
    let (u, v) = ((x / 105.0).clamp(0.0, 1.0), (y / 68.0).clamp(0.0, 1.0));
    egui::pos2(f.left() + u as f32 * f.width(), f.top() + v as f32 * f.height())
}

fn arrow(p: &egui::Painter, from: Pos2, to: Pos2, col: Color32) {
    let st = Stroke::new(1.6, col);
    p.line_segment([from, to], st);
    let dir = to - from;
    let len = dir.length().max(1.0);
    let u = dir / len;
    let n = egui::vec2(-u.y, u.x);
    let head = 7.0;
    p.line_segment([to, to - u * head + n * head * 0.5], st);
    p.line_segment([to, to - u * head - n * head * 0.5], st);
    p.circle_filled(from, 3.0, col);
}

fn star(p: &egui::Painter, c: Pos2, radius: f32, col: Color32) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { radius } else { radius * 0.45 };
        pts.push(egui::pos2(c.x + rad * ang.cos(), c.y + rad * ang.sin()));
    }
    let mut mesh = egui::Mesh::default();
    for q in &pts {
        mesh.colored_vertex(*q, col);
    }
    for i in 0..8 {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Goals as (side, where the move started, where the shot was taken).
fn goal_arrows(m: &Match, analysis: Option<&serde_json::Value>) -> Vec<(usize, (f64, f64), (f64, f64))> {
    let by_id: std::collections::HashMap<u64, (f64, f64)> = m.events.iter().map(|e| (e.id, (e.x, e.y))).collect();
    let mut out = Vec::new();
    if let Some(a) = analysis {
        for g in a.get("goals").and_then(|g| g.as_array()).into_iter().flatten() {
            let side = if g.get("side").and_then(|s| s.as_str()) == Some("Away") { 1 } else { 0 };
            let Some(chain) = g.get("chain").and_then(|c| c.as_array()) else { continue };
            let first = chain.first().and_then(|v| v.as_u64()).and_then(|id| by_id.get(&id)).copied();
            let shot = g.get("shot").and_then(|v| v.as_u64()).and_then(|id| by_id.get(&id)).copied();
            if let (Some(f), Some(s)) = (first, shot) {
                out.push((side, f, s));
            }
        }
    }
    if out.is_empty() {
        // no chains: one arrow per goal, straight from the shot back to the edge of the box
        for e in &m.events {
            if e.kind == Kind::Shot && e.shot.as_ref().map(|s| s.outcome == ShotOutcome::Goal).unwrap_or(false) {
                let from = if e.x > 52.5 { (e.x - 18.0, e.y) } else { (e.x + 18.0, e.y) };
                out.push((e.side as usize, from, (e.x, e.y)));
            }
        }
    }
    out
}

/// Where each side entered the box (from the analysis entry list, by event id).
fn entry_points(m: &Match, analysis: Option<&serde_json::Value>) -> [Vec<(f64, f64)>; 2] {
    let mut out: [Vec<(f64, f64)>; 2] = [vec![], vec![]];
    let Some(a) = analysis else { return out };
    let teams = a.get("team").and_then(|t| t.as_array());
    for (side, t) in teams.into_iter().flatten().enumerate().take(2) {
        for e in t.get("entries").and_then(|x| x.as_array()).into_iter().flatten() {
            if let Some(idx) = e.get("idx").and_then(|v| v.as_u64()) {
                if let Some(ev) = m.events.get(idx as usize) {
                    out[side].push((ev.x, ev.y));
                }
            }
        }
    }
    out
}

/// The left / centre / right share of each side's box entries, from the analysis lanes.
/// The share of all box entries that came down each third, as the three numbers under the first pitch.
fn lane_split(ui: &mut Ui, _s: &library::Summary, d: &HubData) -> [f32; 3] {
    let mut lanes = [0usize; 3];
    if let Some(a) = d.analysis.as_ref() {
        for t in a.get("team").and_then(|t| t.as_array()).into_iter().flatten().take(2) {
            for e in t.get("entries").and_then(|x| x.as_array()).into_iter().flatten() {
                // analysis.json writes the lane as a word; older builds wrote an index
                let lane = match e.get("lane") {
                    Some(serde_json::Value::String(s)) => match s.as_str() {
                        "Left" => 0,
                        "Right" => 2,
                        _ => 1,
                    },
                    other => other.and_then(|v| v.as_u64()).unwrap_or(1) as usize,
                };
                if lane < 3 {
                    lanes[lane] += 1;
                }
            }
        }
    }
    let total = lanes.iter().sum::<usize>().max(1) as f32;
    let share = [lanes[0] as f32 / total, lanes[1] as f32 / total, lanes[2] as f32 / total];
    ui.add_space(8.0);
    let w = ui.available_width();
    let third = w / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, name) in ["Left", "Centre", "Right"].iter().enumerate() {
            seg(ui, third, 34.0, Layout::top_down(Align::Center), |ui| {
                ui.label(RichText::new(*name).font(semi(10.0)).color(TEXT_MUTED));
                ui.label(RichText::new(format!("{:.0}%", share[i] * 100.0)).font(fig(15.0)).color(TEXT_PRIMARY));
            });
        }
    });
    share
}

/// Tints the three vertical thirds of a pitch so the lane split reads off the picture as well as the numbers.
fn lane_bands(p: &egui::Painter, r: Rect, share: [f32; 3]) {
    let f = r.shrink(6.0);
    let third = f.width() / 3.0;
    for (i, s) in share.iter().enumerate() {
        let x0 = f.left() + i as f32 * third;
        let band = Rect::from_min_max(egui::pos2(x0, f.top()), egui::pos2(x0 + third, f.bottom()));
        let a = (10.0 + 46.0 * s).clamp(10.0, 56.0) as u8;
        p.rect_filled(band.intersect(f), 0.0, alpha(ACCENT_2, a));
    }
}

fn best_player(s: &library::Summary, side: usize) -> Option<&library::PlayerMeta> {
    s.players
        .iter()
        .filter(|p| p.side == side && p.minutes >= 1.0)
        .max_by(|a, b| a.vaep.partial_cmp(&b.vaep).unwrap_or(std::cmp::Ordering::Equal).then(a.goals.cmp(&b.goals)))
}

fn player_block(ui: &mut Ui, p: &library::PlayerMeta, col: Color32) {
    ui.horizontal(|ui| {
        // the monogram the rest of the app uses for a player without a crest
        let (r, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 19.0, mix(BG_SIDEBAR, BG_BASE, 12));
        ui.painter().circle_stroke(r.center(), 19.0, Stroke::new(1.5, alpha(col, 160)));
        let initials: String = p.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, initials.to_uppercase(), semi(13.0), col);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.add(egui::Label::new(RichText::new(&p.name).font(semi(15.0)).color(TEXT_PRIMARY)).truncate());
            let mut bits: Vec<String> = Vec::new();
            if p.goals > 0 {
                bits.push(format!("{} goal{}", p.goals, if p.goals == 1 { "" } else { "s" }));
            }
            if p.shots > 0 {
                bits.push(format!("{} shot{}", p.shots, if p.shots == 1 { "" } else { "s" }));
            }
            if bits.is_empty() {
                bits.push(format!("{:.2} VAEP", p.vaep));
            }
            ui.add(egui::Label::new(RichText::new(bits.join(" · ")).font(body(12.0)).color(TEXT_SECONDARY)).truncate());
        });
    });
}

/// Cumulative xG per side, sampled per minute: (minutes, home, away).
struct XgSteps {
    minutes: Vec<f64>,
    home: Vec<f64>,
    away: Vec<f64>,
}

fn cumulative_xg(m: Option<&Match>) -> Option<XgSteps> {
    let m = m?;
    let duration = (m.duration() / 60.0).max(90.0);
    let mut shots: Vec<(f64, usize, f64)> = m
        .events
        .iter()
        .filter(|e| e.kind == Kind::Shot && !e.shot.as_ref().map(|s| s.own_goal).unwrap_or(false))
        .map(|e| (e.t / 60.0, e.side as usize, e.shot.as_ref().map(|s| s.xg_headline()).unwrap_or(0.0)))
        .collect();
    if shots.is_empty() {
        return None;
    }
    shots.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let step = 1.0;
    let n = (duration / step).ceil() as usize + 1;
    let mut minutes = Vec::with_capacity(n);
    let mut home = Vec::with_capacity(n);
    let mut away = Vec::with_capacity(n);
    let (mut h, mut a) = (0.0, 0.0);
    let mut k = 0usize;
    for i in 0..n {
        let t = i as f64 * step;
        while k < shots.len() && shots[k].0 <= t {
            if shots[k].1 == 0 {
                h += shots[k].2;
            } else {
                a += shots[k].2;
            }
            k += 1;
        }
        minutes.push(t);
        home.push(h);
        away.push(a);
    }
    Some(XgSteps { minutes, home, away })
}

fn draw_momentum_xg(p: &egui::Painter, r: Rect, s: &library::Summary, xg: Option<&XgSteps>) {
    let (hc, ac) = (series_a(), series_b());
    // faint vertical guides every 15 minutes
    for m in [15.0f32, 30.0, 45.0, 60.0, 75.0] {
        let x = r.left() + m / 90.0 * r.width();
        let mut y = r.top();
        while y < r.bottom() {
            p.line_segment([egui::pos2(x, y), egui::pos2(x, (y + 3.0).min(r.bottom()))], Stroke::new(1.0, mix(BG_SIDEBAR, BG_BASE, 14)));
            y += 8.0;
        }
    }
    let n = s.momentum[0].len();
    if n > 1 {
        let mx = s.momentum[0].iter().chain(&s.momentum[1]).cloned().fold(0.01f32, f32::max);
        // the wave sits in the upper two thirds of the card; the xG steps get the rest
        let band = Rect::from_min_max(egui::pos2(r.left(), r.top()), egui::pos2(r.right(), r.top() + r.height() * 0.62));
        let mid = band.center().y;
        let x = |i: usize| band.left() + i as f32 / (n - 1) as f32 * band.width();
        for (k, sgn) in [(0usize, -1.0f32), (1, 1.0)] {
            let col = if k == 0 { hc } else { ac };
            // a three-sample average takes the sawtooth out of the per-minute momentum series
            let v: Vec<f32> = (0..n)
                .map(|i| {
                    let a = s.momentum[k][i.saturating_sub(1)];
                    let b = s.momentum[k][i];
                    let c = s.momentum[k][(i + 1).min(n - 1)];
                    (a + 2.0 * b + c) / 4.0
                })
                .map(|v| v / mx * (band.height() / 2.0 - 4.0))
                .collect();
            let mut pts: Vec<Pos2> = Vec::with_capacity(n + 2);
            pts.push(egui::pos2(x(0), mid));
            for (i, h) in v.iter().enumerate() {
                pts.push(egui::pos2(x(i), mid + sgn * h));
            }
            pts.push(egui::pos2(x(n - 1), mid));
            // one closed shape per side: the area itself, then its edge line
            p.add(area_mesh(&pts, mid, alpha(col, 70)));
            for w in pts[1..pts.len() - 1].windows(2) {
                p.line_segment([w[0], w[1]], Stroke::new(1.4, col));
            }
        }
        p.line_segment([egui::pos2(band.left(), mid), egui::pos2(band.right(), mid)], Stroke::new(1.0, mix(BG_SIDEBAR, BG_BASE, 26)));
        // goals: a dot on the midline, its minute on a small dark plate so the wave never hides it
        for (side, minute, text) in &s.goals {
            let t = minute.clamp(0.0, 90.0);
            let gx = r.left() + (t as f32) / 90.0 * r.width();
            let col = if *side == 0 { hc } else { ac };
            p.circle_filled(egui::pos2(gx, mid), 4.0, col);
            let up = *side == 0;
            let ty = if up { mid - 16.0 } else { mid + 20.0 };
            let label = text.rsplit(' ').next().unwrap_or("").to_string();
            let galley = p.layout_no_wrap(label, semi(11.0), col);
            let at = Rect::from_center_size(egui::pos2(gx, ty), galley.size() + Vec2::new(8.0, 4.0));
            p.rect_filled(at, 4.0, alpha(BG_SURFACE, 235));
            p.galley(at.center() - galley.size() / 2.0, galley, col);
        }
    }
    if let Some(xg) = xg {
        let base = r.bottom() - 6.0;
        let top = r.top() + r.height() * 0.64;
        let max = xg.home.iter().chain(&xg.away).cloned().fold(0.5f64, f64::max);
        let n = xg.minutes.len().max(1);
        for (vals, col) in [(&xg.home, hc), (&xg.away, ac)] {
            let pts: Vec<Pos2> = vals
                .iter()
                .enumerate()
                .map(|(i, v)| egui::pos2(r.left() + i as f32 / (n - 1) as f32 * r.width(), base - (*v / max) as f32 * (base - top)))
                .collect();
            for w in pts.windows(2) {
                p.line_segment([*w.first().unwrap(), *w.last().unwrap()], Stroke::new(1.8, col));
            }
        }
    }
}

fn draw_minute_axis(p: &egui::Painter, plot: Rect, bottom: f32, samples: usize) {
    let _ = samples;
    let y = bottom - 8.0;
    p.line_segment([egui::pos2(plot.left(), plot.bottom() + 4.0), egui::pos2(plot.right(), plot.bottom() + 4.0)], Stroke::new(1.0, mix(BG_SIDEBAR, BG_BASE, 26)));
    for (m, label) in [(0.0f32, "0"), (15.0, "15"), (30.0, "30"), (45.0, "HT"), (60.0, "60"), (75.0, "75"), (90.0, "90")] {
        let x = plot.left() + m / 90.0 * plot.width();
        p.text(egui::pos2(x, y), egui::Align2::CENTER_CENTER, label, semi(10.0), TEXT_MUTED);
    }
}

/// The area between a curve and the horizontal line `base`, one quad per step: the outline is not convex, so
/// `Shape::convex_polygon` would fill straight across its valleys.
fn area_mesh(pts: &[egui::Pos2], base: f32, fill: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    for w in pts.windows(2) {
        let k = mesh.vertices.len() as u32;
        for q in [egui::pos2(w[0].x, base), w[0], egui::pos2(w[1].x, base), w[1]] {
            mesh.colored_vertex(q, fill);
        }
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    egui::Shape::mesh(mesh)
}
