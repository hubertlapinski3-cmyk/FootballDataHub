//! Reads the match clock on a broadcast picture, without an OCR library and whatever the font.
//!
//! The seconds digit of a running clock is the only thing on screen that changes once per second and is still in
//! between. That finds it. The digit beside it changes when the seconds go from 9 to 0, which says which picture of
//! the seconds digit is which number: ten pictures, one per digit, in the clock's own font. With those the minutes
//! are read by comparing pictures. The readings then tie the match clock to the time in the file, half by half.

/// Samples per second of the stretches the clock is learned from.
pub const LEARN_FPS: usize = 5;
/// Seconds a stretch lasts: more than ten, so that the tens digit changes in it.
pub const LEARN_SECS: usize = 14;

/// A grey picture, row by row.
#[derive(Clone, Default)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Where the clock is and what its digits look like.
#[derive(Clone)]
pub struct Reader {
    /// the seconds digit, in the pixels of the pictures it was learned from
    pub unit: Rect,
    glyphs: Vec<Vec<f32>>,
}

/// The least likeness (correlation) at which a digit counts as read.
const LIKE: f32 = 0.78;

fn patch(g: &Gray, x: i32, y: i32, w: i32, h: i32) -> Option<Vec<f32>> {
    if x < 0 || y < 0 || x + w > g.w as i32 || y + h > g.h as i32 {
        return None;
    }
    let mut v = Vec::with_capacity((w * h) as usize);
    for r in y..y + h {
        let o = r as usize * g.w + x as usize;
        v.extend(g.px[o..o + w as usize].iter().map(|&p| p as f32));
    }
    Some(v)
}

/// Zero mean, unit length; None for a flat patch, which looks like nothing.
fn normal(mut v: Vec<f32>) -> Option<Vec<f32>> {
    let n = v.len() as f32;
    let mean = v.iter().sum::<f32>() / n;
    v.iter_mut().for_each(|p| *p -= mean);
    let len = v.iter().map(|p| p * p).sum::<f32>().sqrt();
    if len / n.sqrt() < 10.0 {
        return None;
    }
    v.iter_mut().for_each(|p| *p /= len);
    Some(v)
}

impl Reader {
    /// The digit at a place, a pixel of play each way: (likeness, digit, x).
    fn digit(&self, g: &Gray, x: i32) -> Option<(f32, u32, i32)> {
        let u = self.unit;
        let mut best: Option<(f32, u32, i32)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let Some(p) = patch(g, x + dx, u.y + dy, u.w, u.h).and_then(normal) else { continue };
                for (d, t) in self.glyphs.iter().enumerate() {
                    let like: f32 = p.iter().zip(t).map(|(a, b)| a * b).sum();
                    if best.is_none_or(|b| like > b.0) {
                        best = Some((like, d as u32, x + dx));
                    }
                }
            }
        }
        best
    }

    /// The first digit going left with its left edge between two places: the best place of the first run that is
    /// like one. The digits further left may be likelier still, but they are the next ones.
    fn find(&self, g: &Gray, from: i32, to: i32) -> Option<(f32, u32, i32)> {
        let mut best: Option<(f32, u32, i32)> = None;
        for x in (from..=to).rev() {
            match self.digit(g, x).filter(|b| b.0 >= LIKE) {
                Some(d) if best.is_none_or(|b| d.0 > b.0) => best = Some(d),
                Some(_) => {}
                None if best.is_some() => break,
                None => {}
            }
        }
        best
    }

    /// The match clock in seconds, when the whole of it can be read.
    pub fn read(&self, g: &Gray) -> Option<u32> {
        let (u, w) = (self.unit, self.unit.w as f32);
        let step = |x: i32, k: f32| x - (w * k).round() as i32;
        let (l0, ones, _) = self.digit(g, u.x)?;
        if l0 < LIKE {
            return None;
        }
        let (_, tens, tx) = self.find(g, step(u.x, 1.8), step(u.x, 0.75))?;
        if tens > 5 {
            return None;
        }
        // past the colon, then as many digits as stand close together
        let (_, m1, mut x) = self.find(g, step(tx, 2.7), step(tx, 1.1))?;
        let pitch = (u.x - tx).max(1);
        let mut minutes = m1;
        for k in [10, 100] {
            let slack = (pitch / 4).max(2);
            let Some((_, d, nx)) = self.find(g, x - pitch - slack, x - pitch + slack) else { break };
            minutes += d * k;
            x = nx;
        }
        (minutes < 140).then_some(minutes * 60 + tens * 10 + ones)
    }

    /// The part of the picture `read` needs.
    pub fn region(&self) -> Rect {
        let u = self.unit;
        Rect { x: (u.x - u.w * 9).max(0), y: (u.y - 4).max(0), w: u.w * 10 + 4, h: u.h + 8 }
    }

    /// The same reader for pictures cut out at `r`.
    pub fn within(&self, r: Rect) -> Reader {
        Reader { unit: Rect { x: self.unit.x - r.x, y: self.unit.y - r.y, ..self.unit }, glyphs: self.glyphs.clone() }
    }
}

