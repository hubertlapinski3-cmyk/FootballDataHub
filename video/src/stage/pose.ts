// Poses and the clips made of them. A pose is a flat list of numbers so two poses mix with one loop. Lengths are metres
// in the body frame (z forward, x to the player's left), angles radians, hands in arm lengths from the shoulder
// (x outward, y up, z forward). Everything is a pure function of time.
import { clamp, lerp, smooth } from "./sdf";

const NAMES = [
  "dx", "dy", "dz", "tiltX", "tiltZ", // whole body: shift, lift, tilt about the ground point
  "px", "py", "pz", "pX", "pY", "pZ", // pelvis
  "cX", "cY", "cZ", "hX", "hY", "hZ", // chest, head
  "lfx", "lfy", "lfz", "lft", "rfx", "rfy", "rfz", "rft", // feet: place and toe pitch (+ = toes down)
  "lhx", "lhy", "lhz", "rhx", "rhy", "rhz", // hands
  "knee", "toeOut", "elbowUp", "ankleFree",
  "stL", "stR", // cartoon stretch: how much longer the arm gets at full reach
] as const;
type Name = (typeof NAMES)[number];
export type Pose = number[];
export const I = Object.fromEntries(NAMES.map((n, i) => [n, i])) as Record<Name, number>;
const BASE: Partial<Record<Name, number>> = { py: 0.745, lfx: 0.13, rfx: -0.13, lhx: 0.32, lhy: -0.86, lhz: 0.12, rhx: 0.32, rhy: -0.86, rhz: 0.12, knee: 0.12, toeOut: 0.3 };
type P = Partial<Record<Name, number>>;
export const pose = (p: P, from: P = BASE): Pose => NAMES.map((n) => p[n] ?? from[n] ?? 0);
export const mixPose = (a: Pose, b: Pose, k: number): Pose => (k <= 0 ? a : k >= 1 ? b : a.map((v, i) => lerp(v, b[i], k)));
export const meanPose = (ps: Pose[], w: number[]): Pose => {
  const out: Pose = new Array(ps[0].length).fill(0);
  let n = 0;
  ps.forEach((p, j) => {
    if (!w[j]) return;
    n += w[j];
    for (let i = 0; i < out.length; i++) out[i] += p[i] * w[j];
  });
  return out.map((v) => v / n);
};
/** a clip without its corners: the mean of the hundredths of a second around now */
export const soft = (f: (t: number) => Pose, t: number, r = 0.035): Pose => meanPose([-2, -1, 0, 1, 2].map((k) => f(t + k * r)), [1, 3, 4, 3, 1]);
/** the same pose with left and right swapped */
export const mirror = (p: Pose): Pose => {
  const q = p.slice();
  for (const n of ["dx", "tiltZ", "px", "pY", "pZ", "cY", "cZ", "hY", "hZ"] as Name[]) q[I[n]] = -p[I[n]];
  const sw = (a: Name, b: Name, s: number) => {
    q[I[a]] = s * p[I[b]];
    q[I[b]] = s * p[I[a]];
  };
  sw("lfx", "rfx", -1);
  sw("lfy", "rfy", 1);
  sw("lfz", "rfz", 1);
  sw("lft", "rft", 1);
  sw("lhx", "rhx", 1);
  sw("lhy", "rhy", 1);
  sw("lhz", "rhz", 1);
  sw("stL", "stR", 1);
  return q;
};
type Keyed = Array<[number, Pose, ("in" | "out" | "io" | "lin")?]>;
/** sample keyed poses: each key names how the move INTO it eases */
export const keys = (k: Keyed, t: number): Pose => {
  if (t <= k[0][0]) return k[0][1];
  for (let i = 1; i < k.length; i++)
    if (t <= k[i][0]) {
      const x = clamp((t - k[i - 1][0]) / (k[i][0] - k[i - 1][0] || 1e-6));
      const e = k[i][2] ?? "io";
      return mixPose(k[i - 1][1], k[i][1], e === "in" ? x * x : e === "out" ? 1 - (1 - x) * (1 - x) : e === "lin" ? x : x * x * (3 - 2 * x));
    }
  return k[k.length - 1][1];
};

