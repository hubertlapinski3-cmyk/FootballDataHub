//! Tables > Players and Charts: season totals and per-90 figures of every player, split per league, as a table, a
//! scatter plot of any two stats, a ranking and a league comparison.

use super::*;
use crate::layout::Class;
use egui::{pos2, Align2, Pos2, Rect, ScrollArea, Shape};
use matchhub::catalog::{League, ScoutRole};
use matchhub::player_table::{self as pt, PlayerSeasonRow, PlayerTable, Stat, GROUPS};

const HEAD_H: f32 = 40.0;
const MINUTES: [f32; 5] = [0.0, 90.0, 270.0, 450.0, 900.0];
/// Per 90 a few minutes say nothing, so a floor applies until the reader picks another.
const PER90_FLOOR: f32 = 270.0;
const POSITIONS: [&str; 5] = ["All positions", "Goalkeepers", "Defenders", "Midfielders", "Forwards"];
/// Pairs worth a look, as (chip, across, up).
const PAIRS: [(&str, &str, &str); 7] = [
    ("Finishing", "xG", "Goals"),
    ("Creating", "xA (inferred)", "Assists"),
    ("Shooting", "Shots", "xG"),
    ("Goals and chances", "xG", "xA (inferred)"),
    ("Moving the ball", "Progressive actions", "Positive xT"),
    ("Dribbling", "Take-ons won", "Take-on success"),
    ("Winning it back", "Recoveries", "Defensive actions"),
];

pub struct PlayerStatsUi {
    /// Tables page: 0 Clubs, 1 Players, 2 Charts
    pub page: usize,
    /// competition slug, empty = every league
    pub league: String,
    pub per90: bool,
    pub group: usize,
    pub pos: usize,
    /// None = the default floor of the mode
    pub min: Option<f32>,
    pub query: String,
    /// label of the sorted stat; "Matches" and "Minutes" sort by those
    pub sort: &'static str,
    pub desc: bool,
    pub x: &'static str,
    pub y: &'static str,
    /// the player tapped in a chart: league and id
    pub picked: Option<(String, u64)>,
    cache: Option<(Key, Arc<Vec<usize>>)>,
}

#[derive(PartialEq, Clone)]
struct Key {
    table: (usize, usize),
    league: String,
    per90: bool,
    pos: usize,
    min: u32,
    query: String,
    sort: &'static str,
    desc: bool,
}

impl Default for PlayerStatsUi {
    fn default() -> Self {
        PlayerStatsUi { page: 0, league: League::PremierLeague.slug().into(), per90: false, group: 0, pos: 0, min: None, query: String::new(), sort: "Goals", desc: true, x: "xG", y: "Goals", picked: None, cache: None }
    }
}

fn pos_index(r: Option<ScoutRole>) -> usize {
    use matchhub::model::Role;
    match r.map(|r| r.broad()) {
        Some(Role::Goalkeeper) => 1,
        Some(Role::Defender) => 2,
        Some(Role::Midfielder) => 3,
        Some(Role::Forward) => 4,
        None => 0,
    }
}

fn pill_of(slug: &str) -> &str {
    League::from_slug(slug).map(|l| l.pill()).unwrap_or(slug)
}

fn stat(label: &str) -> &'static Stat {
    Stat::of(label).unwrap_or(&GROUPS[0].1[0])
}

fn axis_name(s: &Stat, per90: bool) -> String {
    if per90 && !s.is_share() { format!("{} per 90", s.label) } else { s.label.to_string() }
}

/// The competitions that have players, in app order.
fn leagues(t: &PlayerTable) -> Vec<League> {
    League::TOP5.iter().copied().chain([League::ChampionsLeague]).filter(|l| t.players.iter().any(|p| p.league == l.slug())).collect()
}

impl PlayerStatsUi {
    /// The player table was read again: the places worked out from the old one point anywhere.
    pub fn forget(&mut self) {
        self.cache = None;
    }
    fn floor(&self) -> f32 {
        self.min.unwrap_or(if self.per90 { PER90_FLOOR } else { 0.0 })
    }
    fn sort_value(&self, p: &PlayerSeasonRow) -> Option<f64> {
        match self.sort {
            "Matches" => Some(p.matches as f64),
            "Minutes" => Some(p.minutes as f64),
            s => stat(s).value(p, self.per90),
        }
    }
    /// Places of the players that pass the filters, sorted; worked out again only when something changes.
    /// The query is left out for the charts, which point at the hits instead.
    fn order(&mut self, t: &Arc<PlayerTable>, query: bool) -> Arc<Vec<usize>> {
        let q = if query { self.query.trim().to_lowercase() } else { String::new() };
        let key = Key { table: (Arc::as_ptr(t) as usize, t.players.len()), league: self.league.clone(), per90: self.per90, pos: self.pos, min: self.floor() as u32, query: q.clone(), sort: self.sort, desc: self.desc };
        if let Some((k, v)) = &self.cache {
            if *k == key {
                return v.clone();
            }
        }
        let mut v: Vec<(Option<f64>, usize)> = t
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| if self.league.is_empty() { League::from_slug(&p.league).is_some_and(|l| l.in_app()) } else { p.league == self.league })
            .filter(|(_, p)| p.minutes >= self.floor() && (self.pos == 0 || pos_index(p.role) == self.pos))
            .filter(|(_, p)| q.is_empty() || p.name.to_lowercase().contains(&q) || p.team.to_lowercase().contains(&q))
            .map(|(i, p)| (self.sort_value(p), i))
            .collect();
        // unknown figures stand last whatever the direction; equal ones by minutes
        v.sort_by(|a, b| {
            let o = match (a.0, b.0) {
                (Some(x), Some(y)) => if self.desc { y.total_cmp(&x) } else { x.total_cmp(&y) },
                (x, y) => x.is_none().cmp(&y.is_none()),
            };
            o.then(t.players[b.1].minutes.total_cmp(&t.players[a.1].minutes)).then(a.1.cmp(&b.1))
        });
        let v = Arc::new(v.into_iter().map(|x| x.1).collect::<Vec<_>>());
        self.cache = Some((key, v.clone()));
        v
    }
}