/// Finds a running clock in `LEARN_SECS` of pictures taken `LEARN_FPS` times a second, and the time it shows on the
/// first of them.
pub fn learn(f: &[Gray]) -> Option<(Reader, u32)> {
    let n = f.len();
    if n < LEARN_FPS * 12 {
        return None;
    }
    let (w, h) = (f[0].w, f[0].h);
    const CHANGE: u8 = 28;
    // how often each pixel changes, by the place in the second
    let mut hits = vec![vec![0u8; w * h]; LEARN_FPS];
    for i in 1..n {
        let row = &mut hits[i % LEARN_FPS];
        for ((c, a), b) in row.iter_mut().zip(&f[i].px).zip(&f[i - 1].px) {
            *c += (a.abs_diff(*b) > CHANGE) as u8;
        }
    }
    let mut spots: Vec<(usize, usize, Rect)> = vec![];
    for ph in 0..LEARN_FPS {
        let next = (ph + 1) % LEARN_FPS;
        let mask: Vec<bool> = (0..w * h)
            .map(|i| {
                let rest: u32 = (0..LEARN_FPS).filter(|&k| k != ph && k != next).map(|k| hits[k][i] as u32).sum();
                // a clock that fades from digit to digit spills into the next picture, never further
                hits[ph][i] >= 3 && rest <= 2 && hits[next][i] <= hits[ph][i]
            })
            .collect();
        for (count, r) in blobs(&mask, w, h) {
            if (7..=90).contains(&r.h) && r.w * 4 >= r.h && r.w * 10 <= r.h * 11 && count * 6 >= (r.w * r.h) as usize {
                spots.push((count, ph, r));
            }
        }
    }
    spots.sort_by_key(|s| std::cmp::Reverse(s.0));
    spots.iter().take(12).find_map(|&(_, ph, r)| learn_at(f, ph, r))
}

fn learn_at(f: &[Gray], ph: usize, r: Rect) -> Option<(Reader, u32)> {
    // whole seconds: the pictures between two changes, without the first, which may still be fading
    let first = if ph == 0 { 0 } else { ph };
    let secs: Vec<usize> = (0..).map(|k| first + k * LEARN_FPS).take_while(|&s| s + LEARN_FPS <= f.len()).collect();
    if secs.len() < 11 {
        return None;
    }
    let mean = |s: usize, r: Rect| -> Option<Vec<f32>> {
        let ps: Vec<Vec<f32>> = (s + 1..s + LEARN_FPS).filter_map(|i| patch(&f[i], r.x, r.y, r.w, r.h)).collect();
        (ps.len() == LEARN_FPS - 1).then(|| (0..ps[0].len()).map(|k| ps.iter().map(|p| p[k]).sum::<f32>() / ps.len() as f32).collect())
    };
    let r = Rect { x: r.x - 1, y: r.y - 1, w: r.w + 2, h: r.h + 2 };
    let units: Vec<Vec<f32>> = secs.iter().map(|&s| mean(s, r).and_then(normal)).collect::<Option<_>>()?;
    // the tens digit: how much the place to the left changes at each second
    let left = Rect { x: r.x - (r.w as f32 * 1.7) as i32, w: (r.w as f32 * 1.6) as i32, ..r };
    let tens: Vec<Vec<f32>> = secs.iter().map(|&s| mean(s, left)).collect::<Option<_>>()?;
    let jump: Vec<usize> = tens.windows(2).map(|p| p[0].iter().zip(&p[1]).filter(|(a, b)| (*a - *b).abs() > 28.0).count()).collect();
    let k = (0..jump.len()).max_by_key(|&k| jump[k])?;
    if jump[k] < 6 || (0..jump.len()).any(|j| j % 10 != k % 10 && jump[j] * 3 > jump[k]) {
        return None;
    }
    // second k + 1 shows a zero
    let digit = |s: usize| (s + 9 - k % 10) % 10;
    let mut glyphs: Vec<Vec<f32>> = vec![vec![]; 10];
    for (s, u) in units.iter().enumerate() {
        let g = &mut glyphs[digit(s)];
        if g.is_empty() {
            *g = u.clone();
        } else if g.iter().zip(u).map(|(a, b)| a * b).sum::<f32>() < 0.85 {
            // the same number has to look the same ten seconds later
            return None;
        }
    }
    // and ten numbers have to look different
    for a in 0..10 {
        for b in 0..a {
            if glyphs[a].iter().zip(&glyphs[b]).map(|(x, y)| x * y).sum::<f32>() > 0.97 {
                return None;
            }
        }
    }
    let rd = Reader { unit: r, glyphs };
    // it runs: the first and the last whole second read as far apart as they are
    let read = |i: usize| rd.read(&f[secs[i] + LEARN_FPS / 2]);
    let last = secs.len() - 1;
    let (a, b) = (read(0)?, read(last)?);
    (b == a + last as u32).then(|| (rd, a - (first > 0 && a > 0) as u32))
}

