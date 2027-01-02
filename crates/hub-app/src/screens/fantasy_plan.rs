//! The official side of Fantasy: where every number comes from, the person's own team as the official app showed it, the
//! transfer plan towards the best fifteen, and how a player's forecast is put together.

use super::*;
use egui::{CornerRadius, Rect};
use matchhub::fantasy::{self as fx, Evidence, Move, PlayerSeason, PoolPlayer, Pos, Projections, Solution};
use matchhub::fantasy_model::PARTS;
use matchhub::fantasy_official as fo;
use std::sync::{Arc, Mutex};

/// The best fifteen under the budget and the way there, worked out beside the drawing thread.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub key: String,
    pub sol: Option<Solution>,
    pub moves: Vec<Move>,
    /// the best eleven with Stars of the squad as it stands
    pub before: f64,
}

#[derive(Default)]
pub struct PlanSlot {
    pub running: bool,
    pub done: Option<Plan>,
}

/// What a plan is worked out from.
pub struct PlanInput {
    pub key: String,
    pub cands: Vec<fx::Candidate>,
    pub squad: Vec<PoolPlayer>,
    pub proj: Projections,
    pub budget: f64,
}

pub fn work(i: PlanInput) -> Plan {
    let points = |id: u64| i.proj.expected(id, 1);
    let sol = fx::solve_squad(&i.cands, i.budget);
    let members: Vec<fx::Member> = i.squad.iter().map(|p| fx::Member { id: p.id, pos: p.pos, club: 0, score: points(p.id) }).collect();
    let before = fx::optimize_xi(&members).map(|l| l.total).unwrap_or(0.0);
    let moves = match &sol {
        Some(s) if i.squad.len() == fx::SQUAD_SIZE => {
            let target: Vec<PoolPlayer> = s.squad.iter().filter_map(|id| i.cands.iter().find(|c| c.id == *id)).map(|c| PoolPlayer { id: c.id, pos: c.pos, club: c.club.clone(), price: c.price }).collect();
            fx::transfer_path(&i.squad, &target, &points, i.budget)
        }
        _ => vec![],
    };
    Plan { key: i.key, sol, moves, before }
}

pub fn start(slot: &Arc<Mutex<PlanSlot>>, input: PlanInput, wait: bool, ctx: &egui::Context) {
    if wait {
        slot.lock().unwrap().done = Some(work(input));
        return;
    }
    slot.lock().unwrap().running = true;
    let (slot, ctx) = (slot.clone(), ctx.clone());
    std::thread::spawn(move || {
        let p = work(input);
        let mut s = slot.lock().unwrap();
        s.done = Some(p);
        s.running = false;
        ctx.request_repaint();
    });
}

/// Whole cents, and never a minus before a zero.
pub(super) fn cents(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

fn note(ui: &mut Ui, t: impl Into<String>, c: Color32) {
    ui.label(RichText::new(t.into()).font(body(12.0)).color(c));
}

/// A small grey label over its value, side by side with others.
fn figure(ui: &mut Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(label.to_uppercase()).font(semi(11.0)).color(TEXT_SECONDARY));
        ui.label(RichText::new(value).font(fig(24.0 * 100.0 / text_scale_pct() as f32)).color(TEXT_PRIMARY));
    });
}

/// A row with text at the left, cut to the room, and a figure at the right.
pub(super) fn split(ui: &mut Ui, left: &str, font: egui::FontId, right: &str, right_font: egui::FontId, c: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0 * text_scale_pct() as f32 / 100.0), Sense::hover());
    let g = ui.painter().layout_no_wrap(right.to_string(), right_font, c);
    let w = g.size().x;
    ui.painter().galley(egui::pos2(r.right() - w, r.center().y - g.size().y / 2.0), g, c);
    let l = one_line(ui, left, font, TEXT_PRIMARY, (r.width() - w - 10.0).max(20.0));
    ui.painter().galley(egui::pos2(r.left(), r.center().y - l.size().y / 2.0), l, TEXT_PRIMARY);
}

/// Red tag of a player the official app shows as out.
pub fn out_tag(p: &egui::Painter, left_center: egui::Pos2) -> f32 {
    small_tag(p, left_center, "OUT", RATING_LOW)
}

