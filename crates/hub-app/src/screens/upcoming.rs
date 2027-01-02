//! Upcoming fixtures (ESPN) with the Fantasy Premier League difficulty, on Home and on the team season page, and the
//! one-click preview of a fixture in Compare > Season.

use super::*;
use matchhub::sources::espn::Fixture;

/// `2026-12-06T16:30Z` (UTC) shown in the given offset: `Sun 6 Dec · 16:30`.
pub fn kickoff_text_in(iso: &str, offset: chrono::FixedOffset) -> String {
    match chrono::DateTime::parse_from_str(&iso.replace('Z', "+0000"), "%Y-%m-%dT%H:%M%z") {
        Ok(t) => t.with_timezone(&offset).format("%a %-d %b · %H:%M").to_string(),
        Err(_) => iso.to_string(),
    }
}

/// Kick-off in this computer's time zone.
pub fn kickoff_text(iso: &str) -> String {
    // the offset of that day, not of today: the clocks may change in between
    let offset = chrono::DateTime::parse_from_str(&iso.replace('Z', "+0000"), "%Y-%m-%dT%H:%M%z").map(|t| *t.with_timezone(&chrono::Local).offset());
    kickoff_text_in(iso, offset.unwrap_or_else(|_| *chrono::Local::now().offset()))
}

impl App {
    /// (competition slug, club name) of a canonical club in the current season's team rows: what Compare > Season needs.
    pub fn compare_key(&self, club: &str) -> Option<(String, String)> {
        let t = self.data.team_rows.as_ref()?;
        // a domestic league first: a club's European rows are a small part of its season
        let slugs: Vec<&str> = matchhub::catalog::League::TOP5.iter().map(|l| l.slug()).collect();
        t.rows.iter().filter(|r| r.season == t.season && r.club == club).min_by_key(|r| slugs.iter().position(|s| *s == r.league).unwrap_or(99)).map(|r| (r.league.clone(), r.team.clone()))
    }

    /// FPL availability of a scouting row: `(status letter, chance)`, None when the player is available or unknown.
    pub fn availability_of(&self, p: &matchhub::catalog::ScoutPlayerRow) -> Option<(String, Option<u8>)> {
        let feeds = self.data.feeds.as_ref()?;
        if p.league != "premier-league" {
            return None;
        }
        let club = matchhub::entities::entities().club_key(&p.team, Some("England"));
        let a = feeds.availability(p.id, &p.name, &club)?;
        if a.status == "a" { None } else { Some((a.status.clone(), a.chance)) }
    }

    /// Canonical club key of a team of the current season rows.
    pub fn club_of(&self, league: &str, team: &str) -> Option<String> {
        let t = self.data.team_rows.as_ref()?;
        t.rows.iter().find(|r| r.season == t.season && r.league == league && r.team == team).map(|r| r.club.clone())
    }

    /// Opens Compare > Season preloaded with the two clubs of a fixture.
    pub fn preview_in_compare(&mut self, f: &Fixture) {
        let (Some(l), Some(r)) = (self.compare_key(&f.home_club), self.compare_key(&f.away_club)) else { return };
        self.data.t_season = String::new();
        self.compare.players_mode = false;
        self.compare.season_mode = true;
        self.compare.s_left = Some(l);
        self.compare.s_right = Some(r);
        self.push(Screen::Compare);
    }

