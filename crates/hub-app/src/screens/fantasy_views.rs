//! Fantasy laid out the way the official manager does it, in our own style: the Team tab (matchday strip, Stars and
//! formation, the eleven on a pitch, bench, full squad), the Transfers tab (market rows, filter, drawer with the bank) and the
//! page of one player.

use super::fantasy::tag;
use super::*;
use egui::{pos2, Align2, CornerRadius, Rect, StrokeKind};
use matchhub::fantasy::{self as fx, Appeared, Evidence, Next, Panel, PlayerSeason, Pos, Src};
use matchhub::fantasy_official as fo;
use std::collections::{BTreeMap, BTreeSet};

pub const MARKET_SORTS: [&str; 9] = ["Market value", "Total points", "Average", "Form, last 5 matchdays", "Last matchday", "Last season", "Ownership", "Our projection", "Projection / €M"];
const ROW_H: f32 = 116.0;
const BLOCK_W: f32 = 86.0;

/// What the market list shows.
#[derive(Default)]
pub struct Market {
    pub query: String,
    /// 0 all, then GK, DEF, MID, FOR
    pub pos: usize,
    pub sort: usize,
    pub fit: bool,
    pub watch: bool,
    pub mine: bool,
    pub clubs: BTreeSet<String>,
    /// the filter page of a narrow window
    pub open: bool,
}

impl Market {
    fn count(&self) -> usize {
        (self.pos > 0) as usize + (self.sort > 0) as usize + self.fit as usize + self.watch as usize + !self.clubs.is_empty() as usize
    }
    fn reset(&mut self) {
        *self = Market { query: std::mem::take(&mut self.query), mine: self.mine, open: self.open, ..Market::default() };
    }
}

/// The dark block at the end of a player row: a mark, a word and whether it can be pressed.
struct Block {
    icon: &'static str,
    label: String,
    col: Color32,
    on: bool,
}

/// `Sat 15:30` in local time; a date alone stays a date.
fn kick_short(iso: &str) -> String {
    match chrono::DateTime::parse_from_str(&iso.replace('Z', "+0000"), "%Y-%m-%dT%H:%M%z") {
        Ok(t) => t.with_timezone(&chrono::Local).format("%a %H:%M").to_string(),
        Err(_) => short_date(iso),
    }
}

/// `1,366`
pub(super) fn grouped(v: i32) -> String {
    let d = v.abs().to_string();
    let mut s = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            s.push(',');
        }
        s.push(c);
    }
    format!("{}{s}", if v < 0 { "-" } else { "" })
}

/// Green for a kind next match, red for a hard one.
fn ease_col(mult: f64) -> Color32 {
    if mult >= 1.03 { RATING_HIGH } else if mult <= 0.97 { RATING_LOW } else { TEXT_SECONDARY }
}

fn star_mark(p: &egui::Painter, c: egui::Pos2, r: f32, col: Color32) {
    let at = |i: usize, r: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        c + Vec2::new(a.cos(), a.sin()) * r
    };
    let inner = r * 0.45;
    p.add(egui::Shape::convex_polygon((0..5).map(|i| at(2 * i + 1, inner)).collect(), col, Stroke::new(0.5, col)));
    for i in 0..5 {
        p.add(egui::Shape::convex_polygon(vec![at(2 * i, r), at(2 * i + 1, inner), at((2 * i + 9) % 10, inner)], col, Stroke::NONE));
    }
}

/// One of the last five matches: started (tick), came on or went off (arrow), did not play (bar).
fn last_mark(p: &egui::Painter, c: egui::Pos2, r: f32, a: Appeared) {
    let col = match a {
        Appeared::Started => RATING_HIGH,
        Appeared::Sub => RATING_MID,
        Appeared::Out => RATING_LOW,
    };
    p.circle_filled(c, r, col);
    let s = Stroke::new(1.6, ON_PRIMARY);
    let v = |x: f32, y: f32| c + Vec2::new(x, y) * r;
    match a {
        Appeared::Started => {
            p.line_segment([v(-0.45, 0.05), v(-0.1, 0.4)], s);
            p.line_segment([v(-0.1, 0.4), v(0.48, -0.32)], s);
        }
        Appeared::Sub => {
            p.line_segment([v(0.0, 0.5), v(0.0, -0.45)], s);
            p.line_segment([v(-0.38, -0.08), v(0.0, -0.48)], s);
            p.line_segment([v(0.38, -0.08), v(0.0, -0.48)], s);
        }
        Appeared::Out => {
            p.line_segment([v(-0.45, 0.0), v(0.45, 0.0)], s);
        }
    }
}

fn last_marks(p: &egui::Painter, left: egui::Pos2, r: f32, v: &[Appeared]) {
    for (i, a) in v.iter().enumerate() {
        last_mark(p, pos2(left.x + r + i as f32 * (2.0 * r + 3.0), left.y), r, *a);
    }
}

fn caps(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t.to_uppercase()).font(semi(12.0)).color(TEXT_SECONDARY));
}

/// The text size of Settings as a factor: what is painted at fixed places grows with it.
fn text_k() -> f32 {
    text_scale_pct() as f32 / 100.0
}

/// Figures in one row, each over its label, sharing the width.
fn figures(ui: &mut Ui, v: &[(&str, String, Color32)]) {
    let k = text_k();
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 62.0 * k), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(CONTROL_RADIUS), BG_SURFACE);
    let w = r.width() / v.len() as f32;
    for (i, (label, value, col)) in v.iter().enumerate() {
        let c = r.left() + w * (i as f32 + 0.5);
        if i > 0 {
            p.line_segment([pos2(r.left() + w * i as f32, r.top() + 14.0), pos2(r.left() + w * i as f32, r.bottom() - 14.0)], Stroke::new(1.0, BORDER_SUBTLE));
        }
        let g = one_line(ui, value, fig(20.0), *col, w - 10.0);
        p.galley(pos2(c - g.size().x / 2.0, r.top() + 10.0 * k), g, *col);
        let g = one_line(ui, label, body(12.0), TEXT_SECONDARY, w - 10.0);
        p.galley(pos2(c - g.size().x / 2.0, r.top() + 37.0 * k), g, TEXT_SECONDARY);
    }
}