/// Groups of set pixels at most two apart: (pixels, box).
fn blobs(mask: &[bool], w: usize, h: usize) -> Vec<(usize, Rect)> {
    let mut seen = vec![false; mask.len()];
    let mut out = vec![];
    for i in 0..mask.len() {
        if !mask[i] || seen[i] {
            continue;
        }
        seen[i] = true;
        let mut todo = vec![i];
        let (mut n, mut x0, mut x1, mut y0, mut y1) = (0, w, 0, h, 0);
        while let Some(p) = todo.pop() {
            let (x, y) = (p % w, p / w);
            n += 1;
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            for yy in y.saturating_sub(2)..(y + 3).min(h) {
                for xx in x.saturating_sub(2)..(x + 3).min(w) {
                    let q = yy * w + xx;
                    if mask[q] && !seen[q] {
                        seen[q] = true;
                        todo.push(q);
                    }
                }
            }
        }
        if n >= 12 {
            out.push((n, Rect { x: x0 as i32, y: y0 as i32, w: (x1 - x0 + 1) as i32, h: (y1 - y0 + 1) as i32 }));
        }
    }
    out
}

// ---------------------------------------------------------------- match clock -> video time

/// What the clock showed at a time of the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub t: f64,
    pub clock: u32,
}

/// The match clock each period starts at, in seconds.
pub const STARTS: [u32; 4] = [0, 45 * 60, 90 * 60, 105 * 60];

/// How a moment was placed in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Placed {
    /// the clock was read close to the moment
    Clock,
    /// no clock close by, or the file is cut near there: counted from the nearest reading
    Estimated,
    /// counted from the kick-off time that was typed in
    KickOff,
}

/// The match clock tied to the file, period by period.
#[derive(Debug, Clone, Default)]
pub struct MatchClock {
    halves: [Vec<Reading>; 4],
    kick_offs: [Option<f64>; 4],
}

/// Two readings belong to the same uncut stretch when they agree on when the clock stood at zero.
fn agree(a: &Reading, b: &Reading) -> bool {
    ((a.t - a.clock as f64) - (b.t - b.clock as f64)).abs() < 1.6
}

