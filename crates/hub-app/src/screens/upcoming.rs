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
    kickoff_text_in(iso, *chrono::Local::now().offset())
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
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    self.club_crest(ui, &f.home, 22.0);
                    ui.label(RichText::new(&f.home).font(semi(13.0)).color(fg()));
                    ui.label(RichText::new("v").font(body(12.0)).color(sub()));
                    self.club_crest(ui, &f.away, 22.0);
                    ui.label(RichText::new(&f.away).font(semi(13.0)).color(fg()));
                    // a computer window has room on the line itself: the preview sits at its right end
                    if !compact && can_preview {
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
                if compact && can_preview && ghost(ui, "Preview in Compare", lt()) {
                    self.preview_in_compare(f);
                }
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