    /// One fixture on a phone: both clubs share the width, the day under them; a tap compares the two.
    fn upcoming_line(&mut self, ui: &mut Ui, f: &Fixture, can_preview: bool, fdr: Vec<u8>) {
        let k = text_scale_pct() as f32 / 100.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0 * k), if can_preview { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_preview, format!("{} v {}", f.home, f.away)));
        let p = ui.painter().clone();
        if resp.is_pointer_button_down_on() {
            p.rect_filled(r.expand2(Vec2::new(8.0, 0.0)), 12.0, BG_CONTROL);
        }
        let right = r.right() - if can_preview { 20.0 } else { 0.0 };
        let room = right - r.left() - 24.0;
        let y = r.top() + 18.0 * k;
        let mut x = r.left();
        // both names in one size
        let font = fit_font(ui, &format!("{}{}", f.home, f.away), semi(13.0), right - r.left() - 84.0);
        let home_w = ((room - 56.0) / 2.0).max(room - 60.0 - ui.painter().layout_no_wrap(f.away.clone(), font.clone(), fg()).size().x);
        for (i, name) in [&f.home, &f.away].into_iter().enumerate() {
            let cr = egui::Rect::from_center_size(egui::pos2(x + 11.0, y), Vec2::splat(22.0));
            self.club_crest(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), name, 22.0);
            let g = cut_line(ui, name, font.clone(), fg(), if i == 0 { home_w } else { right - x - 32.0 });
            let end = x + 28.0 + g.size().x;
            p.galley(egui::pos2(x + 28.0, y - g.size().y / 2.0), g, fg());
            if i == 0 {
                p.text(egui::pos2(end + 12.0, y), egui::Align2::CENTER_CENTER, "v", body(12.0), sub());
                x = end + 24.0;
            }
        }
        let g = super::one_line(ui, &format!("{} · {}", kickoff_text(&f.kickoff), f.competition), body(12.0), sub(), right - r.left() - 40.0);
        let line = egui::pos2(r.left(), r.top() + 33.0 * k);
        let after = line + Vec2::new(g.size().x + 8.0, -2.0);
        p.galley(line, g, sub());
        if let Some(d) = fdr.first() {
            fdr_badge(&mut ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(after, Vec2::new(40.0, 20.0)))), *d);
        }
        if can_preview {
            crate::icon::paint(&p, egui::pos2(r.right() - 6.0, r.center().y), crate::icon::CARET_RIGHT, 14.0, false, sub());
        }
        if resp.clicked() {
            self.preview_in_compare(f);
        }
    }

    /// The Upcoming Fixtures card. `club` limits it to one club's next fixtures (the team season page).
    pub fn upcoming_strip(&mut self, ui: &mut Ui, club: Option<&str>) {
        let Some(feeds) = self.data.feeds.clone() else { return };
        let fixtures: Vec<Fixture> = match club {
            Some(c) => feeds.fixtures_of(c, 3).into_iter().cloned().collect(),
            None => feeds.next(5).into_iter().cloned().collect(),
        };
        if fixtures.is_empty() {
            return;
        }
        ui.add_space(12.0);
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Upcoming fixtures").font(head(20.0)).color(TEXT_PRIMARY));
            for (i, f) in fixtures.iter().enumerate() {
                if i > 0 {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(r, 0.0, BORDER_SUBTLE);
                }
                let compact = self.class == crate::layout::Class::Compact;
                let can_preview = self.compare_key(&f.home_club).is_some() && self.compare_key(&f.away_club).is_some();
                if compact {
                    self.upcoming_line(ui, f, can_preview, match club {
                        Some(c) if c == f.home_club => feeds.fdr(&f.home_club, &f.away_club).into_iter().collect(),
                        Some(_) => feeds.fdr(&f.away_club, &f.home_club).into_iter().collect(),
                        None => vec![],
                    });
                    continue;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    self.club_crest(ui, &f.home, 22.0);
                    ui.label(RichText::new(&f.home).font(semi(13.0)).color(fg()));
                    ui.label(RichText::new("v").font(body(12.0)).color(sub()));
                    self.club_crest(ui, &f.away, 22.0);
                    ui.label(RichText::new(&f.away).font(semi(13.0)).color(fg()));
                    // a computer window has room on the line itself: the preview sits at its right end
                    if can_preview {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if chip(ui, "Preview", false, lt()) {
                                self.preview_in_compare(f);
                            }
                        });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{} · {}", kickoff_text(&f.kickoff), f.competition)).font(body(12.0)).color(sub()));
                    // the official difficulty, Premier League only: from each side's point of view
                    if let (Some(h), Some(a)) = (feeds.fdr(&f.home_club, &f.away_club), feeds.fdr(&f.away_club, &f.home_club)) {
                        match club {
                            Some(c) if c == f.home_club => fdr_badge(ui, h),
                            Some(_) => fdr_badge(ui, a),
                            None => {
                                fdr_badge(ui, h);
                                ui.label(RichText::new("FDR").font(body(11.0)).color(sub()));
                                fdr_badge(ui, a);
                            }
                        }
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kickoffs_are_utc_converted_to_the_viewers_offset() {
        let utc = chrono::FixedOffset::east_opt(0).unwrap();
        let cet = chrono::FixedOffset::east_opt(3600).unwrap();
        assert_eq!(kickoff_text_in("2026-12-06T16:30Z", utc), "Sun 6 Dec · 16:30");
        assert_eq!(kickoff_text_in("2026-12-06T23:30Z", cet), "Mon 7 Dec · 00:30");
        assert_eq!(kickoff_text_in("soon", utc), "soon");
    }
}
