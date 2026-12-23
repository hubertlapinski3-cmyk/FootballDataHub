//! The 3D stage of a goal replay: a floodlit pitch with goals, nets and cartoon players, drawn with OpenGL into
//! its own multisampled buffer and laid over the egui card.
//!
//! Everything round (limbs, heads, the ball, posts, the ball's trail) is one tapered capsule drawn many times:
//! the CPU poses the players each frame, the GPU gets one small list of capsules. When the graphics driver
//! refuses any of it, `Stage::error` says why and the hub shows the replay from above instead.

use crate::replay::{Actor, BALL_R, Play};
use crate::style;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::Color32;
use std::sync::{Arc, Mutex};

pub type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-6))
}
fn mix3(a: V3, b: V3, k: f32) -> V3 {
    add(a, mul(sub(b, a), k))
}

// ---------------------------------------------------------------- camera

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    /// from the stand, following the ball
    Broadcast,
    /// from behind the goal the shot goes to
    Goal,
    /// low, behind the ball
    Chase,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: V3,
    pub target: V3,
    pub fov: f32,
}

impl Camera {
    /// The camera of a view at `t`, turned by the drag (`yaw`, `pitch`) and brought closer by `zoom`.
    pub fn of(p: &Play, t: f32, view: View, yaw: f32, pitch: f32, zoom: f32) -> Camera {
        // follow the ball softly: the average of the next and the last half second
        let mut b = [0.0; 3];
        for k in 0..12 {
            b = add(b, mul(p.ball_at((t + (k as f32 - 5.0) * 0.09).clamp(0.0, p.hit_t + 0.2)), 1.0 / 12.0));
        }
        let s = if p.side == 0 { 1.0 } else { -1.0 };
        let goal = [if p.side == 0 { 105.0 } else { 0.0 }, 34.0, 1.0];
        // 0 at the start of the move, 1 when the shot is on
        let near = ((t - (p.shot_t - 2.2)) / 2.2).clamp(0.0, 1.0);
        let near = near * near * (3.0 - 2.0 * near);
        let (eye, target, fov) = match view {
            View::Broadcast => {
                // a shot from far out: the shooter stays in the picture, and the camera a little further off
                let far = ((goal[0] - b[0]).hypot(goal[1] - b[1]) - 16.0).max(0.0);
                let look = mix3(b, mix3(b, goal, 0.46 * 16.0 / (16.0 + far * 1.3)), near);
                let look = [look[0], look[1] * 0.8 + 34.0 * 0.2, 0.9];
                let back = 34.0 - (12.0 - (far * 1.2).min(17.0)) * near;
                // always from the same stand, so the attack never changes direction on the way
                ([look[0] - s * 7.0 * (1.0 - near) - s * 9.0 * near, look[1] - back, 15.0 - 7.5 * near], look, 0.62)
            }
            View::Goal => {
                let look = mix3([b[0], b[1], 1.0], goal, 0.15);
                ([goal[0] + s * 9.5, 34.0 + (b[1] - 34.0) * -0.12, 6.2], look, 0.72)
            }
            View::Chase => {
                let dir = norm(sub(goal, [b[0], b[1], 1.0]));
                let look = add([b[0], b[1], 1.2], mul(dir, 6.0));
                (add([b[0], b[1], 4.2], mul(dir, -11.0)), look, 0.85)
            }
        };
        // orbit around the target
        let d = mul(sub(eye, target), zoom);
        let (r, az, el) = (dot(d, d).sqrt(), d[1].atan2(d[0]) + yaw, (d[2] / dot(d, d).sqrt().max(1e-3)).asin() + pitch);
        let el = el.clamp(0.05, 1.45);
        let mut eye = add(target, [r * el.cos() * az.cos(), r * el.cos() * az.sin(), r * el.sin()]);
        eye[2] = eye[2].max(0.5);
        Camera { eye, target, fov }
    }

    /// Column-major view-projection.
    pub fn matrix(&self, aspect: f32) -> [f32; 16] {
        let f = norm(sub(self.target, self.eye));
        let r = norm(cross(f, [0.0, 0.0, 1.0]));
        let u = cross(r, f);
        let (n, far) = (0.3, 400.0);
        let e = 1.0 / (self.fov / 2.0).tan();
        let (a, b) = ((far + n) / (n - far), 2.0 * far * n / (n - far));
        let (tx, ty, tz) = (-dot(r, self.eye), -dot(u, self.eye), dot(f, self.eye));
        let (sx, sy) = (e / aspect, e);
        // projection * view, written out
        [
            sx * r[0], sy * u[0], -a * f[0], f[0], //
            sx * r[1], sy * u[1], -a * f[1], f[1], //
            sx * r[2], sy * u[2], -a * f[2], f[2], //
            sx * tx, sy * ty, a * tz + b, -tz,
        ]
    }

    /// A point of the pitch on the card, when it is in front of the camera.
    pub fn project(&self, rect: egui::Rect, p: V3) -> Option<egui::Pos2> {
        let m = self.matrix(rect.width() / rect.height());
        let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        if w < 0.5 {
            return None;
        }
        let x = (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / w;
        let y = (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / w;
        Some(egui::pos2(rect.center().x + x * rect.width() / 2.0, rect.center().y - y * rect.height() / 2.0))
    }
}

// ---------------------------------------------------------------- the capsules of a frame

/// A tapered capsule from `a` to `b`. `side` widens it across one direction (a chest is wider than deep).
/// `mode`: 1 lit, 2 the ball, below 1 a glow with that opacity.
#[repr(C)]
#[derive(Clone, Copy)]
struct Cap {
    a: V3,
    ra: f32,
    b: V3,
    rb: f32,
    col: V3,
    mode: f32,
    side: V3,
    wide: f32,
}

fn rgb(c: Color32) -> V3 {
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]
}

/// What a side wears.
#[derive(Clone, Copy)]
pub struct Kit {
    pub shirt: Color32,
    pub shorts: Color32,
    pub keeper: Color32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cut {
    Bald,
    Short,
    Full,
}

/// A figure's head: a cartoon in the colours of the player, never their photograph.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Head {
    pub skin: Color32,
    pub hair: Color32,
    pub cut: Cut,
    /// 0 clean-shaven to 1 full beard
    pub beard: f32,
    /// hair down beside the neck
    pub long: bool,
    /// height of the hair over the forehead, in faces
    pub volume: f32,
    /// against a player of 1.82 m
    pub tall: f32,
}

impl Default for Head {
    fn default() -> Self {
        Head { skin: style::STAGE_SKIN, hair: style::STAGE_HAIR, cut: Cut::Short, beard: 0.0, long: false, volume: 0.3, tall: 1.0 }
    }
}

impl Head {
    pub fn of(p: &matchhub::portraits::Portrait) -> Head {
        let d = Head { tall: p.height_cm.map_or(1.0, |h| h as f32 / 182.0), ..Head::default() };
        let Some(l) = p.look.as_ref().filter(|_| p.status == matchhub::portraits::Status::Ok) else { return d };
        let col = |s: &str, or| Color32::from_hex(s).unwrap_or(or);
        let cut = match l.cut.as_str() {
            "bald" => Cut::Bald,
            "full" => Cut::Full,
            _ => Cut::Short,
        };
        Head { skin: col(&l.skin, d.skin), hair: col(&l.hair, d.hair), cut, beard: l.beard, long: l.long, volume: l.volume.clamp(0.1, 0.7), ..d }
    }
}

/// Players are drawn a little larger than life so they read from the stand.
const SCALE: f32 = 1.22;

struct Rig<'a> {
    out: &'a mut Vec<Cap>,
    at: V3,
    f: V3,
    l: V3,
    /// the body's own up: tilts in a dive
    up: V3,
    /// how much larger than life
    k: f32,
}