// ------------------------------------------------------------------ getting about
export const strideLen = (v: number) => lerp(0.75, 1.95, clamp((v - 0.6) / 6));
/** stand, walk, jog, sprint; `dir` is the way the feet travel against the way the body faces (0 = forward) */
export const move = (v: number, ph: number, t: number, dir = 0, seed = 0, ready = 0): Pose => {
  const br = Math.sin(t * 2.1 + seed);
  const stand = pose({ py: 0.742 - ready * 0.07 + br * 0.004, pX: ready * 0.18, cX: 0.04 + ready * 0.18 + br * 0.012, hX: -0.05 - ready * 0.25, lfx: 0.13 + ready * 0.08, rfx: -0.13 - ready * 0.08, lhx: 0.34 + ready * 0.2, rhx: 0.34 + ready * 0.2, lhy: -0.84 + ready * 0.35, rhy: -0.84 + ready * 0.35, lhz: 0.14 + ready * 0.35, rhz: 0.14 + ready * 0.35, cZ: Math.sin(t * 0.9 + seed) * 0.02, knee: 0.12 + ready * 0.3 });
  const w = smooth(0.15, 1.1, v);
  if (w <= 0) return stand;
  const run = clamp((v - 1.5) / 4.5);
  const duty = lerp(0.6, 0.36, run), S = strideLen(v), reach = (S * duty) / 2;
  const foot = (q: number) => {
    const f = ((q % 1) + 1) % 1;
    if (f < duty) {
      const k = f / duty;
      return [0, reach * (1 - 2 * k), smooth(0.7, 1, k) * 0.35 - smooth(0.25, 0, k) * 0.25];
    }
    const k = (f - duty) / (1 - duty);
    const lift = Math.sin(Math.PI * Math.pow(k, 0.8)) * lerp(0.09, 0.36, run);
    const e = k * k * (3 - 2 * k);
    return [lift, lerp(-reach, reach, e) - Math.sin(Math.PI * k) * 0.1 * run, lerp(0.75, -0.3, smooth(0.1, 0.9, k)) * lerp(0.6, 1, run)];
  };
  const l = foot(ph), r = foot(ph + 0.5);
  const a = ph * Math.PI * 2;
  const sw = Math.cos(a), bob = Math.cos(a * 2 + 0.9);
  const c = Math.cos(dir), s = Math.sin(dir);
  const arm = lerp(0.3, 0.72, run);
  const go = pose({
    py: lerp(0.735, 0.725, run) + bob * lerp(0.012, 0.04, run),
    pX: lerp(0.03, 0.16, run) * c, pY: -sw * 0.18 * lerp(0.6, 1.3, run), pZ: Math.sin(a) * 0.05,
    cX: lerp(0.04, 0.16, run) * c, cY: sw * 0.42 * lerp(0.6, 1.2, run), cZ: -Math.sin(a) * 0.06, hY: -sw * 0.2, hX: -lerp(0.03, 0.2, run),
    lfx: 0.1 + l[1] * s, lfy: l[0], lfz: l[1] * c, lft: l[2], rfx: -0.1 + r[1] * s, rfy: r[0], rfz: r[1] * c, rft: r[2],
    lhx: lerp(0.28, 0.2, run), lhy: lerp(-0.8, -0.45, run) + Math.abs(sw) * 0.12, lhz: lerp(0.12, 0.28, run) - sw * arm,
    rhx: lerp(0.28, 0.2, run), rhy: lerp(-0.8, -0.45, run) + Math.abs(sw) * 0.12, rhz: lerp(0.12, 0.28, run) + sw * arm,
    knee: 0.08, toeOut: 0.1,
  });
  return mixPose(stand, go, w);
};

