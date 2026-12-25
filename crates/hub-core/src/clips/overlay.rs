//! What stands on the picture of a match clip: the score top left with both clubs written out, the Data Hub mark top
//! right, the title under them. Names are measured and set smaller or on a second line, never cut off.
//!
//! The motion follows three ideas of cinetic (MIT, © 2026 Leonxlnx, <https://github.com/Leonxlnx/cinetic>), made anew
//! for this renderer: a line is complete on its first picture and settles from a few pixels away, a figure rolls over
//! instead of blinking, and the light starts at the contact, here the roar of the crowd.

use super::cut::{Frame, SAFE};
use anyhow::Result;

const INK: &str = "#0A0B09";
const LIME: &str = "#B8F400";
const MARK: &str = include_str!("../../../hub-app/assets/brand/mark-medium.svg");
/// Height of the score plate and side of the logo plate.
const PLATE: f32 = 108.0;
/// The top edge of the title in the upright formats.
const TITLE_Y: u32 = SAFE[1] + PLATE as u32 + 14;
/// Seconds: the row fills with lime and the figure rolls, it stays lit, it goes dark again.
const ROLL: f64 = 0.4;
const LIT: f64 = 1.8;
const DIM: f64 = 0.4;

pub struct Layer {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    px: Vec<u8>,
}