pub fn small_tag(p: &egui::Painter, left_center: egui::Pos2, text: &str, col: Color32) -> f32 {
    let g = p.layout_no_wrap(text.into(), bold(10.0), col);
    let r = Rect::from_min_size(egui::pos2(left_center.x, left_center.y - 7.5), Vec2::new(g.size().x + 10.0, 15.0));
    p.rect_filled(r, CornerRadius::same(7), alpha(col, 38));
    p.galley(egui::pos2(r.left() + 5.0, r.center().y - g.size().y / 2.0), g, col);
    r.width()
}

impl App {
    pub(super) fn fantasy_player(&self, id: u64) -> Option<&PlayerSeason> {
        self.fantasy.rated.iter().find(|p| p.id == id)
    }
    fn fantasy_name(&self, id: u64) -> String {
        self.fantasy_player(id).map(|p| p.short.clone()).unwrap_or_default()
    }

    /// True once the deadline the snapshot was taken for has passed.
    pub(super) fn fantasy_stale(&self) -> bool {
        let f = &self.fantasy;
        f.sheet.as_ref().is_some_and(|s| f.clock.unwrap_or_else(chrono::Utc::now) >= s.valid_until(f.team_sheet.as_ref()))
    }

    /// The price used in sums. A squad player the snapshot does not list stands at his share of what the official market
    /// value leaves open; the lists never show that share as a price.
    pub(super) fn fantasy_price(&self, p: &PlayerSeason) -> f64 {
        let own = self.fantasy.team.as_ref().filter(|t| t.unpriced.contains(&p.id)).map(|t| t.share_m);
        p.price_m.map(|v| v as f64).filter(|v| *v > 0.0).or(own).unwrap_or(fx::DEFAULT_PRICE_M)
    }

    /// Why this player cannot come in, with the squad as it is.
    pub(super) fn fantasy_block(&self, p: &PlayerSeason) -> Option<String> {
        self.fantasy.sheet.as_ref()?;
        fo::transfer_block(p, &[])
    }

    /// Club keys in a rule message become club names.
    pub(super) fn fantasy_problem(&self, s: String) -> String {
        self.fantasy.rated.iter().filter(|p| !p.club.is_empty()).find(|p| s.contains(&p.club)).map(|p| s.replace(&p.club, &p.team)).unwrap_or(s)
    }

    /// A squad player without a listed price costs the best squad all that the market value leaves open: whichever of them
    /// stays, the plan then fits the budget.
    pub(super) fn fantasy_plan_input(&self, key: String) -> PlanInput {
        let f = &self.fantasy;
        let min = f.min_minutes as f64;
        let cands = f.rated.iter().filter(|p| f.keep.squad.contains(&p.id) || (p.plays(min) && self.fantasy_block(p).is_none())).map(|p| fx::Candidate { id: p.id, pos: p.pos, club: p.club.clone(), price: f.team.as_ref().filter(|t| t.unpriced.contains(&p.id)).map(|t| t.open_m).unwrap_or_else(|| self.fantasy_price(p)), e: f.proj.expected(p.id, 1) }).collect();
        let squad = f.keep.squad.iter().filter_map(|id| self.fantasy_player(*id)).map(|p| self.fantasy_pool_player(p)).collect();
        PlanInput { key, cands, squad, proj: f.proj.clone(), budget: f.keep.budget_m as f64 + self.fantasy_cent() }
    }