impl MatchClock {
    /// From readings over the whole file. Misread and frozen clocks go: nothing around them agrees with them.
    pub fn from_readings(mut all: Vec<Reading>) -> MatchClock {
        all.sort_by(|a, b| a.t.total_cmp(&b.t));
        let good: Vec<Reading> = (0..all.len())
            .filter(|&i| {
                let near = i.saturating_sub(5)..(i + 6).min(all.len());
                near.filter(|&j| j != i && agree(&all[i], &all[j])).count() >= 2
            })
            .map(|i| all[i])
            .collect();
        let mut out = MatchClock::default();
        let mut p = 0;
        let mut prev: Option<Reading> = None;
        for r in good {
            // the file may start in a later period
            if prev.is_none() {
                p = 0;
            }
            if let Some(a) = prev {
                let gap = (r.t - r.clock as f64) - (a.t - a.clock as f64);
                // the clock went back to 45, 90 or 105, or the interval was cut out right there
                while p < 3 && r.clock + 5 >= STARTS[p + 1] && (r.clock + 5 < a.clock || (gap > 60.0 && a.clock + 180 >= STARTS[p + 1])) {
                    p += 1;
                    if r.clock + 5 < STARTS[(p + 1).min(3)] || p == 3 {
                        break;
                    }
                }
            }
            out.halves[p].push(r);
            prev = Some(r);
        }
        // only a later period in the file: its clock never stood below the period's start
        if out.halves[1..].iter().all(|h| h.is_empty()) {
            if let Some(f) = out.halves[0].first().map(|r| r.clock) {
                let q = STARTS.iter().rposition(|&s| f >= s).unwrap_or(0);
                // a first half that is read only from its added time on is a rarity next to a file of the second half
                if q > 0 {
                    out.halves.swap(0, q);
                }
            }
        }
        out
    }

    /// From typed times of the file at which each period kicks off.
    pub fn from_kick_offs(times: &[f64]) -> MatchClock {
        let mut out = MatchClock::default();
        for (k, t) in out.kick_offs.iter_mut().zip(times) {
            *k = Some(*t);
        }
        out
    }

    pub fn readings(&self) -> usize {
        self.halves.iter().map(|h| h.len()).sum()
    }

    /// The time in the file at which a period kicks off.
    pub fn kick_off(&self, period: u8) -> Option<f64> {
        self.locate(period, STARTS[(period.max(1) as usize - 1).min(3)] as f64).map(|x| x.0)
    }