impl Rig<'_> {
    fn p(&self, x: f32, y: f32, z: f32) -> V3 {
        add(self.at, mul(add(add(mul(self.f, x), mul(self.l, y)), mul(self.up, z)), self.k))
    }
    fn cap(&mut self, a: V3, ra: f32, b: V3, rb: f32, col: V3) {
        self.wide(a, ra, b, rb, col, 1.0);
    }
    fn wide(&mut self, a: V3, ra: f32, b: V3, rb: f32, col: V3, wide: f32) {
        self.out.push(Cap { a, ra: ra * self.k, b, rb: rb * self.k, col, mode: 1.0, side: self.l, wide });
    }
}

/// Poses one player at `t` and adds their capsules.
fn player(out: &mut Vec<Cap>, a: &Actor, play: &Play, t: f32, kit: &Kit, face: &Head) {
    let p = a.at(t);
    let (q0, q1) = (a.at((t - 0.12).max(0.0)), a.at((t + 0.12).min(play.dur)));
    let v = [(q1[0] - q0[0]) / 0.24, (q1[1] - q0[1]) / 0.24];
    let speed = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let ball = play.ball_at(t);
    let to_ball = norm([ball[0] - p[0], ball[1] - p[1], 0.0]);
    // a runner looks where they run, somebody standing looks at the ball
    let run = ((speed - 0.8) / 2.2).clamp(0.0, 1.0);
    let f = norm(add(mul(norm([v[0], v[1], 1e-4]), run), mul(to_ball, 1.05 - run)));
    let f = norm([f[0], f[1], 0.0]);
    let l = [-f[1], f[0], 0.0];
    // the distance covered so far drives the stride, so the feet never slide
    let phase = a.shirt as f32 * 1.7 + stride(a, t) * 2.35;
    let amp = (speed / 6.5).clamp(0.0, 1.0);
    let joy = play.goal && a.side == play.side && t > play.hit_t + 0.45 && !a.keeper;
    let jump = if joy { ((t * 6.0 + a.shirt as f32).sin()).max(0.0) * 0.32 } else { 0.0 };
    let bob = (phase * 2.0).sin().abs() * 0.05 * amp;
    let mut rig = Rig { at: [p[0], p[1], jump + bob], f, l, up: [0.0, 0.0, 1.0], k: SCALE * face.tall, out };
    let mut dive = 0.0;
    if let Some((t0, y, z)) = a.dive {
        // the keeper goes down sideways towards the ball, facing the shot
        let k = ((t - t0) / 0.42).clamp(0.0, 1.0);
        let down = ((t - t0 - 0.55) / 0.5).clamp(0.0, 1.0);
        let reach = (y.abs() / 2.2).clamp(0.0, 1.0);
        dive = k * k * (3.0 - 2.0 * k) * reach;
        let dir = [0.0, y.signum(), 0.0];
        rig.f = [if play.side == 0 { -1.0 } else { 1.0 }, 0.0, 0.0];
        rig.up = norm(add(mul([0.0, 0.0, 1.0], 1.0 - dive * 0.86), mul(dir, dive)));
        rig.l = cross(rig.up, rig.f);
        rig.at[2] = (z * 0.55).min(1.1) * dive * (1.0 - down * down) + 0.22 * dive;
    }
    // a strike: the kicking leg swings back and through
    let kick = a.kicks.iter().map(|k| t - k).find(|d| (-0.22..0.3).contains(d)).map(|d| if d < 0.0 { -1.3 * (1.0 + d / 0.22).min(1.0) } else { 1.5 * (1.0 - d / 0.3) });

    let shirt = rgb(if a.keeper { kit.keeper } else { kit.shirt });
    let shorts = rgb(if a.keeper { style::STAGE_KEEPER_SHORTS } else { kit.shorts });
    let skin = rgb(face.skin);
    let hair = rgb(face.hair);
    let boot = rgb(style::STAGE_BOOT);
    let lean = 0.16 * amp;
    for (s, side) in [(1.0f32, 0.0f32), (-1.0, std::f32::consts::PI)] {
        let swing = (phase + side).sin();
        let mut th = swing * 0.85 * amp + dive * 0.25 * s;
        let mut knee = ((phase + side).cos().max(0.0) * 1.35 * amp) + 0.06 + dive * 0.5 * (s + 1.0) * 0.5;
        if let (Some(k), true) = (kick, s < 0.0) {
            th = k * 0.75;
            knee = if k < 0.0 { 1.2 } else { 0.1 };
        }
        let hip = (0.0, 0.11 * s, 0.86);
        let kn = (hip.0 + 0.42 * th.sin(), 0.12 * s, hip.2 - 0.42 * th.cos());
        let sh = th - knee;
        let an = (kn.0 + 0.4 * sh.sin(), 0.12 * s, kn.2 - 0.4 * sh.cos());
        let (h, k, n) = (rig.p(hip.0, hip.1, hip.2), rig.p(kn.0, kn.1, kn.2), rig.p(an.0, an.1, an.2));
        rig.cap(mix3(h, k, 0.4), 0.092, k, 0.062, skin);
        // shorts hang a little wide at the hem
        rig.cap(h, 0.118, mix3(h, k, 0.6), 0.122, shorts);
        // the sock follows the calf: fullest a third of the way down, narrow at the ankle
        let calf = add(mix3(k, n, 0.34), mul(rig.f, -0.02 * rig.k));
        rig.cap(mix3(k, n, 0.1), 0.06, calf, 0.073, shirt);
        rig.cap(calf, 0.073, n, 0.045, shirt);
        rig.cap(mix3(k, n, 0.1), 0.064, mix3(k, n, 0.16), 0.066, shorts);
        let toe = rig.p(an.0 + 0.17 * sh.cos().max(0.3), an.1, an.2 - 0.03 + 0.17 * sh.sin());
        let heel = rig.p(an.0 - 0.03, an.1, an.2 - 0.02);
        rig.cap(heel, 0.056, toe, 0.046, boot);
        // arms swing against the legs; up in the air after a goal, stretched out in a dive
        let shoulder = (lean * 0.9, 0.235 * s, 1.36);
        let up = if joy { 1.0 } else { dive };
        let sw = -swing * 0.8 * amp;
        let el = (shoulder.0 + 0.27 * sw.sin() * (1.0 - up), shoulder.1 + s * (0.09 + 0.06 * up), shoulder.2 - 0.26 * (1.0 - up) + 0.25 * up);
        let ha = (el.0 + (0.1 + 0.2 * sw.sin().max(0.0) + 0.05 * amp) * (1.0 - up), el.1 + s * 0.03, el.2 - 0.2 * (1.0 - up) + 0.25 * up);
        let (a0, a1, a2) = (rig.p(shoulder.0, shoulder.1, shoulder.2), rig.p(el.0, el.1, el.2), rig.p(ha.0, ha.1, ha.2));
        rig.cap(a0, 0.078, mix3(a0, a1, 0.8), 0.08, shirt);
        rig.cap(mix3(a0, a1, 0.7), 0.05, a1, 0.046, if a.keeper { shirt } else { skin });
        rig.cap(a1, 0.047, a2, 0.034, if a.keeper { shirt } else { skin });
        let glove = if a.keeper { (rgb(style::STAGE_LINE), 0.1) } else { (skin, 0.043) };
        // the hand goes on in the line of the forearm
        let tip = add(a2, mul(sub(a2, a1), if a.keeper { 0.3 } else { 0.38 }));
        rig.cap(a2, glove.1 * 0.85, tip, glove.1, glove.0);
    }
    let (pelvis, chest) = (rig.p(0.0, 0.0, 0.92), rig.p(lean, 0.0, 1.3));
    rig.wide(pelvis, 0.135, rig.p(0.0, 0.0, 0.95), 0.14, shorts, 1.35);
    rig.wide(rig.p(0.005, 0.0, 1.0), 0.128, chest, 0.155, shirt, 1.38);
    // the shoulders run across under the neck, so the shirt does not end in a dome
    let (sl, sr) = (rig.p(lean, 0.17, 1.375), rig.p(lean, -0.17, 1.375));
    rig.cap(sl, 0.088, sr, 0.088, shirt);
    // the head: a skull that narrows to the chin, everything on it in the skull's own measure
    const R: f32 = 0.148;
    let q = R / 0.17;
    let hx = lean * 1.5 + 0.02;
    let on = |rig: &Rig, x: f32, y: f32, z: f32| rig.p(hx + x * q, y * q, 1.715 + z * q);
    let head = on(&rig, 0.0, 0.0, 0.0);
    rig.cap(rig.p(lean * 0.95, 0.0, 1.4), 0.075, on(&rig, -0.02, 0.0, -0.04), 0.062, skin);
    rig.cap(rig.p(lean, 0.0, 1.45), 0.078, rig.p(lean, 0.0, 1.455), 0.076, shorts);
    rig.wide(head, R, head, R, skin, 0.94);
    let chin = on(&rig, 0.05, 0.0, -0.125);
    rig.cap(on(&rig, 0.01, 0.0, -0.03), R * 0.9, chin, 0.079, skin);
    match face.cut {
        Cut::Bald => {}
        Cut::Short | Cut::Full => {
            // cropped hair hugs the skull, a lot of it stands off
            let up = face.volume - 0.3;
            let r = (0.168 + 0.09 * up) * q;
            let crown = on(&rig, -0.05, 0.0, 0.052 + 0.1 * up);
            let nape = on(&rig, -0.088, 0.0, if face.cut == Cut::Full { -0.04 } else { 0.01 });
            rig.cap(crown, r, nape, r.min(0.16 * q), hair);
        }
    }
    if face.long && face.cut != Cut::Bald {
        for s in [1.0, -1.0] {
            rig.cap(on(&rig, -0.08, 0.12 * s, 0.02), 0.078, rig.p(lean * 1.4 - 0.08, 0.125 * s, 1.5), 0.06, hair);
        }
        rig.cap(on(&rig, -0.13, 0.0, 0.0), 0.094, rig.p(lean * 1.4 - 0.12, 0.0, 1.48), 0.07, hair);
    } else {
        for s in [1.0, -1.0] {
            rig.cap(on(&rig, -0.005, 0.163 * s, 0.0), 0.026, on(&rig, -0.012, 0.165 * s, -0.035), 0.019, skin);
        }
    }
    rig.cap(on(&rig, 0.155, 0.0, 0.0), 0.014, on(&rig, 0.182, 0.0, -0.045), 0.021, skin);
    let mark = if style::luminance(if a.keeper { kit.keeper } else { kit.shirt }) > 0.4 { style::STAGE_BOOT } else { style::STAGE_LINE };
    number(&mut rig, a.shirt, lean, rgb(mark));
    if face.beard > 0.4 {
        // stubble is halfway between skin and hair; it runs along the jaw from ear to ear and round the chin
        let col = mix3(skin, hair, 0.35 + 0.6 * face.beard.min(1.0));
        let low = on(&rig, 0.062, 0.0, -0.137);
        for s in [1.0, -1.0] {
            rig.cap(on(&rig, 0.005, 0.105 * s, -0.075), 0.05, low, 0.078, col);
        }
    }
    // the mouth, brows and eyes
    let lip = mix3(skin, [0.35, 0.08, 0.07], 0.55);
    rig.cap(on(&rig, 0.142, 0.026, -0.098), 0.0085, on(&rig, 0.142, -0.026, -0.098), 0.0085, lip);
    for s in [1.0, -1.0] {
        let e = on(&rig, 0.14, 0.062 * s, 0.018);
        rig.cap(e, 0.0175, e, 0.0175, mix3(rgb(style::STAGE_LINE), skin, 0.25));
        let e = on(&rig, 0.15, 0.061 * s, 0.018);
        rig.cap(e, 0.0135, e, 0.0135, rgb(style::STAGE_HAIR));
        rig.cap(on(&rig, 0.155, 0.035 * s, 0.055), 0.0085, on(&rig, 0.14, 0.09 * s, 0.058), 0.007, mix3(hair, rgb(style::STAGE_HAIR), 0.4));
    }
}

