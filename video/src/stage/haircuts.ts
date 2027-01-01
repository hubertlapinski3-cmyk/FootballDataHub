// The haircuts and beards added for the character designer, sculpted around the same skull as the first ones (head.ts).
// Every cut must be told from all the others by its outline alone, at the size a player has in a video: change the
// silhouette (height, width, what hangs down, what is shaved), not only the surface. The names, labels and groups the
// app shows are in styles.json; look at all of them with the `Styles` composition.
import { cone, ellipsoid, hash, lerp, smax, smin, smooth } from "./sdf";
import type { SDF, V } from "./sdf";

export type Tools = {
  skull: SDF;
  /** hair of thickness `o` above the hairline: `front` over the forehead, `nape` at the back */
  cap: (o: number, front: number, nape: number, k?: number) => SDF;
  curls: (x: number, y: number, z: number, f: number) => number;
};
export type Cut = { r: number; down?: number; fade?: number; /** where the fade starts and where only skin is left; low behind the ears when not given */ at?: [number, number]; /** cropped so close that skin shows through all over, 0 to 1 */ thin?: number; /** GLSL, 0 to 1: where skin is painted into the hair, from vP */ bare?: string; fine?: boolean; matt?: boolean; make: (t: Tools) => SDF };

const TAU = Math.PI * 2;
/** a point over the scalp: `a` turns from the front (0) to the player's left, `e` climbs to the crown, `o` metres out */
const on = (a: number, e: number, o = 0): V => [(0.285 + o) * Math.cos(e) * Math.sin(a), 0.015 + (0.295 + o) * Math.sin(e), (0.27 + o) * Math.cos(e) * Math.cos(a)];
/** many tufts joined softly; each is skipped while the point is well outside its own ball */
type Tuft = { f: SDF; c: V; r: number };
const tuft = (a: V, b: V, ra: number, rb: number): Tuft => ({ f: cone(a, b, ra, rb), c: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2], r: Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) / 2 + Math.max(ra, rb) });
/** a lock along several points, one radius for each */
const lock = (p: V[], r: number[]): Tuft[] => p.slice(1).map((q, i) => tuft(p[i], q, r[i], r[i + 1]));
const grow = (base: SDF, tufts: Tuft[], k: number): SDF => (x, y, z) => {
  let d = base(x, y, z);
  for (const t of tufts) if (Math.hypot(x - t.c[0], y - t.c[1], z - t.c[2]) - t.r < d + k) d = smin(d, t.f(x, y, z), k);
  return d;
};
const both = (f: (s: number) => Tuft[]) => [...f(1), ...f(-1)];
const block = (c: V, h: V, r: number): SDF => (x, y, z) => {
  const qx = Math.abs(x - c[0]) - h[0] + r, qy = Math.abs(y - c[1]) - h[1] + r, qz = Math.abs(z - c[2]) - h[2] + r;
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0), Math.max(qz, 0)) + Math.min(Math.max(qx, qy, qz), 0) - r;
};
/** shaved close all round, the base of every fade */
const crop = (t: Tools) => t.cap(0.015, 0.16, -0.12, 0.012);
const join = (a: SDF, b: SDF, k: number): SDF => (x, y, z) => smin(a(x, y, z), b(x, y, z), k);
/** a skin fade that shows from the front too */
const HIGH: [number, number] = [0.235, 0.12];
/** back and sides falling to `down`, open in front of the ears */
const curtain = (t: Tools, o: number, down: number, open = 0.06): SDF => (x, y, z) => smax(smax(Math.hypot(x / 1.08, z + 0.03) - 0.262 - o * 0.6, y - 0.12, 0.05), smax(down - y, z - open, 0.02), 0.03);