    /// The time in the file of a match clock time.
    pub fn locate(&self, period: u8, clock: f64) -> Option<(f64, Placed)> {
        let p = (period.max(1) as usize - 1).min(3);
        if let Some(k) = self.kick_offs[p] {
            return Some((k + clock - STARTS[p] as f64, Placed::KickOff));
        }
        let h = &self.halves[p];
        let near = h.iter().min_by(|a, b| (a.clock as f64 - clock).abs().total_cmp(&(b.clock as f64 - clock).abs()))?;
        // a reading holds for its whole second: many of them narrow the start down
        let same: Vec<f64> = h.iter().filter(|r| (r.clock as f64 - near.clock as f64).abs() < 420.0 && agree(r, near)).map(|r| r.t - r.clock as f64).collect();
        let (lo, hi) = same.iter().fold((f64::MAX, f64::MIN), |(l, u), &o| (l.min(o), u.max(o)));
        let t = clock + (hi - 1.0 + lo) / 2.0;
        // on the other side of the moment the file has to run on without a cut
        let other = if (near.clock as f64) < clock { h.iter().find(|r| r.clock as f64 >= clock) } else { h.iter().rev().find(|r| (r.clock as f64) < clock) };
        let cut = other.is_some_and(|o| !agree(o, near));
        if cut && other.is_some_and(|o| if (o.clock as f64) >= clock { t > o.t } else { t < o.t }) {
            return None;
        }
        let far = (near.clock as f64 - clock).abs() > 150.0;
        Some((t, if cut || far { Placed::Estimated } else { Placed::Clock }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(t0: f64, c0: u32, n: usize, every: f64) -> Vec<Reading> {
        (0..n).map(|i| Reading { t: t0 + i as f64 * every, clock: c0 + (i as f64 * every) as u32 }).collect()
    }

    #[test]
    fn halves_added_time_and_a_frozen_clock() {
        // kick-off at 600 s, 48 minutes, a frozen 45:00 board, second half kicks off at 4500 s; one misread
        let mut v = run(620.0, 20, 142, 20.0);
        v.extend((0..6).map(|i| Reading { t: 3700.0 + 20.0 * i as f64, clock: 2700 }));
        v.push(Reading { t: 2001.0, clock: 5000 });
        v.extend(run(4510.0, 2710, 140, 20.0));
        let s = MatchClock::from_readings(v);
        let (t, how) = s.locate(1, 46.0 * 60.0 + 30.0).unwrap();
        assert!((t - 3390.0).abs() < 1.1, "{t}");
        assert_eq!(how, Placed::Clock);
        let (t, _) = s.locate(2, 46.0 * 60.0 + 30.0).unwrap();
        assert!((t - 4590.0).abs() < 1.1, "{t}");
        assert!(s.locate(3, 5500.0).is_none());
    }

    #[test]
    fn a_stretch_cut_out_of_the_file_is_not_invented() {
        // clock 0:20 to 10:00, then the file jumps to 20:00
        let mut v = run(120.0, 20, 30, 20.0);
        v.extend(run(710.0, 1200, 60, 20.0));
        let s = MatchClock::from_readings(v);
        assert!(s.locate(1, 900.0).is_none(), "minute 15 is not in the file");
        assert!((s.locate(1, 1500.0).unwrap().0 - 1010.0).abs() < 1.1);
        assert!((s.locate(1, 300.0).unwrap().0 - 400.0).abs() < 1.1);
    }

    #[test]
    fn a_file_of_the_second_half_only() {
        let s = MatchClock::from_readings(run(30.0, 2705, 100, 20.0));
        assert!(s.locate(1, 600.0).is_none());
        assert!((s.locate(2, 3000.0).unwrap().0 - 325.0).abs() < 1.1);
    }

    #[test]
    fn typed_kick_offs() {
        let s = MatchClock::from_kick_offs(&[750.0, 4445.0]);
        assert_eq!(s.locate(1, 60.0), Some((810.0, Placed::KickOff)));
        assert_eq!(s.locate(2, 2760.0), Some((4505.0, Placed::KickOff)));
        assert_eq!(s.locate(3, 5400.0), None);
    }

    /// Seven-segment digits on a dark plate over a moving, noisy picture.
    fn broadcast(first: u32, offset: usize) -> Vec<Gray> {
        const SEG: [u8; 10] = [0x77, 0x24, 0x5d, 0x6d, 0x2e, 0x6b, 0x7b, 0x25, 0x7f, 0x6f];
        let (w, h) = (320usize, 60usize);
        let mut seed = 7u32;
        (0..LEARN_FPS * LEARN_SECS)
            .map(|i| {
                let mut px: Vec<u8> = (0..w * h).map(|p| ((p % w * 3 + p / w * 5 + i * 9) % 200) as u8).collect();
                for y in 10..44 {
                    px[y * w + 20..y * w + 130].fill(25);
                }
                let t = first as usize + (i + offset) / LEARN_FPS;
                for (x, d) in [(30, t / 600), (46, t / 60 % 10), (70, t % 60 / 10), (86, t % 10)] {
                    let mut bar = |x0: usize, y0: usize, bw: usize, bh: usize| (y0..y0 + bh).for_each(|y| px[y * w + x + x0..y * w + x + x0 + bw].fill(235));
                    // top, upper left, upper right, middle, lower left, lower right, bottom
                    let at = [(0, 0, 12, 3), (0, 0, 3, 11), (9, 0, 3, 11), (0, 9, 12, 3), (0, 10, 3, 11), (9, 10, 3, 11), (0, 18, 12, 3)];
                    for (b, r) in at.iter().enumerate().filter(|(b, _)| SEG[d] >> b & 1 == 1) {
                        let _ = b;
                        bar(r.0, 14 + r.1, r.2, r.3);
                    }
                }
                for p in px.iter_mut() {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    *p = p.saturating_add((seed >> 28) as u8);
                }
                Gray { w, h, px }
            })
            .collect()
    }

    #[test]
    fn learns_a_clock_it_has_never_seen() {
        for (first, offset) in [(2347, 0), (3594, 3), (725, 4)] {
            let (r, c) = learn(&broadcast(first, offset)).expect("the clock is found");
            assert_eq!(c, first);
            for (i, t) in [(0, 5405), (2, 68), (4, 1939)] {
                assert_eq!(r.read(&broadcast(t, 0)[i]), Some(t));
            }
            let part = r.region();
            assert!(part.x >= 0 && r.within(part).unit.x > 0);
        }
        // no clock: moving pictures only
        let mut f = broadcast(100, 0);
        let still = f[0].clone();
        for g in f.iter_mut() {
            for y in 10..44 {
                g.px[y * 320 + 20..y * 320 + 130].copy_from_slice(&still.px[y * 320 + 20..y * 320 + 130]);
            }
        }
        assert!(learn(&f).is_none());
    }
}