/// The shirt number on the back, in strokes that follow the round of it.
fn number(rig: &mut Rig, n: u32, lean: f32, col: V3) {
    // which of the seven strokes a digit has: top, right upper, right lower, bottom, left lower, left upper, middle
    const DIGITS: [u8; 10] = [0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111, 0b1111111, 0b1101111];
    if n == 0 || n > 99 {
        return;
    }
    let digits: Vec<usize> = if n > 9 { vec![n as usize / 10, n as usize % 10] } else { vec![n as usize] };
    let (w, h) = (0.085, 0.105);
    for (i, d) in digits.iter().enumerate() {
        // seen from behind the first digit is on the player's left
        let mid = if digits.len() == 2 { 0.072 - 0.144 * i as f32 } else { 0.0 };
        let at = |right: f32, z: f32| {
            let y = mid - right * w / 2.0;
            let z = 1.2 + z * h;
            let k = (z - 1.02) / 0.28;
            let r = 0.13 + 0.025 * k;
            let round = (1.0 - (y / (r * 1.38)).powi(2)).max(0.0).sqrt();
            (0.01 + (lean - 0.01) * k - r * round - 0.004, y, z)
        };
        let ends = [((-1.0, 1.0), (1.0, 1.0)), ((1.0, 1.0), (1.0, 0.0)), ((1.0, 0.0), (1.0, -1.0)), ((-1.0, -1.0), (1.0, -1.0)), ((-1.0, 0.0), (-1.0, -1.0)), ((-1.0, 1.0), (-1.0, 0.0)), ((-1.0, 0.0), (1.0, 0.0))];
        for (s, (a, b)) in ends.into_iter().enumerate() {
            if DIGITS[*d] >> s & 1 == 1 {
                let (a, b) = (at(a.0, a.1), at(b.0, b.1));
                let (a, b) = (rig.p(a.0, a.1, a.2), rig.p(b.0, b.1, b.2));
                rig.cap(a, 0.019, b, 0.019, col);
            }
        }
    }
}