export const CUTS: Record<string, Cut> = {
  // ------------------------------------------------------------ short and shaved
  receding: {
    r: 0.4,
    make: ({ skull }) => (x, y, z) => {
      const m = Math.abs(x), front = 0.2 + smooth(0.035, 0.15, m) * 0.11 - smooth(0.2, 0.27, m) * 0.1;
      return smax(skull(x, y, z) - 0.028, lerp(-0.12, front, smooth(-0.1, 0.12, z)) - y, 0.014) + Math.sin(x * 52) * 0.003;
    },
  },
  skinhead: { r: 0.36, thin: 0.34, matt: true, make: (t) => t.cap(0.014, 0.17, -0.12, 0.012) },
  horseshoe: {
    r: 0.46, matt: true, fine: true,
    make: (t) => (x, y, z) => smax(smax(t.skull(x, y, z) - 0.075 + smooth(0.02, 0.17, y) * 0.03, lerp(-0.13, 0.03, smooth(-0.05, 0.1, z)) - y, 0.03), Math.max(y - 0.15, z - 0.12), 0.05) - t.curls(x, y, z, 50) * 0.012,
  },
  waves: { r: 0.4, fine: true, matt: true, thin: 0.12, make: (t) => { const c = t.cap(0.022, 0.155, -0.13, 0.01); return (x, y, z) => c(x, y, z) + Math.sin(Math.hypot(x, (y - 0.3) * 1.1, z + 0.08) * 118) * 0.0055; } },
  skinfade: { r: 0.42, fade: 0.95, at: HIGH, make: (t) => { const c = join(t.cap(0.01, 0.16, -0.12, 0.01), ellipsoid([0, 0.235, 0.005], [0.2, 0.13, 0.235]), 0.02); return (x, y, z) => c(x, y, z) + Math.sin(z * 44 + x * 12) * 0.003; } },
  razor: {
    r: 0.4,
    // two zigzag lines shaved from the temples to behind the ears
    bare: "smoothstep(0.1, 0.12, abs(vP.x)) * (1.0 - smoothstep(0.013, 0.017, min(abs(vP.y - 0.255 + abs(fract(vP.z * 5.0) - 0.5) * 0.09), abs(vP.y - 0.185 + abs(fract(vP.z * 5.0) - 0.5) * 0.09))))",
    make: (t) => join(t.cap(0.026, 0.155, -0.13, 0.012), ellipsoid([0, 0.2, 0], [0.215, 0.135, 0.22]), 0.05),
  },
  caesar: {
    r: 0.42, fade: 0.8, at: HIGH,
    make: (t) => grow(join(t.cap(0.014, 0.19, -0.12, 0.012), ellipsoid([0, 0.2, -0.01], [0.225, 0.13, 0.225]), 0.03), [-3, -2, -1, 0, 1, 2, 3].flatMap((i) => lock([[i * 0.05, 0.275, 0.08], [i * 0.06, 0.255, 0.17], [i * 0.066, 0.205, 0.24 - Math.abs(i) * 0.008], [i * 0.068, 0.15, 0.272 - Math.abs(i) * 0.013]], [0.045, 0.045, 0.043, 0.02])), 0.014),
  },
  hardpart: {
    r: 0.44, fade: 0.85, at: HIGH, fine: true,
    make: (t) => {
      const c = crop(t), top = ellipsoid([-0.06, 0.235, 0.02], [0.215, 0.145, 0.235]);
      return (x, y, z) => smin(c(x, y, z), smax(top(x, y - x * 0.15, z) + Math.sin(z * 50 + x * 26) * 0.007, x - 0.105, 0.012), 0.012);
    },
  },
  flattop: { r: 0.44, fade: 0.95, at: [0.2, 0.09], matt: true, make: (t) => join(t.cap(0.012, 0.16, -0.12, 0.012), block([0, 0.27, -0.005], [0.225, 0.105, 0.22], 0.06), 0.05) },
  hitop: {
    r: 0.6, fade: 0.95, at: [0.22, 0.1], matt: true, fine: true,
    make: (t) => { const c = crop(t); return (x, y, z) => { const k = 1 + (y - 0.2) * 0.35; return smin(c(x, y, z), block([0, 0.345, -0.01], [0.21, 0.2, 0.2], 0.05)(x / k, y, z / k) - t.curls(x, y, z, 88) * 0.005, 0.03); }; },
  },
  // ------------------------------------------------------------ styled on top
  slick: {
    r: 0.42, down: -0.32,
    make: (t) => {
      const c = t.cap(0.045, 0.23, -0.2, 0.02), tail = both((s) => lock([[s * 0.12, 0.05, -0.27], [s * 0.13, -0.14, -0.27], [s * 0.15, -0.21, -0.32]], [0.07, 0.055, 0.02]));
      const g = grow(c, tail, 0.05);
      return (x, y, z) => g(x, y, z) + Math.abs(Math.sin(x * 30)) * 0.024 - 0.012;
    },
  },
  pompadour: {
    r: 0.56, fade: 0.9, at: HIGH,
    make: (t) => {
      const c = join(t.cap(0.014, 0.165, -0.12, 0.012), ellipsoid([0, 0.25, -0.03], [0.205, 0.15, 0.22]), 0.04), roll = ellipsoid([0, 0.33, 0.13], [0.205, 0.145, 0.165]);
      return (x, y, z) => smin(c(x, y, z), smax(roll(x, y, z), 0.19 - y, 0.05), 0.07) + Math.sin(x * 46 + z * 6) * 0.007;
    },
  },
  spikes: {
    r: 0.5, fade: 0.3, fine: true,
    make: (t) => {
      const s: Tuft[] = [];
      [[0.45, 11, 0.13], [0.85, 8, 0.15], [1.25, 4, 0.16]].forEach(([e, n, len], ring) => {
        for (let i = 0; i < n; i++) { const a = (i / n) * TAU + ring * 0.4; s.push(tuft(on(a, e, -0.03), on(a, e + 0.12, len), 0.062, 0.012)); }
      });
      return grow(t.cap(0.025, 0.17, -0.12, 0.012), s, 0.02);
    },
  },
  fauxhawk: {
    r: 0.5, fade: 0.9, at: HIGH,
    make: (t) => grow(join(crop(t), ellipsoid([0, 0.2, -0.01], [0.19, 0.125, 0.23]), 0.04), [0.55, 0.85, 1.2, 1.57, 1.95, 2.3].flatMap((e, i) => [-1, 0, 1].map((s) => tuft([s * 0.085, 0.015 + 0.27 * Math.sin(e), 0.24 * Math.cos(e)], [s * 0.012, 0.015 + (0.41 - i * 0.008) * Math.sin(e), (0.33 - i * 0.008) * Math.cos(e) + 0.03], 0.06, 0.02))), 0.025),
  },
  liberty: {
    r: 0.66, fade: 0.9, at: [0.32, 0.2], fine: true,
    make: (t) => grow(crop(t), [0.86, 1.2, 1.56, 1.93, 2.32, 2.72].map((e) => tuft([0, 0.015 + 0.27 * Math.sin(e), 0.25 * Math.cos(e)], [0, 0.015 + 0.6 * Math.sin(e), 0.54 * Math.cos(e)], 0.075, 0.012)), 0.02),
  },
  mohawkfan: {
    r: 0.56, fade: 0.9, at: [0.3, 0.18],
    make: (t) => { const c = crop(t); return (x, y, z) => { const a = Math.atan2(y - 0.015, z), l = Math.hypot(y - 0.015, z * 1.08); return smin(c(x, y, z), smax(smax(Math.abs(x) - 0.058 + smooth(0.3, 0.5, l) * 0.03, l - 0.485 + Math.sin(a * 26) * 0.006, 0.03), smax(smax(0.2 - l, 0.72 - Math.abs(a), 0.02), -0.12 - y, 0.02), 0.02), 0.015); }; },
  },
  undercut: {
    r: 0.46, down: -0.2, fade: 0.9, at: HIGH,
    make: (t) => grow(crop(t), [0.17, 0.08, -0.02, -0.12].flatMap((z, i) => lock([[0.15, 0.27, z * 0.9], [0.0, 0.365, z], [-0.2, 0.29, z * 1.05], [-0.315, 0.12, z * 1.05], [-0.31, -0.03 - (i % 2) * 0.03, z + 0.02]], [0.045, 0.07, 0.068, 0.055, 0.018])), 0.035),
  },
  combover: {
    r: 0.42, fine: true,
    make: (t) => {
      const ring: SDF = (x, y, z) => smax(smax(t.skull(x, y, z) - 0.042, lerp(-0.13, 0.17, smooth(-0.16, 0.2, z)) - y, 0.015), y - 0.17 + Math.max(0, z) * 0.2, 0.025);
      return grow(ring, [0.13, 0.055, -0.02, -0.095].flatMap((z) => lock([0.45, 0.8, 1.15, 1.5, 1.85, 2.15, 2.45].map((q) => [0.297 * Math.cos(q), 0.025 + 0.297 * Math.sin(q) * (1 - Math.abs(z) * 0.35), z + Math.sin(q * 3) * 0.008] as V), [0.03, 0.024, 0.022, 0.022, 0.022, 0.02, 0.014])), 0.008);
    },
  },
  // ------------------------------------------------------------ medium
  bowl: { r: 0.44, make: (t) => (x, y, z) => smax(t.skull(x, y - 0.012, z) - 0.062, lerp(-0.02, 0.118, smooth(-0.02, 0.18, z)) - y, 0.022) },
  curtains: {
    r: 0.46,
    make: (t) => grow(t.cap(0.03, 0.2, -0.12, 0.02), both((s) => [0, 1, 2].flatMap((i) => lock([[s * 0.03, 0.335 - i * 0.004, 0.13 - i * 0.12], [s * 0.15, 0.32 - i * 0.01, 0.21 - i * 0.14], [s * 0.275, 0.2, 0.18 - i * 0.13], [s * 0.31, 0.05 - i * 0.02, 0.13 - i * 0.12]], [0.03, 0.062, 0.062, 0.022]))), 0.035),
  },
  messy: {
    r: 0.48,
    make: (t) => {
      const s: Tuft[] = [];
      for (let i = 0; i < 38; i++) {
        const e = 0.3 + 1.2 * Math.sqrt(hash(i + 3)), a = i * 2.39996, w = (hash(i * 7.7) - 0.5) * 2.4;
        const front = Math.cos(a) > 0.3 && e < 0.6;
        s.push(tuft(on(a, e, 0.0), on(a + w * 0.35, e + (front ? -0.12 : hash(i * 3.1) * 0.5 - 0.2), 0.085 + hash(i * 5.3) * 0.055), 0.066, 0.016));
      }
      return grow(t.cap(0.035, 0.165, -0.13, 0.02), s, 0.014);
    },
  },
  sweep: {
    r: 0.44, down: -0.24,
    make: (t) => grow(t.cap(0.045, 0.175, -0.2, 0.02), [0, 1, 2, 3].flatMap((i) => lock([[0.2 - i * 0.03, 0.27 + i * 0.016, 0.13 - i * 0.035], [0.05 - i * 0.02, 0.26 + i * 0.028, 0.255 - i * 0.035], [-0.14 - i * 0.02, 0.185 + i * 0.028, 0.265 - i * 0.03], [-0.27 - i * 0.015, 0.045 + i * 0.012, 0.2 - i * 0.045], [-0.3, -0.09, 0.13 - i * 0.05]], [0.03, 0.05, 0.05, 0.042, 0.012])), 0.024),
  },
  wavy: {
    r: 0.48, down: -0.24, matt: true,
    make: (t) => {
      const c: SDF = (x, y, z) => smax(t.skull(x, y - 0.015, z) - 0.075, lerp(-0.17, 0.15 + x * 0.12, smooth(0.02, 0.2, z)) - y, 0.03);
      return (x, y, z) => c(x, y, z) + Math.sin(y * 44 + Math.sin(x * 14) * 1.6 + z * 8) * 0.017;
    },
  },
  bob: {
    r: 0.46, down: -0.3,
    make: (t) => {
      const top: SDF = (x, y, z) => smax(t.skull(x, y, z) - 0.055, lerp(-0.2, 0.128, smooth(0.07, 0.13, z)) - y, 0.016);
      return join(top, (x, y, z) => { const w = curtain(t, 0.11, -0.22, 0.13)(x, y, z); return smax(w, 0.235 - Math.hypot(x, z + 0.03) - (z < -0.05 ? 1 : 0), 0.02); }, 0.03);
    },
  },
  flow: {
    r: 0.5, down: -0.34,
    make: (t) => grow(join(t.cap(0.04, 0.19, -0.16, 0.02), ellipsoid([0, 0.235, 0.02], [0.23, 0.14, 0.23]), 0.05), both((s) => [0, 1, 2].flatMap((i) => lock([[s * 0.2, 0.24 - i * 0.04, 0.14 - i * 0.05], [s * 0.315, 0.09 - i * 0.03, -0.02 - i * 0.05], [s * (0.29 - i * 0.05), -0.12 - i * 0.03, -0.13 - i * 0.05], [s * (0.4 - i * 0.07), -0.17 - i * 0.045, -0.15 - i * 0.05]], [0.05, 0.062, 0.058, 0.014]))), 0.018),
  },
  mullet: {
    r: 0.46, down: -0.46, fade: 0.1,
    make: (t) => {
      const s: Tuft[] = [];
      for (let i = 0; i < 9; i++) { const a = Math.PI + (i - 4) * 0.27, x = Math.sin(a), z = Math.cos(a); s.push(...lock([[x * 0.25, 0.1, z * 0.25], [x * 0.3, -0.14, z * 0.26], [x * 0.36, -0.36 - (i % 2) * 0.04, z * 0.24]], [0.06, 0.066, 0.018])); }
      for (let i = 0; i < 7; i++) s.push(tuft([(i - 3) * 0.055, 0.25, 0.12], [(i - 3) * 0.07, 0.36 - Math.abs(i - 3) * 0.012, 0.2], 0.05, 0.016));
      return grow(join(t.cap(0.02, 0.165, -0.12, 0.012), ellipsoid([0, 0.2, 0], [0.21, 0.125, 0.22]), 0.05), s, 0.016);
    },
  },
  curlymullet: {
    r: 0.5, down: -0.46, fade: 0, fine: true, matt: true,
    make: (t) => {
      const c = crop(t), top = ellipsoid([0, 0.25, 0.03], [0.25, 0.15, 0.25]), back = ellipsoid([0, -0.14, -0.2], [0.34, 0.27, 0.15]);
      return (x, y, z) => smin(c(x, y, z), Math.min(top(x, y, z), back(x, y, z)) - t.curls(x, y, z, 44) * 0.034, 0.025);
    },
  },
  // ------------------------------------------------------------ curls, twists and locs
  sponge: {
    r: 0.46, fade: 0.95, at: HIGH, fine: true, matt: true,
    make: (t) => { const c = crop(t), top = ellipsoid([0, 0.255, 0], [0.235, 0.165, 0.24]); return (x, y, z) => smin(c(x, y, z), smax(top(x, y, z), 0.175 - y, 0.03) - t.curls(x, y, z, 62) * 0.016, 0.015); },
  },
  spacebuns: {
    r: 0.52, fine: true,
    make: (t) => {
      const c = t.cap(0.028, 0.165, -0.14, 0.014);
      return (x, y, z) => { const m = Math.abs(x), l = Math.hypot(m - 0.17, y - 0.365, z + 0.02); return smin(c(x, y, z) + smooth(0.018, 0, m) * 0.018 + Math.sin(Math.atan2(m - 0.17, z + 0.02) * 9) * 0.004, l - 0.098 + Math.sin(Math.atan2(m - 0.17, z + 0.02) + l * 10 + (y - 0.365) * 58) * 0.007, 0.012); };
    },
  },
  afropuffs: {
    r: 0.58, matt: true, fine: true,
    make: (t) => {
      const c = t.cap(0.024, 0.165, -0.13, 0.014), p = ellipsoid([0.3, 0.3, -0.04], [0.165, 0.165, 0.165]);
      return (x, y, z) => Math.min(c(x, y, z) + smooth(0.02, 0.0, Math.abs(x)) * 0.02, p(Math.abs(x), y, z) - t.curls(x, y, z, 56) * 0.016);
    },
  },
  highpuff: {
    r: 0.68, matt: true, fine: true,
    make: (t) => {
      const c = t.cap(0.022, 0.165, -0.13, 0.014), p = ellipsoid([0, 0.46, -0.05], [0.23, 0.17, 0.21]);
      return (x, y, z) => smin(c(x, y, z) + Math.sin(Math.atan2(x, z + 0.06) * 15) * 0.004, p(x, y, z) - t.curls(x, y, z, 54) * 0.017, 0.015);
    },
  },
  twists: {
    r: 0.48, fade: 0.9, at: HIGH, fine: true, matt: true,
    make: (t) => {
      const s: Tuft[] = [];
      [[0.62, 13], [0.92, 10], [1.22, 6], [1.57, 1]].forEach(([e, n], ring) => {
        for (let i = 0; i < n; i++) { const a = (i / n) * TAU + ring * 0.5, w = (hash(i * 3 + ring) - 0.5) * 0.25; s.push(tuft(on(a, e, -0.01), on(a + w, e + w * 0.5, 0.085), 0.034, 0.036)); }
      });
      return grow(crop(t), s, 0.008);
    },
  },
  bantu: {
    r: 0.48, fine: true, matt: true,
    make: (t) => {
      const c = t.cap(0.02, 0.165, -0.13, 0.012), k: V[] = [];
      [[0.62, 7, 0], [1.02, 5, 0.45], [1.57, 1, 0]].forEach(([e, n, o]) => { for (let i = 0; i < n; i++) k.push(on((i / n) * TAU + o, e, 0.045)); });
      return (x, y, z) => {
        let d = c(x, y, z);
        for (const p of k) { const l = Math.hypot(x - p[0], y - p[1], z - p[2]); if (l < d + 0.1) d = smin(d, l - 0.064 + Math.sin(l * 10 + y * 105) * 0.006, 0.01); }
        return d;
      };
    },
  },
  locsup: {
    r: 0.62, fade: 0.9, at: HIGH, fine: true, matt: true,
    make: (t) => {
      const s: Tuft[] = [];
      for (let i = 0; i < 15; i++) {
        const a = i * 2.39996, r = 0.1 + 0.15 * Math.sqrt(i / 15), h = 0.56 - r * 0.45;
        s.push(...lock([[Math.sin(a) * 0.04, 0.33, Math.cos(a) * 0.04 - 0.05], [Math.sin(a) * r * 0.75, h, Math.cos(a) * r * 0.75 - 0.05], [Math.sin(a) * (r + 0.09), h - 0.05 - r * 0.35, Math.cos(a) * (r + 0.09) - 0.05]], [0.034, 0.036, 0.03]));
      }
      return grow(join(crop(t), ellipsoid([0, 0.2, -0.02], [0.2, 0.13, 0.21]), 0.04), s, 0.01);
    },
  },
  longlocs: {
    r: 0.52, down: -0.48, fine: true, matt: true,
    make: (t) => {
      const s: Tuft[] = [];
      for (let i = 0; i < 17; i++) {
        const a = 0.72 + (i / 16) * (TAU - 1.44), x = Math.sin(a), z = Math.cos(a), w = (hash(i * 9.1) - 0.5) * 0.04;
        s.push(...lock([on(a, 1.25, 0.03), on(a, 0.6, 0.055), [x * 0.355, -0.02, z * 0.33], [x * 0.35 + w, -0.3 - hash(i) * 0.12, z * 0.32]], [0.04, 0.044, 0.044, 0.032]));
      }
      // two fall over the forehead
      for (const q of [-0.5, 0.42]) s.push(...lock([on(q, 1.25, 0.03), on(q, 0.75, 0.065), [Math.sin(q) * 0.36, 0.12, 0.29]], [0.04, 0.042, 0.03]));
      return grow(t.cap(0.035, 0.18, -0.2, 0.02), s, 0.008);
    },
  },
  boxbraids: {
    r: 0.48, down: -0.5, fine: true, matt: true,
    make: (t) => {
      const s: Tuft[] = [];
      for (const side of [1, -1]) for (let i = 0; i < 11; i++) {
        const a = side * (0.62 + i * 0.235), x = Math.sin(a), z = Math.cos(a), end = -0.44 + (i % 2) * 0.03;
        s.push(...lock([[side * 0.02, 0.335, 0.16 - i * 0.032], on(a, 0.55, 0.035), [x * 0.325, 0, z * 0.31], [x * 0.33, end, z * 0.31]], [0.024, 0.027, 0.028, 0.024]));
        s.push(tuft([x * 0.33, end, z * 0.31], [x * 0.33, end - 0.03, z * 0.31], 0.037, 0.037));
      }
      const g = grow(t.cap(0.034, 0.18, -0.15, 0.015), s, 0.005);
      return (x, y, z) => g(x, y, z) + Math.sin(y * 150) * 0.003;
    },
  },
  braidsback: {
    r: 0.44, down: -0.5, fine: true, matt: true,
    make: (t) => {
      const c = t.cap(0.03, 0.165, -0.14, 0.012), s: Tuft[] = [];
      for (let i = 0; i < 7; i++) {
        const u = i - 3, p: V[] = [[u * 0.075, 0.02, -0.25 + Math.abs(u) * 0.02], [u * 0.095, -0.16, -0.27 + Math.abs(u) * 0.03], [u * 0.12, -0.42, -0.24 + Math.abs(u) * 0.05]];
        s.push(...lock(p, [0.03, 0.036, 0.024]));
      }
      const tails = grow(() => 9, s, 0.006);
      return (x, y, z) => smin(c(x, y, z) + (0.5 - 0.5 * Math.cos(Math.atan2(x, Math.max(0.02, y + 0.12)) * 24)) * 0.03, tails(x, y, z) + Math.abs(Math.sin(y * 62)) * 0.008, 0.01);
    },
  },
  // ------------------------------------------------------------ long and tied
  middlelong: {
    r: 0.46, down: -0.5,
    make: (t) => {
      const g = grow(t.cap(0.034, 0.2, -0.3, 0.02), [...both((s) => [0, 1].flatMap((i) => lock([[s * 0.025, 0.33, 0.12 - i * 0.12], [s * 0.18, 0.28, 0.17 - i * 0.13], [s * 0.29, 0.08, 0.15 - i * 0.1], [s * 0.3, -0.42, 0.1 - i * 0.1]], [0.03, 0.05, 0.05, 0.04]))), ...[-2, -1, 0, 1, 2].map((i) => tuft([i * 0.1, 0.1, -0.24], [i * 0.115, -0.42, -0.2], 0.075, 0.06))], 0.055);
      return (x, y, z) => g(x, y, z) + Math.sin(x * 60 + z * 40) * 0.004;
    },
  },
  halfup: {
    r: 0.56, down: -0.46,
    make: (t) => {
      const g = grow(join(t.cap(0.028, 0.18, -0.3, 0.02), ellipsoid([0, 0.4, -0.13], [0.105, 0.1, 0.105]), 0.02), [-3, -2, -1, 0, 1, 2, 3].map((i) => tuft([i * 0.085, 0.05, -0.23 + Math.abs(i) * 0.03], [i * 0.115, -0.38 + (i % 2) * 0.03, -0.17 + Math.abs(i) * 0.02], 0.075, 0.03)), 0.025);
      return (x, y, z) => g(x, y, z) + Math.sin(Math.atan2(x, y - 0.02) * 22) * 0.005;
    },
  },
  topknot: {
    r: 0.6, fade: 0.95, at: HIGH,
    make: (t) => {
      const c = join(crop(t), ellipsoid([0, 0.215, -0.01], [0.185, 0.125, 0.225]), 0.02), neck = cone([0, 0.3, -0.03], [0, 0.4, -0.03], 0.06, 0.05), knot = ellipsoid([0, 0.455, -0.03], [0.115, 0.09, 0.115]);
      return (x, y, z) => smin(smin(c(x, y, z), neck(x, y, z), 0.04), knot(x, y, z) + Math.sin(y * 70 + x * 30) * 0.006, 0.012) + Math.sin(x * 52) * 0.003;
    },
  },
  ponytail: {
    r: 0.6, down: -0.36,
    make: (t) => {
      const g = grow(t.cap(0.026, 0.18, -0.14, 0.014), lock([[0, 0.27, -0.16], [0, 0.4, -0.24], [0.03, 0.44, -0.37], [0.07, 0.22, -0.47], [0.1, -0.08, -0.45], [0.13, -0.24, -0.38]], [0.05, 0.062, 0.095, 0.095, 0.07, 0.015]), 0.025);
      return (x, y, z) => g(x, y, z) + Math.sin(x * 60) * 0.004;
    },
  },
  viking: {
    r: 0.5, down: -0.46, fade: 0.95, at: [0.3, 0.18], fine: true,
    make: (t) => {
      const c = crop(t), beads: Tuft[] = [];
      for (let i = 0; i < 15; i++) {
        const u = i / 14, e = 0.5 + u * 2.9;
        const p: V = e < 3.05 ? [0, 0.015 + 0.335 * Math.sin(e), 0.3 * Math.cos(e)] : [0, 0, 0];
        if (e < 3.05) for (const s of [-1, 1]) beads.push(tuft([s * 0.05, p[1], p[2]], [s * 0.012, p[1] + 0.03 * Math.cos(e), p[2] + 0.04 * Math.sin(e)], 0.06, 0.045));
      }
      // the plait comes over the left shoulder
      for (let i = 0; i < 8; i++) { const u = i / 7; beads.push(tuft([0.33 * smooth(0, 0.6, u) + (i % 2) * 0.012, 0.0 - u * 0.43, -0.3 + 0.36 * smooth(0.1, 0.9, u)], [0.33 * smooth(0, 0.6, u), -0.03 - u * 0.43, -0.3 + 0.36 * smooth(0.1, 0.9, u)], 0.058 - u * 0.02, 0.05 - u * 0.02)); }
      return grow(c, beads, 0.008);
    },
  },
};

