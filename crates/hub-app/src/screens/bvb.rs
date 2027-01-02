//! BVB tab: Borussia Dortmund from the data the app already has (catalog matches, team rows,
//! scout index, ESPN fixtures). Bundesliga + Champions League; no new feed. Lime stays the app
//! accent, BVB yellow is the club accent inside this tab only.

use super::*;
use matchhub::catalog::{CatalogMatch, ScoutPlayerRow, TeamMatchRow};
use matchhub::sources::espn::Fixture;
use matchhub::tables::TableRow;

pub fn is_dortmund(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    n.contains("dortmund") || n == "bvb" || n == "borussia dortmund"
}

/// Expected points of one match from xG for/against: independent Poisson scorelines, summed.
pub fn expected_points(xg: f64, xga: f64) -> f64 {
    fn pmf(lambda: f64, k: u32) -> f64 {
        let l = lambda.max(0.01);
        let mut p = (-l).exp();
        for i in 1..=k {
            p *= l / i as f64;
        }
        p
    }
    let (mut win, mut draw) = (0.0, 0.0);
    for h in 0..=10u32 {
        for a in 0..=10u32 {
            let p = pmf(xg, h) * pmf(xga, a);
            match h.cmp(&a) {
                std::cmp::Ordering::Greater => win += p,
                std::cmp::Ordering::Equal => draw += p,
                std::cmp::Ordering::Less => {}
            }
        }
    }
    3.0 * win + draw
}

pub struct BvbData {
    team: String,
    season: String,
    place: usize,
    table: Vec<TableRow>,
    row: Option<TableRow>,
    /// (club, xPts) ranked, Bundesliga event matches only
    xpts: Vec<(String, f64)>,
    form: Vec<TeamMatchRow>,
    matches: Vec<(String, CatalogMatch)>,
    next: Option<Fixture>,
    squad: Vec<ScoutPlayerRow>,
}

impl App {
    /// Everything the tab shows, worked out once per set of season files.
    fn bvb_data(&mut self) -> std::sync::Arc<BvbData> {
        let key = (self.data.stamp(), self.data.season(), self.ppda_variant().idx());
        match &self.bvb {
            Some((k, d)) if *k == key => d.clone(),
            _ => {
                let d = std::sync::Arc::new(self.read_bvb());
                self.bvb = Some((key, d.clone()));
                d
            }
        }
    }

    fn read_bvb(&self) -> BvbData {
        let season = self.data.season();
        let pv = self.ppda_variant().idx();
        let empty_rows: Vec<TeamMatchRow> = Vec::new();
        let rows: &[TeamMatchRow] = self.data.team_rows.as_ref().map(|t| t.rows.as_slice()).unwrap_or(&empty_rows);
        let table = (*self.data.table(&season, "bundesliga", pv)).clone();
        let place = table.iter().position(|r| is_dortmund(&r.team)).map(|i| i + 1).unwrap_or(0);
        let row = table.iter().find(|r| is_dortmund(&r.team)).cloned();
        let team = row.as_ref().map(|r| r.team.clone()).unwrap_or_else(|| "Borussia Dortmund".into());
        let club = row.as_ref().map(|r| r.club.clone()).unwrap_or_default();
        // xPts per club from per-match xG for/against (event matches only)
        let mut xpts_map: std::collections::BTreeMap<String, f64> = Default::default();
        for r in rows.iter().filter(|r| r.season == season && r.league == "bundesliga" && r.has_events()) {
            *xpts_map.entry(r.team.clone()).or_default() += expected_points(r.xg, r.xga);
        }
        let mut xpts: Vec<(String, f64)> = xpts_map.into_iter().collect();
        xpts.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut form: Vec<TeamMatchRow> = rows
            .iter()
            .filter(|r| r.season == season && r.league == "bundesliga" && is_dortmund(&r.team))
            .cloned()
            .collect();
        form.sort_by(|a, b| a.date.cmp(&b.date));
        let form: Vec<TeamMatchRow> = form.into_iter().rev().take(5).collect::<Vec<_>>().into_iter().rev().collect();
        let mut matches: Vec<(String, CatalogMatch)> = Vec::new();
        if let Some(cat) = &self.data.catalog {
            for l in &cat.leagues {
                if l.slug != "bundesliga" && l.slug != "champions-league" {
                    continue;
                }
                for m in &l.matches {
                    if is_dortmund(&m.home) || is_dortmund(&m.away) {
                        matches.push((l.name.clone(), m.clone()));
                    }
                }
            }
        }
        matches.sort_by(|a, b| b.1.date.cmp(&a.1.date));
        matches.truncate(30);
        let next = self.data.feeds.as_ref().and_then(|f| {
            f.fixtures
                .iter()
                .find(|x| is_dortmund(&x.home) || is_dortmund(&x.away) || (!club.is_empty() && (x.home_club == club || x.away_club == club)))
                .cloned()
        });
        let mut squad: Vec<ScoutPlayerRow> = self
            .data
            .index
            .as_ref()
            .map(|ix| ix.players.iter().filter(|p| p.league == "bundesliga" && is_dortmund(&p.team)).cloned().collect())
            .unwrap_or_default();
        squad.sort_by(|a, b| b.minutes.partial_cmp(&a.minutes).unwrap_or(std::cmp::Ordering::Equal));
        squad.truncate(18);
        BvbData { team, season, place, table, row, xpts, form, matches, next, squad }
    }