/// Metres an actor has run by `t`.
fn stride(a: &Actor, t: f32) -> f32 {
    let n = ((t * crate::replay::FPS) as usize).min(a.pos.len() - 1);
    let mut s = 0.0;
    // every third sample is plenty for a stride and keeps this cheap
    let mut last = a.pos[0];
    let mut i = 3;
    while i <= n {
        let p = a.pos[i];
        s += ((p[0] - last[0]).powi(2) + (p[1] - last[1]).powi(2)).sqrt();
        last = p;
        i += 3;
    }
    let p = a.at(t);
    s + ((p[0] - last[0]).powi(2) + (p[1] - last[1]).powi(2)).sqrt()
}

fn goal_frames(out: &mut Vec<Cap>) {
    let c = rgb(style::STAGE_LINE);
    let net = mul(c, 0.55);
    for (x, s) in [(0.0f32, -1.0f32), (105.0, 1.0)] {
        let r = 0.075;
        let (l, h) = (34.0 + 3.66 + r, 2.44 + r);
        let rr = 34.0 - 3.66 - r;
        let mut post = |a: V3, b: V3, r: f32, col: V3| out.push(Cap { a, ra: r, b, rb: r, col, mode: 1.0, side: [0.0; 3], wide: 1.0 });
        post([x, l, 0.0], [x, l, h], r, c);
        post([x, rr, 0.0], [x, rr, h], r, c);
        post([x, l, h], [x, rr, h], r, c);
        for y in [l, rr] {
            post([x, y, h], [x + s * 0.9, y, h], 0.03, net);
            post([x + s * 0.9, y, h], [x + s * 2.1, y, 0.0], 0.03, net);
            post([x, y, 0.03], [x + s * 2.1, y, 0.03], 0.03, net);
        }
        post([x + s * 2.1, l, 0.03], [x + s * 2.1, rr, 0.03], 0.03, net);
        post([x + s * 0.9, l, h], [x + s * 0.9, rr, h], 0.03, net);
    }
}

/// The solid capsules and the glowing ones of a frame.
fn frame_caps(play: &Play, t: f32, kits: &[Kit; 2], heads: &[Head]) -> (Vec<Cap>, Vec<Cap>) {
    let mut solid = Vec::with_capacity(1100);
    goal_frames(&mut solid);
    for (i, a) in play.actors.iter().enumerate() {
        player(&mut solid, a, play, t, &kits[a.side], heads.get(i).unwrap_or(&Head::default()));
    }
    let b = play.ball_at(t);
    solid.push(Cap { a: b, ra: BALL_R, b, rb: BALL_R, col: rgb(style::STAGE_BALL), mode: 2.0, side: [0.0; 3], wide: 1.0 });
    // the way the ball came: lime, fading over the last two and a half seconds
    let mut glow = vec![];
    let lime = rgb(style::ACCENT);
    let steps = 56;
    let mut last = b;
    for i in 1..=steps {
        let back = i as f32 / steps as f32;
        let at = t - back * 2.5;
        if at < 0.0 {
            break;
        }
        let p = play.ball_at(at);
        let d = sub(p, last);
        if dot(d, d) > 0.0004 {
            let r = 0.085 * (1.0 - back * 0.7);
            glow.push(Cap { a: last, ra: r, b: p, rb: r, col: lime, mode: 0.75 * (1.0 - back), side: [0.0; 3], wide: 1.0 });
            last = p;
        }
    }
    (solid, glow)
}

// ---------------------------------------------------------------- shaders

const CAP_VS: &str = r#"
layout(location=0) in vec4 v;      // direction on the unit sphere, end (0 or 1)
layout(location=1) in vec4 ia;
layout(location=2) in vec4 ib;
layout(location=3) in vec4 ic;
layout(location=4) in vec4 is;
uniform mat4 u_vp; uniform vec3 u_shadow; uniform float u_flat;
out vec3 n; out vec3 w; out vec4 c;
void main(){
  vec3 ax = ib.xyz - ia.xyz; float len = length(ax);
  ax = len > 1e-4 ? ax/len : vec3(0.,0.,1.);
  vec3 t = normalize(abs(ax.z) < .9 ? cross(ax, vec3(0.,0.,1.)) : cross(ax, vec3(1.,0.,0.)));
  vec3 b = cross(ax, t);
  n = t*v.x + b*v.y + ax*v.z;
  float r = mix(ia.w, ib.w, v.w);
  vec3 off = n*r;
  off += is.xyz * dot(off, is.xyz) * (is.w - 1.);
  w = mix(ia.xyz, ib.xyz, v.w) + off;
  c = ic;
  if (u_flat > .5) { w -= u_shadow * (w.z / u_shadow.z); w.z = .015; }
  gl_Position = u_vp * vec4(w, 1.);
}"#;

const CAP_FS: &str = r#"
in vec3 n; in vec3 w; in vec4 c; out vec4 o;
uniform vec3 u_sun; uniform vec3 u_eye; uniform float u_flat; uniform float u_spin; uniform vec3 u_rim;
void main(){
  if (u_flat > .5) { o = vec4(0.,0.,0.,.42); return; }
  if (c.a < .99) { o = vec4(c.rgb * c.a, c.a); return; }
  vec3 N = normalize(n), V = normalize(u_eye - w);
  vec3 col = c.rgb;
  if (c.a > 1.5) {
    float s = sin(u_spin), k = cos(u_spin);
    vec3 q = vec3(k*N.x + s*N.z, N.y, -s*N.x + k*N.z);
    vec3 a = abs(q); float g = 1.618034;
    float m = max(max(dot(a, normalize(vec3(0.,1.,g))), dot(a, normalize(vec3(1.,g,0.)))), dot(a, normalize(vec3(g,0.,1.))));
    col = mix(col, vec3(.06), smoothstep(.925, .95, m));
  }
  float d = dot(N, u_sun);
  float lit = .42 + .50*smoothstep(-.35, .75, d) + .16*smoothstep(.25, .32, d);
  float sky = .5 + .5*N.z;
  float spec = pow(max(dot(N, normalize(u_sun + V)), 0.), 38.) * .22;
  float rim = pow(clamp(1. - dot(N, V), 0., 1.), 3.) * (.25 + .5*sky);
  col = col * lit * mix(vec3(.80,.90,.84), vec3(1.04), sky) + spec + u_rim * rim;
  o = vec4(col, 1.);
}"#;

const GROUND_VS: &str = r#"
layout(location=0) in vec2 v; uniform mat4 u_vp; out vec2 p;
void main(){ p = v; gl_Position = u_vp * vec4(v, 0., 1.); }"#;

const GROUND_FS: &str = r#"
in vec2 p; out vec4 o;
uniform vec3 u_grass; uniform vec3 u_grass2; uniform vec3 u_line; uniform vec3 u_far; uniform vec3 u_eye;
float bx(vec2 q, vec2 c, vec2 h){ vec2 d = abs(q-c)-h; return abs(max(d.x,d.y)); }
float hash(vec2 q){ return fract(sin(dot(q, vec2(127.1,311.7)))*43758.5453); }
float noise(vec2 q){ vec2 i=floor(q), f=fract(q); f=f*f*(3.-2.*f);
  return mix(mix(hash(i),hash(i+vec2(1.,0.)),f.x), mix(hash(i+vec2(0.,1.)),hash(i+vec2(1.,1.)),f.x), f.y); }