impl Layer {
    fn svg(x: u32, y: u32, w: f32, h: f32, body: &str) -> Result<Layer> {
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}">{body}</svg>"##, w.ceil(), h.ceil());
        let (w, h, px) = crate::render::rasterize(&svg, 1.0)?;
        Ok(Layer { x, y, w, h, px })
    }

    /// Onto a picture `w` pixels wide, `down` pixels under its place.
    fn blend(&self, out: &mut [u8], w: u32, down: u32) {
        for (row, line) in self.px.chunks_exact(self.w as usize * 4).enumerate() {
            let o = (((self.y + down) as usize + row) * w as usize + self.x as usize) * 3;
            let Some(to) = out.get_mut(o..) else { return };
            for (d, s) in to.chunks_exact_mut(3).zip(line.chunks_exact(4)) {
                let a = s[3] as u32;
                for c in 0..3 {
                    d[c] = ((s[c] as u32 * a + d[c] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Width of the ink of a bold line, in pixels.
fn measure(s: &str, size: f32) -> Result<f32> {
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="3200" height="90"><text x="4" y="66" font-family="Inter" font-weight="700" font-size="{size}" fill="#fff">{}</text></svg>"##, esc(s));
    let (w, _, px) = crate::render::rasterize(&svg, 1.0)?;
    Ok(px.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 20).map(|(i, _)| i as u32 % w).max().unwrap_or(0) as f32 - 3.0)
}

/// 0 to 1 with a soft start and a soft end.
fn ease(x: f64) -> f32 {
    let x = x.clamp(0.0, 1.0);
    (x * x * x * (10.0 + x * (6.0 * x - 15.0))) as f32
}

/// What is left of a way of 1 after `t` seconds: half of it goes every 45 ms, all of it is gone after seven halves.
fn remaining(t: f64) -> f64 {
    let end = 0.5f64.powi(7);
    ((0.5f64.powf(t / 0.045) - end) / (1.0 - end)).max(0.0)
}

/// Both clubs of the match as they stand on the plate.
#[derive(Debug, Clone)]
pub struct Sides {
    pub names: [String; 2],
    pub colours: [String; 2],
}

/// The score plate.
struct Score {
    sides: Sides,
    size: f32,
    w: f32,
    before: [u32; 2],
    after: [u32; 2],
}

const PAD: f32 = 26.0;
const FIGURE: f32 = 66.0;

impl Score {
    fn new(sides: &Sides, score: [[u32; 2]; 2], room: f32) -> Result<Score> {
        let base = 38.0;
        let widest = measure(&sides.names[0], base)?.max(measure(&sides.names[1], base)?);
        let k = ((room - PAD - 20.0 - FIGURE) / widest).min(1.0);
        Ok(Score { sides: sides.clone(), size: base * k, w: (widest * k + PAD + 20.0 + FIGURE).ceil(), before: score[0], after: score[1] })
    }

    /// `t`: seconds since the goal; below 0 the score is the one before it.
    fn svg(&self, t: f64) -> String {
        let (w, h) = (self.w, PLATE / 2.0);
        let roll = ease(t / ROLL);
        let mut s = format!(r##"<defs><clipPath id="p"><rect width="{w}" height="{PLATE}" rx="14"/></clipPath></defs><g clip-path="url(#p)"><rect width="{w}" height="{PLATE}" fill="{INK}"/>"##);
        for i in 0..2 {
            let y = h * i as f32;
            let (old, new) = (self.before[i], self.after[i]);
            // one row in its two dresses: on ink, and lit in lime
            let row = |name: &str, figure: &str| {
                let text = |x: f32, y: f32, size: f32, fill: &str, how: &str, s: &str| format!(r##"<text x="{x}" y="{y}" font-family="Inter" font-weight="700" font-size="{size}" fill="{fill}"{how}>{}</text>"##, esc(s));
                let mid = |size: f32| y + h / 2.0 + size * 0.36;
                let fx = w - FIGURE / 2.0 - 4.0;
                let end = r#" text-anchor="middle""#;
                let mut r = text(PAD, mid(self.size), self.size, name, "", &self.sides.names[i]);
                if old == new || roll >= 1.0 || roll <= 0.0 {
                    r += &text(fx, mid(40.0), 40.0, figure, end, &if roll > 0.0 { new } else { old }.to_string());
                } else {
                    r += &text(fx, mid(40.0) - h * roll, 40.0, figure, end, &old.to_string());
                    r += &text(fx, mid(40.0) + h * (1.0 - roll), 40.0, figure, end, &new.to_string());
                }
                r
            };
            s += &format!(r##"<clipPath id="r{i}"><rect x="0" y="{y}" width="{w}" height="{h}"/></clipPath><g clip-path="url(#r{i})">{}</g>"##, row("#FFFFFF", LIME));
            let dim = 1.0 - ease((t - ROLL - LIT) / DIM);
            if old != new && roll > 0.0 && dim > 0.0 {
                s += &format!(r##"<clipPath id="l{i}"><rect x="0" y="{y}" width="{}" height="{h}"/></clipPath><g clip-path="url(#l{i})" opacity="{dim}"><rect y="{y}" width="{w}" height="{h}" fill="{LIME}"/>{}</g>"##, w * roll, row(INK, INK));
            }
            s += &format!(r##"<rect x="0" y="{y}" width="10" height="{h}" fill="{}"/>"##, self.sides.colours[i]);
        }
        s + "</g>"
    }

    fn layer(&self, x: u32, y: u32, t: f64) -> Result<Layer> {
        Layer::svg(x, y, self.w, PLATE, &self.svg(t))
    }
}

/// A title that would get too small on one line goes on two, broken where both are closest in length.
fn wrap(line: &str, room: f32) -> Result<Vec<(String, f32)>> {
    const BIG: f32 = 58.0;
    let size = BIG * (room / measure(line, BIG)?.max(1.0)).min(1.0);
    let broken = line.match_indices(' ').map(|(i, _)| (&line[..i], &line[i + 1..])).min_by_key(|(a, b)| a.chars().count().abs_diff(b.chars().count()));
    match broken.filter(|_| size < 42.0) {
        None => Ok(vec![(line.to_string(), size)]),
        Some((a, b)) => {
            let k = 50.0 * (room / measure(a, 50.0)?.max(measure(b, 50.0)?).max(1.0)).min(1.0);
            Ok(vec![(a.to_string(), k), (b.to_string(), k)])
        }
    }
}

/// The title on dark plates and the line under it on a lime one, each as wide as its text.
fn title(line: &str, strap: &str) -> Result<(f32, f32, String)> {
    let max = (SAFE[2] - SAFE[0]) as f32;
    let pad = 22.0;
    let mut rows: Vec<(String, f32, bool)> = wrap(line, max - 2.0 * pad)?.into_iter().map(|(s, k)| (s, k, false)).collect();
    let k = 38.0 * ((max - 2.0 * pad) / measure(strap, 38.0)?.max(1.0)).min(1.0);
    rows.push((strap.to_string(), k, true));
    let (mut y, mut body) = (0.0, String::new());
    for (s, size, lime) in rows.iter().filter(|r| !r.0.is_empty()) {
        let (pw, ph) = (measure(s, *size)? + 2.0 * pad, (size * 1.5).round());
        let (bg, ink) = if *lime { (LIME, INK) } else { (INK, "#FFFFFF") };
        body += &format!(r##"<rect x="0" y="{y}" width="{pw}" height="{ph}" rx="14" fill="{bg}"/><text x="{pad}" y="{}" font-family="Inter" font-weight="700" font-size="{size}" fill="{ink}">{}</text>"##, y + ph / 2.0 + size * 0.36, esc(s));
        y += ph + 6.0;
    }
    Ok((max, (y - 6.0).max(1.0), body))
}

pub struct Overlay {
    title: Layer,
    logo: Layer,
    score: Score,
    before: Layer,
    after: Layer,
    /// seconds into the clip at which the score changes
    pub goal: Option<f64>,
}

impl Overlay {
    pub fn new(line: &str, strap: &str, sides: &Sides, score: [[u32; 2]; 2], frame: Frame, out: [u32; 2]) -> Result<Overlay> {
        let side = PLATE as u32;
        let (tw, th, body) = title(line, strap)?;
        let (left, top, right, ty) = match frame {
            Frame::Wide => (64, 56, out[0] - 64, out[1] - 64 - th.ceil() as u32),
            _ => (SAFE[0], SAFE[1], SAFE[2], TITLE_Y),
        };
        let score = Score::new(sides, score, (SAFE[2] - SAFE[0] - side - 14) as f32)?;
        let logo = MARK.replacen("<svg ", r#"<svg x="13" y="13" width="82" height="82" "#, 1);
        Ok(Overlay {
            title: Layer::svg(left, ty, tw, th, &body)?,
            logo: Layer::svg(right - side, top, PLATE, PLATE, &format!(r##"<rect width="{PLATE}" height="{PLATE}" rx="14" fill="{INK}"/>{logo}"##))?,
            before: score.layer(left, top, -1.0)?,
            after: score.layer(left, top, 60.0)?,
            score,
            goal: None,
        })
    }

    /// Where the picture can start under the title.
    pub fn bottom(&self) -> u32 {
        self.title.y + self.title.h
    }

    /// Onto the picture that stands `t` seconds into the clip.
    pub fn draw(&self, out: &mut [u8], w: u32, t: f64) -> Result<()> {
        self.title.blend(out, w, (16.0 * remaining(t)).round() as u32);
        self.logo.blend(out, w, 0);
        match self.goal.map(|g| t - g) {
            Some(s) if s > 0.0 && s < ROLL + LIT + DIM => self.score.layer(self.before.x, self.before.y, s)?.blend(out, w, 0),
            Some(s) if s > 0.0 => self.after.blend(out, w, 0),
            _ => self.before.blend(out, w, 0),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(a: &str, b: &str) -> Sides {
        Sides { names: [a.into(), b.into()], colours: ["#e3242b".into(), "#fde100".into()] }
    }

    #[test]
    fn long_names_stay_whole_and_inside_the_safe_box() {
        for (line, s) in [
            ("Christopher Nkunku makes it 1-0", sides("RB Leipzig", "Borussia Dortmund")),
            ("Pierre-Emerick Aubameyang misses a big chance", sides("Wolverhampton Wanderers", "Borussia Mönchengladbach")),
            ("Trent Alexander-Arnold is denied by Marc-André ter Stegen", sides("Brighton & Hove Albion and some more words", "Inter")),
        ] {
            let o = Overlay::new(line, "90+11' Bundesliga", &s, [[0, 0], [1, 0]], Frame::Vertical, [1080, 1920]).unwrap();
            let words: String = wrap(line, 724.0).unwrap().into_iter().map(|x| x.0).collect::<Vec<_>>().join(" ");
            assert_eq!(words, line);
            assert!(wrap(line, 724.0).unwrap().iter().all(|(s, k)| *k >= 30.0 && measure(s, *k).unwrap() <= 726.0));
            assert!(s.names.iter().all(|n| measure(n, o.score.size).unwrap() + PAD + 20.0 + FIGURE <= o.score.w + 2.0));
            for l in [&o.title, &o.logo, &o.before] {
                assert!(l.x >= SAFE[0] && l.y >= SAFE[1] && l.x + l.w <= SAFE[2] && l.y + l.h <= SAFE[3], "{line}: {} {} {} {}", l.x, l.y, l.w, l.h);
            }
            assert!(o.before.x + o.before.w < o.logo.x && o.before.y + o.before.h < o.title.y);
        }
    }

    #[test]
    fn the_score_turns_with_the_goal_and_the_title_is_there_at_once() {
        let mut o = Overlay::new("A makes it 1-0", "1' Cup", &sides("A", "B"), [[0, 0], [1, 0]], Frame::Vertical, [1080, 1920]).unwrap();
        o.goal = Some(3.0);
        let at = |t: f64| {
            let mut b = vec![90u8; 1080 * 1920 * 3];
            o.draw(&mut b, 1080, t).unwrap();
            b
        };
        let (first, second, later) = (at(1.0), at(2.9), at(9.0));
        assert!(first == second && second != later);
        assert!(at(4.0) != later, "the row of the goal is lit");
        assert_eq!((remaining(0.0), remaining(0.4)), (1.0, 0.0));
        let lit = |b: &[u8]| b.iter().filter(|v| **v != 90).count();
        assert!(lit(&at(0.0)) * 100 > lit(&first) * 98, "nothing is missing on the first picture");
    }
}