impl App {
    fn crest_at(&mut self, ui: &mut Ui, team: &str, c: egui::Pos2, size: f32) {
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(c, Vec2::splat(size))));
        self.club_crest_in(&mut u, team, matchhub::crests::country_of_slug("bundesliga"), size);
    }

    /// The number of a coming matchday, as long as the deadline of the team sheet has not passed.
    pub(super) fn fantasy_matchday(&self, k: usize) -> Option<u32> {
        self.fantasy.team_sheet.as_ref().filter(|t| self.fantasy.clock.unwrap_or_else(chrono::Utc::now) < t.deadline).map(|t| t.matchday + k as u32 - 1)
    }

    /// Time left to the deadline of the official team, `6d 9h`.
    fn fantasy_countdown(&self) -> String {
        let Some(t) = &self.fantasy.team_sheet else { return "-".into() };
        let m = (t.deadline - self.fantasy.clock.unwrap_or_else(chrono::Utc::now)).num_minutes();
        match m {
            i64::MIN..=0 => "passed".into(),
            1..=59 => format!("{m}min"),
            60..=1439 => format!("{}h {}min", m / 60, m % 60),
            _ => format!("{}d {}h", m / 1440, m % 1440 / 60),
        }
    }

    fn fantasy_cost(&self, ids: &[u64]) -> f64 {
        ids.iter().filter_map(|i| self.fantasy_player(*i)).map(|p| self.fantasy_price(p)).sum()
    }

    /// The official market value and the sum of the prices differ by a rounding cent: what it takes for the official bank to
    /// come out with the official team.
    pub(super) fn fantasy_cent(&self) -> f64 {
        let f = &self.fantasy;
        let cent = match (&f.team_sheet, &f.team) {
            (Some(s), Some(t)) if (s.spend_m() - f.keep.budget_m as f64).abs() < 0.01 => self.fantasy_cost(&t.squad()) - s.market_value_m,
            _ => 0.0,
        };
        if cent.abs() < 0.1 { cent } else { 0.0 }
    }

    /// What the bank holds with this squad.
    fn fantasy_bank(&self, ids: &[u64]) -> f64 {
        fantasy_plan::cents(self.fantasy.keep.budget_m as f64 - self.fantasy_cost(ids) + self.fantasy_cent())
    }

    /// The eleven as set, as long as it is a legal one of this squad; else the best one.
    pub(super) fn fantasy_line(&self) -> (Vec<u64>, Vec<u64>) {
        let k = &self.fantasy.keep;
        let set: Vec<u64> = k.xi.iter().copied().filter(|i| k.squad.contains(i)).collect();
        let xi = if self.fantasy_legal(&set) { set } else { fx::optimize_xi(&self.fantasy_members()).map(|l| l.eleven.ids).unwrap_or_else(|| {
            // a squad that is not full yet: whoever is there, as far as a line can hold them
            let mut room = [1, 5, 5, 3];
            k.squad.iter().copied().filter(|i| self.fantasy_player(*i).is_some_and(|p| { let r = &mut room[p.pos.idx()]; *r -= 1; *r >= 0 })).take(11).collect()
        }) };
        let bench = k.squad.iter().copied().filter(|i| !xi.contains(i) && self.fantasy_player(*i).is_some()).collect();
        (xi, bench)
    }

    fn fantasy_legal(&self, ids: &[u64]) -> bool {
        let pos: Vec<Pos> = ids.iter().filter_map(|i| self.fantasy_player(*i)).map(|p| p.pos).collect();
        pos.len() == ids.len() && fx::legal_eleven(&pos)
    }

    /// Projected points of an eleven on matchday `md` (1 is the next one), the Stars at 1.5x: the sum of its shields.
    pub(super) fn fantasy_points(&self, xi: &[u64], stars: &[u64], md: u8) -> i32 {
        xi.iter().map(|i| fx::with_star(self.fantasy.proj.expected(*i, md), stars.contains(i))).sum()
    }

    /// What the best eleven of these players is projected to score on the next matchday; none without a legal one.
    pub(super) fn fantasy_best(&self, ids: &[u64]) -> Option<i32> {
        let m: Vec<fx::Member> = ids.iter().filter_map(|i| self.fantasy_player(*i)).map(|p| fx::Member { id: p.id, pos: p.pos, club: 0, score: self.fantasy.proj.expected(p.id, 1) }).collect();
        fx::optimize_xi(&m).map(|l| self.fantasy_points(&l.eleven.ids, &l.stars, 1))
    }

    /// One line on what the numbers are; an old snapshot and a broken list are said loudly.
    pub(super) fn fantasy_origin(&mut self, ui: &mut Ui) {
        let (text, col) = match &self.fantasy.sheet {
            None => ("No official prices on this device. The Plan tab says how to add them.".to_string(), RATING_MID),
            Some(s) if self.fantasy_stale() => (format!("OUT OF DATE: the deadline has passed. Prices and points are from {}.", short_date(&s.captured.to_string())), RATING_MID),
            Some(s) if !self.fantasy.report.alarm.is_empty() => (format!("The clubs in the price list of {} are wrong. See Plan.", short_date(&s.captured.to_string())), RATING_LOW),
            Some(s) => (format!("Official data of {}. Projections are our own model; the arrow beside one shows whether the next opponent helps or hurts.", short_date(&s.captured.to_string())), TEXT_SECONDARY),
        };
        ui.label(RichText::new(text).font(body(12.0)).color(col));
    }

    // -------------------------------------------------------------- the player row

    /// Portrait, name, club, points, the last five matches and the next one, with the price and one action at the right.
    /// Says whether the row was opened and whether the action was pressed.
    fn fantasy_row(&mut self, ui: &mut Ui, id: u64, w: f32, block: impl FnOnce(&App, &PlayerSeason) -> Block) -> (bool, bool) {
        let tk = text_k();
        // large text on a narrow screen: the action goes below the text instead of beside it
        let below = w / tk < 300.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, if below { 104.0 * tk + 56.0 } else { ROW_H * tk }), Sense::click());
        if !ui.is_rect_visible(r) {
            return (false, false);
        }
        let Some(p) = self.fantasy_player(id).cloned() else { return (false, false) };
        let b = block(self, &p);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &p.name));
        let hv = hover(ui, &resp);
        let q = ui.painter().clone();
        q.rect_filled(r, CornerRadius::same(CONTROL_RADIUS), mix(BG_LIFT, BG_SURFACE, (hv * 60.0) as u32));
        // the action block
        let br = Rect::from_min_max(if below { pos2(r.left() + 6.0, r.bottom() - 54.0) } else { pos2(r.right() - BLOCK_W * tk - 6.0, r.top() + 6.0) }, r.max - Vec2::splat(6.0));
        // where the text ends
        let (edge, foot) = if below { (r.right() - 4.0, br.top()) } else { (br.left(), r.bottom()) };
        let act = ui.interact(br, ui.scope_id().with(("fblock", id)), if b.on { Sense::click() } else { Sense::hover() });
        act.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, b.on, format!("{} {}", b.label, p.short)));
        let bh = if b.on { hover(ui, &act) } else { 0.0 };
        q.rect_filled(br, CornerRadius::same(TAG_RADIUS), mix(BG_LIFT, BG_BASE, (bh * 100.0) as u32));
        let old = if self.fantasy_stale() { RATING_MID } else { TEXT_PRIMARY };
        let price = p.price_m.map(|v| format!("{v:.2}M")).unwrap_or_else(|| "no price".into());
        let price_col = if p.price_m.is_some() { old } else { RATING_MID };
        let col = if b.on { b.col } else { TEXT_MUTED };
        let ink = if b.on { TEXT_PRIMARY } else { TEXT_SECONDARY };
        if below {
            q.text(pos2(br.left() + 14.0, br.center().y), Align2::LEFT_CENTER, price, fig(16.0), price_col);
            let g = one_line(ui, &b.label, body(12.0), ink, br.width() * 0.5);
            let x = br.right() - 14.0 - g.size().x;
            if !b.icon.is_empty() {
                crate::icon::paint(&q, pos2(x - 18.0, br.center().y), b.icon, 20.0, false, col);
            }
            q.galley(pos2(x, br.center().y - g.size().y / 2.0), g, ink);
        } else {
            q.text(pos2(br.center().x, br.top() + 22.0 * tk), Align2::CENTER_CENTER, price, fig(16.0), price_col);
            if !b.icon.is_empty() {
                crate::icon::paint(&q, pos2(br.center().x, br.center().y + 2.0), b.icon, 20.0, false, col);
            }
            let g = one_line(ui, &b.label, body(12.0), ink, br.width() - 8.0);
            q.galley(pos2(br.center().x - g.size().x / 2.0, br.bottom() - 24.0 * tk), g, ink);
        }
        // the portrait
        let small = w / tk < 400.0;
        let rad = if small { 24.0 } else { 30.0 };
        let c = pos2(r.left() + 12.0 + rad, r.top() + 14.0 + rad);
        let face = self.face_tex(p.id, &p.name);
        let star = self.fantasy.keep.stars.contains(&id) && self.fantasy.keep.squad.contains(&id);
        super::avatar_disc(&q, c, rad, &p.name, face.as_ref(), if star { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, BORDER_SUBTLE) }, TEXT_SECONDARY);
        if star {
            q.circle_filled(pos2(c.x, c.y + rad), 9.0, ACCENT);
            star_mark(&q, pos2(c.x, c.y + rad), 6.0, ON_PRIMARY);
        }
        // the text
        let x = c.x + rad + 12.0;
        let room = edge - 10.0 - x;
        let whole = q.layout_no_wrap(p.name.clone(), semi(15.0), TEXT_PRIMARY).size().x <= room - 7.0 - 33.0 * tk;
        let g = one_line(ui, if whole { &p.name } else { &p.short }, semi(15.0), TEXT_PRIMARY, room - 7.0 - 33.0 * tk);
        let nx = x + g.size().x;
        q.galley(pos2(x, r.top() + 10.0 * tk), g, TEXT_PRIMARY);
        let pr = Rect::from_min_size(pos2(nx + 7.0, r.top() + 11.5 * tk), Vec2::new(33.0 * tk, 16.0 * tk));
        q.rect_filled(pr, 8.0 * tk, BG_CONTROL);
        q.text(pr.center(), Align2::CENTER_CENTER, p.pos.label(), semi(10.5), TEXT_PRIMARY);
        if p.club.is_empty() {
            fantasy_plan::small_tag(&q, pos2(x, r.top() + 41.0 * tk), "CLUB ?", RATING_MID);
        } else {
            self.crest_at(ui, &p.team, pos2(x + 8.0, r.top() + 41.0 * tk), 16.0);
            let g = one_line(ui, &p.team, body(12.5), TEXT_SECONDARY, room - 22.0);
            q.galley(pos2(x + 22.0, r.top() + 41.0 * tk - g.size().y / 2.0), g, TEXT_SECONDARY);
        }
        // points, average and the last five share what is left
        let o = p.official.as_ref();
        let marks = o.map(|o| o.last5.clone()).unwrap_or_default();
        let mr = if small { 6.0 } else { 7.0 };
        let mw = if marks.is_empty() { 0.0 } else { marks.len() as f32 * (2.0 * mr + 3.0) };
        let half = ((room - mw) / 2.0).min(96.0 * tk);
        for (i, (v, l)) in [(o.map(|o| grouped(o.overall)), "total"), (o.and_then(|o| o.avg).map(|a| a.to_string()), "Ø match")].into_iter().enumerate() {
            let lx = x + half * i as f32;
            q.text(pos2(lx, r.top() + 64.0 * tk), Align2::LEFT_CENTER, v.as_deref().unwrap_or("-"), fig(15.0), if v.is_some() { old } else { TEXT_MUTED });
            q.text(pos2(lx, r.top() + 79.0 * tk), Align2::LEFT_CENTER, l, body(11.0), TEXT_SECONDARY);
        }
        if !marks.is_empty() {
            last_marks(&q, pos2(edge - 7.0 - mw, r.top() + 64.0 * tk), mr, &marks);
            q.text(pos2(edge - 10.0, r.top() + 79.0 * tk), Align2::RIGHT_CENTER, "last 5", body(11.0), TEXT_SECONDARY);
        }
        // the next match: home and away code, then day and time
        let y = foot - if below { 12.0 } else { 17.0 } * tk;
        let mut nx = x;
        if let Some(n) = self.fantasy.next.get(&p.club).and_then(|v| v.first()) {
            let own = fo::code(&p.club).map(str::to_string).unwrap_or_else(|| p.team.chars().take(3).collect::<String>().to_uppercase());
            let opp = tag(n).split(' ').next().unwrap_or("").to_string();
            for t in if n.home { [own, opp] } else { [opp, own] } {
                let g = q.layout_no_wrap(t, semi(11.0), TEXT_PRIMARY);
                let b = Rect::from_min_size(pos2(nx, y - 9.0 * tk), Vec2::new(g.size().x + 10.0, 18.0 * tk));
                q.rect_filled(b, 6.0, BG_BASE);
                q.galley(b.center() - g.size() / 2.0, g, TEXT_PRIMARY);
                nx = b.right() + 3.0;
            }
            let when = if n.estimated { "~ date open".to_string() } else { kick_short(&n.date) };
            let g = one_line(ui, &when, body(12.0), TEXT_SECONDARY, edge - nx - 12.0);
            q.galley(pos2(nx + 5.0, y - g.size().y / 2.0), g.clone(), TEXT_SECONDARY);
            nx += g.size().x + 12.0;
        }
        if p.unavailable() {
            fantasy_plan::out_tag(&q, pos2(nx, y));
        } else if nx + 20.0 + 42.0 * tk < edge {
            if let Some(e) = p.proj_next {
                let mult = self.fantasy.proj.get(id, 1).map(|x| x.fixture_multiplier).unwrap_or(1.0);
                let t = if nx + 20.0 + 92.0 * tk < edge { format!("proj {e:.0}") } else { format!("{e:.0}") };
                // the arrow says what the next opponent does to it
                let arrow = if mult >= 1.03 { crate::icon::CARET_UP } else if mult <= 0.97 { crate::icon::CARET_DOWN } else { "" };
                let right = edge - if arrow.is_empty() { 10.0 } else { 24.0 };
                if !arrow.is_empty() {
                    crate::icon::paint(&q, pos2(edge - 15.0, y), arrow, 12.0, false, ease_col(mult));
                }
                q.text(pos2(right, y), Align2::RIGHT_CENTER, t, semi(12.0), ACCENT);
            }
        }
        let hit = act.clicked();
        (resp.clicked() && !hit, hit)
    }

    /// Rows in as many columns as fit.
    fn fantasy_rows(&mut self, ui: &mut Ui, ids: &[u64], block: &dyn Fn(&App, &PlayerSeason) -> Block) -> Option<u64> {
        let w = ui.available_width();
        let cols = crate::layout::columns(w, 372.0, 8.0).clamp(1, 3);
        let cw = crate::layout::column_w(w, cols, 8.0);
        let mut act = None;
        for chunk in ids.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for id in chunk {
                    let (open, hit) = self.fantasy_row(ui, *id, cw, |s, p| block(s, p));
                    if open {
                        self.fantasy.selected = Some(*id);
                    }
                    if hit {
                        act = Some(*id);
                    }
                }
            });
            ui.add_space(8.0);
        }
        act
    }

    // -------------------------------------------------------------- Team

    pub(super) fn fantasy_team_tab(&mut self, ui: &mut Ui, wide: bool) {
        if self.fantasy.keep.squad.is_empty() {
            card(lt()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                headline(ui, "No squad yet", 30.0);
                ui.label(RichText::new("Buy 15 players on the Transfers tab, or let the solver build the best squad for the budget.").font(body(14.0)).color(sub()));
                ui.add_space(8.0);
                if cta(ui, "Build the best squad", self.fantasy.report.alarm.is_empty()) {
                    self.fantasy_auto_build();
                }
            });
            return;
        }
        let w = ui.available_width();
        if wide {
            let left = (w * 0.44).min(600.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for (k, cw) in [left, w - left - 20.0].into_iter().enumerate() {
                    ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(cw);
                        pane_spacing(ui);
                        if k == 0 { self.fantasy_line_up(ui) } else { self.fantasy_full_squad(ui) }
                    });
                }
            });
        } else {
            self.fantasy_line_up(ui);
            self.fantasy_full_squad(ui);
        }
    }

    fn fantasy_line_up(&mut self, ui: &mut Ui) {
        let (xi, bench) = self.fantasy_line();
        let official = self.fantasy_is_official();
        // a warning belongs above the figures, the usual line below them
        let warn = self.fantasy.sheet.is_none() || self.fantasy_stale() || !self.fantasy.report.alarm.is_empty();
        if warn {
            self.fantasy_origin(ui);
            ui.add_space(6.0);
        }
        if let Some(d) = &self.fantasy.keep.draft {
            let n = self.fantasy_moved(d).max(self.fantasy.keep.squad.iter().filter(|i| !d.contains(i)).count());
            if ghost(ui, &format!("{} not confirmed yet", many(n, "transfer")), lt()) {
                self.fantasy.tab = 1;
            }
            ui.add_space(6.0);
        }
        let bank = self.fantasy_bank(&self.fantasy.keep.squad);
        let mv = self.fantasy.keep.budget_m as f64 - bank;
        figures(ui, &[("Market value", format!("{mv:.2}M"), TEXT_PRIMARY), ("Bank", format!("{bank:.2}M"), if bank < 0.0 { RATING_LOW } else { TEXT_PRIMARY }), ("Deadline", self.fantasy_countdown(), if self.fantasy_stale() { RATING_MID } else { TEXT_PRIMARY })]);
        ui.add_space(8.0);
        self.fantasy_strip(ui, &xi);
        ui.add_space(8.0);
        self.fantasy_cards(ui, &xi);
        ui.add_space(8.0);
        for p in self.fantasy.keep.stars.iter().filter(|i| bench.contains(i)).filter_map(|i| self.fantasy_player(*i)) {
            ui.label(RichText::new(format!("{} is still a Star but on the bench, where the 1.5x counts for nothing here. Make somebody of the eleven the Star, or sub the Star in.", p.short)).font(body(12.0)).color(RATING_MID));
            ui.add_space(6.0);
        }
        self.fantasy_pitch(ui, &xi, &bench);
        ui.add_space(8.0);
        let label = "Best eleven and Stars";
        ui.horizontal_wrapped(|ui| {
            if cta(ui, label, true) {
                self.fantasy_optimize_xi();
            }
            if !official && self.fantasy.team.is_some() && ghost(ui, "Official team", lt()) {
                if let (Some(s), Some(t)) = (self.fantasy.team_sheet.clone(), self.fantasy.team.clone()) {
                    fo::put_team(&mut self.fantasy.keep, &s, &t);
                    (self.fantasy.sub, self.fantasy.note) = (None, None);
                    self.fantasy_save();
                }
            }
        });
        if let Some(n) = self.fantasy.note.clone() {
            ui.label(RichText::new(n).font(body(12.0)).color(sub()));
        }
        if self.fantasy.team.is_some() {
            ui.label(RichText::new(if official { "This is your official team." } else { "Changed by you since the official team was read. Changes stay in Data Hub." }).font(body(12.0)).color(sub()));
        }
        if !warn {
            self.fantasy_origin(ui);
        }
    }

    fn fantasy_is_official(&self) -> bool {
        let k = &self.fantasy.keep;
        let same = |a: &[u64], b: &[u64]| a.len() == b.len() && a.iter().all(|x| b.contains(x));
        self.fantasy.team.as_ref().is_some_and(|t| same(&k.squad, &t.squad()) && same(&k.stars, &t.stars) && same(&k.xi, &t.xi))
    }

    /// Past matchdays with the official points of the team, then the next three with our projection: one of those is chosen.
    fn fantasy_strip(&mut self, ui: &mut Ui, xi: &[u64]) {
        let past = self.fantasy.team_sheet.as_ref().map(|t| t.past.clone()).unwrap_or_default();
        let tk = text_k();
        let n = past.len() + 3;
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 46.0 * tk + 8.0), Sense::hover());
        ui.painter().rect_filled(r, 23.0 * tk + 4.0, BG_SURFACE);
        let cw = (w - 8.0) / n as f32;
        for i in 0..n {
            let c = Rect::from_min_size(pos2(r.left() + 4.0 + cw * i as f32, r.top() + 4.0), Vec2::new(cw, 46.0 * tk));
            let (top, low, on) = if let Some((md, pts)) = past.get(i) {
                let resp = ui.interact(c, ui.scope_id().with(("fpast", *md)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.fantasy.past == Some(*md), format!("Matchday {md}")));
                if resp.clicked() {
                    self.fantasy.past = Some(*md);
                }
                (md.to_string(), grouped(*pts), self.fantasy.past == Some(*md))
            } else {
                let k = i - past.len() + 1;
                let name = self.fantasy_matchday(k).map(|m| m.to_string()).unwrap_or_else(|| ["Next", "2nd", "3rd"][k - 1].into());
                let resp = ui.interact(c, ui.scope_id().with(("fmd", k)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.fantasy.past.is_none() && self.fantasy.md == k, format!("Matchday {name}")));
                if resp.clicked() {
                    self.fantasy.md = k;
                    self.fantasy.past = None;
                }
                (name, format!("~{}", grouped(self.fantasy_points(xi, &self.fantasy.keep.stars, k as u8))), self.fantasy.past.is_none() && self.fantasy.md == k)
            };
            let p = ui.painter().clone();
            if on {
                p.rect_filled(c, c.height().min(c.width()) / 2.0, ACCENT);
            }
            let past = i < past.len();
            p.text(pos2(c.center().x, c.top() + 15.0 * tk), Align2::CENTER_CENTER, top, fig(15.0), if on { ON_PRIMARY } else if past { TEXT_SECONDARY } else { TEXT_PRIMARY });
            let ink = if on { ON_PRIMARY } else { TEXT_SECONDARY };
            let g = one_line(ui, &low, body(if cw < 46.0 { 10.0 } else { 11.5 }), ink, cw - 2.0);
            p.galley(pos2(c.center().x - g.size().x / 2.0, c.top() + 32.0 * tk - g.size().y / 2.0), g, ink);
        }
        if !past.is_empty() {
            let t = match self.fantasy.past {
                Some(md) => format!("Matchday {md}: the pitch shows what today's squad scored then, with today's Stars at 1.5x. The figure above is the official total of your team of that day."),
                None => "Matchdays: official points of your team, then our projection (~) with the Stars at 1.5x".into(),
            };
            ui.label(RichText::new(t).font(body(11.5)).color(sub()));
        }
    }

    /// The three Stars and the formation, side by side.
    fn fantasy_cards(&mut self, ui: &mut Ui, xi: &[u64]) {
        let tk = text_k();
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0 + 60.0 * tk), Sense::hover());
        let w = (r.width() - 8.0) / 2.0;
        let a = Rect::from_min_size(r.min, Vec2::new(w, r.height()));
        let b = a.translate(Vec2::new(w + 8.0, 0.0));
        let q = ui.painter().clone();
        for (c, t) in [(a, "Star players 1.5x"), (b, "Formation")] {
            q.rect_filled(c, CornerRadius::same(CONTROL_RADIUS), BG_SURFACE);
            let g = one_line(ui, t, semi(12.5), TEXT_PRIMARY, w - 12.0);
            q.galley(pos2(c.center().x - g.size().x / 2.0, c.top() + 17.0 * tk - g.size().y / 2.0), g, TEXT_PRIMARY);
        }
        let mut stars: Vec<PlayerSeason> = self.fantasy.keep.stars.iter().filter_map(|i| self.fantasy_player(*i).cloned()).collect();
        stars.sort_by_key(|p| p.pos);
        if stars.is_empty() {
            q.text(a.center() + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, "none chosen", body(12.0), TEXT_SECONDARY);
        }
        let cw = (w - 8.0) / stars.len().max(1) as f32;
        // one size for the three names
        let longest = stars.iter().map(|p| p.short.as_str()).max_by_key(|n| n.chars().count()).unwrap_or("");
        let font = fit_font(ui, longest, body(11.5), cw - 4.0);
        for (i, p) in stars.iter().enumerate() {
            let c = pos2(a.left() + 4.0 + cw * (i as f32 + 0.5), a.top() + 22.0 + 32.0 * tk);
            let face = self.face_tex(p.id, &p.name);
            super::avatar_disc(&q, c, 20.0, &p.name, face.as_ref(), Stroke::new(2.0, ACCENT), TEXT_SECONDARY);
            let g = cut_line(ui, &p.short, font.clone(), TEXT_PRIMARY, cw - 2.0);
            q.galley(pos2(c.x - g.size().x / 2.0, a.bottom() - 28.0 * tk), g, TEXT_PRIMARY);
        }
        let n = |pos: Pos| xi.iter().filter(|i| self.fantasy_player(**i).is_some_and(|p| p.pos == pos)).count();
        let lines = [n(Pos::FOR), n(Pos::MID), n(Pos::DEF), n(Pos::GK)];
        for (k, c) in lines.iter().enumerate() {
            for i in 0..*c {
                q.circle_filled(pos2(b.center().x + (i as f32 - (*c as f32 - 1.0) / 2.0) * 15.0, b.top() + 4.0 + 32.0 * tk + k as f32 * 13.0), 3.6, TEXT_SECONDARY);
            }
        }
        q.text(pos2(b.center().x, b.bottom() - 18.0 * tk), Align2::CENTER_CENTER, format!("{} - {} - {}", lines[2], lines[1], lines[0]), fig(15.0), TEXT_PRIMARY);
    }

    /// The eleven on the pitch, attack at the top, and the bench below it.
    fn fantasy_pitch(&mut self, ui: &mut Ui, xi: &[u64], bench: &[u64]) {
        let w = ui.available_width();
        let sw = ((w - 20.0) / 5.0 - 5.0).clamp(54.0, 92.0);
        let tk = text_k();
        let sh = sw * 1.42;
        let dip = sh * 0.12;
        let h = 4.0 * sh + 2.0 * dip + 5.0 * 12.0;
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let q = ui.painter_at(r);
        let round = CornerRadius::same(CARD_RADIUS);
        let (dark, light) = (mix(STAGE_GRASS, BG_BASE, 34), mix(STAGE_GRASS, BG_BASE, 42));
        q.rect_filled(r, round, dark);
        let band = h / 8.0;
        for i in (1..7).step_by(2) {
            q.rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + band * i as f32), Vec2::new(w, band)), 0.0, light);
        }
        let line = Stroke::new(1.5, TEXT_PRIMARY.gamma_multiply(0.22));
        q.rect_stroke(r.shrink(6.0), CornerRadius::same(CARD_RADIUS - 6), line, StrokeKind::Inside);
        q.line_segment([pos2(r.left() + 6.0, r.top() + h * 0.2), pos2(r.right() - 6.0, r.top() + h * 0.2)], line);
        q.circle_stroke(pos2(r.center().x, r.top() + h * 0.2), w * 0.14, line);
        for (bw, bh) in [(0.56, 0.17), (0.26, 0.07)] {
            q.rect_stroke(Rect::from_min_size(pos2(r.center().x - w * bw / 2.0, r.bottom() - 6.0 - h * bh), Vec2::new(w * bw, h * bh)), 0.0, line, StrokeKind::Inside);
        }
        for (k, pos) in [Pos::FOR, Pos::MID, Pos::DEF, Pos::GK].into_iter().enumerate() {
            let row: Vec<u64> = xi.iter().copied().filter(|i| self.fantasy_player(*i).is_some_and(|p| p.pos == pos)).collect();
            let n = row.len().max(1) as f32;
            let cell = ((w - 20.0) / n).min(sw * 1.5);
            for (i, id) in row.iter().enumerate() {
                let off = i as f32 - (n - 1.0) / 2.0;
                // the middle of a line stands deeper, so it reads as a shape
                let y = r.top() + 12.0 + k as f32 * (sh + 12.0) + if k == 0 || k == 3 { 0.0 } else { dip * (k as f32 - 1.0).max(0.0) + dip * (1.0 - (off.abs() / (n / 2.0)).min(1.0)) };
                let y = if k == 3 { r.bottom() - 12.0 - sh } else { y };
                self.fantasy_shield(ui, *id, Rect::from_min_size(pos2(r.center().x + off * cell - sw / 2.0, y), Vec2::new(sw, sh)));
            }
        }
        if bench.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, sh + 62.0 * tk), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(CARD_RADIUS), BG_CONTROL);
        ui.painter().text(pos2(r.left() + 16.0, r.top() + 17.0 * tk), Align2::LEFT_CENTER, "Bench", semi(14.0), TEXT_PRIMARY);
        let cell = ((w - 16.0) / bench.len() as f32).min(sw * 1.35);
        for (i, id) in bench.iter().enumerate() {
            let x = r.left() + 12.0 + cell * i as f32;
            self.fantasy_shield(ui, *id, Rect::from_min_size(pos2(x, r.top() + 32.0 * tk), Vec2::new(sw.min(cell - 4.0), sh)));
            if let Some(p) = self.fantasy_player(*id) {
                ui.painter().text(pos2(x + sw.min(cell - 4.0) / 2.0, r.bottom() - 15.0 * tk), Align2::CENTER_CENTER, p.pos.label(), semi(11.0), TEXT_SECONDARY);
            }
        }
    }

    /// A player as a charcoal shield: Star, crest and projected points, then name, kick-off and portrait.
    fn fantasy_shield(&mut self, ui: &mut Ui, id: u64, r: Rect) {
        let Some(p) = self.fantasy_player(id).cloned() else { return };
        let resp = ui.interact(r, ui.scope_id().with(("fshield", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &p.name));
        let hv = hover(ui, &resp);
        let md = self.fantasy.md as u8;
        let star = self.fantasy.keep.stars.contains(&id);
        let out = match self.fantasy.past {
            Some(_) => false,
            None => p.unavailable() || self.fantasy.keep.start.get(&id) == Some(&0),
        };
        let q = ui.painter().clone();
        let fill = if out { mix(RATING_LOW, BG_BASE, 30) } else { mix(BG_LIFT, BG_BASE, (hv * 100.0) as u32) };
        let pending = self.fantasy.sub == Some(id);
        let edge = if pending { Stroke::new(2.5, RATING_MID) } else if star { Stroke::new(1.5, ACCENT) } else { Stroke::new(1.0, BORDER_SUBTLE) };
        q.add(egui::Shape::convex_polygon(vec![r.left_top(), r.right_top(), pos2(r.right(), r.top() + r.height() * 0.8), r.center_bottom(), pos2(r.left(), r.top() + r.height() * 0.8)], fill, edge));
        let u = r.width() / 66.0;
        // drawn to the width of the pitch like a board, so the type does not follow the text size; the rows below do
        let t = u / text_k();
        let top = r.top() + 13.0 * u;
        if star {
            star_mark(&q, pos2(r.left() + 11.0 * u, top), 6.0 * u, ACCENT);
        }
        if !p.club.is_empty() {
            self.crest_at(ui, &p.team, pos2(r.center().x - 2.0 * u, top), 17.0 * u);
        }
        let day = self.fantasy.past.map(|md| p.official.as_ref().and_then(|o| o.days.iter().find(|d| d.matchday == md).copied()));
        let row = self.fantasy.proj.get(id, md).cloned();
        // on the bench the 1.5x counts for nothing, so it is not shown there either
        let star = star && self.fantasy.keep.xi.contains(&id);
        let pts = match day {
            Some(d) => d.map(|d| fx::with_star(d.points as f64, star).to_string()),
            None => row.as_ref().filter(|_| p.model.is_some()).map(|x| fx::with_star(x.expected_pts, star).to_string()),
        };
        let pts = pts.unwrap_or_else(|| "-".into());
        q.text(pos2(r.right() - 12.0 * u, top), Align2::CENTER_CENTER, pts, fig(11.5 * t), if star { ACCENT } else { TEXT_PRIMARY });
        q.line_segment([pos2(r.left(), r.top() + 26.0 * u), pos2(r.right(), r.top() + 26.0 * u)], Stroke::new(1.0, BORDER_SUBTLE));
        let g = one_line(ui, &p.short, semi(11.0 * t), TEXT_PRIMARY, r.width() - 4.0);
        q.galley(pos2(r.center().x - g.size().x / 2.0, r.top() + 28.0 * u), g, TEXT_PRIMARY);
        let when = match day {
            Some(Some(d)) => format!("{} min", d.minutes),
            Some(None) => "not listed".into(),
            None => row.map(|x| if x.estimated { format!("~{}", fo::code(&x.opponent_club).unwrap_or("?")) } else { kick_short(&x.date) }).or_else(|| self.fantasy.next.get(&p.club).and_then(|v| v.get(md as usize - 1)).filter(|n| !n.estimated).map(|n| kick_short(&n.date))).unwrap_or_else(|| "no match".into()),
        };
        q.text(pos2(r.center().x, r.top() + 47.5 * u), Align2::CENTER_CENTER, when, body(10.0 * t), TEXT_SECONDARY);
        let face = self.face_tex(id, &p.name);
        super::avatar_disc(&q, pos2(r.center().x, r.top() + 70.0 * u), 14.5 * u, &p.name, face.as_ref(), Stroke::NONE, TEXT_SECONDARY);
        if let Some(a) = day.flatten().and_then(|d| d.status) {
            last_mark(&q, pos2(r.center().x + 21.0 * u, r.top() + 64.0 * u), 6.0 * u, a);
        }
        if resp.clicked() {
            self.fantasy.selected = Some(id);
        }
    }

    /// All fifteen by position, each with the way in or out of the eleven.
    fn fantasy_full_squad(&mut self, ui: &mut Ui) {
        let (xi, _) = self.fantasy_line();
        section_title(ui, "Full squad", lt());
        let pending = self.fantasy.sub;
        if let Some(p) = pending.and_then(|i| self.fantasy_player(i)) {
            ui.label(RichText::new(format!("{} {}: choose who changes places", p.short, if xi.contains(&p.id) { "goes out" } else { "comes in" })).font(semi(13.0)).color(RATING_MID));
            ui.add_space(4.0);
        }
        let mut hit = None;
        for (pos, title) in [(Pos::GK, "Goalkeepers"), (Pos::DEF, "Defenders"), (Pos::MID, "Midfielders"), (Pos::FOR, "Forwards")] {
            let mut ids: Vec<u64> = self.fantasy.keep.squad.iter().copied().filter(|i| self.fantasy_player(*i).is_some_and(|p| p.pos == pos)).collect();
            ids.sort_by_key(|i| !xi.contains(i));
            if ids.is_empty() {
                continue;
            }
            caps(ui, title);
            ui.add_space(4.0);
            let xi = &xi;
            hit = hit.or(self.fantasy_rows(ui, &ids, &|s, p| {
                let on = xi.contains(&p.id);
                match pending {
                    Some(q) if q == p.id => Block { icon: crate::icon::X, label: "cancel".into(), col: RATING_MID, on: true },
                    Some(q) => {
                        let ok = s.fantasy_swapped(xi, q, p.id).is_some();
                        Block { icon: if ok { crate::icon::ARROW_RIGHT } else { "" }, label: if ok { if on { "goes out" } else { "comes in" } } else { "not possible" }.into(), col: ACCENT, on: ok }
                    }
                    None if on => Block { icon: crate::icon::ARROW_LEFT, label: "sub out".into(), col: RATING_LOW, on: true },
                    None => Block { icon: crate::icon::ARROW_RIGHT, label: "sub in".into(), col: RATING_HIGH, on: true },
                }
            }));
            ui.add_space(6.0);
        }
        if let Some(id) = hit {
            self.fantasy_sub(id);
        }
    }

    /// The eleven after `a` and `b` change places; none when both are on the same side or the formation is not allowed.
    fn fantasy_swapped(&self, xi: &[u64], a: u64, b: u64) -> Option<Vec<u64>> {
        let (out, inn) = match (xi.contains(&a), xi.contains(&b)) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return None,
        };
        let next: Vec<u64> = xi.iter().map(|i| if *i == out { inn } else { *i }).collect();
        self.fantasy_legal(&next).then_some(next)
    }

    /// First press marks a player, the second one on somebody who can take the place swaps the two.
    pub fn fantasy_sub(&mut self, id: u64) {
        match self.fantasy.sub.take() {
            Some(q) if q == id => {}
            Some(q) => {
                let (xi, _) = self.fantasy_line();
                if let Some(next) = self.fantasy_swapped(&xi, q, id) {
                    self.fantasy.keep.xi = next;
                    self.fantasy.note = None;
                    self.fantasy_save();
                }
            }
            None => self.fantasy.sub = Some(id),
        }
    }

    // -------------------------------------------------------------- Transfers

    /// The squad with the transfers that are not confirmed yet.
    pub fn fantasy_draft(&self) -> Vec<u64> {
        self.fantasy.keep.draft.clone().unwrap_or_else(|| self.fantasy.keep.squad.clone())
    }

    /// Why this player cannot be bought into the draft now. The short text fits the action block.
    fn fantasy_no_buy(&self, draft: &[u64], bank: f64, p: &PlayerSeason) -> Option<(String, String)> {
        // somebody of the squad who was sold in the draft can always be kept
        if let Some(why) = self.fantasy_block(p).filter(|_| !self.fantasy.keep.squad.contains(&p.id)) {
            return Some((if p.unavailable() { "out" } else { "no price" }.into(), why));
        }
        let of = |i: &u64| self.fantasy_player(*i);
        if draft.iter().filter_map(of).filter(|q| !p.club.is_empty() && q.club == p.club).count() >= fx::MAX_PER_CLUB {
            return Some(("3 of this club".into(), format!("already {} players of {}", fx::MAX_PER_CLUB, p.team)));
        }
        if draft.iter().filter_map(of).filter(|q| q.pos == p.pos).count() >= fx::SQUAD_MAX[p.pos.idx()] {
            let pos = p.pos.label();
            return Some((format!("sell a {pos}"), format!("{} {pos} at most: sell one first", fx::SQUAD_MAX[p.pos.idx()])));
        }
        if draft.len() >= fx::SQUAD_SIZE {
            return Some(("sell first".into(), format!("{} players already: sell one first", fx::SQUAD_SIZE)));
        }
        if self.fantasy_price(p) > bank + 1e-6 {
            return Some(("over budget".into(), format!("costs {:.2}M, the bank holds {bank:.2}M", self.fantasy_price(p))));
        }
        None
    }

    /// Buys or sells in the draft, or says why not.
    pub fn fantasy_trade(&mut self, id: u64) {
        let mut d = self.fantasy_draft();
        if let Some(i) = d.iter().position(|x| *x == id) {
            d.remove(i);
        } else {
            let Some(p) = self.fantasy_player(id).cloned() else { return };
            let bank = self.fantasy_bank(&d);
            if let Some((_, w)) = self.fantasy_no_buy(&d, bank, &p) {
                self.toast = Some((format!("{}: {w}", p.short), self.now + 3.0));
                return;
            }
            d.push(id);
        }
        let same = d.len() == self.fantasy.keep.squad.len() && d.iter().all(|i| self.fantasy.keep.squad.contains(i));
        self.fantasy.keep.draft = (!same).then_some(d);
        self.fantasy_save();
    }

    /// What stands against confirming the draft.
    fn fantasy_draft_problems(&self, d: &[u64]) -> Vec<String> {
        let pairs: Vec<(Pos, &str)> = d.iter().filter_map(|i| self.fantasy_player(*i)).map(|p| (p.pos, p.club.as_str())).collect();
        // a squad that is still being put together may be kept half full
        let full = self.fantasy.keep.squad.len() == fx::SQUAD_SIZE;
        let mut v: Vec<String> = fx::squad_problems(&pairs, full).into_iter().map(|t| self.fantasy_problem(t)).collect();
        let bank = self.fantasy_bank(d);
        if bank < -1e-6 {
            v.push(format!("{:.2}M over the budget", -bank));
        }
        let n = self.fantasy_moved(d);
        if full && !self.fantasy.wildcard && n > fx::NORMAL_TRANSFER_LIMIT {
            v.push(format!("{n} transfers: {} per matchday", fx::NORMAL_TRANSFER_LIMIT));
        }
        v
    }

    fn fantasy_moved(&self, d: &[u64]) -> usize {
        d.iter().filter(|i| !self.fantasy.keep.squad.contains(i)).count()
    }

    /// Makes the draft the squad; whoever comes in takes the place of somebody who left.
    pub fn fantasy_confirm(&mut self) {
        let Some(d) = self.fantasy.keep.draft.clone() else { return };
        if !self.fantasy_draft_problems(&d).is_empty() {
            return;
        }
        let (xi, _) = self.fantasy_line();
        let mut fresh: Vec<u64> = d.iter().copied().filter(|i| !self.fantasy.keep.squad.contains(i)).collect();
        let mut next: Vec<u64> = vec![];
        for i in xi {
            if d.contains(&i) {
                next.push(i);
            } else if let Some(k) = fresh.iter().position(|f| self.fantasy_player(*f).map(|p| p.pos) == self.fantasy_player(i).map(|p| p.pos)) {
                next.push(fresh.remove(k));
            }
        }
        self.fantasy.keep.squad = d.clone();
        self.fantasy.keep.stars.retain(|s| d.contains(s));
        self.fantasy.keep.xi = next;
        if !self.fantasy_legal(&self.fantasy.keep.xi.clone()) {
            self.fantasy.keep.xi = self.fantasy_line().0;
        }
        self.fantasy.keep.draft = None;
        self.fantasy.sub = None;
        self.fantasy.note = None;
        self.fantasy_save();
        self.toast = Some(("Saved here. Make the same transfers in the official app.".into(), self.now + 4.0));
    }

    fn fantasy_market_ids(&self, draft: &[u64], bank: f64) -> Vec<u64> {
        let m = &self.fantasy.market;
        let want = fo::fold(&m.query).join(" ");
        let squad = &self.fantasy.keep.squad;
        let mut v: Vec<&PlayerSeason> = self
            .fantasy
            .rated
            .iter()
            .filter(|p| p.official.is_some() || p.evidence != Evidence::Nothing)
            .filter(|p| m.pos == 0 || p.pos == Pos::ALL[m.pos - 1])
            .filter(|p| m.clubs.is_empty() || m.clubs.contains(&p.club))
            .filter(|p| !m.mine || draft.contains(&p.id) || squad.contains(&p.id))
            .filter(|p| !m.watch || self.fantasy.keep.shortlist.contains(&p.id))
            .filter(|p| !m.fit || draft.contains(&p.id) || self.fantasy_price(p) <= bank + 1e-6)
            .filter(|p| want.is_empty() || fo::fold(&format!("{} {}", p.name, p.team)).join(" ").contains(&want))
            .collect();
        let key = |p: &PlayerSeason| -> Option<f64> {
            let o = p.official.as_ref();
            match m.sort {
                0 => p.price_m.map(|v| v as f64),
                1 => o.map(|o| o.overall as f64),
                2 => o.and_then(|o| o.avg).map(|a| a as f64),
                3 => o.filter(|o| !o.days.is_empty()).map(|o| o.days.iter().rev().take(5).map(|d| d.points as f64).sum()),
                4 => o.and_then(|o| o.days.last()).map(|d| d.points as f64),
                5 => o.and_then(|o| o.details).map(|d| d.last_season as f64),
                6 => o.and_then(|o| o.details).map(|d| d.owned_pct as f64),
                7 => p.proj_next,
                _ => p.value_per_m,
            }
        };
        let none = f64::NEG_INFINITY;
        v.sort_by(|a, b| key(b).unwrap_or(none).total_cmp(&key(a).unwrap_or(none)).then_with(|| b.price_m.unwrap_or(0.0).total_cmp(&a.price_m.unwrap_or(0.0))).then(a.id.cmp(&b.id)));
        v.into_iter().map(|p| p.id).collect()
    }

    pub(super) fn fantasy_transfers_tab(&mut self, ui: &mut Ui, wide: bool) {
        if self.fantasy.market.open && !wide {
            self.fantasy_filter(ui);
            return;
        }
        let w = ui.available_width();
        if wide {
            let side = 340.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for (k, cw) in [w - side - 20.0, side].into_iter().enumerate() {
                    ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(cw);
                        pane_spacing(ui);
                        if k == 0 {
                            self.fantasy_market(ui, true);
                        } else {
                            self.fantasy_filter(ui);
                            ui.add_space(8.0);
                            if ghost(ui, "Reset filter", lt()) {
                                self.fantasy.market.reset();
                            }
                        }
                    });
                }
            });
        } else {
            self.fantasy_market(ui, false);
        }
    }

    fn fantasy_market(&mut self, ui: &mut Ui, wide: bool) {
        let draft = self.fantasy_draft();
        let bank = self.fantasy_bank(&draft);
        ui.horizontal(|ui| {
            let w = ui.available_width() - if wide { 0.0 } else { 56.0 };
            ui.allocate_ui_with_layout(Vec2::new(w, 48.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                App::search_box(ui, &mut self.fantasy.market.query, "Player or club", lt());
            });
            if !wide {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Filter"));
                let t = hover(ui, &resp);
                let n = self.fantasy.market.count();
                let (fill, ink) = if n > 0 { (ACCENT, ON_PRIMARY) } else { (mix(BG_LIFT, BG_SURFACE, (t * 100.0) as u32), TEXT_PRIMARY) };
                ui.painter().circle_filled(r.center(), 23.0, fill);
                for (i, l) in [9.0, 6.0, 2.5].into_iter().enumerate() {
                    let y = r.center().y - 6.0 + 6.0 * i as f32;
                    ui.painter().line_segment([pos2(r.center().x - l, y), pos2(r.center().x + l, y)], Stroke::new(2.0, ink));
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.fantasy.market.open = true;
                }
            }
        });
        let ids = self.fantasy_market_ids(&draft, bank);
        ui.add_space(4.0);
        // whoever is only in the match data is no official player and is not counted as one
        let extra = if self.fantasy.sheet.is_some() { ids.iter().filter_map(|i| self.fantasy_player(*i)).filter(|p| p.official.is_none()).count() } else { 0 };
        let more = if extra > 0 { format!(", and {extra} from match data only, not in the official list") } else { String::new() };
        ui.label(RichText::new(format!("{} by {}{}{more}", many(ids.len() - extra, "player"), MARKET_SORTS[self.fantasy.market.sort].to_lowercase(), if self.fantasy.market.mine { ", my squad only" } else { "" })).font(body(12.5)).color(sub()));
        self.fantasy_origin(ui);
        ui.add_space(6.0);
        if ids.is_empty() {
            ui.label(RichText::new("Nobody fits this search and filter.").font(body(14.0)).color(fg()));
        }
        let (d, squad) = (&draft, self.fantasy.keep.squad.clone());
        let hit = self.fantasy_rows(ui, &ids, &|s, p| {
            if d.contains(&p.id) {
                return Block { icon: crate::icon::X, label: if squad.contains(&p.id) { "sell" } else { "take back" }.into(), col: RATING_LOW, on: true };
            }
            match s.fantasy_no_buy(d, bank, p) {
                Some((t, _)) => Block { icon: "", label: t, col: TEXT_MUTED, on: false },
                None => Block { icon: crate::icon::PLUS, label: if squad.contains(&p.id) { "keep" } else { "buy" }.into(), col: ACCENT, on: true },
            }
        });
        if let Some(id) = hit {
            self.fantasy_trade(id);
        }
    }

    /// Position, order, switches and the clubs by their crest. Every change shows at once.
    fn fantasy_filter(&mut self, ui: &mut Ui) {
        caps(ui, "Position");
        ui.add_space(4.0);
        if let Some(i) = tab_row(ui, &["All", "GK", "DEF", "MID", "FOR"], self.fantasy.market.pos) {
            self.fantasy.market.pos = i;
        }
        ui.add_space(14.0);
        caps(ui, "Sort by");
        for (i, l) in MARKET_SORTS.iter().enumerate() {
            let on = self.fantasy.market.sort == i;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0 * text_k()), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, *l));
            let c = pos2(r.left() + 12.0, r.center().y);
            ui.painter().circle_stroke(c, 10.0, Stroke::new(1.5, if on { ACCENT } else { TEXT_MUTED }));
            if on {
                ui.painter().circle_filled(c, 5.5, ACCENT);
            }
            ui.painter().text(pos2(c.x + 24.0, c.y), Align2::LEFT_CENTER, *l, body(15.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.fantasy.market.sort = i;
            }
        }
        ui.add_space(8.0);
        switch(ui, &mut self.fantasy.market.fit, "Only players who fit the bank");
        switch(ui, &mut self.fantasy.market.watch, "Only my watchlist");
        switch(ui, &mut self.fantasy.market.mine, "Only my squad");
        ui.add_space(14.0);
        caps(ui, "Club");
        ui.add_space(6.0);
        let mut clubs: BTreeMap<String, String> = BTreeMap::new();
        for p in self.fantasy.rated.iter().filter(|p| !p.club.is_empty()) {
            clubs.entry(p.club.clone()).or_insert_with(|| p.team.clone());
        }
        let mut clubs: Vec<(String, String)> = clubs.into_iter().collect();
        clubs.sort_by(|a, b| a.1.cmp(&b.1));
        let cw = (ui.available_width() - 3.0 * 8.0) / 4.0;
        for chunk in clubs.chunks(4) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (key, team) in chunk {
                    let on = self.fantasy.market.clubs.contains(key);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, 62.0 + 16.0 * text_k()), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, team));
                    let t = hover(ui, &resp);
                    ui.painter().rect_filled(r, CornerRadius::same(CONTROL_RADIUS), if on { selected() } else { mix(BG_LIFT, BG_SURFACE, (t * 100.0) as u32) });
                    if on {
                        ui.painter().rect_stroke(r, CornerRadius::same(CONTROL_RADIUS), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
                    }
                    self.crest_at(ui, team, pos2(r.center().x, r.top() + 31.0), 38.0);
                    let code = fo::code(key).map(str::to_string).unwrap_or_else(|| team.clone());
                    let g = one_line(ui, &code, semi(12.0), TEXT_PRIMARY, cw - 6.0);
                    ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() - 5.0 - 18.0 * text_k()), g, TEXT_PRIMARY);
                    if resp.on_hover_text(team).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !self.fantasy.market.clubs.remove(key) {
                        self.fantasy.market.clubs.insert(key.clone());
                    }
                }
            });
            ui.add_space(8.0);
        }
    }

    // -------------------------------------------------------------- what stays at the bottom edge

    /// A turned phone: too low for the title, the tabs and a tall bar.
    pub(super) fn fantasy_low(ui: &Ui) -> bool {
        ui.ctx().content_rect().height() < 480.0 && ui.available_width() >= 560.0
    }

    /// Height of the bar under the scrolled part of the page.
    pub(super) fn fantasy_bar_h(&self, wide: bool, low: bool) -> f32 {
        match (self.fantasy.selected.is_some(), self.fantasy.tab) {
            (true, _) => 72.0,
            (_, 1) if self.fantasy.market.open && !wide => 72.0,
            (_, 1) if low => 72.0,
            (_, 1) => 82.0 + 50.0 * text_k(),
            _ => 0.0,
        }
    }

    pub(super) fn fantasy_bar(&mut self, ui: &mut Ui, wide: bool, low: bool) {
        if let Some(id) = self.fantasy.selected {
            return self.fantasy_player_bar(ui, id);
        }
        let d = self.fantasy_draft();
        let bank = self.fantasy_bank(&d);
        if self.fantasy.market.open && !wide {
            let n = self.fantasy_market_ids(&d, bank).len();
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ghost(ui, "Reset", lt()) {
                    self.fantasy.market.reset();
                }
                if cta(ui, &format!("Show {}", many(n, "player")), true) {
                    self.fantasy.market.open = false;
                }
            });
            return;
        }
        let tk = text_k();
        let changed = self.fantasy.keep.draft.is_some();
        let problems = if changed { self.fantasy_draft_problems(&d) } else { vec![] };
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), self.fantasy_bar_h(wide, low) - 6.0), Sense::hover());
        let r = Rect::from_min_max(pos2(r.left(), r.top() + 6.0), r.max);
        let q = ui.painter().clone();
        q.rect_filled(r, CornerRadius::same(CARD_RADIUS), BG_CONTROL);
        // the words: above the controls, or beside them on a turned phone
        let words = if low { r.width() * 0.44 } else { r.width() };
        let y = r.top() + 20.0 * tk;
        let b = q.text(pos2(r.left() + 16.0, y), Align2::LEFT_CENTER, format!("{bank:.2}M"), fig(20.0), if bank < 0.0 { RATING_LOW } else { ACCENT });
        let b = q.text(pos2(b.right() + 6.0, y + 1.0), Align2::LEFT_CENTER, "bank", body(12.0), TEXT_SECONDARY);
        let limit = if self.fantasy.wildcard { "unlimited".to_string() } else { format!("of {}", fx::NORMAL_TRANSFER_LIMIT) };
        let moved = self.fantasy_moved(&d);
        let g = one_line(ui, &format!("{moved} transfer{}, {limit}", if moved == 1 { "" } else { "s" }), semi(13.0), TEXT_PRIMARY, r.left() + words - 16.0 - b.right() - 10.0);
        q.galley(pos2(r.left() + words - 16.0 - g.size().x, y - g.size().y / 2.0), g, TEXT_PRIMARY);
        // one line: what is wrong, or what the change brings
        let (text, col) = match (problems.first(), changed) {
            (Some(p), _) => (p.clone(), RATING_MID),
            (None, false) => (if self.fantasy_matchday(1).is_none() { "The transfer window of this data has closed".into() } else { format!("Deadline in {}", self.fantasy_countdown()) }, TEXT_SECONDARY),
            _ => match (self.fantasy_best(&self.fantasy.keep.squad), self.fantasy_best(&d)) {
                (Some(a), Some(b)) => (format!("Best eleven ~{} to ~{} points", grouped(a), grouped(b)), TEXT_PRIMARY),
                _ => (format!("{} of {} players", d.len(), fx::SQUAD_SIZE), TEXT_SECONDARY),
            },
        };
        let g = one_line(ui, &text, body(12.5), col, words - 32.0);
        q.galley(pos2(r.left() + 16.0, r.top() + 37.0 * tk), g, col);
        let left = if low { r.left() + words } else { r.left() + 8.0 };
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(left, r.bottom() - 60.0), pos2(r.right() - 8.0, r.bottom() - 4.0))).layout(Layout::left_to_right(Align::Center)));
        let ui = &mut u;
        ui.spacing_mut().item_spacing.x = 8.0;
        // the two buttons keep their room, the switch takes what is left
        let confirm = ui.painter().layout_no_wrap("Confirm".into(), semi(scale::LEAD), TEXT_PRIMARY).size().x + 2.0 * ui.spacing().button_padding.x;
        let room = ui.available_width() - confirm - 48.0 - 16.0;
        let tw = room.clamp(90.0, 300.0);
        let th = control_h(ui) + 8.0;
        // without room for two words the filters hold the same switch
        if room >= 90.0 * tk {
            ui.allocate_ui_with_layout(Vec2::new(tw, th), Layout::top_down(Align::Min), |ui| {
                ui.set_width(tw);
                if let Some(i) = tab_row(ui, &["Squad", "All"], !self.fantasy.market.mine as usize) {
                    self.fantasy.market.mine = i == 0;
                }
            });
        }
        if cta(ui, "Confirm", changed && problems.is_empty()) {
            self.fantasy_confirm();
        }
        if changed && icon_button(ui, crate::icon::TRASH, "Drop these transfers") {
            self.fantasy.keep.draft = None;
            self.fantasy_save();
        }
    }

    fn fantasy_player_bar(&mut self, ui: &mut Ui, id: u64) {
        let Some(p) = self.fantasy_player(id).cloned() else { return };
        let d = self.fantasy_draft();
        let (inn, mine) = (d.contains(&id), self.fantasy.keep.squad.contains(&id));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let price = p.price_m.map(|v| format!(" {v:.2}M")).unwrap_or_default();
            // the same words and the same refusals as the market row
            let no = if inn { None } else { self.fantasy_no_buy(&d, self.fantasy_bank(&d), &p) };
            let word = if mine { "Keep" } else { "Buy" };
            if inn {
                if ghost(ui, &format!("{}{price}", if mine { "Sell" } else { "Take back" }), lt()) {
                    self.fantasy_trade(id);
                }
            } else if let Some((_, why)) = no {
                cta(ui, word, false);
                ui.add(egui::Label::new(RichText::new(why).font(body(12.5)).color(TEXT_SECONDARY)).wrap());
            } else if cta(ui, &format!("{word}{price}"), true) {
                self.fantasy_trade(id);
                if self.fantasy_draft().contains(&id) {
                    self.toast = Some((format!("{} is in the transfers, not confirmed yet", p.short), self.now + 3.0));
                }
            }
            if inn && mine && p.pos != Pos::GK {
                let star = self.fantasy.keep.stars.contains(&id);
                if if star { cta(ui, "Star 1.5x", true) } else { ghost(ui, "Make Star", lt()) } {
                    self.fantasy_star(id);
                }
            }
        });
    }

    /// One Star each among defenders, midfielders and forwards: a new one takes the place of the old.
    pub fn fantasy_star(&mut self, id: u64) {
        let Some(pos) = self.fantasy_player(id).map(|p| p.pos) else { return };
        let had = self.fantasy.keep.stars.contains(&id);
        let same: Vec<u64> = self.fantasy.keep.stars.iter().copied().filter(|i| self.fantasy_player(*i).map(|p| p.pos) == Some(pos)).collect();
        self.fantasy.keep.stars.retain(|i| !same.contains(i));
        if !had {
            self.fantasy.keep.stars.push(id);
        }
        self.fantasy.note = None;
        self.fantasy_save();
    }

    // -------------------------------------------------------------- one player

    pub(super) fn fantasy_player_page(&mut self, ui: &mut Ui, id: u64, wide: bool) {
        let Some(p) = self.fantasy_player(id).cloned() else { return };
        self.fantasy_player_head(ui, &p);
        ui.add_space(10.0);
        let w = ui.available_width();
        if wide {
            let cw = (w - 20.0) / 2.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for k in 0..2 {
                    ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(cw);
                        pane_spacing(ui);
                        if k == 0 { self.fantasy_player_facts(ui, &p) } else { self.fantasy_player_model(ui, &p) }
                    });
                }
            });
        } else {
            self.fantasy_player_facts(ui, &p);
            self.fantasy_player_model(ui, &p);
        }
    }

    fn fantasy_player_head(&mut self, ui: &mut Ui, p: &PlayerSeason) {
        let tk = text_k();
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0 + 80.0 * tk), Sense::hover());
        let q = ui.painter().clone();
        q.rect_filled(r, CornerRadius::same(CARD_RADIUS), BG_SURFACE);
        let c = pos2(r.left() + 66.0, r.center().y);
        let face = self.face_tex(p.id, &p.name);
        let star = self.fantasy.keep.stars.contains(&p.id);
        super::avatar_disc(&q, c, 48.0, &p.name, face.as_ref(), if star { Stroke::new(2.5, ACCENT) } else { Stroke::new(1.0, BORDER_SUBTLE) }, TEXT_SECONDARY);
        let x = c.x + 62.0;
        let pos = match p.pos { Pos::GK => "Goalkeeper", Pos::DEF => "Defender", Pos::MID => "Midfielder", Pos::FOR => "Forward" };
        q.text(pos2(x, r.top() + 26.0 * tk), Align2::LEFT_CENTER, pos, semi(16.0), TEXT_PRIMARY);
        if p.club.is_empty() {
            fantasy_plan::small_tag(&q, pos2(x, r.top() + 52.0 * tk), "CLUB ?", RATING_MID);
        } else {
            self.crest_at(ui, &p.team, pos2(x + 10.0, r.top() + 52.0 * tk), 20.0);
            let g = one_line(ui, &p.team, body(14.0), TEXT_SECONDARY, r.right() - x - 42.0);
            q.galley(pos2(x + 28.0, r.top() + 52.0 * tk - g.size().y / 2.0), g, TEXT_SECONDARY);
        }
        let on = self.fantasy.keep.shortlist.contains(&p.id);
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(x, r.top() + 72.0 * tk), Vec2::new(r.right() - x - 10.0, 44.0))).layout(Layout::left_to_right(Align::Center)));
        let word = match (on, r.right() - x < 150.0 * tk) {
            (true, false) => "On your watchlist",
            (false, false) => "Add to watchlist",
            (true, true) => "Watched",
            (false, true) => "Watch",
        };
        if chip(&mut u, word, on, true) {
            if on {
                self.fantasy.keep.shortlist.retain(|i| *i != p.id);
            } else {
                self.fantasy.keep.shortlist.push(p.id);
            }
            self.fantasy_save();
        }
        if p.unavailable() {
            fantasy_plan::out_tag(&q, pos2(r.right() - 50.0, r.top() + 26.0 * tk));
        }
    }

    fn fantasy_player_facts(&mut self, ui: &mut Ui, p: &PlayerSeason) {
        let o = p.official.as_ref();
        let old = if self.fantasy_stale() { RATING_MID } else { TEXT_PRIMARY };
        let events = p.evidence == Evidence::Events && p.matches > 0;
        let t = |v: Option<String>| v.unwrap_or_else(|| "-".into());
        let more = o.and_then(|o| o.details);
        // the official minutes, else the ones of the match data
        let minutes = more.map(|d| d.avg_minutes as f64).or(events.then(|| p.minutes / p.matches as f64));
        let tiles: [(String, &str, Color32); 10] = [
            (t(o.map(|o| grouped(o.overall))), "Total points", old),
            (t(p.price_m.map(|v| format!("{v:.2}M"))), "Market value", old),
            (t(o.and_then(|o| o.avg).map(|a| a.to_string())), "Ø match", old),
            (String::new(), "Last 5 matches", old),
            (t(minutes.map(|m| format!("{m:.0}'"))), "Ø minutes", if more.is_some() { old } else { TEXT_PRIMARY }),
            (t(more.map(|d| format!("{}%", d.owned_pct))), "Ownership", old),
            (t(more.map(|d| grouped(d.last_season))), "Last season", old),
            (t(more.map(|d| d.starts.to_string())), "Starting eleven", old),
            (t(p.proj_next.map(|v| format!("{v:.0}"))), "Projection, next match", ACCENT),
            (t(p.value_per_m.map(|v| format!("{v:.1}"))), "Projection per €M", TEXT_PRIMARY),
        ];
        let marks = o.map(|o| o.last5.clone()).unwrap_or_default();
        let tk = text_k();
        let cw = (ui.available_width() - 8.0) / 2.0;
        for pair in tiles.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (v, l, col) in pair {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(cw, 64.0 * tk), Sense::hover());
                    let q = ui.painter().clone();
                    q.rect_filled(r, CornerRadius::same(CONTROL_RADIUS), BG_SURFACE);
                    if *l == "Last 5 matches" && !marks.is_empty() {
                        last_marks(&q, pos2(r.center().x - (marks.len() as f32 * 19.0 - 3.0) / 2.0, r.top() + 23.0 * tk), 8.0, &marks);
                    } else {
                        let none = v.is_empty() || v == "-";
                        q.text(pos2(r.center().x, r.top() + 23.0 * tk), Align2::CENTER_CENTER, if none { "-" } else { v }, fig(20.0), if none { TEXT_MUTED } else { *col });
                    }
                    let g = one_line(ui, l, body(12.0), TEXT_SECONDARY, cw - 12.0);
                    q.galley(pos2(r.center().x - g.size().x / 2.0, r.top() + 39.0 * tk), g, TEXT_SECONDARY);
                }
            });
            ui.add_space(8.0);
        }
        section_title(ui, "Next matches", lt());
        let next: Vec<Next> = self.fantasy.next.get(&p.club).cloned().unwrap_or_default();
        if next.is_empty() {
            ui.label(RichText::new("No fixture known.").font(body(13.0)).color(sub()));
        }
        for (k, n) in next.iter().take(3).enumerate() {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0 * tk), Sense::hover());
            let q = ui.painter().clone();
            q.rect_filled(r, CornerRadius::same(CONTROL_RADIUS), BG_SURFACE);
            let y = r.center().y;
            let when = if n.estimated { "order open".to_string() } else { kickoff_text(&n.date).replace(" · ", "\n") };
            let g = q.layout_no_wrap(when, body(12.5 * tk.min(1.1) / tk), TEXT_SECONDARY);
            // the two clubs stand in the middle, or closer together where the date and the points leave less
            let (from, to) = (r.left() + 20.0 + g.size().x, r.right() - 20.0 - 36.0 * tk);
            q.galley(pos2(r.left() + 14.0, y - g.size().y / 2.0), g, TEXT_SECONDARY);
            let half = ((to - from) / 2.0).min(76.0);
            let c = (r.center().x + 6.0).clamp(from + half, to - half);
            let (h, a) = if n.home { ((&p.team, &p.club), (&n.opponent, &n.opponent_club)) } else { ((&n.opponent, &n.opponent_club), (&p.team, &p.club)) };
            self.crest_at(ui, h.0, pos2(c - half + 14.0, y), 28.0);
            self.crest_at(ui, a.0, pos2(c + half - 14.0, y), 28.0);
            for (x, key, name) in [(c - (half - 30.0) / 2.0, h.1, h.0), (c + (half - 30.0) / 2.0, a.1, a.0)] {
                let own = key == &p.club;
                let ink = if own { TEXT_PRIMARY } else { TEXT_SECONDARY };
                let g = one_line(ui, &fo::code(key).map(str::to_string).unwrap_or_else(|| name.chars().take(3).collect::<String>().to_uppercase()), semi(13.0), ink, half - 36.0);
                q.galley(pos2(x, y) - g.size() / 2.0, g, ink);
            }
            if let Some(x) = self.fantasy.proj.get(p.id, k as u8 + 1).filter(|_| p.model.is_some()) {
                let pct = ((x.fixture_multiplier - 1.0) * 100.0).round() as i32;
                q.text(pos2(r.right() - 14.0, y - 8.0 * tk), Align2::RIGHT_CENTER, format!("{:.0}", x.expected_pts), fig(18.0), ACCENT);
                let t = if x.estimated { "no effect".into() } else { format!("{pct:+}%") };
                q.text(pos2(r.right() - 14.0, y + 12.0 * tk), Align2::RIGHT_CENTER, t, semi(12.0), ease_col(x.fixture_multiplier));
            }
            ui.add_space(6.0);
        }
        if p.model.is_some() {
            ui.label(RichText::new("Right: our projected points, and what this opponent and the venue add or take away").font(body(12.0)).color(sub()));
        }
        ui.add_space(8.0);
        caps(ui, "Chance to start");
        ui.add_space(4.0);
        let cur = self.fantasy.keep.start.get(&p.id).copied().unwrap_or(if p.unavailable() { 0 } else { 100 });
        let labels: Vec<&str> = fx::START_CHOICES.iter().map(|c| c.1).collect();
        if let Some(i) = tab_row(ui, &labels, fx::START_CHOICES.iter().position(|c| c.0 == cur).unwrap_or(0)) {
            self.fantasy_set_start(p.id, fx::START_CHOICES[i].0);
        }
        ui.label(RichText::new("Your own estimate. The projection counts doubtful as 75%, bench as 25%, out as 0.").font(body(12.0)).color(sub()));
    }

    fn fantasy_player_model(&mut self, ui: &mut Ui, p: &PlayerSeason) {
        let days = p.official.as_ref().map(|o| o.days.clone()).unwrap_or_default();
        if !days.is_empty() {
            section_title(ui, "Matchday performance", lt());
            let v: Vec<(String, i32, Option<u32>, Option<Appeared>)> = days.iter().map(|d| (d.matchday.to_string(), d.points, Some(d.minutes), d.status)).collect();
            self.fantasy_performance(ui, &v);
            ui.label(RichText::new("Official points and minutes of every matchday. The mark below (started, substitute, out) is known from matchday 10 on.").font(body(12.0)).color(sub()));
        } else if p.evidence == Evidence::Events && !p.log.is_empty() {
            section_title(ui, "Matchday performance", lt());
            let day = |d: &str| {
                let d = short_date(d);
                d.rsplit_once(' ').filter(|x| x.1.len() == 4).map(|x| x.0.to_string()).unwrap_or(d)
            };
            let v: Vec<(String, i32, Option<u32>, Option<Appeared>)> = p.log.iter().map(|(d, n)| (day(d), *n, None, None)).collect();
            self.fantasy_performance(ui, &v);
            ui.label(RichText::new("Points of each match played, counted by us from match data. The official count can differ.").font(body(12.0)).color(sub()));
        }
        section_title(ui, "How the projection is made", lt());
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            self.fantasy_model_card(ui, p);
        });
        if p.evidence != Evidence::Events {
            return;
        }
        section_title(ui, "Season points", lt());
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 20.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new(format!("{} points counted from match data, {:.1} per 90 (not the official total)", grouped(p.total), p.pts_90)).font(body(12.0)).color(sub()));
            let b = fx::breakdown(&p.tally, p.pos);
            let max = b.iter().map(|x| x.1.abs()).max().unwrap_or(1).max(1) as f32;
            for (panel, v) in b {
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0 * text_k()), Sense::hover());
                let q = ui.painter();
                q.text(r.left_center(), Align2::LEFT_CENTER, panel.label(), body(13.0), TEXT_SECONDARY);
                q.text(r.right_center(), Align2::RIGHT_CENTER, format!("{v:+}"), semi(13.0), TEXT_PRIMARY);
                let track = Rect::from_min_max(pos2(r.left() + 120.0 * text_k(), r.center().y - 3.0), pos2(r.right() - 52.0 * text_k(), r.center().y + 3.0));
                q.rect_filled(track, 3.0, BG_CONTROL);
                q.rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * v.abs() as f32 / max, 6.0)), 3.0, if panel == Panel::Deductions { RATING_LOW } else { TEXT_SECONDARY });
            }
            // the rules behind the numbers, biggest first
            let mut lines: Vec<(&str, u32, i32)> = Src::ALL.iter().filter(|s| p.tally[**s as usize] > 0).map(|s| (s.rule().label, p.tally[*s as usize], p.tally[*s as usize] as i32 * s.rule().pts[p.pos.idx()])).collect();
            lines.sort_by_key(|l| -l.2.abs());
            ui.add_space(6.0);
            for (label, n, pts) in lines.into_iter().take(8) {
                fantasy_plan::split(ui, &format!("{label} × {n}"), body(12.5), &format!("{pts:+}"), semi(12.5), if pts < 0 { RATING_LOW } else { TEXT_PRIMARY });
            }
        });
    }

    /// One column for each match: its name, the points in a circle on their height, minutes and status below. What does not
    /// fit scrolls sideways, the newest match in view first.
    fn fantasy_performance(&mut self, ui: &mut Ui, v: &[(String, i32, Option<u32>, Option<Appeared>)]) {
        let w = ui.available_width();
        let tk = text_k();
        egui::Frame::new().fill(BG_SURFACE).corner_radius(CornerRadius::same(CARD_RADIUS)).inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| {
            ui.set_width(w - 24.0);
            sideways(ui, "fantasy_perf").stick_to_right(true).auto_shrink([false, true]).show(ui, |ui| {
                let cw = ((w - 24.0) / v.len() as f32).max(46.0 * tk);
                let (r, _) = ui.allocate_exact_size(Vec2::new(cw * v.len() as f32, 106.0 + 130.0 * tk), Sense::hover());
                let q = ui.painter().clone();
                let (lo, hi) = v.iter().fold((0, 1), |a, x| (a.0.min(x.1), a.1.max(x.1)));
                let (top, low) = (r.top() + 28.0 + 28.0 * tk, r.bottom() - 30.0 - 44.0 * tk);
                for (i, (name, pts, minutes, status)) in v.iter().enumerate() {
                    let x = r.left() + cw * (i as f32 + 0.5);
                    q.text(pos2(x, r.top() + 20.0 * tk), Align2::CENTER_CENTER, name, semi(13.0), TEXT_PRIMARY);
                    q.line_segment([pos2(x, r.top() + 34.0 * tk), pos2(x, low + 20.0)], Stroke::new(1.0, BORDER_SUBTLE));
                    let c = pos2(x, low - (low - top) * (pts - lo) as f32 / (hi - lo) as f32);
                    let played = minutes.is_none_or(|m| m > 0);
                    let best = *pts == hi && played;
                    q.circle_filled(c, 18.0 * tk, if best { ACCENT } else { BG_CONTROL });
                    q.text(c, Align2::CENTER_CENTER, pts.to_string(), fig(13.0), if best { ON_PRIMARY } else if played { TEXT_PRIMARY } else { TEXT_MUTED });
                    if let Some(m) = minutes {
                        q.text(pos2(x, low + 34.0 * tk), Align2::CENTER_CENTER, format!("{m}'"), body(12.0), TEXT_SECONDARY);
                    }
                    if let Some(a) = status {
                        last_mark(&q, pos2(x, low + 14.0 + 40.0 * tk), 7.0, *a);
                    }
                }
            });
        });
    }
}