void main(){
  vec2 px = fwidth(p); float aa = max(max(px.x, px.y), .004);
  float s = sin(p.x * 3.14159265 / 5.25);
  float sw = fwidth(s) + .02;
  vec3 g = mix(u_grass, u_grass2, smoothstep(-sw, sw, s));
  g *= .93 + .14*noise(p*.55) ;
  g *= mix(1., .90 + .2*noise(p*vec2(9.,9.)), clamp(1. - aa*6., 0., 1.));
  vec2 q = vec2(abs(p.x-52.5), p.y);
  bool on = p.x > -.06 && p.x < 105.06 && p.y > -.06 && p.y < 68.06;
  float d = bx(p, vec2(52.5,34.), vec2(52.5,34.));
  if (on) {
    d = min(d, abs(p.x-52.5));
    float rc = length(p-vec2(52.5,34.)); d = min(d, abs(rc-9.15)); d = min(d, max(rc-.16, 0.));
    d = min(d, bx(q, vec2(44.25,34.), vec2(8.25,20.16)));
    d = min(d, bx(q, vec2(49.75,34.), vec2(2.75,9.16)));
    float rs = length(q-vec2(41.5,34.)); d = min(d, max(rs-.13, 0.));
    if (q.x < 36.) d = min(d, abs(rs-9.15));
    vec2 k = vec2(52.5-q.x, min(p.y, 68.-p.y)); d = min(d, abs(length(k)-1.));
  }
  float line = 1. - smoothstep(.06, .06 + aa*1.3, d);
  line *= clamp(.12/aa, .35, 1.);
  vec3 col = mix(g, u_line, line*.86);
  vec2 e = (p - vec2(52.5,34.)) / vec2(74., 54.);
  float pool = 1.10 - .42*dot(e,e);
  vec2 od = max(max(-p, p - vec2(105.,68.)), 0.);
  float out_ = length(od);
  col *= max(pool, 0.);
  col = mix(col, u_far, smoothstep(3., 13., out_));
  col = mix(col, u_far, smoothstep(70., 170., distance(vec3(p,0.), u_eye))*.8);
  o = vec4(col, 1.);
}"#;

/// Nets, advertising boards and stands: flat panels with a pattern.
const PANEL_VS: &str = r#"
layout(location=0) in vec3 v; layout(location=1) in vec3 uvk;
uniform mat4 u_vp; uniform vec4 u_hit; out vec3 q; out vec3 w;
void main(){
  vec3 p = v;
  if (uvk.z < .5) { float d = distance(p, u_hit.xyz); p.x += u_hit.w * exp(-d*d*.9); }
  q = uvk; w = p; gl_Position = u_vp * vec4(p, 1.);
}"#;

const PANEL_FS: &str = r#"
in vec3 q; in vec3 w; out vec4 o; uniform vec3 u_line; uniform vec3 u_lime; uniform vec3 u_far; uniform vec3 u_board; uniform float u_t; uniform vec3 u_home; uniform vec3 u_away; uniform float u_mid; uniform vec3 u_eye;
float hash(vec2 p){ return fract(sin(dot(p, vec2(41.3,289.1)))*45758.5453); }
void main(){
  if (q.z < .5) {
    vec2 g = q.xy * 8.; vec2 a = fwidth(g); vec2 d = abs(fract(g-.5)-.5);
    vec2 l = 1. - smoothstep(vec2(.05), vec2(.05)+a*1.2, d);
    float k = max(l.x, l.y) * clamp(.30/max(a.x,a.y), .28, 1.);
    o = vec4(u_line*k*.62, k*.62);
  } else if (q.z < 1.5) {
    float s = smoothstep(.0,.02,abs(q.y-.12)-.05);
    vec3 c = mix(u_lime*.95, u_board, s);
    float b = step(.72, fract(q.x/9.)) * step(.34,q.y) * step(q.y,.78);
    c = mix(c, u_lime*.55, b);
    o = vec4(c, 1.);
  } else {
    // people in rows: shoulders and a head each, many in the colours of the two sides, jumping after a goal. They stand
    // upright on their step: the line of sight is met with the upright plane of the row, and of the two before it, so
    // a stand seen from the side holds people and not streaks. Steps are 2 m deep and 0.91 m high.
    bool side = max(-11. - w.y, w.y - 79.) > max(-12. - w.x, w.x - 117.);
    vec2 nn = side ? vec2(0., w.y < 34. ? -1. : 1.) : vec2(w.x < 52. ? -1. : 1., 0.);
    float foot = side ? (w.y < 34. ? 11. : 79.) : (w.x < 52. ? 12. : 117.);
    vec2 tt = vec2(-nn.y, nn.x);
    float de = dot(u_eye.xy, nn), dw = dot(w.xy, nn);
    float a = fwidth(q.y*17.)*1.3, own = floor(q.y*17.);
    vec3 step_ = mix(vec3(.035,.042,.038), vec3(.075,.085,.078), smoothstep(.0,.12,fract(q.y*17.)));
    vec3 col = step_, coat = vec3(.2);
    for (int i = 0; i < 3; i++) {
      float row = own - float(i);
      if (row < 0.) break;
      vec3 hit = mix(u_eye, w, (foot + 2.*row - de)/(dw - de));
      float along = q.x + dot(hit.xy - w.xy, tt);
      float gx = along*1.25 + .5*mod(row, 2.);
      float who = hash(vec2(floor(gx), row));
      float hop = u_t > 0. ? abs(sin(u_t*7. + who*6.28)) * .22 * exp(-u_t*.35) : .03*sin(u_t*1.5 + who*30.);
      vec2 f = vec2(fract(gx)-.5, (hit.z - 1.5 - .9118*row)/1.25 - hop);
      float head = 1. - smoothstep(.13, .15 + a, length((f-vec2(0.,.66))*vec2(1.,1.3)));
      float body = (1. - smoothstep(.30, .33 + a, abs(f.x) + .22*max(f.y-.25, 0.))) * (1. - smoothstep(.46, .50 + a, f.y)) * smoothstep(-.02, .02 + a, f.y);
      vec3 c = mix(vec3(.13,.15,.14), vec3(.42,.44,.42), hash(vec2(who, 3.)));
      if (who > .45) c = (along < u_mid ? u_home : u_away) * (.55 + .35*hash(vec2(who, 9.)));
      if (i == 0) coat = c;
      float here = step(.10, hash(vec2(row, floor(gx))+5.)) * smoothstep(.55, .6, abs(mod(along, 22.) - 11.));
      col = mix(col, c, body*here); col = mix(col, vec3(.52,.42,.34), head*here);
    }
    float aisle = 1. - smoothstep(.55, .6, abs(mod(q.x, 22.) - 11.));
    step_ = mix(step_, vec3(.10,.11,.10), aisle);
    float far_ = clamp(1. - a*1.1, 0., 1.);
    col = mix(mix(step_, coat, .42), col, far_);
    o = vec4(mix(u_far, col, .80 - .62*q.y), 1.);
  }
}"#;

const BLIT_VS: &str = r#"
layout(location=0) in vec2 v; out vec2 u; void main(){ u = v*.5+.5; gl_Position = vec4(v, 0., 1.); }"#;
const BLIT_FS: &str = r#"
in vec2 u; out vec4 o; uniform sampler2D u_tex; uniform vec2 u_size; uniform float u_radius; uniform float u_alpha;
void main(){
  vec2 d = abs(u-.5)*u_size - (u_size*.5 - u_radius);
  float r = length(max(d,0.)) - u_radius;
  float a = (1. - smoothstep(-1., .3, r)) * u_alpha;
  vec3 c = texture(u_tex, u).rgb;
  vec2 v = u-.5; c *= 1. - .55*dot(v,v);
  o = vec4(c*a, a);
}"#;

