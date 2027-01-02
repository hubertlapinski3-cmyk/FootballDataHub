//! Quick search (Ctrl K, or the field on Home): one box that finds matches, clubs, players and screens.

use super::avatar_disc;
use super::home::lens;
use super::one_line;
use crate::style::*;
use crate::{App, Screen};
use egui::{Align2, Key, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use matchhub::catalog::{CatalogMatch, League};

#[derive(Default)]
pub struct Finder {
    pub open: bool,
    query: String,
    /// what `hits` was found for: the text and the loaded season files
    pub(crate) asked: Option<(String, crate::data::Stamp, usize)>,
    hits: Vec<Hit>,
    at: usize,
    since: f64,
}

#[derive(Clone)]
enum Goal {
    Go(Screen),
    Saved(usize),
    Match(Box<CatalogMatch>),
}

#[derive(Clone)]
struct Hit {
    kind: &'static str,
    title: String,
    line: String,
    /// clubs whose crests stand in front, with their league
    crests: Vec<String>,
    slug: String,
    goal: Goal,
}

/// Lower case without accents, so "muller" finds Müller.
pub(super) fn plain(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ő' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ñ' | 'ń' | 'ň' => 'n',
            'ç' | 'ć' | 'č' => 'c',
            'š' | 'ś' | 'ş' | 'ș' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            'ł' => 'l',
            'đ' | 'ď' => 'd',
            'ř' => 'r',
            'ť' | 'ţ' | 'ț' => 't',
            'ý' | 'ÿ' => 'y',
            'ğ' => 'g',
            c => c,
        })
        .collect()
}

/// How well `text` answers the words of `q` (all have to be there): a hit at the start of a word beats one inside.
fn score(text: &str, q: &[String]) -> Option<i32> {
    let mut s = 0;
    for w in q {
        let i = text.find(w.as_str())?;
        s += if i == 0 { 6 } else if text.as_bytes()[i - 1].is_ascii_alphanumeric() { 1 } else { 4 };
    }
    Some(s * 100 - text.len() as i32)
}

impl App {
    pub fn open_search(&mut self) {
        self.finder = Finder { open: true, since: self.now, ..Default::default() };
    }