/// A chooser that fills `w`.
fn choose(ui: &mut Ui, id: &str, w: f32, now: &str, items: &[String]) -> Option<usize> {
    let mut hit = None;
    // the cell holds a long label to `w`; the box itself would take all the room there is
    ui.allocate_ui(Vec2::new(w, ui.spacing().interact_size.y), |ui| {
        egui::ComboBox::from_id_salt(id).truncate().width(w).height(360.0).selected_text(RichText::new(now).color(TEXT_PRIMARY)).show_ui(ui, |ui| {
            for (i, l) in items.iter().enumerate() {
                if ui.selectable_label(l == now, l).clicked() {
                    hit = Some(i);
                }
            }
        })
    });
    hit
}

impl App {
    pub(super) fn player_stats_page(&mut self, ui: &mut Ui) {
        let Some(t) = self.data.players.clone().filter(|t| !t.players.is_empty()) else {
            return self.no_team_data(ui);
        };
        let page = self.data.p_ui.page;
        ScrollArea::vertical().id_salt(("player_stats", page)).show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            ui.add_space(4.0);
            self.player_filters(ui, &t);
            if page == 1 {
                self.player_table(ui, &t);
            } else {
                self.player_charts(ui, &t);
            }
            ui.add_space(24.0);
        });
    }

    fn player_filters(&mut self, ui: &mut Ui, t: &Arc<PlayerTable>) {
        let ls = leagues(t);
        let mut names: Vec<&str> = ls.iter().map(|l| l.pill()).collect();
        names.push("All five");
        let u = &mut self.data.p_ui;
        if !u.league.is_empty() && !ls.iter().any(|l| l.slug() == u.league) {
            u.league = ls.first().map(|l| l.slug().to_string()).unwrap_or_default();
        }
        let cur = ls.iter().position(|l| l.slug() == u.league).unwrap_or(ls.len());
        if let Some(i) = chip_row(ui, "ps_league", &names, &|i| i == cur) {
            u.league = ls.get(i).map(|l| l.slug().to_string()).unwrap_or_default();
            u.picked = None;
        }
        if u.page == 1 {
            let (labels, g) = (GROUPS.map(|g| g.0), u.group);
            if let Some(i) = chip_row(ui, "ps_group", &labels, &|i| i == g) {
                u.group = i;
                u.sort = GROUPS[i].1[0].label;
                u.desc = true;
            }
        }
        let phone = self.class == Class::Compact;
        let u = &mut self.data.p_ui;
        let choosers = |ui: &mut Ui, u: &mut PlayerStatsUi, w: f32| {
            if let Some(i) = choose(ui, "ps_pos", w, POSITIONS[u.pos], &POSITIONS.map(String::from)) {
                u.pos = i;
            }
            let text = |m: f32| if m == 0.0 { "Any minutes".to_string() } else { format!("{m:.0}+ minutes") };
            if let Some(i) = choose(ui, "ps_min", w, &text(u.floor()), &MINUTES.map(text)) {
                u.min = Some(MINUTES[i]);
            }
        };
        let modes = |ui: &mut Ui, u: &mut PlayerStatsUi| {
            for (l, v) in [("Total", false), ("Per 90", true)] {
                if chip(ui, l, u.per90 == v, true) {
                    u.per90 = v;
                }
            }
        };
        let gap = ui.spacing().item_spacing.x;
        if phone {
            // the field takes what the two chips leave; larger text gives the chips a line of their own
            if text_scale_pct() > 110 {
                Self::search_box(ui, &mut u.query, "Player or club", true);
                ui.horizontal(|ui| modes(ui, u));
            } else {
                ui.horizontal(|ui| {
                    let w = ui.available_width() - 158.0;
                    ui.allocate_ui_with_layout(Vec2::new(w, 48.0), Layout::top_down(Align::Min), |ui| Self::search_box(ui, &mut u.query, "Player or club", true));
                    modes(ui, u);
                });
            }
            ui.horizontal(|ui| {
                let w = (ui.available_width() - gap) / 2.0;
                choosers(ui, u, w);
            });
        } else {
            // a turned phone: the field gives way first, then the choosers wrap
            let field = (ui.available_width() - 320.0 - 165.0 * text_scale_pct() as f32 / 100.0).clamp(160.0, 280.0);
            ui.horizontal_wrapped(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(field, 48.0), Layout::top_down(Align::Min), |ui| Self::search_box(ui, &mut u.query, "Player or club", true));
                modes(ui, u);
                choosers(ui, u, 150.0);
            });
        }
        ui.add_space(6.0);
    }

    fn open_player(&mut self, id: u64) {
        if self.data.index.as_ref().is_some_and(|i| i.find(id).is_some()) {
            self.push(Screen::ScoutPlayer(id));
        }
    }

    // ------------------------------------------------------------------ table

    fn player_table(&mut self, ui: &mut Ui, t: &Arc<PlayerTable>) {
        let phone = self.class == Class::Compact;
        let rows = self.data.p_ui.order(t, true);
        let u = &self.data.p_ui;
        let (per90, all) = (u.per90, u.league.is_empty());
        let scope = if all { "five leagues, one line per player and league".to_string() } else { League::from_slug(&u.league).map(|l| l.name().to_string()).unwrap_or_default() };
        ui.label(RichText::new(format!("{} · {scope} · {} · {}", many(rows.len(), "player"), t.season, if per90 { "per 90 minutes" } else { "season totals" })).font(body(12.0)).color(TEXT_SECONDARY));
        // a column nobody has a figure for is left out, and said so
        let have_extras = t.players.iter().any(|p| !p.extra.is_empty());
        let stats: Vec<&'static Stat> = GROUPS[u.group].1.iter().filter(|s| have_extras || !s.needs_extras()).collect();
        if stats.len() < GROUPS[u.group].1.len() {
            ui.label(RichText::new(if crate::phone() { "Assists, tackles, cards and other counts are being added from the matches on this phone" } else { "Assists, tackles, cards and other counts come with the next data update" }).font(body(12.0)).color(TEXT_SECONDARY));
        }
        ui.add_space(6.0);
        if rows.is_empty() {
            ui.label(RichText::new("No players match these filters").font(body(13.0)).color(TEXT_PRIMARY));
            return;
        }
        let k = (text_scale_pct() as f32 / 100.0).max(1.0);
        let row_h = 48.0 * k;
        let avail = ui.available_width();
        let left_w = if phone { (avail * 0.46).clamp(150.0, 230.0) } else { 300.0 };
        // matches and minutes, then the figures; on a phone the sorted figure comes first
        let mut cols: Vec<Option<&'static Stat>> = stats.iter().map(|s| Some(*s)).collect();
        if phone {
            if let Some(i) = stats.iter().position(|s| s.label == u.sort) {
                let c = cols.remove(i);
                cols.insert(0, c);
            }
        }
        let head = |c: &Option<&'static Stat>, i: usize| match c {
            Some(s) => (s.short, s.label),
            None if i == 0 => ("MP", "Matches"),
            None => ("Min", "Minutes"),
        };
        let at = if phone { 1.min(cols.len()) } else { 0 };
        cols.splice(at..at, [None, None]);
        let names: Vec<(&str, &'static str)> = cols.iter().enumerate().map(|(i, c)| head(c, i - at.min(i))).collect();
        let min_w = |i: usize| (ui.painter().layout_no_wrap(names[i].0.to_string(), semi(12.0), TEXT_PRIMARY).size().x + 28.0).max(if phone { 56.0 } else { 62.0 } * k.sqrt());
        let need: Vec<f32> = (0..cols.len()).map(min_w).collect();
        let spare = ((avail - left_w - need.iter().sum::<f32>()) / cols.len() as f32).max(0.0);
        let col_w: Vec<f32> = need.iter().map(|w| w + spare).collect();
        let stats_w: f32 = col_w.iter().sum();
        if left_w + stats_w > avail + 0.5 {
            ui.label(RichText::new("Swipe the figures sideways for more, tap a heading to sort").font(body(11.0)).color(TEXT_MUTED));
            ui.add_space(4.0);
        }
        // the page scrolls, the heading stays in view, and only the lines in view are drawn
        let top = ui.cursor().min;
        let clip = ui.clip_rect();
        let total_h = HEAD_H + rows.len() as f32 * row_h;
        let (area, _) = ui.allocate_exact_size(Vec2::new(avail, total_h), Sense::hover());
        let first = (((clip.top() - top.y - HEAD_H) / row_h).floor().max(0.0) as usize).min(rows.len());
        let last = (((clip.bottom() - top.y - HEAD_H) / row_h).ceil().max(0.0) as usize).min(rows.len());
        let head_y = clip.top().clamp(top.y, (area.bottom() - HEAD_H).max(top.y));
        let row_y = |i: usize| top.y + HEAD_H + i as f32 * row_h;
        let mut open = None;
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p) && clip.contains(*p) && p.y > head_y + HEAD_H).map(|p| ((p.y - top.y - HEAD_H) / row_h) as usize);
        let left = Rect::from_min_size(top, Vec2::new(left_w, total_h));
        let right = Rect::from_min_max(pos2(top.x + left_w, top.y), area.max);
        let line = |ui: &Ui, r: Rect, i: usize| {
            zebra(ui, r, i);
            if hover == Some(i) {
                ui.painter().rect_filled(r, 0.0, BG_HOVER);
            }
        };
        let resp = ui.interact(left, ui.scope_id().with("ps_left"), Sense::click());
        if resp.clicked() {
            open = resp.interact_pointer_pos().filter(|p| p.y > head_y + HEAD_H).map(|p| ((p.y - top.y - HEAD_H) / row_h) as usize);
        }
        for i in first..last {
            let p = &t.players[rows[i]];
            let r = Rect::from_min_size(pos2(left.left(), row_y(i)), Vec2::new(left_w, row_h));
            line(ui, r, i);
            let pa = ui.painter().clone();
            pa.text(pos2(r.left() + 26.0 * k, r.center().y), Align2::RIGHT_CENTER, (i + 1).to_string(), body(11.0), TEXT_SECONDARY);
            let mut x = r.left() + 32.0 * k;
            if !phone {
                self.avatar(ui, pos2(x + 15.0, r.center().y), 30.0, p.id, &p.name);
                x += 38.0;
            }
            let room = r.right() - x - 6.0;
            let g = one_line(ui, if phone { &p.short } else { &p.name }, semi(13.5), TEXT_PRIMARY, room);
            pa.galley(pos2(x, r.center().y - g.size().y + 1.0), g, TEXT_PRIMARY);
            let under = if all { format!("{} · {}", pill_of(&p.league), p.team) } else { p.team.clone() };
            let role = p.role.map(|r| r.label()).unwrap_or("");
            let g = one_line(ui, &if role.is_empty() { under } else { format!("{role} · {under}") }, body(11.0), TEXT_SECONDARY, room);
            pa.galley(pos2(x, r.center().y + 2.0), g, TEXT_SECONDARY);
        }
        ui.painter().rect_filled(Rect::from_min_size(pos2(left.left(), head_y), Vec2::new(left_w, HEAD_H)), 0.0, BG_BASE);
        ui.painter().text(pos2(left.left() + 32.0 * k, head_y + HEAD_H / 2.0), Align2::LEFT_CENTER, "PLAYER", semi(12.0), TEXT_SECONDARY);
        let mut sort_to = None;
        let (sort, desc) = (self.data.p_ui.sort, self.data.p_ui.desc);
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(right));
        ScrollArea::horizontal().id_salt("ps_x").content_margin(Margin::ZERO).auto_shrink([false, false]).show(&mut rui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(stats_w, total_h), Sense::click());
            let pa = ui.painter().clone();
            for i in first..last {
                let p = &t.players[rows[i]];
                let y = row_y(i);
                line(ui, Rect::from_min_size(pos2(r.left(), y), Vec2::new(stats_w, row_h)), i);
                let mut x = r.left();
                for (c, w) in cols.iter().zip(&col_w) {
                    x += w;
                    let (txt, on) = match c {
                        Some(s) => (s.value(p, per90).map(|v| s.text(v, per90)).unwrap_or_else(|| "-".into()), s.label == sort),
                        None if x - r.left() <= col_w[..=at].iter().sum::<f32>() + 0.5 => (p.matches.to_string(), sort == "Matches"),
                        None => (format!("{:.0}", p.minutes), sort == "Minutes"),
                    };
                    pa.text(pos2(x - 10.0, y + row_h / 2.0), Align2::RIGHT_CENTER, txt, if on { semi(14.0) } else { body(13.0) }, if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                }
            }
            pa.rect_filled(Rect::from_min_size(pos2(r.left(), head_y), Vec2::new(stats_w, HEAD_H)), 0.0, BG_BASE);
            let mut x = r.left();
            for (i, w) in col_w.iter().enumerate() {
                let (short, label) = names[i];
                let cell = Rect::from_min_size(pos2(x, head_y), Vec2::new(*w, HEAD_H));
                let on = label == sort;
                let arrow = if !on { "" } else if desc { crate::icon::CARET_DOWN } else { crate::icon::CARET_UP };
                pa.text(pos2(cell.right() - 10.0, cell.center().y), Align2::RIGHT_CENTER, format!("{short}{arrow}"), semi(12.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                if on {
                    pa.rect_filled(Rect::from_min_size(pos2(cell.right() - 28.0, cell.bottom() - 2.0), Vec2::new(18.0, 2.0)), 1.0, ACCENT);
                }
                if ui.interact(cell, ui.scope_id().with(("ps_sort", i)), Sense::click()).on_hover_text(label).clicked() {
                    sort_to = Some(label);
                }
                x += w;
            }
            if resp.clicked() {
                open = resp.interact_pointer_pos().filter(|p| p.y > head_y + HEAD_H).map(|p| ((p.y - top.y - HEAD_H) / row_h) as usize);
            }
        });
        ui.painter().line_segment([pos2(left.right(), top.y.max(clip.top())), pos2(left.right(), area.bottom())], Stroke::new(1.0, BORDER_SUBTLE));
        ui.painter().line_segment([pos2(area.left(), head_y + HEAD_H), pos2(area.right(), head_y + HEAD_H)], Stroke::new(1.0, BORDER_SUBTLE));
        if let Some(label) = sort_to {
            let u = &mut self.data.p_ui;
            u.desc = u.sort != label || !u.desc;
            u.sort = label;
        }
        if let Some(p) = open.and_then(|i| rows.get(i)) {
            self.open_player(t.players[*p].id);
        }
    }

    // ------------------------------------------------------------------ charts

    fn player_charts(&mut self, ui: &mut Ui, t: &Arc<PlayerTable>) {
        let have_extras = t.players.iter().any(|p| !p.extra.is_empty());
        let usable = |l: &str| have_extras || !stat(l).needs_extras();
        let pairs: Vec<_> = PAIRS.iter().filter(|p| usable(p.1) && usable(p.2)).collect();
        let chips: Vec<&str> = pairs.iter().map(|p| p.0).collect();
        let u = &mut self.data.p_ui;
        let (x, y) = (u.x, u.y);
        if let Some(i) = chip_row(ui, "ps_pairs", &chips, &|i| (pairs[i].1, pairs[i].2) == (x, y)) {
            (u.x, u.y) = (pairs[i].1, pairs[i].2);
        }
        let all: Vec<&'static Stat> = pt::stats().filter(|s| usable(s.label)).collect();
        let labels: Vec<String> = all.iter().map(|s| s.label.to_string()).collect();
        // larger text on a phone: the two axes go below each other
        let (k, room) = (text_scale_pct() as f32 / 100.0, ui.available_width());
        let stacked = k > 1.1 && room < 480.0;
        let w = if stacked { room - 50.0 * k - 8.0 } else { ((room - 60.0 * k - 28.0) / 2.0).min(240.0) };
        let mut axis = |ui: &mut Ui, name: &str, id: &str| {
            ui.label(RichText::new(name).font(semi(12.0)).color(TEXT_SECONDARY));
            let now = if id == "ps_ax" { u.x } else { u.y };
            if let Some(i) = choose(ui, id, w, now, &labels) {
                *(if id == "ps_ax" { &mut u.x } else { &mut u.y }) = all[i].label;
            }
        };
        if stacked {
            ui.horizontal(|ui| axis(ui, "Across", "ps_ax"));
            ui.horizontal(|ui| axis(ui, "Up", "ps_ay"));
        } else {
            ui.horizontal(|ui| {
                axis(ui, "Across", "ps_ax");
                axis(ui, "Up", "ps_ay");
            });
        }
        // the ranking follows the upright axis, so the list comes sorted by it
        let (kept_sort, kept_desc, kept_min) = (u.sort, u.desc, u.min);
        (u.sort, u.desc) = (u.y, true);
        // a share of two or three tries says nothing and would take the best corner
        if stat(u.x).is_share() || stat(u.y).is_share() {
            u.min = Some(u.min.unwrap_or(PER90_FLOOR));
        }
        let (rows, floor) = (u.order(t, false), u.floor());
        (u.sort, u.desc, u.min) = (kept_sort, kept_desc, kept_min);
        let (sx, sy, per90) = (stat(u.x), stat(u.y), u.per90);
        ui.add_space(8.0);
        let q = u.query.trim().to_lowercase();
        let pts: Vec<Dot> = rows
            .iter()
            .filter_map(|&i| {
                let p = &t.players[i];
                let lit = q.len() > 1 && (p.name.to_lowercase().contains(&q) || p.team.to_lowercase().contains(&q));
                Some(Dot { i, at: [sx.value(p, per90)? as f32, sy.value(p, per90)? as f32], lit })
            })
            .collect();
        if pts.len() < 2 {
            ui.label(RichText::new("No players match these filters").font(body(13.0)).color(TEXT_PRIMARY));
            return;
        }
        let w = ui.available_width();
        let phone = self.class == Class::Compact;
        let split = self.data.p_ui.league.is_empty();
        let title = format!("{} against {}", axis_name(sy, per90), axis_name(sx, per90));
        section_title(ui, &title, true);
        let about = if split { format!("{}, one plot per league, each on its own scale", many(pts.len(), "player")) } else { format!("{} · {}", many(pts.len(), "player"), pill_of(&self.data.p_ui.league)) };
        let about = if floor > 0.0 { format!("{about} · {floor:.0}+ minutes") } else { about };
        ui.label(RichText::new(format!("{about} · best towards the top right · dashed lines are the medians · tap a dot for the player")).font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(6.0);
        let axes = |pts: &[Dot]| Axes::of(pts, sx, sy, per90);
        let picked = self.data.p_ui.picked.clone();
        let mut pick = None;
        if split {
            let n = crate::layout::columns(w, 340.0, 16.0).min(3);
            let cw = crate::layout::column_w(w, n, 16.0);
            let ls: Vec<League> = leagues(t).into_iter().filter(|l| l.in_app()).collect();
            for chunk in ls.chunks(n) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for l in chunk {
                        ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                            let own: Vec<Dot> = pts.iter().filter(|d| t.players[d.i].league == l.slug()).copied().collect();
                            ui.label(RichText::new(format!("{} · {}", l.name(), count(own.len()))).font(semi(13.0)).color(TEXT_PRIMARY));
                            pick = scatter(ui, Vec2::new(cw, (cw * 0.8).min(340.0)), t, &own, &axes(&own), &picked, 5).or(pick);
                        });
                    }
                });
                ui.add_space(10.0);
            }
        } else {
            pick = scatter(ui, Vec2::new(w, if phone { w * 1.05 } else { (w * 0.52).min(620.0) }), t, &pts, &axes(&pts), &picked, if phone { 12 } else { 18 });
        }
        if let Some(i) = pick {
            let p = &t.players[i];
            self.data.p_ui.picked = Some((p.league.clone(), p.id));
        }
        if let Some(p) = self.data.p_ui.picked.clone().and_then(|(l, id)| t.players.iter().find(|p| p.id == id && p.league == l)) {
            self.picked_card(ui, p, sx, sy);
        }
        ui.add_space(14.0);
        let two = w >= 900.0;
        let cw = if two { (w - 28.0) / 2.0 } else { w };
        let bars = |s: &mut Self, ui: &mut Ui| {
            section_title(ui, &format!("Most {}", lower(sy, per90)), true);
            if let Some(id) = s.ranking(ui, t, &rows, sy, per90, split) {
                s.open_player(id);
            }
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 28.0;
            ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(cw);
                bars(self, ui);
                if !two {
                    ui.add_space(18.0);
                    self.league_spread(ui, t, sy);
                }
            });
            if two {
                ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(cw);
                    self.league_spread(ui, t, sy);
                });
            }
        });
    }

    /// The tapped player: who it is, the two figures as total and per 90, and the way to the season card.
    fn picked_card(&mut self, ui: &mut Ui, p: &PlayerSeasonRow, sx: &Stat, sy: &Stat) {
        ui.add_space(8.0);
        let mut open = false;
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(&p.name).font(semi(16.0)).color(TEXT_PRIMARY));
            ui.label(RichText::new(format!("{} · {} · {}, {:.0} minutes", p.team, pill_of(&p.league), many(p.matches as usize, "match"), p.minutes)).font(body(12.0)).color(TEXT_SECONDARY));
            for s in [sx, sy] {
                let v = |per90| s.value(p, per90).map(|v| s.text(v, per90)).unwrap_or_else(|| "-".into());
                ui.label(RichText::new(if s.is_share() { format!("{}: {}", s.label, v(false)) } else { format!("{}: {} in total, {} per 90", s.label, v(false), v(true)) }).font(body(13.0)).color(TEXT_PRIMARY));
            }
            if self.data.index.as_ref().is_some_and(|i| i.find(p.id).is_some()) {
                open = ghost(ui, "Season card", true);
            }
        });
        if open {
            self.open_player(p.id);
        }
    }

    /// The fifteen best as bars from zero.
    fn ranking(&mut self, ui: &mut Ui, t: &PlayerTable, rows: &[usize], s: &Stat, per90: bool, all: bool) -> Option<u64> {
        let top: Vec<(&PlayerSeasonRow, f64)> = rows.iter().filter_map(|&i| Some((&t.players[i], s.value(&t.players[i], per90)?))).take(15).collect();
        let max = top.iter().map(|x| x.1).fold(0.0, f64::max).max(1e-9);
        let w = ui.available_width();
        let k = (text_scale_pct() as f32 / 100.0).max(1.0);
        let (name_w, val_w) = ((w * 0.42).min(230.0), 52.0 * k);
        let mut hit = None;
        for (p, v) in top {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0 * k), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 8.0, BG_HOVER);
            }
            let g = one_line(ui, &p.short, semi(13.0), TEXT_PRIMARY, name_w - 8.0);
            ui.painter().galley(pos2(r.left() + 2.0, r.center().y - g.size().y + 1.0), g, TEXT_PRIMARY);
            let under = if all { format!("{} · {}", pill_of(&p.league), p.team) } else { p.team.clone() };
            let g = one_line(ui, &under, body(10.5), TEXT_SECONDARY, name_w - 8.0);
            ui.painter().galley(pos2(r.left() + 2.0, r.center().y + 1.0), g, TEXT_SECONDARY);
            let bw = (w - name_w - val_w) * (v.max(0.0) / max) as f32;
            let b = Rect::from_min_size(pos2(r.left() + name_w, r.center().y - 6.0), Vec2::new(bw.max(1.0), 12.0));
            ui.painter().rect_filled(b, CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, SERIES_A);
            ui.painter().text(pos2(b.right() + 8.0, r.center().y), Align2::LEFT_CENTER, s.text(v, per90), semi(13.0), TEXT_PRIMARY);
            if resp.clicked() {
                hit = Some(p.id);
            }
        }
        hit
    }

    /// The upright stat per league: the middle half of the players, the median and the best one.
    fn league_spread(&mut self, ui: &mut Ui, t: &PlayerTable, s: &Stat) {
        let u = &self.data.p_ui;
        // totals depend on how much each league has played, so this one is always per 90
        let floor = u.min.unwrap_or(PER90_FLOOR);
        section_title(ui, "League by league", true);
        ui.label(RichText::new(format!("{} · the bar holds the middle half of the players with {floor:.0}+ minutes, the line is the median, the dot the highest", axis_name(s, true))).font(body(12.0)).color(TEXT_SECONDARY));
        ui.add_space(4.0);
        let pos = u.pos;
        let sets: Vec<(League, [f64; 3], (f64, &str))> = leagues(t)
            .into_iter()
            .filter_map(|l| {
                let v: Vec<(f64, &str)> = t.players.iter().filter(|p| p.league == l.slug() && p.minutes >= floor && (pos == 0 || pos_index(p.role) == pos)).filter_map(|p| Some((s.value(p, true)?, p.short.as_str()))).collect();
                let best = v.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0))?;
                Some((l, pt::quartiles(v.iter().map(|x| x.0).collect())?, best))
            })
            .collect();
        if sets.is_empty() {
            ui.label(RichText::new("No players match these filters").font(body(13.0)).color(TEXT_PRIMARY));
            return;
        }
        let w = ui.available_width();
        let hi = sets.iter().map(|s| s.2 .0).fold(1e-6, f64::max);
        let lo = sets.iter().map(|s| s.1[0]).fold(0.0, f64::min);
        for (l, q, best) in sets {
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::hover());
            let pa = ui.painter().clone();
            let name = pa.text(pos2(r.left() + 2.0, r.top() + 10.0), Align2::LEFT_CENTER, l.name(), semi(13.0), TEXT_PRIMARY);
            let note = format!("median {} · {} {}", s.text(q[1], true), best.1, s.text(best.0, true));
            let g = one_line(ui, &note, body(12.0), TEXT_SECONDARY, (w - 130.0).min(r.right() - name.right() - 12.0));
            pa.galley(pos2(r.right() - g.size().x - 2.0, r.top() + 10.0 - g.size().y / 2.0), g, TEXT_SECONDARY);
            let (x0, x1, y) = (r.left() + 6.0, r.right() - 8.0, r.top() + 32.0);
            let at = |v: f64| x0 + ((v - lo) / (hi - lo).max(1e-9)) as f32 * (x1 - x0);
            pa.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, BORDER_SUBTLE));
            pa.rect_filled(Rect::from_min_max(pos2(at(q[0]), y - 6.0), pos2(at(q[2]).max(at(q[0]) + 2.0), y + 6.0)), 4.0, alpha(SERIES_A, 130));
            pa.line_segment([pos2(at(q[1]), y - 9.0), pos2(at(q[1]), y + 9.0)], Stroke::new(2.0, TEXT_PRIMARY));
            pa.circle_filled(pos2(at(best.0), y), 4.5, SERIES_A);
        }
    }
}