// ---------------------------------------------------------------- GPU side

struct Gpu {
    cap: glow::Program,
    ground: glow::Program,
    panel: glow::Program,
    cap_vao: glow::VertexArray,
    cap_inst: glow::Buffer,
    cap_n: i32,
    ground_vao: glow::VertexArray,
    panel_vao: glow::VertexArray,
    /// solid panels first, then the nets
    panel_n: [i32; 2],
    canvas: Canvas,
}

/// A multisampled buffer of our own and the way it gets onto a card with round corners.
pub(crate) struct Canvas {
    blit: glow::Program,
    quad_vao: glow::VertexArray,
    target: Option<Target>,
}

pub(crate) struct Target {
    pub size: [i32; 2],
    pub ms: glow::Framebuffer,
    ms_bufs: [glow::Renderbuffer; 2],
    fbo: glow::Framebuffer,
    tex: glow::Texture,
}

pub(crate) fn f32s(v: &[f32]) -> &[u8] {
    // SAFETY: f32 has no padding and any byte pattern is a valid u8
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}
fn caps(v: &[Cap]) -> &[u8] {
    // SAFETY: Cap is repr(C) and made of f32 only, so it has no padding
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

/// The unit capsule: two half spheres, each vertex a direction and the end it belongs to.
fn capsule_mesh() -> (Vec<f32>, Vec<u8>) {
    let (seg, rings) = (18usize, 6usize);
    let mut v = vec![];
    let mut idx: Vec<u16> = vec![];
    // rings from the bottom pole to the top pole; the equator is there twice, once for each end
    let mut lat: Vec<(f32, f32)> = (0..=rings).map(|i| (-90.0 + 90.0 * i as f32 / rings as f32, 0.0)).collect();
    lat.extend((0..=rings).map(|i| (90.0 * i as f32 / rings as f32, 1.0)));
    for (deg, end) in &lat {
        let (s, c) = deg.to_radians().sin_cos();
        for j in 0..=seg {
            let (y, x) = (j as f32 / seg as f32 * std::f32::consts::TAU).sin_cos();
            v.extend([x * c, y * c, s, *end]);
        }
    }
    let w = seg as u16 + 1;
    for i in 0..lat.len() as u16 - 1 {
        for j in 0..seg as u16 {
            let a = i * w + j;
            idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    (v, idx.iter().flat_map(|i| i.to_ne_bytes()).collect())
}

fn panels() -> (Vec<f32>, [i32; 2]) {
    let mut v: Vec<f32> = vec![];
    let quad = |v: &mut Vec<f32>, p: [V3; 4], uv: [[f32; 2]; 4], kind: f32| {
        for i in [0, 1, 2, 0, 2, 3] {
            v.extend(p[i]);
            v.extend(uv[i]);
            v.push(kind);
        }
    };
    // advertising boards, one metre high, five metres off the pitch
    let (x0, x1, y0, y1) = (-6.0, 111.0, -5.0, 73.0);
    for (a, b) in [([x0, y0], [x1, y0]), ([x1, y0], [x1, y1]), ([x1, y1], [x0, y1]), ([x0, y1], [x0, y0])] {
        let len = ((b[0] - a[0] as f32).powi(2) + (b[1] - a[1] as f32).powi(2)).sqrt();
        quad(&mut v, [[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], 1.0], [a[0], a[1], 1.0]], [[0.0, 0.0], [len, 0.0], [len, 1.0], [0.0, 1.0]], 1.0);
    }
    // stands: a slope on every side, mitred where two meet
    let (o, d, h) = (6.0, 34.0, 17.0);
    let (sx0, sx1, sy0, sy1) = (x0 - o, x1 + o, y0 - o, y1 + o);
    for (a, b, n) in [([sx0, sy0], [sx1, sy0], [0.0, -1.0]), ([sx1, sy0], [sx1, sy1], [1.0, 0.0]), ([sx1, sy1], [sx0, sy1], [0.0, 1.0]), ([sx0, sy1], [sx0, sy0], [-1.0, 0.0])] {
        let len = ((b[0] - a[0] as f32).powi(2) + (b[1] - a[1] as f32).powi(2)).sqrt();
        quad(
            &mut v,
            [[a[0], a[1], 1.5], [b[0], b[1], 1.5], [b[0] + (n[0] - n[1]) * d, b[1] + (n[1] + n[0]) * d, h], [a[0] + (n[0] + n[1]) * d, a[1] + (n[1] - n[0]) * d, h]],
            [[0.0, 0.0], [len, 0.0], [len + d, 1.0], [-d, 1.0]],
            2.0,
        );
    }
    let solid = (v.len() / 6) as i32;
    // nets as fine grids, so the back can bulge where the ball lands
    let mut sheet = |p: [V3; 4], w: f32, h: f32, nx: usize, ny: usize| {
        let at = |u: f32, t: f32| mix3(mix3(p[0], p[1], u), mix3(p[3], p[2], u), t);
        for i in 0..nx {
            for j in 0..ny {
                let (u0, u1) = (i as f32 / nx as f32, (i + 1) as f32 / nx as f32);
                let (t0, t1) = (j as f32 / ny as f32, (j + 1) as f32 / ny as f32);
                quad(&mut v, [at(u0, t0), at(u1, t0), at(u1, t1), at(u0, t1)], [[u0 * w, t0 * h], [u1 * w, t0 * h], [u1 * w, t1 * h], [u0 * w, t1 * h]], 0.0);
            }
        }
    };
    for (x, s) in [(0.0f32, -1.0f32), (105.0, 1.0)] {
        let (l, r, h) = (37.7, 30.3, 2.47);
        let (m, b) = (x + s * 0.9, x + s * 2.1);
        sheet([[b, r, 0.0], [b, l, 0.0], [m, l, h], [m, r, h]], 7.4, 2.7, 30, 12);
        sheet([[m, r, h], [m, l, h], [x, l, h], [x, r, h]], 7.4, 0.9, 12, 3);
        for y in [l, r] {
            sheet([[x, y, 0.0], [b, y, 0.0], [m, y, h], [x, y, h]], 1.6, 2.5, 4, 6);
        }
    }
    let n = (v.len() / 6) as i32 - solid;
    (v, [solid, n])
}

pub(crate) unsafe fn program(gl: &glow::Context, head: &str, vs: &str, fs: &str) -> Result<glow::Program, String> {
    unsafe {
        let p = gl.create_program()?;
        let mut parts = vec![];
        for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, &format!("{head}{src}"));
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(format!("shader: {}", gl.get_shader_info_log(s)));
            }
            gl.attach_shader(p, s);
            parts.push(s);
        }
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            return Err(format!("link: {}", gl.get_program_info_log(p)));
        }
        for s in parts {
            gl.detach_shader(p, s);
            gl.delete_shader(s);
        }
        Ok(p)
    }
}

pub(crate) unsafe fn buffer(gl: &glow::Context, kind: u32, data: &[u8]) -> Result<glow::Buffer, String> {
    unsafe {
        let b = gl.create_buffer()?;
        gl.bind_buffer(kind, Some(b));
        gl.buffer_data_u8_slice(kind, data, glow::STATIC_DRAW);
        Ok(b)
    }
}

