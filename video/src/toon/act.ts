// Shared acting and camera grammar for the cut-out puppets (moved out of the old example film so every scene uses it).
//   camAt(setups, u)   each inner list is one set-up (a cut); keys ease between each other inside a set-up
//   handheld(...)      slow drift plus decaying jolts at [time, strength] hits
//   perform(...)       a list of acting beats -> this frame's drawing (registered in `reg`) plus squash, tilt, hop
// Everything is a pure function of the time arguments: no Math.random, no Date.
import type { Cam } from "../inkbeat/core/View";
import type { V3 } from "../inkbeat/types";
import { charLive } from "./rig2d.gen";
import { hashKey } from "./Cutout";

export const cl = (x: number) => Math.max(0, Math.min(1, x));
export const ease = (x: number) => {
  const t = cl(x);
  return t * t * (3 - 2 * t);
};
export const mix = (a: number, b: number, k: number) => a + (b - a) * k;
export const mixV = (a: V3, b: V3, k: number): V3 => [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)];

// ------------------------------------------------------------------ camera
export type Key = { t: number; pos: V3; look: V3; fov: number; roll?: number };
/** a set-up is a run of keys; a new set-up is a cut. The camera eases between the keys of the set-up that is on. */
export const camAt = (setups: Key[][], u: number): Cam => {
  let s = setups[0];
  for (const x of setups) if (u >= x[0].t) s = x;
  let i = 0;
  while (i < s.length - 2 && u >= s[i + 1].t) i++;
  const a = s[i], b = s[Math.min(i + 1, s.length - 1)];
  const k = b.t > a.t ? ease((u - a.t) / (b.t - a.t)) : 0;
  return { pos: mixV(a.pos, b.pos, k), look: mixV(a.look, b.look, k), fov: mix(a.fov, b.fov, k), roll: mix(a.roll ?? 0, b.roll ?? 0, k) };
};
/** hand-held drift (slow, under 2 Hz) plus decaying impact shakes at the given times */
export const handheld = (c: Cam, t: number, amp: number, hits: [number, number][] = [], u = 0): Cam => {
  const d = Math.hypot(c.pos[0] - c.look[0], c.pos[1] - c.look[1], c.pos[2] - c.look[2]);
  const n = (a: number, b: number, p: number) => Math.sin(t * a + p) * 0.6 + Math.sin(t * b + p * 1.7) * 0.4;
  let sx = 0, sy = 0;
  for (const [at, mag] of hits) {
    const dt = u - at;
    if (dt >= 0 && dt < 0.45) {
      const e = Math.exp(-11 * dt) * mag;
      sx += e * Math.sin(dt * 62);
      sy += e * Math.cos(dt * 51);
    }
  }
  return {
    ...c,
    pos: [c.pos[0] + n(1.1, 2.3, 0) * amp * d, c.pos[1] + n(0.9, 2.7, 2) * amp * d * 0.7, c.pos[2] + n(1.3, 1.9, 4) * amp * d * 0.5],
    look: [c.look[0] + n(1.4, 2.9, 1) * amp * d * 1.4 + sx * d, c.look[1] + n(1.2, 3.1, 3) * amp * d * 1.1 + sy * d, c.look[2]],
    roll: (c.roll ?? 0) + n(0.7, 1.6, 5) * amp * 28 + sx * 40,
  };
};
// ------------------------------------------------------------------ acting
// A performance is a list of beats. Between beats the rig draws the true in-between for every frame: the arm swings
// round the shoulder, fingers re-shape, brows slide. Each move has an anticipation (a small dip the other way), a
// springy overshoot and a settle; the body squashes and stretches with it, the head drags behind, the eyes blink on
// the change of expression. On top: breathing, blinks, hand sway, shouting mouths, finger wags and hops.
export type Beat = { t: number; pose: string; expr: string; dur?: number; yaw?: number; pitch?: number; lean?: number; talk?: boolean; wag?: number; hop?: number; nod?: boolean; stomp?: number; head?: number };
export type Reg = Record<string, string>;
const ANT = 0.2; // share of a move spent on the anticipation
export const perform = (reg: Reg, who: string, spec: Record<string, unknown>, beats: Beat[], u: number, t: number, seed: number, hits: number[] = []) => {
  let i = 0;
  while (i < beats.length - 1 && u >= beats[i + 1].t) i++;
  const cur = beats[i], prev = beats[Math.max(0, i - 1)];
  const moving = i > 0;
  const tau = Math.max(0, u - cur.t);
  const x = moving ? tau / (cur.dur ?? 0.75) : 9;
  // the other arm follows a few frames behind, so the two never move as one
  const xl = moving ? Math.max(0, tau - 0.09) / (cur.dur ?? 0.75) : 9;
  const spring = (q: number) => {
    const w = Math.max(0, (q - ANT) / (1 - ANT));
    return q < ANT ? -0.07 * Math.sin((Math.PI * q) / ANT) : 1 - Math.exp(-4.2 * w) * Math.cos(5.4 * w);
  };
  // a flinch when something slams down nearby: duck, then spring back
  let flinch = 0;
  for (const h of hits) {
    const dt = u - h - seed * 0.012;
    if (dt >= 0 && dt < 0.7) flinch += Math.exp(-7 * dt) * Math.cos(15 * dt);
  }
  // stomping: two small jumps a second, landing with a squash
  const st = cur.stomp ? ease((tau - 0.5) / 0.3) * cur.stomp : 0;
  const stPh = (tau * 1.9 + seed * 0.3) % 1;
  const stUp = st * Math.max(0, Math.sin(Math.PI * Math.min(1, stPh / 0.55)));
  const stLand = st * (stPh > 0.55 ? Math.exp(-9 * (stPh - 0.55)) : 0);
  const y = Math.max(0, (x - ANT) / (1 - ANT));
  // spring: 0 -> overshoot -> 1, after a small pull the other way
  const k = spring(x);
  const ring = Math.exp(-4 * y); // how much of the move is still ringing
  const ke = cl(x / 0.5);
  const kk = ease(x / 0.8);
  // blinks: a natural one every few seconds, and one that hides the change of eyes
  const period = 2.6 + seed * 0.37, ph = (t + seed * 1.3) % period;
  const nat = ph < 0.16 ? Math.abs(ph - 0.08) / 0.08 : 1;
  const chg = moving && prev.expr !== cur.expr && x < 0.5 ? cl(Math.abs(x - 0.25) / 0.2) : 1;
  // shouting: syllables from two beating sines, so the mouth never loops evenly
  const syl = cur.talk ? Math.abs(Math.sin(tau * 9.5 + seed * 2)) * (0.55 + 0.45 * Math.sin(tau * 3.1 + seed)) : 0;
  const shout = syl > 0.3;
  const wagK = cur.wag ? ease((tau - 0.35) / 0.3) * cur.wag : 0;
  const wag = wagK * Math.sin(tau * Math.PI * 2 * 1.7);
  const up = (pose: string) => (pose === "point" || pose === "cheer" || pose === "hold" ? 1 : 0);
  const sway = [
    2.5 * Math.sin(t * 1.7 + seed) + (cur.pose === "cheer" ? -wag : 0),
    2 * Math.sin(t * 2.1 + seed * 2) + Math.abs(wag) * 0.35 * (cur.pose === "cheer" ? 1 : 0),
    2.5 * Math.sin(t * 1.5 + seed * 3) + wag * up(cur.pose),
    2 * Math.sin(t * 1.9 + seed * 4) + Math.abs(wag) * 0.35 * up(cur.pose),
  ];
  const nod = cur.nod ? Math.max(0, Math.sin((tau - 0.5) * Math.PI * 2 * 1.4)) * cl(1.9 - tau) * cl((tau - 0.5) * 4) : 0;
  const hopK = cur.hop ? cur.hop * Math.abs(Math.sin(Math.max(0, tau - 0.12) * Math.PI * 2.4)) * Math.exp(-1.1 * tau) * cl((tau - 0.12) * 20) : 0;
  const svg = charLive(spec, {
    a: { pose: prev.pose, expr: prev.expr },
    b: moving ? { pose: cur.pose, expr: cur.expr } : undefined,
    k,
    kL: spring(xl),
    ke,
    blink: Math.min(nat, chg),
    mouth: shout ? "shout" : undefined,
    mouthOpen: shout ? 0.35 + 0.65 * syl : cur.expr === "happy" ? 0.8 + 0.2 * Math.sin(tau * 9) : 1,
    yaw: mix(prev.yaw ?? 0, cur.yaw ?? 0, moving ? kk : 1) + 0.04 * Math.sin(t * 0.8 + seed),
    pitch: mix(prev.pitch ?? 0, cur.pitch ?? 0, moving ? kk : 1) + nod * 0.9 + (x < ANT ? 0.5 * Math.sin((Math.PI * x) / ANT) : 0),
    tilt: 1.6 * Math.sin(t * 0.9 + seed * 2) + mix(prev.head ?? 0, cur.head ?? 0, moving ? kk : 1) + (moving ? -5 * ring * Math.sin(6 * y) : 0) + wag * 0.12 + syl * 2 * Math.sin(tau * 5) + flinch * 4,
    dy: (x < ANT ? 9 * Math.sin((Math.PI * x) / ANT) : moving ? -7 * ring * Math.sin(6 * y) : 0) + nod * 10 - syl * 3 + flinch * 12 + stLand * 60,
    sway,
  });
  const key = hashKey(who, svg);
  reg[key] = svg;
  return {
    sprite: key,
    squash: 1 + 0.012 * Math.sin(t * 2.2 + seed) + (x < ANT ? -0.07 * Math.sin((Math.PI * x) / ANT) : moving ? 0.07 * ring * Math.sin(7 * y) : 0) + syl * 0.012 - flinch * 0.09 - stLand * 0.9,
    tilt: mix(prev.lean ?? 0, cur.lean ?? 0, moving ? cl(k) : 1) + (moving ? 0.03 * ring * Math.sin(6 * y) : 0),
    hop: hopK + stUp,
  };
};

