//! Aggregate boards of a club's season, from stored rows (no match needed): xG for and against match by match, and
//! where the squad plays, as average positions. Composed for a 640 pt column like the player season card.

use super::pitch::Pitch;
use super::svg::{Anchor, Scene, Svg};
use crate::catalog::{ScoutPlayerRow, TeamMatchRow};
use crate::theme;

const PW: f64 = 640.0;

fn abbr(name: &str) -> String {
    name.split_whitespace().next().unwrap_or(name).chars().take(3).collect::<String>().to_uppercase()
}

/// `log` is newest first (as `tables::match_log` returns it); `players` are the club's season rows.
/// `colour` is the club's series colour: series A on the left of a comparison, series B on the right.
pub fn team_boards(team: &str, log: &[&TeamMatchRow], players: &[&ScoutPlayerRow], colour: &str) -> Scene {
    let mut s = Svg::new(PW, 3000.0);
    // the club's name is the page title in the app: the boards start straight away
    let _ = team;
    let mut y = 28.0;

    // xG for and against, chronological, newest last
    let mut matches: Vec<&&TeamMatchRow> = log.iter().collect();
    matches.reverse();
    let matches: Vec<&&TeamMatchRow> = matches.into_iter().rev().take(14).rev().collect();
    // event data gives xG; a box-score season has goals only
    let use_xg = matches.iter().any(|r| r.has_events());
    let (m_for, m_against) = if use_xg { ("xG for", "xG against") } else { ("Goals for", "Goals against") };
    s.t(24.0, y, if use_xg { "xG for and against, match by match" } else { "Goals for and against, match by match" }, 18.0, 700, theme::TEXT, Anchor::Start);
    y += 12.0;
    let (ch, top) = (250.0, y);
    s.rrect(20.0, top, PW - 40.0, ch + 70.0, 16.0, theme::PANEL, theme::LINE, 1.0);
    let measure = |r: &TeamMatchRow| -> Option<(f64, f64)> { if use_xg { r.has_events().then_some((r.xg, r.xga)) } else { Some((r.gf as f64, r.ga as f64)) } };
    let max = matches.iter().filter_map(|r| measure(r)).map(|(a, b)| a.max(b)).fold(1.0f64, f64::max).ceil();
    let (x0, plot_w, base) = (50.0, PW - 90.0, top + 24.0 + ch);
    for k in 0..=(max as i32) {
        let gy = base - ch * k as f64 / max;
        s.line(x0 - 8.0, gy, x0 + plot_w, gy, theme::LINE, 1.0, "");
        s.t(x0 - 14.0, gy + 4.0, &format!("{k}"), 11.0, 500, theme::MUTED, Anchor::End);
    }
    let n = matches.len().max(1) as f64;
    let slot = plot_w / n;
    let bw = (slot * 0.34).min(16.0);
    for (i, r) in matches.iter().enumerate() {
        let cx = x0 + slot * (i as f64 + 0.5);
        if let Some((vf, va)) = measure(r) {
            let (hf, ha) = (ch * vf / max, ch * va / max);
            s.tip = Some(if use_xg { format!("{} {}-{} {} · xG {:.2} - {:.2}", r.team, r.gf, r.ga, r.opp, vf, va) } else { format!("{} {}-{} {}", r.team, r.gf, r.ga, r.opp) });
            s.rrect(cx - bw - 1.0, base - hf, bw, hf.max(1.0), 3.0, colour, "none", 0.0);
            s.rrect(cx + 1.0, base - ha, bw, ha.max(1.0), 3.0, theme::MUTED, "none", 0.0);
        } else {
            // a match without event data has no xG: a dash, not a zero bar
            s.t(cx, base - 6.0, "—", 12.0, 600, theme::MUTED, Anchor::Middle);
        }
        let res = match r.gf.cmp(&r.ga) {
            std::cmp::Ordering::Greater => theme::WIN,
            std::cmp::Ordering::Equal => theme::DRAW,
            std::cmp::Ordering::Less => theme::LOSS,
        };
        s.t(cx, base + 16.0, &abbr(&r.opp), 10.0, 600, theme::MUTED, Anchor::Middle);
        s.t(cx, base + 31.0, &format!("{}-{}", r.gf, r.ga), 11.0, 700, res, Anchor::Middle);
    }
    s.tip = None;
    // legend
    let ly = top + 14.0;
    s.rrect(x0, ly - 8.0, 10.0, 10.0, 2.0, colour, "none", 0.0);
    s.t(x0 + 16.0, ly + 1.0, m_for, 12.0, 500, theme::MUTED, Anchor::Start);
    s.rrect(x0 + 80.0, ly - 8.0, 10.0, 10.0, 2.0, theme::MUTED, "none", 0.0);
    s.t(x0 + 96.0, ly + 1.0, m_against, 12.0, 500, theme::MUTED, Anchor::Start);
    y = top + ch + 70.0 + 34.0;

    // where the squad plays: average positions, attacking up
    s.t(24.0, y, "Average positions of the squad", 18.0, 700, theme::TEXT, Anchor::Start);
    y += 14.0;
    let ph = 520.0;
    s.rrect(20.0, y, PW - 40.0, ph + 28.0, 16.0, theme::PANEL, theme::LINE, 1.0);
    let pm = Pitch::up(40.0, y + 34.0, PW - 80.0, ph - 20.0, 0.0);
    pm.label_attack(&mut s);
    pm.draw(&mut s);
    let mut squad: Vec<&&ScoutPlayerRow> = players.iter().filter(|p| p.avg_x > 0.0).collect();
    squad.sort_by(|a, b| b.minutes.partial_cmp(&a.minutes).unwrap());
    let most = squad.first().map(|p| p.minutes).unwrap_or(1.0).max(1.0);
    // names keep clear of each other and of the dots: under the dot, else above, right or left; a crowded one is left to
    // the tooltip
    let dots: Vec<(f64, f64, f64)> = squad.iter().take(14).map(|p| { let (x, y) = pm.p(p.avg_x as f64, p.avg_y as f64); (x, y, 6.0 + 6.0 * (p.minutes as f64 / most as f64)) }).collect();
    let mut taken: Vec<[f64; 4]> = vec![];
    for p in squad.iter().take(14) {
        let (px, py) = pm.p(p.avg_x as f64, p.avg_y as f64);
        let r = 6.0 + 6.0 * (p.minutes as f64 / most as f64);
        s.tip = Some(format!("{} · {:.0} min · average position {:.0} m up the pitch", p.name, p.minutes, p.avg_x));
        s.circle(px, py, r, colour, theme::TEXT, 1.5, "");
        let last = p.short.split(' ').last().unwrap_or(&p.short);
        let half = last.chars().count() as f64 * 3.3 + 2.0;
        let spots = [(px, py + r + 13.0), (px, py - r - 5.0), (px + r + 4.0 + half, py + 4.0), (px - r - 4.0 - half, py + 4.0)];
        let clear = |b: &[f64; 4]| {
            !taken.iter().any(|t| t[0] < b[2] && b[0] < t[2] && t[1] < b[3] && b[1] < t[3])
                && !dots.iter().any(|d| (d.0 - d.0.clamp(b[0], b[2])).hypot(d.1 - d.1.clamp(b[1], b[3])) < d.2)
        };
        if let Some((x, y, b)) = spots.iter().map(|(x, y)| (*x, *y, [x - half, y - 10.0, x + half, y + 3.0])).find(|q| clear(&q.2)) {
            s.t(x, y, last, 11.0, 600, theme::TEXT, Anchor::Middle);
            taken.push(b);
        }
    }
    s.tip = None;
    y += ph + 28.0 + 26.0;
    for l in ["Dot size follows minutes played. Positions are the season average of each player's recorded actions, in the team's own attacking direction."] {
        for part in l.split(". ") {
            s.t(24.0, y, part.trim_end_matches('.'), 13.0, 400, theme::MUTED, Anchor::Start);
            y += 19.0;
        }
    }
    y += 16.0;
    s.h = y;
    s.scene.h = y as f32;
    s.scene
}