/// The first lines of every shader for this driver.
pub(crate) fn version_head(gl: &glow::Context) -> Result<&'static str, String> {
    let ver = gl.version();
    Ok(if ver.is_embedded {
        if ver.major < 3 {
            return Err("needs OpenGL ES 3".into());
        }
        "#version 300 es\nprecision highp float;\n"
    } else {
        if (ver.major, ver.minor) < (3, 3) {
            return Err(format!("needs OpenGL 3.3, this driver has {}.{}", ver.major, ver.minor));
        }
        "#version 330\n"
    })
}

impl Canvas {
    pub unsafe fn new(gl: &glow::Context) -> Result<Canvas, String> {
        unsafe {
            let blit = program(gl, version_head(gl)?, BLIT_VS, BLIT_FS)?;
            let quad_vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(quad_vao));
            buffer(gl, glow::ARRAY_BUFFER, f32s(&[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]))?;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Canvas { blit, quad_vao, target: None })
        }
    }

    pub fn target(&self) -> Result<&Target, String> {
        self.target.as_ref().ok_or_else(|| "no drawing buffer".into())
    }

    /// The finished drawing leaves the multisampled buffer.
    pub unsafe fn resolve(&self, gl: &glow::Context) -> Result<(), String> {
        let tg = self.target()?;
        let [w, h] = tg.size;
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(tg.ms));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(tg.fbo));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
        }
        Ok(())
    }

    unsafe fn drop_target(&mut self, gl: &glow::Context) {
        if let Some(t) = self.target.take() {
            unsafe {
                gl.delete_framebuffer(t.ms);
                gl.delete_framebuffer(t.fbo);
                gl.delete_texture(t.tex);
                for b in t.ms_bufs {
                    gl.delete_renderbuffer(b);
                }
            }
        }
    }

    pub unsafe fn resize(&mut self, gl: &glow::Context, w: i32, h: i32) -> Result<(), String> {
        if self.target.as_ref().is_some_and(|t| t.size == [w, h]) {
            return Ok(());
        }
        unsafe {
            self.drop_target(gl);
            let samples = gl.get_parameter_i32(glow::MAX_SAMPLES).clamp(0, 4);
            let ms = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(ms));
            let (color, depth) = (gl.create_renderbuffer()?, gl.create_renderbuffer()?);
            for (buf, fmt, at) in [(color, glow::RGBA8, glow::COLOR_ATTACHMENT0), (depth, glow::DEPTH24_STENCIL8, glow::DEPTH_STENCIL_ATTACHMENT)] {
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(buf));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, fmt, w, h);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, at, glow::RENDERBUFFER, Some(buf));
            }
            let ok1 = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            let tex = gl.create_texture()?;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            let ok2 = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            self.target = Some(Target { size: [w, h], ms, ms_bufs: [color, depth], fbo, tex });
            if ok1 && ok2 { Ok(()) } else { Err("the driver refused the drawing buffer".into()) }
        }
    }

    /// Lays the finished picture over the card, with its round corners.
    pub unsafe fn show(&self, gl: &glow::Context, info: &egui::PaintCallbackInfo, radius: f32, alpha: f32) {
        let Some(tg) = &self.target else { return };
        let (vp, clip) = (info.viewport_in_pixels(), info.clip_rect_in_pixels());
        unsafe {
            gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px.max(0), clip.height_px.max(0));
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.blit));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tg.tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.blit, "u_tex").as_ref(), 0);
            gl.uniform_2_f32(gl.get_uniform_location(self.blit, "u_size").as_ref(), vp.width_px as f32, vp.height_px as f32);
            gl.uniform_1_f32(gl.get_uniform_location(self.blit, "u_radius").as_ref(), radius);
            gl.uniform_1_f32(gl.get_uniform_location(self.blit, "u_alpha").as_ref(), alpha);
            gl.bind_vertex_array(Some(self.quad_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }}

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Result<Gpu, String> {
        unsafe {
            let head = version_head(gl)?;
            let cap = program(gl, head, CAP_VS, CAP_FS)?;
            let ground = program(gl, head, GROUND_VS, GROUND_FS)?;
            let panel = program(gl, head, PANEL_VS, PANEL_FS)?;

            let (verts, idx) = capsule_mesh();
            let cap_vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(cap_vao));
            buffer(gl, glow::ARRAY_BUFFER, f32s(&verts))?;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, 16, 0);
            buffer(gl, glow::ELEMENT_ARRAY_BUFFER, &idx)?;
            let cap_inst = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(cap_inst));
            for i in 0..4u32 {
                gl.enable_vertex_attrib_array(1 + i);
                gl.vertex_attrib_pointer_f32(1 + i, 4, glow::FLOAT, false, 64, 16 * i as i32);
                gl.vertex_attrib_divisor(1 + i, 1);
            }

            let flat = |data: &[f32], stride: i32, sizes: &[i32]| -> Result<glow::VertexArray, String> {
                let vao = gl.create_vertex_array()?;
                gl.bind_vertex_array(Some(vao));
                buffer(gl, glow::ARRAY_BUFFER, f32s(data))?;
                let mut off = 0;
                for (i, n) in sizes.iter().enumerate() {
                    gl.enable_vertex_attrib_array(i as u32);
                    gl.vertex_attrib_pointer_f32(i as u32, *n, glow::FLOAT, false, stride, off);
                    off += n * 4;
                }
                Ok(vao)
            };
            let (a, b, c, d) = (-120.0, 225.0, -110.0, 180.0);
            let ground_vao = flat(&[a, c, b, c, a, d, b, d], 8, &[2])?;
            let (pv, panel_n) = panels();
            let panel_vao = flat(&pv, 24, &[3, 3])?;
            let canvas = Canvas::new(gl)?;
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Gpu { cap, ground, panel, cap_vao, cap_inst, cap_n: (idx.len() / 2) as i32, ground_vao, panel_vao, panel_n, canvas })
        }
    }

    unsafe fn draw(&mut self, gl: &glow::Context, s: &Shot, w: i32, h: i32) -> Result<(), String> {
        unsafe {
            self.canvas.resize(gl, w, h)?;
            let tg = self.canvas.target()?;
            let far = rgb(style::STAGE_FAR);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(tg.ms));
            gl.disable(glow::SCISSOR_TEST);
            gl.viewport(0, 0, w, h);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            gl.stencil_mask(0xff);
            gl.clear_color(far[0], far[1], far[2], 1.0);
            gl.clear_depth_f32(1.0);
            gl.clear_stencil(0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT | glow::STENCIL_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
            let vp = s.cam.matrix(s.aspect);
            let u3 = |p: glow::Program, n: &str, v: V3| gl.uniform_3_f32(gl.get_uniform_location(p, n).as_ref(), v[0], v[1], v[2]);
            let u1 = |p: glow::Program, n: &str, v: f32| gl.uniform_1_f32(gl.get_uniform_location(p, n).as_ref(), v);
            let um = |p: glow::Program| gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(p, "u_vp").as_ref(), false, &vp);
            let sun = norm([-0.45, -0.55, 0.95]);

            gl.use_program(Some(self.ground));
            um(self.ground);
            u3(self.ground, "u_grass", rgb(style::STAGE_GRASS));
            u3(self.ground, "u_grass2", rgb(style::STAGE_GRASS_2));
            u3(self.ground, "u_line", rgb(style::STAGE_LINE));
            u3(self.ground, "u_far", far);
            u3(self.ground, "u_eye", s.cam.eye);
            gl.bind_vertex_array(Some(self.ground_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

            gl.use_program(Some(self.panel));
            um(self.panel);
            u3(self.panel, "u_line", rgb(style::STAGE_LINE));
            u3(self.panel, "u_lime", rgb(style::ACCENT));
            u3(self.panel, "u_far", far);
            u3(self.panel, "u_board", rgb(style::BG_CONTROL));
            u3(self.panel, "u_home", rgb(s.kits[0].shirt));
            u3(self.panel, "u_away", rgb(s.kits[1].shirt));
            u1(self.panel, "u_mid", 58.5);
            u3(self.panel, "u_eye", s.cam.eye);
            u1(self.panel, "u_t", if s.play.goal { s.t - s.play.hit_t } else { -s.t });
            gl.uniform_4_f32(gl.get_uniform_location(self.panel, "u_hit").as_ref(), s.net[0], s.net[1], s.net[2], s.net[3]);
            gl.bind_vertex_array(Some(self.panel_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, self.panel_n[0]);

            // capsules: first their shadows on the grass (once per pixel, by stencil), then themselves
            let (solid, glow_caps) = frame_caps(&s.play, s.t, &s.kits, &s.heads);
            gl.use_program(Some(self.cap));
            um(self.cap);
            u3(self.cap, "u_sun", sun);
            u3(self.cap, "u_shadow", sun);
            u3(self.cap, "u_eye", s.cam.eye);
            u3(self.cap, "u_rim", rgb(style::STAGE_RIM));
            u1(self.cap, "u_spin", s.t * 9.0);
            gl.bind_vertex_array(Some(self.cap_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.cap_inst));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, caps(&solid), glow::STREAM_DRAW);
            let draw = |n: usize| gl.draw_elements_instanced(glow::TRIANGLES, self.cap_n, glow::UNSIGNED_SHORT, 0, n as i32);
            u1(self.cap, "u_flat", 1.0);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.enable(glow::STENCIL_TEST);
            gl.stencil_func(glow::EQUAL, 0, 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::INCR);
            gl.depth_mask(false);
            draw(solid.len());
            gl.disable(glow::STENCIL_TEST);
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            u1(self.cap, "u_flat", 0.0);
            draw(solid.len());

            // what shines through: the nets, then the ball's trail
            gl.enable(glow::BLEND);
            gl.depth_mask(false);
            gl.use_program(Some(self.panel));
            gl.bind_vertex_array(Some(self.panel_vao));
            gl.draw_arrays(glow::TRIANGLES, self.panel_n[0], self.panel_n[1]);
            if !glow_caps.is_empty() {
                gl.use_program(Some(self.cap));
                gl.bind_vertex_array(Some(self.cap_vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.cap_inst));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, caps(&glow_caps), glow::STREAM_DRAW);
                // each pixel once: overlapping pieces of the trail would show as beads
                gl.clear(glow::STENCIL_BUFFER_BIT);
                gl.enable(glow::STENCIL_TEST);
                draw(glow_caps.len());
                gl.disable(glow::STENCIL_TEST);
            }
            gl.depth_mask(true);
            gl.disable(glow::DEPTH_TEST);

            self.canvas.resolve(gl)?;
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(())
        }
    }
}