    fn find(&self, query: &str) -> Vec<Hit> {
        let screens = [("Home", Screen::Home), ("Matches", Screen::Matches), ("BVB", Screen::Bvb), ("Scout", Screen::Scout), ("Fantasy", Screen::Fantasy), ("Tables", Screen::Table), ("Compare", Screen::Compare), ("Characters", Screen::Designer), ("Creator", Screen::Creator), ("Settings", Screen::Settings)].into_iter().filter(|(_, s)| !(crate::phone() && s.computer_only())).collect::<Vec<_>>();
        let screen = |(n, s): &(&str, Screen)| Hit { kind: "Screen", title: n.to_string(), line: String::new(), crests: vec![], slug: String::new(), goal: Goal::Go(s.clone()) };
        let saved = |i: usize| {
            let s = &self.lib.entries[i].s;
            Hit { kind: "Report", title: format!("{} {}–{} {}", s.home, s.score[0], s.score[1], s.away), line: format!("{} · {}", s.competition, short_date(&s.date)), crests: vec![s.home.clone(), s.away.clone()], slug: String::new(), goal: Goal::Saved(i) }
        };
        let q: Vec<String> = plain(query).split_whitespace().map(str::to_string).collect();
        if q.is_empty() {
            // nothing typed yet: the reports opened last, then the screens
            return (0..self.lib.entries.len().min(4)).map(saved).chain(screens.iter().map(screen)).collect();
        }
        let mut out: Vec<(i32, Hit)> = vec![];
        for s in &screens {
            if let Some(k) = score(&plain(s.0), &q) {
                out.push((k + 500, screen(s)));
            }
        }
        for i in 0..self.lib.entries.len() {
            let s = &self.lib.entries[i].s;
            if let Some(k) = score(&plain(&format!("{} {} {}", s.home, s.away, s.competition)), &q) {
                out.push((k + 60, saved(i)));
            }
        }
        let top = |v: &mut Vec<(i32, Hit)>, n: usize| {
            v.sort_by(|a, b| b.0.cmp(&a.0));
            v.truncate(n);
        };
        if let Some(c) = &self.data.catalog {
            let mut clubs = vec![];
            let mut games = vec![];
            for l in &c.leagues {
                let Some(league) = League::from_slug(&l.slug) else { continue };
                if league.top5() {
                    for t in &l.teams {
                        if let Some(k) = score(&plain(t), &q) {
                            clubs.push((k + 330, Hit { kind: "Club", title: t.clone(), line: league.pill().to_string(), crests: vec![t.clone()], slug: l.slug.clone(), goal: Goal::Go(Screen::Team { league: l.slug.clone(), team: t.clone() }) }));
                        }
                    }
                }
                // the five leagues, and the Champions League nights of the BVB tab
                for m in l.matches.iter().filter(|m| league.top5() || (league == League::ChampionsLeague && (super::bvb::is_dortmund(&m.home) || super::bvb::is_dortmund(&m.away)))) {
                    if let Some(k) = score(&plain(&format!("{} {} {}", m.home, m.away, m.date)), &q) {
                        // of two matches that fit alike the newer one comes first
                        let days = m.date.get(..10).and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).map(|d| (self.data.today() - d).num_days() as i32).unwrap_or(999);
                        games.push((k - days, m, l.slug.clone(), league.pill()));
                    }
                }
            }
            top(&mut clubs, 4);
            out.append(&mut clubs);
            games.sort_by(|a, b| b.0.cmp(&a.0));
            for (k, m, slug, league) in games.into_iter().take(8) {
                if self.lib.entries.iter().any(|e| e.s.id == m.id) {
                    continue;
                }
                out.push((k, Hit { kind: "Match", title: format!("{} {}–{} {}", m.home, m.score[0], m.score[1], m.away), line: format!("{league} · {}", super::home::day_text(&m.date, self.data.today())), crests: vec![m.home.clone(), m.away.clone()], slug, goal: Goal::Match(Box::new(m.clone())) }));
            }
        }
        if let Some(ix) = &self.data.index {
            let mut v = vec![];
            for p in &ix.players {
                if let Some(k) = score(&plain(&p.name), &q) {
                    v.push((k + 200 + (p.minutes / 60.0) as i32, p));
                }
            }
            v.sort_by(|a, b| b.0.cmp(&a.0));
            for (k, p) in v.into_iter().take(6) {
                out.push((k, Hit { kind: "Player", title: p.name.clone(), line: format!("{} · {:.0} minutes", p.team, p.minutes), crests: vec![p.team.clone()], slug: p.league.clone(), goal: Goal::Go(Screen::ScoutPlayer(p.id)) }));
            }
        }
        top(&mut out, 14);
        out.into_iter().map(|x| x.1).collect()
    }

    /// The panel over whatever is on screen. Up, Down and Enter work without the mouse; Escape closes it.
    pub fn search_panel(&mut self, ctx: &egui::Context) {
        if !self.finder.open {
            return;
        }
        let win = ctx.content_rect();
        let k = if still() { 1.0 } else { ease_out((self.now - self.finder.since) as f32 / MOTION) };
        if k < 1.0 {
            ctx.request_repaint();
        }
        // a click beside the panel closes it
        let veil = egui::Area::new(egui::Id::unique("finder_veil")).order(egui::Order::Foreground).fixed_pos(win.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(win.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, alpha(BG_BASE, (k * 190.0) as u8));
            resp.clicked()
        });
        let (esc, up, down, enter) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::Escape), i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, Key::Enter)));
        if veil.inner || esc {
            self.finder.open = false;
            return;
        }
        let stamp = (self.finder.query.clone(), self.data.stamp(), self.lib.entries.len());
        if self.finder.asked.as_ref() != Some(&stamp) {
            self.finder.hits = self.find(&stamp.0);
            self.finder.asked = Some(stamp);
            self.finder.at = 0;
        }
        let n = self.finder.hits.len();
        if n > 0 {
            if down {
                self.finder.at = (self.finder.at + 1) % n;
            }
            if up {
                self.finder.at = (self.finder.at + n - 1) % n;
            }
        }
        let hits = self.finder.hits.clone();
        let mut chosen = (enter && n > 0).then_some(self.finder.at);
        let w = (win.width() - 24.0).min(620.0);
        let pos = egui::pos2(win.center().x - w / 2.0, win.top() + (win.height() * 0.12).min(110.0) - (1.0 - k) * 10.0);
        egui::Area::new(egui::Id::unique("finder")).order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_opacity(k);
            egui::Frame::new().fill(BG_SURFACE).stroke(Stroke::new(1.0, BORDER_SUBTLE)).corner_radius(CARD_RADIUS).inner_margin(10).show(ui, |ui| {
                ui.set_width(w - 20.0);
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(40.0, 48.0), Sense::hover());
                    lens(ui.painter(), r.center(), TEXT_SECONDARY);
                    let f = ui.add_sized([ui.available_width() - 8.0, 48.0], egui::TextEdit::singleline(&mut self.finder.query).hint_text(RichText::new("Match, club, player or screen").color(TEXT_MUTED)).frame(egui::Frame::NONE).font(body(17.0)).text_color(TEXT_PRIMARY).align(Align2::LEFT_CENTER));
                    f.request_focus();
                });
                let (rule, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(rule, 0.0, BORDER_SUBTLE);
                ui.add_space(6.0);
                if hits.is_empty() {
                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| ui.label(RichText::new("Nothing by that name in this season's data").font(body(13.0)).color(TEXT_SECONDARY)));
                    ui.add_space(14.0);
                    return;
                }
                // egui keeps the size of an area: after a search without a hit the list would come back one line high
                let high = (win.height() * 0.62).min(520.0);
                ScrollArea::vertical().max_height(high).min_scrolled_height(high).id_salt("finder_hits").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, h) in hits.iter().enumerate() {
                        if self.finder_row(ui, i, h, up || down) {
                            chosen = Some(i);
                        }
                    }
                });
            });
        });
        if let Some(h) = chosen.and_then(|i| hits.get(i)) {
            self.finder.open = false;
            match h.goal.clone() {
                Goal::Saved(i) => self.open_saved(ctx, i),
                Goal::Match(m) => self.open_remote(ctx, &m),
                Goal::Go(Screen::Home) => self.go_home(),
                Goal::Go(s @ (Screen::Team { .. } | Screen::ScoutPlayer(_))) => self.push(s),
                Goal::Go(s) => self.tab(s),
            }
        }
    }

    fn finder_row(&mut self, ui: &mut Ui, i: usize, h: &Hit, keyed: bool) -> bool {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 48.0 * (text_scale_pct() as f32 / 120.0).max(1.0)), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &h.title));
        // the pointer takes over only when it moves, so it does not fight the arrow keys
        if resp.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.finder.at = i;
        }
        let on = self.finder.at == i;
        if on {
            ui.painter().rect_filled(r, 14.0, BG_CONTROL);
            if keyed {
                resp.scroll_to_me(None);
            }
        }
        let mut x = r.left() + 12.0;
        let face = match h.goal {
            Goal::Go(Screen::ScoutPlayer(id)) => self.face_tex(id, &h.title),
            _ => None,
        };
        if let Some(f) = &face {
            avatar_disc(ui.painter(), egui::pos2(x + 14.0, r.center().y), 17.0, &h.title, Some(f), Stroke::new(1.0, BORDER_SUBTLE), TEXT_SECONDARY);
            x += 34.0;
        }
        for c in h.crests.iter().filter(|_| face.is_none()) {
            let cr = Rect::from_center_size(egui::pos2(x + 14.0, r.center().y), Vec2::splat(28.0));
            self.club_crest_in(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), c, matchhub::crests::country_of_slug(&h.slug), 28.0);
            x += 34.0;
        }
        x += if h.crests.is_empty() { 0.0 } else { 6.0 };
        let p = ui.painter().clone();
        // a narrow list gives the room to the names; what it is shows in the crests and the second line
        let tag = w >= 460.0;
        let max = r.right() - x - if tag { 86.0 } else { 12.0 };
        let a = one_line(ui, &h.title, semi(14.0), TEXT_PRIMARY, max);
        let ah = a.size().y;
        if h.line.is_empty() {
            p.galley(egui::pos2(x, r.center().y - ah / 2.0), a, TEXT_PRIMARY);
        } else {
            let b = one_line(ui, &h.line, body(12.0), TEXT_SECONDARY, max);
            let y = r.center().y - (ah + b.size().y) / 2.0;
            p.galley(egui::pos2(x, y), a, TEXT_PRIMARY);
            p.galley(egui::pos2(x, y + ah), b, TEXT_SECONDARY);
        }
        if tag {
        p.text(egui::pos2(r.right() - 14.0, r.center().y), Align2::RIGHT_CENTER, h.kind, semi(11.0), if on { ACCENT } else { TEXT_MUTED });
        }
        resp.clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_and_word_order_do_not_matter() {
        let q: Vec<String> = plain("mul tho").split_whitespace().map(str::to_string).collect();
        assert!(score(&plain("Thomas Müller"), &q).is_some());
        assert!(score(&plain("Thomas Partey"), &q).is_none());
    }

    #[test]
    fn a_word_that_starts_with_the_text_comes_first() {
        let q = vec!["bar".to_string()];
        assert!(score("barcelona", &q) > score("fc barcelona", &q));
        assert!(score("fc barcelona", &q) > score("abarth club", &q));
    }
}