fn lower(s: &Stat, per90: bool) -> String {
    let n = axis_name(s, per90);
    // "xG" and "VAEP" keep their letters
    if n.chars().take(2).filter(|c| c.is_uppercase()).count() == 1 && n.chars().next().is_some_and(|c| c.is_uppercase()) { n[..1].to_lowercase() + &n[1..] } else { n }
}

#[derive(Clone, Copy)]
struct Dot {
    i: usize,
    at: [f32; 2],
    lit: bool,
}

/// Scale and wording of both axes of a plot.
struct Axes {
    of: [pt::Axis; 2],
    share: [bool; 2],
    names: [String; 2],
    /// goals and expected goals: the line where both are equal means something
    equal: bool,
}

impl Axes {
    fn of(pts: &[Dot], sx: &Stat, sy: &Stat, per90: bool) -> Axes {
        let fit = |k: usize, s: &Stat| pt::Axis::fit(&pts.iter().map(|d| d.at[k] as f64).collect::<Vec<_>>(), s);
        let mut of = [fit(0, sx), fit(1, sy)];
        let pair = (sx.label, sy.label);
        let equal = matches!(pair, ("xG", "Goals") | ("Goals", "xG") | ("xA (inferred)", "Assists") | ("Assists", "xA (inferred)"));
        // the line of equal figures is straight only when both axes stretch the same way
        if equal {
            let root = of.iter().any(|a| a.root);
            of.iter_mut().for_each(|a| a.root = root);
        }
        let name = |s: &Stat| if s.fewer_is_better() { format!("{}, reversed: fewer is better", axis_name(s, per90)) } else { axis_name(s, per90) };
        Axes { of, share: [sx.is_share(), sy.is_share()], names: [name(sx), name(sy)], equal }
    }
    /// The place in the plot, both from 0 to 1.
    fn place(&self, at: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|k| self.of[k].at(at[k] as f64) as f32)
    }
    fn tick(&self, k: usize, v: f64) -> String {
        if self.share[k] { return format!("{:.0}%", v * 100.0) }
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// One plot. Returns the player tapped.
fn scatter(ui: &mut Ui, size: Vec2, t: &PlayerTable, pts: &[Dot], ax: &Axes, picked: &Option<(String, u64)>, names: usize) -> Option<usize> {
    let (outer, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(outer);
    p.rect_filled(outer, CARD_RADIUS as f32, BG_SURFACE);
    let r = Rect::from_min_max(outer.min + Vec2::new(46.0, 34.0), outer.max - Vec2::new(18.0, 46.0));
    // room for the outermost dots and their names
    let inner = r.shrink(14.0);
    let at = |v: [f32; 2]| {
        let [x, y] = ax.place(v);
        pos2(inner.left() + x * inner.width(), inner.bottom() - y * inner.height())
    };
    let grid = Stroke::new(1.0, BORDER_SUBTLE);
    for k in 0..2 {
        let gap = if k == 0 { 44.0 / inner.width() } else { 26.0 / inner.height() };
        for v in ax.of[k].ticks(gap as f64) {
            let c = at([v as f32; 2]);
            if k == 0 {
                p.line_segment([pos2(c.x, r.top()), pos2(c.x, r.bottom())], grid);
                p.text(pos2(c.x, r.bottom() + 11.0), Align2::CENTER_CENTER, ax.tick(0, v), body(11.0), TEXT_SECONDARY);
            } else {
                p.line_segment([pos2(r.left(), c.y), pos2(r.right(), c.y)], grid);
                p.text(pos2(r.left() - 7.0, c.y), Align2::RIGHT_CENTER, ax.tick(1, v), body(11.0), TEXT_SECONDARY);
            }
        }
    }
    let g = one_line(ui, &ax.names[0], semi(12.0), TEXT_PRIMARY, outer.width() - 28.0);
    p.galley(pos2(r.center().x.min(outer.right() - 14.0 - g.size().x / 2.0) - g.size().x / 2.0, r.bottom() + 30.0 - g.size().y / 2.0), g, TEXT_PRIMARY);
    let name = p.text(pos2(outer.left() + 14.0, outer.top() + 16.0), Align2::LEFT_CENTER, &ax.names[1], semi(12.0), TEXT_PRIMARY);
    if ax.equal {
        let (a, b) = (ax.of[0].lo.max(ax.of[1].lo) as f32, ax.of[0].hi.min(ax.of[1].hi) as f32);
        if b > a {
            p.line_segment([at([a, a]), at([b, b])], Stroke::new(1.0, TEXT_MUTED));
        }
        let g = one_line(ui, "above the line: more than expected", body(10.5), TEXT_SECONDARY, outer.right() - 14.0 - name.right() - 10.0);
        p.galley(pos2(outer.right() - 14.0 - g.size().x, outer.top() + 16.0 - g.size().y / 2.0), g, TEXT_SECONDARY);
    }
    for k in 0..2 {
        if let Some([_, m, _]) = pt::quartiles(pts.iter().map(|d| d.at[k] as f64).collect()) {
            let m = m as f32;
            let line = if k == 0 { [pos2(at([m, m]).x, r.top()), pos2(at([m, m]).x, r.bottom())] } else { [pos2(r.left(), at([m, m]).y), pos2(r.right(), at([m, m]).y)] };
            p.extend(Shape::dashed_line(&line, Stroke::new(1.0, TEXT_MUTED), 5.0, 5.0));
        }
    }
    let over = resp.hover_pos().or(resp.interact_pointer_pos());
    let near = over.and_then(|o| pts.iter().map(|d| (d, at(d.at).distance(o))).filter(|x| x.1 < 22.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0));
    let is_picked = |d: &Dot| picked.as_ref().is_some_and(|(l, id)| t.players[d.i].id == *id && t.players[d.i].league == *l);
    let any_lit = pts.iter().any(|d| d.lit);
    let rad = if pts.len() > 250 { 3.5 } else { 4.5 };
    for d in pts.iter().filter(|d| !d.lit && !is_picked(d)) {
        p.circle(at(d.at), rad, alpha(SERIES_A, if any_lit { 70 } else { 170 }), Stroke::new(1.0, BG_SURFACE));
    }
    for d in pts.iter().filter(|d| d.lit || is_picked(d)) {
        p.circle(at(d.at), rad + 2.0, ACCENT, Stroke::new(1.5, BG_SURFACE));
    }
    if let Some(d) = near {
        p.circle_stroke(at(d.at), rad + 4.0, Stroke::new(1.5, TEXT_PRIMARY));
    }
    // names: the chosen ones, then those furthest out, where there is room
    let out = |d: &Dot| ax.place(d.at).iter().map(|v| v * v).sum::<f32>();
    let mut order: Vec<&Dot> = pts.iter().collect();
    order.sort_by(|a, b| (is_picked(b), b.lit).cmp(&(is_picked(a), a.lit)).then(out(b).total_cmp(&out(a))));
    let mut taken: Vec<Rect> = order.iter().map(|d| Rect::from_center_size(at(d.at), Vec2::splat(rad * 1.6))).collect();
    let mut left = names;
    // many hits of a search leave room for the best players
    let mut hits = 0;
    order.retain(|d| {
        hits += d.lit as usize;
        !d.lit || hits <= names / 2
    });
    for d in order.into_iter().take(names * 3) {
        if left == 0 {
            break;
        }
        let g = one_line(ui, &t.players[d.i].short, semi(11.0), TEXT_PRIMARY, 120.0);
        let (c, s, o) = (at(d.at), g.size(), rad + 3.0);
        let spots = [Vec2::new(-s.x / 2.0, -o - s.y), Vec2::new(-s.x / 2.0, o), Vec2::new(o, -s.y / 2.0), Vec2::new(-o - s.x, -s.y / 2.0), Vec2::new(rad, -o - s.y), Vec2::new(-rad - s.x, -o - s.y), Vec2::new(rad, o), Vec2::new(-rad - s.x, o)];
        if let Some(b) = spots.iter().map(|v| Rect::from_min_size(c + *v, s)).find(|b| r.expand(14.0).contains_rect(*b) && !taken.iter().any(|x| x.intersects(*b))) {
            p.galley(b.min, g, TEXT_PRIMARY);
            taken.push(b.expand2(Vec2::new(4.0, 0.0)));
            left -= 1;
        }
    }
    if let (Some(d), true) = (near, resp.hovered()) {
        let q = &t.players[d.i];
        let text = format!("{}, {}\n{}: {}\n{}: {}", q.name, q.team, ax.names[0], short_num(d.at[0], ax.share[0]), ax.names[1], short_num(d.at[1], ax.share[1]));
        tip(ui, &p, outer, at(d.at), text);
    }
    resp.clicked().then(|| near.map(|d| d.i)).flatten()
}

fn short_num(v: f32, share: bool) -> String {
    if share { format!("{:.0}%", v * 100.0) } else if v.fract().abs() < 1e-4 { format!("{v:.0}") } else { format!("{v:.2}") }
}

fn tip(ui: &Ui, p: &egui::Painter, outer: Rect, c: Pos2, text: String) {
    let g = ui.painter().layout(text, body(12.0), TEXT_PRIMARY, 220.0);
    let size = g.size() + Vec2::new(20.0, 14.0);
    let x = if c.x + 14.0 + size.x < outer.right() { c.x + 14.0 } else { c.x - 14.0 - size.x };
    let y = (c.y - size.y / 2.0).clamp(outer.top() + 4.0, (outer.bottom() - size.y - 4.0).max(outer.top() + 4.0));
    let b = Rect::from_min_size(pos2(x.max(outer.left() + 4.0), y), size);
    p.rect_filled(b, TAG_RADIUS as f32, BG_CONTROL);
    p.galley(b.min + Vec2::new(10.0, 7.0), g, TEXT_PRIMARY);
}