    pub fn bvb_screen(&mut self, ui: &mut Ui) {
        self.in_column(ui, 1280.0, |s, ui| s.bvb_inner(ui));
    }

    fn bvb_inner(&mut self, ui: &mut Ui) {
        let d = self.bvb_data();
        egui::ScrollArea::vertical().id_salt("bvb").show(ui, |ui| {
            ui.set_max_width(ui.available_width()); // wrap to the viewport, never widen it
            egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Borussia Dortmund{}", if d.season.is_empty() { String::new() } else { format!(" · {}", d.season) })).font(body(20.0)).color(TEXT_SECONDARY));
                ui.add_space(-10.0);
                headline(ui, "BVB", if ui.available_width() < 560.0 { 60.0 } else { 46.0 });
                ui.add_space(10.0);
                if d.row.is_none() && d.matches.is_empty() && d.squad.is_empty() {
                    card(true).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("No Dortmund data yet").font(head(26.0)).color(TEXT_PRIMARY));
                        ui.label(RichText::new("The BVB tab is built from the league data on this device: Dortmund's Bundesliga and Champions League matches, the table, expected points and the squad. Download the season files from Home (weekly pull) or Settings > League data, then come back.").font(body(13.0)).color(TEXT_SECONDARY));
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if cta(ui, "Go to Home", true) {
                                self.go_home();
                            }
                            if ghost(ui, "League data settings", true) {
                                self.push(Screen::Settings);
                            }
                        });
                    });
                    ui.add_space(24.0);
                    return;
                }
                self.bvb_hero(ui, &d);
                if let Some(f) = &d.next {
                    ui.add_space(12.0);
                    self.bvb_next(ui, f);
                }
                let w = ui.available_width();
                if w >= 1000.0 {
                    ui.add_space(16.0);
                    let left_w = w * 0.54;
                    let right_w = w - left_w - 24.0;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 24.0;
                        ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(left_w);
                            pane_spacing(ui);
                            self.bvb_matches(ui, &d);
                        });
                        ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(right_w);
                            pane_spacing(ui);
                            self.bvb_table(ui, &d);
                            self.bvb_squad(ui, &d);
                        });
                    });
                } else {
                    self.bvb_matches(ui, &d);
                    self.bvb_table(ui, &d);
                    self.bvb_squad(ui, &d);
                }
                ui.add_space(28.0);
            });
        });
    }

    fn bvb_hero(&mut self, ui: &mut Ui, d: &BvbData) {
        egui::Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(CARD_RADIUS))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let narrow = ui.available_width() < 560.0;
                let mut stats = false;
                let top = ui.max_rect();
                ui.horizontal(|ui| {
                    self.club_crest_in(ui, &d.team, Some("Germany"), if narrow { 56.0 } else { 72.0 });
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(RichText::new("Borussia Dortmund").font(head(if narrow { 27.0 } else { 34.0 })).color(TEXT_PRIMARY)).truncate());
                        if let Some(r) = &d.row {
                            ui.label(RichText::new(format!("{}{} in the Bundesliga · {} pts · {} played", d.place, ordinal(d.place), r.pts, r.mp)).font(body(13.0)).color(TEXT_SECONDARY));
                        } else {
                            ui.label(RichText::new("Bundesliga table not downloaded yet").font(body(13.0)).color(TEXT_SECONDARY));
                        }
                        if !d.form.is_empty() {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Form").font(semi(11.0)).color(TEXT_MUTED));
                                for r in &d.form {
                                    result_badge(ui, r.gf, r.ga);
                                }
                            });
                        }
                    });
                });
                if let Some(r) = &d.row {
                    ui.add_space(14.0);
                    outcome_tiles(ui, r.w as u32, r.d as u32, r.l as u32);
                    ui.add_space(14.0);
                    let xpts = d.xpts.iter().find(|(t, _)| is_dortmund(t)).map(|(_, v)| *v);
                    let xplace = d.xpts.iter().position(|(t, _)| is_dortmund(t)).map(|i| i + 1);
                    // frame rows are chunked by width, never horizontal_wrapped (it widens the screen)
                    let mut chips: Vec<(&str, String)> = vec![("Goals", format!("{}-{}", r.gf, r.ga))];
                    if r.has_events() {
                        chips.push(("xG", format!("{:.1}", r.xg)));
                        chips.push(("xGA", format!("{:.1}", r.xga)));
                        chips.push(("xGD", format!("{:+.1}", r.xgd())));
                    }
                    if let (Some(x), Some(xp)) = (xpts, xplace) {
                        chips.push(("xPts", format!("{x:.1} ({xp}{})", ordinal(xp))));
                    }
                    let cols = ((ui.available_width() / (108.0 * text_scale_pct() as f32 / 100.0)) as usize).clamp(1, 6);
                    for chunk in chips.chunks(cols) {
                        ui.horizontal(|ui| {
                            for (label, value) in chunk {
                                metric_chip(ui, label, value, true);
                            }
                        });
                        ui.add_space(6.0);
                    }
                    if xpts.is_some() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("xPts: expected points from each match's xG for and against (Poisson scorelines), event matches only.").font(body(11.5)).color(TEXT_MUTED));
                    }
                    if narrow {
                        ui.add_space(12.0);
                        stats |= ghost(ui, "Team season stats", true);
                    }
                }
                if !narrow && d.row.is_some() {
                    // the way on stands in the corner, beside the name
                    let r = egui::Rect::from_min_size(egui::pos2(top.right() - 170.0, top.top()), Vec2::new(170.0, 44.0));
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Min)));
                    stats |= ghost(&mut c, "Team season stats", true);
                }
                if stats {
                    self.push(Screen::Team { league: "bundesliga".into(), team: d.team.clone() });
                }
            });
    }

    fn bvb_next(&mut self, ui: &mut Ui, f: &Fixture) {
        let t = super::Ticket {
            home: &f.home,
            away: &f.away,
            crests: self.club_crests(&ui.ctx().clone(), &f.home, &f.away),
            score: None,
            over: &super::kickoff_text(&f.kickoff),
            left: (&f.competition, String::new()),
            right: ("Fixture", String::new()),
            tone: Tone::Silver,
            progress: None,
        };
        let w = ui.available_width();
        super::ticket(ui, w, &t);
    }

    fn bvb_matches(&mut self, ui: &mut Ui, d: &BvbData) {
        section_title(ui, "Matches", true);
        ui.label(RichText::new("Bundesliga and Champions League, newest first. Tap a match to open its hub.").font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(10.0);
        if d.matches.is_empty() {
            ui.label(RichText::new("No Dortmund matches in the catalog yet. Pull the weekly update from Home.").font(body(13.0)).color(TEXT_SECONDARY));
            return;
        }
        let ctx = ui.ctx().clone();
        let mut open: Option<CatalogMatch> = None;
        let w = ui.available_width();
        // a computer window lists them, one line a match, as everywhere else
        if self.class != crate::layout::Class::Compact {
            for (_, m) in &d.matches {
                let slug = self.data.catalog.as_ref().and_then(|c| c.leagues.iter().find(|l| l.matches.iter().any(|x| x.id == m.id)).map(|l| l.slug.clone())).unwrap_or_default();
                if self.match_row(ui, &slug, m, w) {
                    open = Some(m.clone());
                }
            }
            if let Some(m) = open {
                self.open_remote(&ctx, &m);
            }
            return;
        }
        let cols = crate::layout::columns(w, 270.0, 16.0).clamp(1, 2);
        let cw = crate::layout::column_w(w, cols, 16.0);
        let list: Vec<_> = d.matches.iter().enumerate().collect();
        for row in list.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for (i, (comp, m)) in row {
                    if self.catalog_ticket(ui, comp, m, cw, Tone::at(*i, cols)) {
                        open = Some(m.clone());
                    }
                }
            });
            ui.add_space(8.0);
        }
        if let Some(m) = open {
            self.open_remote(&ctx, &m);
        }
    }

    fn bvb_table(&mut self, ui: &mut Ui, d: &BvbData) {
        section_title(ui, "Bundesliga table", true);
        if d.table.is_empty() || d.place == 0 {
            ui.label(RichText::new("No Bundesliga table yet. Download the season files from Home or Settings > League data.").font(body(13.0)).color(TEXT_SECONDARY));
            return;
        }
        ui.label(RichText::new("Dortmund and the clubs around them. Pts is the real table; xPts is the expected-points view.").font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(10.0);
        let start = d.place.saturating_sub(3);
        let end = (d.place + 2).min(d.table.len());
        let w = ui.available_width();
        // header
        let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());
        let cols: [(&str, f32); 5] = [("MP", w - 196.0), ("GD", w - 146.0), ("Pts", w - 96.0), ("xPts", w - 18.0), ("", 0.0)];
        ui.painter().text(egui::pos2(hr.left() + 44.0, hr.center().y), egui::Align2::LEFT_CENTER, "CLUB", semi(11.0), TEXT_SECONDARY);
        for (name, x) in cols.iter().take(4) {
            ui.painter().text(egui::pos2(hr.left() + x, hr.center().y), egui::Align2::RIGHT_CENTER, *name, semi(11.0), if *name == "Pts" { ACCENT } else { TEXT_SECONDARY });
        }
        for (i, r) in d.table[start..end].iter().enumerate() {
            let pos = start + i + 1;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
            let bvb = is_dortmund(&r.team);
            if bvb {
                ui.painter().rect_filled(rect, PILL_RADIUS as f32, BG_SELECTED);
                ui.painter().rect_stroke(rect, PILL_RADIUS as f32, Stroke::new(1.0, BVB_YELLOW), egui::StrokeKind::Inside);
            } else {
                zebra(ui, rect, i);
                if resp.hovered() {
                    ui.painter().rect_filled(rect, PILL_RADIUS as f32, BG_HOVER);
                }
            }
            let p = ui.painter();
            p.text(egui::pos2(rect.left() + 16.0, rect.center().y), egui::Align2::CENTER_CENTER, pos.to_string(), fig(18.0), if bvb { BVB_YELLOW } else { TEXT_SECONDARY });
            let crest_r = egui::Rect::from_center_size(egui::pos2(rect.left() + 42.0, rect.center().y), Vec2::splat(26.0));
            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(crest_r));
            self.club_crest(&mut cui, &r.team, 26.0);
            let g = trunc(ui, &r.team, semi(13.0), TEXT_PRIMARY, w - 278.0);
            ui.painter().galley(egui::pos2(rect.left() + 62.0, rect.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
            let xpts = d.xpts.iter().find(|(t, _)| t == &r.team).map(|(_, v)| format!("{v:.1}")).unwrap_or_else(|| "—".into());
            let vals = [r.mp.to_string(), signed(r.gd() as i64), r.pts.to_string(), xpts];
            for (j, v) in vals.iter().enumerate() {
                let col = if j == 2 { ACCENT } else { TEXT_PRIMARY };
                let font = if j == 2 { fig(19.0) } else { body(13.0) };
                ui.painter().text(egui::pos2(rect.left() + cols[j].1, rect.center().y), egui::Align2::RIGHT_CENTER, v, font, col);
            }
            if resp.clicked() {
                self.push(Screen::Team { league: "bundesliga".into(), team: r.team.clone() });
            }
        }
        ui.add_space(8.0);
        if ghost(ui, "Full Bundesliga table", true) {
            self.data.t_league = matchhub::catalog::League::TOP5.iter().position(|l| *l == matchhub::catalog::League::Bundesliga).unwrap_or(2);
            self.tab(Screen::Table);
        }
    }

    fn bvb_squad(&mut self, ui: &mut Ui, d: &BvbData) {
        section_title(ui, "Squad", true);
        if d.squad.is_empty() {
            ui.label(RichText::new("No Dortmund players in the scouting index yet.").font(body(13.0)).color(TEXT_SECONDARY));
            return;
        }
        ui.label(RichText::new("Most minutes first. Tap a player for their season card.").font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(10.0);
        let w = ui.available_width();
        let mut open: Option<u64> = None;
        for (i, p) in d.squad.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 48.0), Sense::click());
            zebra(ui, rect, i);
            if resp.hovered() {
                ui.painter().rect_filled(rect, PILL_RADIUS as f32, BG_HOVER);
            }
            let role = p.role.map(|r| r.label()).unwrap_or("–");
            let g = trunc(ui, &p.name, semi(13.5), TEXT_PRIMARY, w - 234.0);
            self.avatar(ui, egui::pos2(rect.left() + 30.0, rect.center().y), 36.0, p.id, &p.name);
            ui.painter().galley(egui::pos2(rect.left() + 58.0, rect.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
            ui.painter().text(egui::pos2(rect.right() - 118.0, rect.center().y), egui::Align2::RIGHT_CENTER, format!("{role} · {:.0}'", p.minutes), body(12.0), TEXT_SECONDARY);
            ui.painter().text(egui::pos2(rect.right() - 14.0, rect.center().y), egui::Align2::RIGHT_CENTER, format!("{:.0}G · {:.1}xG", p.value("Goals"), p.value("xG")), semi(12.5), TEXT_PRIMARY);
            if resp.clicked() {
                open = Some(p.id);
            }
        }
        if let Some(id) = open {
            self.push(Screen::ScoutPlayer(id));
        }
    }
}

fn trunc(ui: &Ui, text: &str, font: egui::FontId, col: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let whole = ui.painter().layout_no_wrap(text.to_string(), font.clone(), col);
    if whole.size().x <= max_w.max(20.0) {
        return whole;
    }
    let mut s = text.to_string();
    while s.chars().count() > 1 {
        s.pop();
        let g = ui.painter().layout_no_wrap(format!("{s}…"), font.clone(), col);
        if g.size().x <= max_w.max(20.0) {
            return g;
        }
    }
    whole
}

fn ordinal(n: usize) -> &'static str {
    match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dortmund_names_match() {
        assert!(is_dortmund("Borussia Dortmund"));
        assert!(is_dortmund("Dortmund"));
        assert!(is_dortmund("BVB"));
        assert!(!is_dortmund("Borussia Mönchengladbach"));
    }
    #[test]
    fn expected_points_are_sane() {
        assert!((expected_points(1.0, 1.0) - 1.34).abs() < 0.05);
        assert!(expected_points(2.5, 0.5) > 2.2);
        assert!(expected_points(0.5, 2.5) < 0.5);
        assert!(expected_points(0.0, 0.0) > 0.0);
    }
}