    /// Where the numbers come from: one line for each source, and the details on request.
    pub(super) fn fantasy_sources(&mut self, ui: &mut Ui) {
        let Some(sheet) = self.fantasy.sheet.clone() else {
            card(lt()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("No official prices on this device").font(semi(14.0)).color(fg()));
                note(ui, "Prices, official points and the transfer plan need a price snapshot. Put a file named fantasy-prices-YYYY-MM-DD.csv into the app's import folder and open Fantasy again.", sub());
                for e in &self.fantasy.sheet_errors {
                    note(ui, e, RATING_MID);
                }
            });
            return;
        };
        let stale = self.fantasy_stale();
        let md = self.fantasy.team_sheet.as_ref().filter(|t| t.captured == sheet.captured).map(|t| t.matchday);
        let mut open = self.fantasy.show_sources;
        card(lt()).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            if stale {
                ui.label(RichText::new("OUT OF DATE").font(bold(12.0)).color(RATING_MID));
                note(ui, format!("The deadline{} has passed. Prices, points and availability below are from {}, not from today.", md.map(|m| format!(" of matchday {m}")).unwrap_or_default(), short_date(&sheet.captured.to_string())), RATING_MID);
            }
            if !self.fantasy.report.alarm.is_empty() {
                ui.label(RichText::new("CLUBS IN THE PRICE LIST ARE WRONG").font(bold(12.0)).color(RATING_LOW));
                for a in &self.fantasy.report.alarm {
                    note(ui, a, RATING_LOW);
                }
                note(ui, "No transfer plan is made from this list: the limit per club could not be kept.", RATING_LOW);
            }
            note(ui, sheet.label(), if stale { RATING_MID } else { fg() });
            let modelled = self.fantasy.rated.iter().filter(|p| p.model.as_ref().is_some_and(|m| !m.fallback)).count();
            note(ui, format!("Projections are our own model, not official. {}", if modelled == 0 { "No match data yet, so they rest on the official averages alone.".to_string() } else { format!("{modelled} players from match data, the rest from official averages.") }), sub());
            note(ui, "The next opponent counts: its expected goals for and against (while there are few matches, mostly from the official points of its players) move a projection by up to 25%, home or away by 5%, which is our own assumption.", sub());
            note(ui, format!("Fixtures: {}", self.fantasy.fixture_source), sub());
            ui.horizontal(|ui| {
                if ghost(ui, if open { "Hide details" } else { "Matching and calibration" }, lt()) {
                    open = !open;
                }
            });
            if !open {
                return;
            }
            let rep = &self.fantasy.report;
            ui.add_space(4.0);
            ui.label(RichText::new(rep.summary()).font(semi(13.0)).color(fg()));
            note(ui, format!("{} official players of 9M or more without match data · {} app players without an official price · {} club or position conflicts, where the official value is used", rep.unmatched_dear.len(), rep.unmatched_players.len(), rep.conflicts.len()), sub());
            let list = |ui: &mut Ui, title: &str, v: &[String]| {
                if v.is_empty() {
                    return;
                }
                ui.add_space(6.0);
                ui.label(RichText::new(title).font(semi(12.0)).color(TEXT_SECONDARY));
                for l in v.iter().take(12) {
                    note(ui, l, fg());
                }
                if v.len() > 12 {
                    note(ui, format!("and {} more in the log", v.len() - 12), sub());
                }
            };
            list(ui, "Your squad", &rep.squad);
            list(ui, "Club unknown, not counted in the limit per club", &rep.no_club);
            list(ui, "9M or more, no match data", &rep.unmatched_dear);
            list(ui, "Points that contradict their average, left out of the calibration", &rep.doubtful);
            list(ui, "Conflicts", &rep.conflicts);
            list(ui, "App players without an official price", &rep.unmatched_players);
            list(ui, "Lines that could not be read", &rep.rejected);
            list(ui, "Files that could not be read", &self.fantasy.sheet_errors);
            ui.add_space(6.0);
            ui.label(RichText::new("Calibration on the official points per match").font(semi(12.0)).color(TEXT_SECONDARY));
            for pos in Pos::ALL {
                let c = self.fantasy.cal[pos.idx()];
                let t = if c.players < matchhub::fantasy_model::MIN_CALIBRATION { format!("{}: not calibrated, {} players to compare", pos.label(), c.players) } else { format!("{}: our figures x {:.2}, from {} players; mean miss {:.0} points before, {:.0} after", pos.label(), c.factor, c.players, c.before, c.after) };
                note(ui, t, fg());
            }
            ui.add_space(6.0);
            note(ui, format!("Whole log: {}", self.fantasy_log_path().display()), sub());
        });
        self.fantasy.show_sources = open;
    }

    pub(super) fn fantasy_log_path(&self) -> std::path::PathBuf {
        self.fantasy_path().with_file_name("fantasy_match_report.txt")
    }

    /// The ranked moves from the squad to the best fifteen, with the sums behind them.
    pub(super) fn fantasy_plan(&mut self, ui: &mut Ui) {
        if self.fantasy.sheet.is_none() {
            return;
        }
        let (running, plan) = {
            let s = self.fantasy.plan.lock().unwrap();
            (s.running, s.done.clone())
        };
        let budget = self.fantasy.keep.budget_m as f64;
        let mut load = None;
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 5.0;
            headline(ui, "Transfer plan", 30.0);
            let md = self.fantasy_matchday(1);
            note(ui, format!("From your 15 to the best 15 for {}, each time the move that adds most at that point.", md.map(|m| format!("matchday {m}")).unwrap_or_else(|| "the next matchday".into())), sub());
            if let Some(t) = self.fantasy.team_sheet.as_ref().filter(|t| (t.spend_m() - budget).abs() < 0.01) {
                note(ui, format!("Budget {budget:.2}M = official market value {:.2}M + official bank {:.2}M", t.market_value_m, t.bank_m), fg());
            } else {
                note(ui, format!("Budget {budget:.2}M"), fg());
            }
            if !self.fantasy.report.alarm.is_empty() {
                note(ui, format!("No plan: the clubs in the price list are wrong. {}", self.fantasy.report.alarm.join("; ")), RATING_LOW);
                return;
            }
            let Some(plan) = plan else {
                note(ui, "Working out the best squad…", sub());
                return;
            };
            if running {
                note(ui, "Updating…", sub());
            }
            let Some(sol) = &plan.sol else {
                note(ui, "No legal squad fits the budget with these players. A lower minimum of minutes on Best Buys widens the choice.", RATING_MID);
                return;
            };
            if self.fantasy.keep.squad.len() != fx::SQUAD_SIZE {
                note(ui, format!("The plan needs a full squad: you have {} of {}.", self.fantasy.keep.squad.len(), fx::SQUAD_SIZE), RATING_MID);
                return;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                figure(ui, "Now", &fantasy_views::grouped(plan.before.round() as i32));
                figure(ui, "After", &fantasy_views::grouped(sol.total.round() as i32));
                figure(ui, "Gain", &format!("{:+.0}", sol.total - plan.before));
            });
            let left = cents(budget + self.fantasy_cent() - sol.cost).max(0.0);
            note(ui, format!("Projected points of the best eleven, three Stars at 1.5x included. The best 15 costs at most {:.2}M, at least {left:.2}M stays in the bank.", budget - left), sub());
            let none: Vec<String> = self.fantasy.keep.squad.iter().filter_map(|id| self.fantasy_player(*id)).filter(|p| p.model.is_none()).map(|p| p.short.clone()).collect();
            if !none.is_empty() {
                note(ui, format!("No projection for {}: counted as 0, so the gain is the upper end.", none.join(", ")), RATING_MID);
            }
            if let Some(t) = self.fantasy.team.as_ref().filter(|t| !t.unpriced.is_empty()) {
                note(ui, format!("{} have no listed price. Your market value leaves {:.2}M for them together; one that is sold counts as an even share, {:.2}M.", t.unpriced.iter().map(|i| self.fantasy_name(*i)).collect::<Vec<_>>().join(", "), t.open_m, t.share_m), RATING_MID);
                let kept = t.unpriced.iter().filter(|i| sol.squad.contains(i)).count();
                if kept > 0 {
                    note(ui, format!("The plan keeps {kept} of them and sets aside {:.2}M for each, so it fits whatever they really cost.", t.open_m), sub());
                }
            }
            ui.add_space(6.0);
            if plan.moves.is_empty() {
                ui.label(RichText::new("Your squad already is the best one.").font(semi(14.0)).color(fg()));
            }
            for (i, m) in plan.moves.iter().enumerate() {
                let (Some(o), Some(n)) = (self.fantasy_player(m.out), self.fantasy_player(m.inn)) else { continue };
                ui.add_space(4.0);
                split(ui, &format!("{}. {} for {}", i + 1, n.short, o.short), semi(14.0), &format!("{:+.0}", m.gain), fig(17.0), if m.gain >= 0.5 { RATING_HIGH } else { TEXT_SECONDARY });
                let pts = |p: &PlayerSeason| if p.model.is_some() { format!("{:.0} pts", self.fantasy.proj.expected(p.id, 1)) } else { "no projection".into() };
                let price = |p: &PlayerSeason| format!("{}{:.2}M", if p.price_m.is_some() { "" } else { "about " }, self.fantasy_price(p));
                note(ui, format!("In: {} {}, {}, {}", n.pos.label(), n.team, price(n), pts(n)), sub());
                note(ui, format!("Out: {} {}, {}. Left after it {:.2}M", o.pos.label(), price(o), pts(o), cents(m.left.max(-999.0))), sub());
                if n.model.as_ref().is_some_and(|x| x.fallback) {
                    note(ui, "Projection from the official average only", RATING_MID);
                }
                if !m.legal {
                    note(ui, "Only together with the next move: alone it breaks a squad rule or the budget", RATING_MID);
                } else if m.gain < 0.5 {
                    note(ui, if m.cost < 0.0 { "Adds nothing by itself: it frees money for a later move" } else { "Bench: does not change the projected eleven" }, sub());
                }
            }
            ui.add_space(6.0);
            let stars = sol.stars.iter().map(|i| self.fantasy_name(*i)).collect::<Vec<_>>().join(", ");
            note(ui, format!("Formation {}-{}-{}, Stars {stars}. Checked: {} players, 2 GK, 4 to 6 DEF and MID, 2 to 4 FOR, at most {} per club, nobody marked unavailable comes in.", sol.formation.0, sol.formation.1, sol.formation.2, fx::SQUAD_SIZE, fx::MAX_PER_CLUB), sub());
            let unknown: Vec<String> = sol.squad.iter().filter_map(|i| self.fantasy_player(*i)).filter(|p| p.club.is_empty()).map(|p| p.short.clone()).collect();
            if !unknown.is_empty() {
                note(ui, format!("Club unknown for {}: not counted in the limit of {} per club, so check it in the official app.", unknown.join(", "), fx::MAX_PER_CLUB), RATING_MID);
            }
            if !plan.moves.is_empty() && cta(ui, "Put it into Transfers", true) {
                load = Some(sol.squad.clone());
            }
        });
        if let Some(s) = load {
            self.fantasy.keep.draft = Some(s);
            self.fantasy_save();
            self.fantasy.market.mine = true;
            self.fantasy.tab = 1;
        }
    }

    /// How the forecast of a player comes about, part by part.
    pub(super) fn fantasy_model_card(&mut self, ui: &mut Ui, p: &PlayerSeason) {
        if let Some(o) = &p.official {
            let avg = o.avg.map(|a| a.to_string()).unwrap_or_else(|| "not readable".into());
            note(ui, format!("Official: {:.2}M · {} points · {avg} per match{}", o.price_m, o.overall, if o.appearances.is_none() { " · these two contradict each other" } else { "" }), if self.fantasy_stale() { RATING_MID } else { fg() });
            if o.unavailable {
                note(ui, "Marked unavailable in the official app, so projected at 0 until you set a start chance.", RATING_LOW);
            }
        } else if self.fantasy.sheet.is_some() {
            note(ui, "No official price in the snapshot", RATING_MID);
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Our projection").font(bold(12.0)).color(TEXT_SECONDARY));
        let Some(m) = &p.model else {
            note(ui, "No projection: no match data and no official average to go by.", RATING_MID);
            return;
        };
        if m.fallback {
            note(ui, format!("Fallback: no match data. The official average, {:.0}% his own and the rest the mean of all {}, gives {:.0} per match.", m.own * 100.0, p.pos.label(), m.per_match), RATING_MID);
        } else {
            for (name, v) in PARTS.iter().zip(m.parts) {
                split(ui, name, body(12.0), &format!("{v:+.0}"), semi(12.0), if v < 0.0 { RATING_LOW } else { TEXT_PRIMARY });
            }
            split(ui, "Per match", semi(13.0), &format!("{:.0}", m.per_match), fig(15.0), TEXT_PRIMARY);
            note(ui, format!("{:.0}% his own rate, the rest the mean of all {} (small samples count less). Attack x {:.2} for recent form, {:.0} minutes a match, x {:.2} to the official scale of his position.", m.own * 100.0, p.pos.label(), m.form, m.minutes, m.factor), sub());
        }
        if let Some(r) = self.fantasy.proj.get(p.id, 1) {
            let opp = if r.estimated { "opponent not known, no adjustment".to_string() } else { format!("{} {}: opponent strength and {} make it x {:.2}", r.opponent, if r.home { "(H)" } else { "(A)" }, if r.home { "home (+5%)" } else { "away (-5%)" }, r.fixture_multiplier) };
            note(ui, format!("Next: {:.0} · {opp} · start chance {:.0}% = {:.0} points", r.projected_pts_90, r.start_prob * 100.0, r.expected_pts), fg());
        } else if p.evidence != Evidence::Nothing {
            note(ui, "No fixture, so no points in the next matchday.", sub());
        }
    }
}