// ------------------------------------------------------------------ beards
export type Beard = { min: V; max: V; make: (skull: SDF, full: SDF) => SDF };
/** the skin's depth at a place on the face */
const front = (skull: SDF, x: number, y: number) => {
  let a = 0, b = 0.4;
  for (let i = 0; i < 18; i++) { const m = (a + b) / 2; if (skull(x, y, m) < 0) a = m; else b = m; }
  return a;
};
const FACE: { min: V; max: V } = { min: [-0.36, -0.42, -0.12], max: [0.36, 0.1, 0.36] };
/** beards made as a shape of their own; stubble, short, goatee and moustache are painted (figure.ts), full is in head.ts */
export const BEARDS: Record<string, Beard> = {
  handlebar: {
    ...FACE,
    make: (skull) => {
      const at = (x: number, y: number, o: number): V => [x, y, front(skull, x, y) + o];
      return grow(() => 9, both((s) => lock([at(s * 0.008, -0.083, 0.014), at(s * 0.065, -0.093, 0.018), at(s * 0.125, -0.092, 0.018), at(s * 0.168, -0.06, 0.022), at(s * 0.158, -0.022, 0.026)], [0.026, 0.03, 0.021, 0.015, 0.011])), 0.008);
    },
  },
  chinstrap: {
    ...FACE,
    make: (skull) => (x, y, z) => { const m = Math.abs(x), mid = -0.236 + smooth(0.07, 0.29, m) * 0.27; return smax(smax(skull(x, y, z) - 0.024, Math.abs(y - mid) - 0.03 - smooth(0.1, 0.2, m) * 0.012, 0.012), -0.01 - z, 0.02); },
  },
  mutton: {
    ...FACE,
    make: (skull) => {
      const f: SDF = (x, y, z) => { const m = Math.abs(x); return smax(smax(skull(x, y, z) - 0.048 + Math.sin(y * 64 + m * 30) * 0.004, 0.125 + smooth(-0.06, 0.06, y) * 0.115 - m, 0.03), smax(y - 0.07, -0.005 - z, 0.02), 0.02); };
      return grow(f, both((s) => lock([[s * 0.01, -0.083, front(skull, 0.01, -0.083) + 0.008], [s * 0.08, -0.095, front(skull, 0.08, -0.095) + 0.008], [s * 0.15, -0.1, front(skull, 0.15, -0.1) + 0.012]], [0.02, 0.024, 0.028])), 0.02);
    },
  },
  long: {
    min: [-0.36, -0.62, -0.12], max: [0.36, 0.1, 0.42],
    make: (skull, full) => {
      const g = grow(full, [...lock([[0, -0.22, 0.13], [0, -0.36, 0.19], [0, -0.55, 0.23]], [0.17, 0.135, 0.03]), ...both((s) => lock([[s * 0.13, -0.2, 0.13], [s * 0.1, -0.36, 0.2], [s * 0.05, -0.48, 0.24]], [0.09, 0.07, 0.02]))], 0.03);
      const mouth = ellipsoid([0, -0.135, 0.28], [0.1, 0.055, 0.2]);
      return (x, y, z) => smax(g(x, y, z) + Math.sin(x * 62) * 0.005 * smooth(-0.15, -0.3, y), -mouth(x, y, z), 0.015);
    },
  },
  braided: {
    min: [-0.36, -0.64, -0.12], max: [0.36, 0.1, 0.42],
    make: (skull, full) => {
      const s: Tuft[] = [tuft([0, -0.24, 0.15], [0, -0.3, 0.2], 0.12, 0.07)];
      for (let i = 0; i < 5; i++) s.push(tuft([(i % 2 ? 1 : -1) * 0.014, -0.335 - i * 0.05, 0.215 + i * 0.008], [(i % 2 ? -1 : 1) * 0.01, -0.35 - i * 0.05, 0.22 + i * 0.008], 0.052 - i * 0.004, 0.044 - i * 0.004));
      s.push(tuft([0, -0.575, 0.26], [0, -0.6, 0.262], 0.022, 0.034));
      return grow(full, s, 0.009);
    },
  },
};