// ------------------------------------------------------------------ on the ball (right foot; mirror for the left). t = 0 is contact
/** `slip`: metres the body has travelled since contact, so the standing foot stays planted */
export const kick = (t: number, power: number, slip: number): Pose => {
  const pl = clamp(0.1 - slip, -0.42, 0.4);
  const wind = pose({ py: 0.7, pX: 0.05, pY: -0.6 * power, pZ: 0.08, tiltX: -0.1 * power, tiltZ: -0.16 * power, cX: 0.05, cY: 0.75 * power, hX: 0.22, hY: -0.1, lfx: 0.09, lfz: pl, rfx: -0.2, rfy: 0.22 + 0.26 * power, rfz: -0.28 - 0.26 * power, rft: 0.9, lhx: 0.75, lhy: 0.1, lhz: 0.45, rhx: 0.6, rhy: -0.3, rhz: -0.6, toeOut: 0.1 });
  const hit = pose({ py: 0.69, pX: -0.1, pY: 0.12, pZ: 0.1, tiltX: -0.08 * power, tiltZ: -0.2 * power, cX: 0.24, cY: -0.1, hX: 0.3, lfx: 0.09, lfz: pl, rfx: -0.11, rfy: 0.03, rfz: 0.34, rft: 0.75, lhx: 0.85, lhy: 0.0, lhz: 0.0, rhx: 0.7, rhy: -0.25, rhz: -0.35, toeOut: 0.1 });
  const thru = pose({ py: 0.76, pX: -0.35 * power, pY: 0.55 * power, pZ: 0.06, tiltX: 0.02, tiltZ: -0.08, cX: 0.42, cY: -0.65 * power, hX: 0.05, lfx: 0.08, lfy: 0.05 * power, lfz: pl, lft: 0.4, rfx: 0.05, rfy: 0.35 + 0.38 * power, rfz: 0.56, rft: 0.35, lhx: 0.7, lhy: -0.1, lhz: -0.55, rhx: 0.35, rhy: 0.05, rhz: 0.75, toeOut: 0.1 });
  const land = pose({ py: 0.7, pX: 0.05, cX: 0.2, cY: -0.15, hX: -0.2, lfx: 0.1, lfz: -0.25, lft: 0.4, rfx: -0.1, rfz: 0.28, lhx: 0.5, lhy: -0.4, lhz: -0.1, rhx: 0.5, rhy: -0.4, rhz: 0.3 });
  return keys([[-0.24, wind, "io"], [-0.09, wind], [0, hit, "in"], [0.13, thru, "out"], [0.22, thru], [0.42, land]], t);
};
export const header = (t: number): Pose => {
  const crouch = pose({ py: 0.56, pX: 0.35, cX: 0.3, hX: -0.5, lhx: 0.4, lhy: -0.5, lhz: -0.6, rhx: 0.4, rhy: -0.5, rhz: -0.6, knee: 0.25 });
  const cock = pose({ dy: 0.34, py: 0.78, pX: -0.25, cX: -0.35, hX: -0.35, lfy: 0.08, lfz: -0.25, lft: 0.8, rfy: 0.12, rfz: -0.3, rft: 0.8, lhx: 0.8, lhy: 0.1, lhz: 0.3, rhx: 0.8, rhy: 0.1, rhz: 0.3 });
  const snap = pose({ dy: 0.36, py: 0.76, pX: 0.25, cX: 0.45, hX: 0.3, lfy: 0.08, lfz: 0.1, lft: 0.6, rfy: 0.06, rfz: 0.05, rft: 0.6, lhx: 0.7, lhy: -0.2, lhz: -0.6, rhx: 0.7, rhy: -0.2, rhz: -0.6 });
  const land = pose({ py: 0.6, pX: 0.2, cX: 0.25, hX: -0.35, lfz: 0.1, rfz: -0.1, lhx: 0.7, lhy: -0.3, rhx: 0.7, rhy: -0.3 });
  return keys([[-0.42, crouch], [-0.32, crouch], [-0.1, cock, "out"], [0, snap, "in"], [0.1, snap], [0.32, land, "in"], [0.6, pose({}), "io"]], t);
};

// ------------------------------------------------------------------ the goalkeeper
export const set = (t: number): Pose => pose({ py: 0.6 + Math.sin(t * 9) * 0.012, pX: 0.28, cX: 0.3, hX: -0.5, lfx: 0.24, rfx: -0.24, lhx: 0.62, lhy: -0.28, lhz: 0.55, rhx: 0.62, rhy: -0.28, rhz: 0.55, knee: 0.5, toeOut: 0.5 });
/** a full-stretch dive to the player's left (+x); mirror for the right. `angle` is how far the body tips (1.5 = flat),
 * `jump` how high the feet leave the ground, `out` how far the feet travel. t = 0 is the push-off, 0.36 full stretch */