/// One picture of a replay.
#[derive(Clone)]
pub struct Shot {
    pub play: Arc<Play>,
    pub t: f32,
    pub cam: Camera,
    pub kits: [Kit; 2],
    /// width over height of the card
    pub aspect: f32,
    /// aligned with the players of the play
    pub heads: Vec<Head>,
    /// where the ball pushes the net out, and how far
    pub net: [f32; 4],
}

impl Shot {
    pub fn new(play: &Arc<Play>, t: f32, cam: Camera, kits: [Kit; 2], heads: Vec<Head>) -> Shot {
        let out = if play.side == 0 { 1.0 } else { -1.0 };
        let since = t - play.hit_t - 0.05;
        // the net springs out and swings back
        let push = if play.goal && since > 0.0 { 0.75 * (-since * 2.4).exp() * (since * 9.0).cos().abs().max(0.25) } else { 0.0 };
        Shot { play: play.clone(), t, cam, kits, heads, aspect: 16.0 / 9.0, net: [play.hit[0] + out * 1.6, play.hit[1], play.hit[2], out * push] }
    }
}

/// The 3D stage; lives as long as the app and builds its GPU side on first use.
#[derive(Clone, Default)]
pub struct Stage {
    gpu: Arc<Mutex<Option<Gpu>>>,
    error: Arc<Mutex<Option<String>>>,
    tries: Arc<Mutex<u32>>,
}

impl Stage {
    /// Forget what went wrong and try again with the next picture.
    pub fn retry(&self) {
        *self.error.lock().unwrap() = None;
        *self.tries.lock().unwrap() = 0;
    }

    /// Why this computer cannot draw the stage, once it has been tried.
    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }

    /// The paint command for `rect`; the picture is made when egui paints.
    pub fn paint(&self, rect: egui::Rect, mut shot: Shot, radius: f32, opacity: f32) -> egui::Shape {
        shot.aspect = rect.width() / rect.height().max(1.0);
        let me = self.clone();
        let cb = egui_glow::CallbackFn::new(move |info, painter| {
            if me.error.lock().unwrap().is_some() {
                return;
            }
            let gl = painter.gl();
            let px = info.viewport_in_pixels();
            // a very large card is drawn at a slightly lower resolution: smooth motion matters more
            let k = (2048.0 / px.width_px.max(1) as f32).min(1.0);
            // in steps of 64 pixels, so dragging the window edge does not ask for new buffers all the time
            let step = |v: i32| (((v as f32 * k) as i32).max(2) + 63) / 64 * 64;
            let (w, h) = (step(px.width_px), step(px.height_px));
            let mut g = me.gpu.lock().unwrap();
            // SAFETY: egui calls this with its GL context current; egui sets its own state again afterwards
            let r = unsafe {
                (|| {
                    if g.is_none() {
                        *g = Some(Gpu::new(gl)?);
                    }
                    let gpu = g.as_mut().ok_or("no GPU")?;
                    let r = gpu.draw(gl, &shot, w, h);
                    gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
                    r?;
                    gpu.canvas.show(gl, &info, radius * info.pixels_per_point, opacity);
                    Ok::<(), String>(())
                })()
            };
            if let Err(e) = r {
                // SAFETY: as above; leave egui's own buffer bound whatever went wrong
                unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo()) };
                // a lost buffer (sleep, a driver restart) may come back: start afresh a few times before giving up
                *g = None;
                let mut n = me.tries.lock().unwrap();
                *n += 1;
                log::warn!("3D stage, try {n}: {e}");
                if *n >= 4 || e.starts_with("needs") {
                    *me.error.lock().unwrap() = Some(e);
                }
            }
        });
        egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_in_the_middle_of_the_view_lands_in_the_middle_of_the_card() {
        let c = Camera { eye: [52.0, -30.0, 15.0], target: [52.0, 34.0, 0.0], fov: 0.7 };
        let r = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 450.0));
        let p = c.project(r, c.target).unwrap();
        assert!((p - r.center()).length() < 0.01, "{p:?}");
        // the camera stands south of the pitch looking north: larger x is to the right, higher up is up
        assert!(c.project(r, [60.0, 34.0, 0.0]).unwrap().x > p.x);
        assert!(c.project(r, [52.0, 34.0, 5.0]).unwrap().y < p.y);
        assert!(c.project(r, [52.0, -60.0, 15.0]).is_none(), "behind the camera");
    }
}