export const REACH = 1.86;
export const dive = (t: number, angle: number, jump: number, out: number, stay = 0): Pose => {
  const load = pose({ py: 0.5, px: 0.06, pX: 0.3, pZ: -0.2, cX: 0.3, hX: -0.4, lfx: 0.32, rfx: -0.18, lhx: 0.7, lhy: -0.3, lhz: 0.5, rhx: 0.5, rhy: -0.4, rhz: 0.6, knee: 0.5, toeOut: 0.6 });
  const flat = (o: P) => pose({ tiltZ: -angle, py: 0.8, cX: -0.12, hX: -0.15, hZ: 0.35, lfx: 0.06, lfz: 0.05, lfy: 0.06, lft: 0.9, rfx: -0.1, rfy: 0.22, rfz: -0.28, rft: 0.9, lhx: 0.12, lhy: 1.0, lhz: 0.12, rhx: -0.18, rhy: 0.98, rhz: 0.2, ankleFree: 1, elbowUp: 0.9, dx: out, stL: 0.38, stR: 0.36, ...o });
  const fly = flat({ dy: jump });
  const land = pose({}, undefined) && flat({ tiltZ: -1.5, dy: 0.2, lhy: 0.8, lhz: 0.5, rhy: 0.7, rhz: 0.5, rfy: 0.3, rfz: 0.15, lfz: 0.2, lfy: 0.2 });
  const lie = flat({ tiltZ: -1.52, dy: 0.17, cX: 0.25, hX: 0.15, lhy: 0.65, lhz: 0.55, rhy: 0.45, rhz: 0.7, rfy: 0.4, rfz: 0.3, lfy: 0.3, lfz: 0.25 });
  const half = flat({ tiltZ: -angle * 0.45, dy: jump * 0.35, dx: out * 0.35, lhy: 0.7, rhy: 0.4, rfy: 0.0, rfz: -0.1, lfy: 0.02, ankleFree: 0.5 });
  void stay;
  return keys([[-0.16, set(0)], [0, load, "io"], [0.14, half, "in"], [0.36, fly, "out"], [0.44, fly], [0.72, land, "in"], [1.1, lie]], t);
};

// ------------------------------------------------------------------ defenders
export const slide = (t: number): Pose => {
  const a = pose({ py: 0.55, pX: -0.2, tiltX: -0.1, lfz: 0.3, rfz: -0.3, lhx: 0.8, lhy: 0, rhx: 0.8, rhy: 0 });
  const b = pose({ py: 0.2, pX: -0.75, pY: 0.4, cX: 0.35, hX: 0.35, lfx: 0.1, lfz: 0.72, lfy: 0.05, lft: -0.4, rfx: -0.25, rfy: 0.04, rfz: 0.05, rft: 0.9, lhx: 0.8, lhy: 0.1, lhz: 0.2, rhx: 0.5, rhy: -0.75, rhz: -0.55, knee: 0.7 });
  return keys([[-0.25, a], [0, b, "out"], [0.9, b]], t);
};
export const block = (t: number): Pose => {
  const a = pose({ py: 0.66, lhx: 0.5, rhx: 0.5 });
  const b = pose({ dy: 0.16, py: 0.74, cX: 0.1, cY: 0.5, pY: 0.3, hY: 0.7, hX: 0.15, lfx: 0.24, lfy: 0.05, rfx: -0.16, rfy: 0.28, rfz: 0.12, rft: 0.5, lhx: 0.15, lhy: -0.6, lhz: 0.35, rhx: 0.1, rhy: -0.55, rhz: 0.4 });
  return keys([[-0.3, a], [-0.05, b, "out"], [0.1, b], [0.35, a, "in"], [0.6, pose({})]], t);
};

// ------------------------------------------------------------------ feelings
export const cheerJump = (t: number, seed = 0): Pose => {
  const T = 0.62, k = (((t + seed * T) % T) + T) % T / T;
  const up = Math.max(0, Math.sin(k * Math.PI * 1.25 - 0.35));
  const dn = smooth(0.25, 0, k) + smooth(0.82, 1, k);
  return pose({ dy: up * 0.3, py: 0.735 - dn * 0.12, pX: dn * 0.15, cX: -0.08 + dn * 0.15, hX: -0.22, cZ: Math.sin(t * 5 + seed) * 0.08, lfy: up * 0.12, rfy: up * 0.16, lfz: -up * 0.18, rfz: -up * 0.1, lft: up * 0.8, rft: up * 0.8, lhx: 0.42, lhy: 0.86 + up * 0.06, lhz: 0.1, rhx: 0.42, rhy: 0.86 + up * 0.06, rhz: 0.1, elbowUp: 0.9, stL: 0.12 + up * 0.14, stR: 0.12 + up * 0.14 });
};
export const plane = (v: number, ph: number, t: number): Pose => {
  const p = move(v, ph, t);
  const b = Math.sin(t * 3.2) * 0.3;
  p[I.lhx] = p[I.rhx] = 0.97;
  p[I.lhy] = 0.12 - b * 0.4;
  p[I.rhy] = 0.12 + b * 0.4;
  p[I.lhz] = p[I.rhz] = -0.05;
  p[I.cZ] = b * 0.5;
  p[I.cY] *= 0.3;
  p[I.hX] = -0.3;
  p[I.tiltZ] = b * 0.28;
  return p;
};
/** knees down, sliding, arms out, then a roar with both fists */
export const kneeSlide = (t: number): Pose => {
  const drop = pose({ py: 0.5, pX: -0.2, cX: 0.05, hX: -0.2, lfz: -0.2, rfz: -0.35, lft: 0.8, rft: 0.8, lhx: 0.8, lhy: 0.2, rhx: 0.8, rhy: 0.2 });
  const g: P = { py: 0.405, pX: -0.3, cX: -0.2, hX: -0.12, lfx: 0.2, lfy: 0.0, lfz: -0.3, lft: 1.5, rfx: -0.2, rfy: 0.0, rfz: -0.3, rft: 1.5, knee: 0.35 };
  const w = Math.sin(t * 22) * 0.02 * smooth(1.6, 0.4, t);
  const wide = pose({ ...g, lhx: 0.93, lhy: 0.3 + w, lhz: 0.1, rhx: 0.93, rhy: 0.3 - w, rhz: 0.1, cZ: w * 2 });
  const lo = pose({ ...g, pX: 0.0, cX: 0.3, hX: 0.1, lhx: 0.25, lhy: -0.25, lhz: 0.5, rhx: 0.25, rhy: -0.25, rhz: 0.5 });
  const roar = pose({ ...g, pX: -0.36, cX: -0.34, hX: -0.3, hZ: Math.sin(t * 13) * 0.05, lhx: 0.52, lhy: 0.16 + w * 2, lhz: 0.42, rhx: 0.52, rhy: 0.16 - w * 2, rhz: 0.42, elbowUp: -0.5 });
  return keys([[-0.2, drop], [0.08, wide, "out"], [0.95, wide], [1.15, lo], [1.32, roar, "out"], [4, roar]], t);
};
/** a running leap, half turn, landing square with arms thrown down */
export const punch = (t: number): Pose => {
  const load = pose({ py: 0.54, pX: 0.3, cX: 0.25, hX: -0.35, lhx: 0.4, lhy: -0.6, lhz: -0.5, rhx: 0.4, rhy: -0.6, rhz: -0.5, knee: 0.3 });
  const up = pose({ dy: 0.55, py: 0.8, cX: -0.15, hX: -0.3, hY: 0.15, lfy: 0.1, lfz: -0.32, lft: 0.9, rfy: 0.22, rfz: 0.2, rft: 0.6, lhx: 0.4, lhy: -0.5, lhz: 0.2, rhx: 0.2, rhy: 1.0, rhz: 0.1, elbowUp: 0.7 });
  const land = pose({ py: 0.58, pX: 0.1, cX: 0.2, hX: -0.2, lfx: 0.3, rfx: -0.3, lhx: 0.7, lhy: -0.6, lhz: 0.2, rhx: 0.7, rhy: -0.6, rhz: 0.2, knee: 0.6, toeOut: 0.7 });
  const roar = pose({ py: 0.69, pX: -0.05, cX: -0.12, hX: -0.18, hZ: Math.sin(t * 12) * 0.04, lfx: 0.3, rfx: -0.3, lhx: 0.55, lhy: -0.55 + Math.sin(t * 21) * 0.02, lhz: 0.35, rhx: 0.55, rhy: -0.55 - Math.sin(t * 21) * 0.02, rhz: 0.35, knee: 0.5, toeOut: 0.7, elbowUp: 0.2 });
  return keys([[-0.2, load], [0, load], [0.26, up, "out"], [0.38, up], [0.62, land, "in"], [0.9, roar], [4, roar]], t);
};
export const headInHands = (t: number): Pose => pose({ py: 0.7 + Math.sin(t * 2) * 0.004, pX: 0.05, cX: 0.05 + 0.25 * smooth(0.6, 1.4, t), hX: -0.28 + 0.75 * smooth(0.7, 1.5, t), hY: Math.sin(t * 2.6) * 0.14, lhx: 0.02, lhy: 0.93, lhz: 0.18, rhx: 0.02, rhy: 0.93, rhz: 0.18, elbowUp: 0.75, lfx: 0.17, rfx: -0.17 });
export const slump = (t: number): Pose => pose({ py: 0.72, cX: 0.26, hX: 0.45 + Math.sin(t * 1.7) * 0.03, hY: Math.sin(t * 2.2) * 0.22, lhx: 0.55, lhy: -0.42, lhz: 0.05, rhx: 0.55, rhy: -0.42, rhz: 0.05, lfx: 0.17, rfx: -0.17, elbowUp: 0.2 });
export const clap = (t: number): Pose => {
  const o = Math.abs(Math.sin(t * 11)) * 0.22;
  return pose({ hX: -0.12, cX: 0.05, lhx: -0.34 + o, lhy: 0.05, lhz: 0.7, rhx: -0.34 + o, rhy: 0.05, rhz: 0.7, elbowUp: -0.4, py: 0.735 + Math.abs(Math.sin(t * 5.5)) * 0.01 });
};
export const fists = (t: number): Pose => {
  const k = Math.max(0, Math.sin(t * 7.5));
  return pose({ py: 0.68 - k * 0.04, pX: 0.06, cX: 0.12 + k * 0.12, hX: -0.15, hZ: Math.sin(t * 9) * 0.05, lfx: 0.24, rfx: -0.24, lhx: 0.45, lhy: -0.15 - k * 0.3, lhz: 0.5, rhx: 0.45, rhy: -0.15 - k * 0.3, rhz: 0.5, knee: 0.4, toeOut: 0.5 });
};
/** the trophy goes up in the left hand, the right fist pumps */
export const lift = (t: number): Pose => {
  const b = Math.abs(Math.sin(t * 5)), sw = Math.sin(t * 5);
  const hold = pose({ py: 0.735, cX: -0.02, hX: 0.2, hY: 0.35, lhx: 0.25, lhy: -0.2, lhz: 0.72, rhx: 0.3, rhy: -0.45, rhz: 0.45 });
  const dip = pose({ py: 0.66, pX: 0.12, cX: 0.16, hX: 0.15, hY: 0.3, lhx: 0.3, lhy: -0.5, lhz: 0.6, rhx: 0.35, rhy: -0.6, rhz: 0.3, knee: 0.3 });
  const up = pose({ dy: b * 0.16, py: 0.73 + b * 0.015, cX: -0.1, hX: -0.2, hY: 0.22, hZ: sw * 0.06, cZ: -0.1 + sw * 0.05, lhx: 0.5, lhy: 0.84, lhz: 0.18, stL: 0.35, rhx: 0.5, rhy: 0.05 + b * 0.35, rhz: 0.45, elbowUp: 0.1, lfx: 0.18, rfx: -0.18 });
  return keys([[0.3, hold], [0.5, dip], [0.78, up, "out"], [9, up]], t);
};
/** a ball struck close to the keeper: down behind it, or both hands up to it; `late` lets it through */
export const smother = (t: number, h: number, lat: number, late: boolean): Pose => {
  const y = clamp((h - 0.95) / 0.44, -1.3, 1), low = smooth(1.1, 0.4, h), k = late ? 0.35 : 0;
  const get = pose({ py: lerp(0.74, 0.36, low), px: lat * 0.6, pX: 0.35 * low, cX: 0.15 + 0.5 * low, hX: -0.15, lfx: 0.28 + lat * 0.4, rfx: -0.28 + lat * 0.4, lhx: -0.2 + lat * 0.5, lhy: lerp(y, -0.8, low) - k, lhz: 0.72, rhx: -0.2 - lat * 0.5, rhy: lerp(y, -0.8, low) - k, rhz: 0.72, knee: 0.55, toeOut: 0.6 });
  const over = pose({ py: 0.42, pX: 0.5, cX: 0.55, hX: -0.1, lfx: 0.28, rfx: -0.28, lhx: -0.1, lhy: -0.6, lhz: 0.55, rhx: -0.1, rhy: -0.6, rhz: 0.55, knee: 0.5 });
  return keys([[-0.26, set(0)], [0, get, "out"], [0.18, get], [0.6, late ? over : get]], t);
};
