// The head of a cartoon player: a few face shapes, a dozen haircuts, a beard and a headband, all sculpted around the
// same skull so any of them can be combined. What a player gets comes from his `look` (recap/types.ts).
import { cone, ellipsoid, lerp, smax, smin, smooth } from "./sdf";
import type { SDF, V } from "./sdf";
import { BEARDS, CUTS } from "./haircuts";

const HR: V = [0.285, 0.295, 0.27];
/** jaw centre height and radii; the eyes, nose and ears stay where the painted face expects them */
const NAMED: Record<string, { y: number; r: V }> = {
  round: { y: -0.1, r: [0.25, 0.2, 0.235] },
  square: { y: -0.125, r: [0.268, 0.2, 0.235] },
  slim: { y: -0.13, r: [0.2, 0.215, 0.225] },
  long: { y: -0.155, r: [0.222, 0.215, 0.23] },
};
/** a face: one of the four names, or the measured one of a player (`build`, see tools/measure_faces.py) */
export type Shape = { key: string; y: number; r: V; nose: V; noseY: number };
export type Build = { tall?: number; jaw?: number; eyes?: number; eyeSize?: number; brow?: number; nose?: number; noseLen?: number; mouth?: number; lips?: number };
const half = (v?: number) => Math.round(Math.max(-2.2, Math.min(2.2, v ?? 0)) * 2) / 2;
export const shapeOf = (face?: string, b?: Build): Shape => {
  const f = face && NAMED[face] ? face : "round", N = NAMED[f];
  if (!b) return { key: f, ...N, nose: [0.042, 0.036, 0.045], noseY: -0.035 };
  // half the drawn-by-eye shape, half the numbers: a caricature pushes what sets a man apart from the average
  const t = half(b.tall), j = half(b.jaw), n = half(b.nose), l = half(b.noseLen);
  const wide = lerp(N.r[0], 0.228 + j * 0.014, 0.5);
  return { key: `${f}${t}/${j}/${n}/${l}`, y: lerp(N.y, -0.128 - t * 0.02, 0.6), r: [wide, 0.21 + t * 0.004, 0.23], nose: [0.043 + n * 0.0065, 0.034 + l * 0.0045, 0.05 + l * 0.005 + n * 0.002], noseY: -0.036 - l * 0.006 };
};
const skullOf = (F: Shape): SDF => {
  // a narrow face needs a smaller cranium low down, or the jaw never shows
  const slim = 0.04 * smooth(0.25, 0.225, F.r[0]);
  const a = ellipsoid([0, 0.015 + slim, 0], [HR[0], HR[1] - slim, HR[2]]), jaw = ellipsoid([0, F.y, 0.02], F.r);
  return (x, y, z) => smin(a(x, y, z), jaw(x, y, z), 0.09);
};
export const headSdf = (face: Shape): SDF => {
  const skull = skullOf(face), nose = ellipsoid([0, face.noseY, 0.275], face.nose), lobe = ellipsoid([0.285, -0.02, -0.01], [0.045, 0.07, 0.05]);
  return (x, y, z) => {
    const ax = Math.abs(x);
    const ear = smax(lobe(ax, y, z), -(Math.hypot(ax - 0.33, (y + 0.02) * 0.8, z - 0.03) - 0.028), 0.012);
    return smin(smin(skull(x, y, z), ear, 0.02), nose(x, y, z), 0.022);
  };
};

type Hair = { min: V; max: V; /** how much skin shows through at the sides, 0 to 1 */ fade: number; fine?: boolean; /** see Cut in haircuts.ts */ at?: [number, number]; thin?: number; bare?: string; /** curls: every bump would catch the floodlights as a white dot */ matt?: boolean };
const box = (r: number, down = -0.3): { min: V; max: V } => ({ min: [-r, down, -r], max: [r, r, r] });
export const HAIRS: Record<string, Hair> = {
  none: { ...box(0.4), fade: 0 },
  short: { ...box(0.4), fade: 0 },
  side: { ...box(0.42), fade: 0 },
  sides: { ...box(0.4), fade: 0 },
  curly: { ...box(0.42), fade: 0, matt: true },
  long: { ...box(0.42, -0.45), fade: 0 },
  bun: { ...box(0.42), fade: 0 },
  // cropped to the skin all round
  buzz: { ...box(0.36), fade: 0.45 },
  // skin fade with a flat, close top
  fade: { ...box(0.4), fade: 0.75 },
  // fade with the front combed up
  quiff: { ...box(0.46), fade: 0.45 },
  // tight natural hair standing up over a fade
  taper: { ...box(0.46), fade: 0.6, fine: true, matt: true },
  // fade with a mop of curls that falls on the forehead
  curltop: { ...box(0.48), fade: 0.7, fine: true, matt: true },
  afro: { ...box(0.56), fade: 0, matt: true },
  // big loose curls down to the shoulders
  longcurly: { ...box(0.5, -0.5), fade: 0, fine: true, matt: true },
  // short locs from the crown over a fade
  locs: { ...box(0.52), fade: 0.7, fine: true, matt: true },
  cornrows: { ...box(0.38), fade: 0.25, fine: true, matt: true },
  mohawk: { ...box(0.48), fade: 0.8 },
  ...Object.fromEntries(Object.entries(CUTS).map(([k, c]) => [k, { ...box(c.r, c.down), fade: c.fade ?? 0, at: c.at, thin: c.thin, bare: c.bare, fine: c.fine, matt: c.matt }])),
};
export const hairSdf = (kind: string, face: Shape): SDF | null => {
  const skull = skullOf(face);
  const shell = (o: number): SDF => (x, y, z) => skull(x, y, z) - o;
  // the hairline: above the brow in front, over the ears, down to the nape
  const line = (x: number, z: number, front: number, nape: number) => lerp(nape, front, smooth(-0.16, 0.17, z)) + (z > 0.05 ? Math.abs(x) * 0.12 : 0);
  const cap = (o: number, front: number, nape: number, k = 0.02): SDF => (x, y, z) => smax(skull(x, y, z) - o, line(x, z, front, nape) - y, k);
  const curls = (x: number, y: number, z: number, f: number) =>
    Math.sin(x * f + Math.sin(y * 13 + z * 9) * 1.3) * Math.sin(y * f + 1 + Math.sin(z * 11 - x * 8) * 1.3) * Math.sin(z * f + 2 + Math.sin(x * 12) * 1.3);
  const grooves = (x: number, z: number) => Math.sin(x * 46 + z * 14) * 0.005;
  if (kind === "none") return null;
  if (CUTS[kind]) return CUTS[kind].make({ skull, cap, curls });
  if (kind === "curly") return (x, y, z) => smax(shell(0.062)(x, y - 0.02, z) - curls(x, y, z, 41) * 0.022, line(x, z, 0.135, -0.13) - y, 0.03);
  if (kind === "sides") return (x, y, z) => smax(smax(shell(0.02)(x, y, z), line(x, z, 0.2, -0.13) - y, 0.015), y - 0.11 + Math.max(0, z) * 0.3, 0.02);
  if (kind === "buzz") return cap(0.015, 0.165, -0.12, 0.012);
  if (kind === "fade") {
    const c = cap(0.015, 0.16, -0.12, 0.012), top = ellipsoid([0, 0.2, -0.01], [0.215, 0.125, 0.225]);
    return (x, y, z) => smin(c(x, y, z), top(x, y, z), 0.05) + grooves(x, z) * 0.5;
  }
  if (kind === "quiff") {
    const c = cap(0.02, 0.155, -0.12, 0.012), top = ellipsoid([0, 0.22, 0.0], [0.205, 0.13, 0.21]), front = ellipsoid([0.02, 0.295, 0.13], [0.165, 0.085, 0.1]);
    return (x, y, z) => smin(smin(c(x, y, z), top(x, y, z), 0.05), front(x, y - x * 0.12, z), 0.06) + Math.sin(x * 58) * 0.0055;
  }
  if (kind === "taper") {
    const c = cap(0.015, 0.16, -0.12, 0.012), top = ellipsoid([0, 0.225, -0.01], [0.25, 0.165, 0.245]);
    return (x, y, z) => smin(c(x, y, z), smax(top(x, y, z), 0.15 - y, 0.03), 0.03) - curls(x, y, z, 74) * 0.011;
  }
  if (kind === "curltop") {
    const c = cap(0.015, 0.16, -0.12, 0.012), top = ellipsoid([0, 0.245, 0.055], [0.245, 0.14, 0.245]);
    return (x, y, z) => smin(c(x, y, z), top(x, y, z) - curls(x, y, z, 46) * 0.034, 0.025);
  }
  if (kind === "afro") {
    const top = ellipsoid([0, 0.13, -0.05], [0.4, 0.36, 0.36]);
    return (x, y, z) => smax(top(x, y, z) - curls(x, y, z, 52) * 0.014, line(x, z, 0.15, -0.13) - y, 0.05);
  }
  if (kind === "longcurly") {
    const c = cap(0.055, 0.15, -0.35), back = ellipsoid([0, -0.12, -0.14], [0.36, 0.3, 0.19]), top = ellipsoid([0, 0.2, 0.0], [0.29, 0.17, 0.25]);
    return (x, y, z) => smin(smin(c(x, y, z), back(x, y, z), 0.05), smax(top(x, y, z), 0.15 - y, 0.03), 0.04) - curls(x, y, z, 36) * 0.032;
  }
  if (kind === "locs") {
    const c = cap(0.015, 0.16, -0.12, 0.012), base = ellipsoid([0, 0.21, 0.0], [0.215, 0.12, 0.22]);
    const strands: SDF[] = [];
    // each loc leaves the scalp, then bends over and hangs; the ring at the front stays short of the eyes
    [[0.06, 5, 0.075], [0.15, 9, 0.085], [0.215, 12, 0.07]].forEach(([r, n, out], ring) => {
      for (let i = 0; i < n; i++) {
        const a = (i / n) * Math.PI * 2 + ring * 0.6, ca = Math.cos(a), sa = Math.sin(a), wob = Math.sin(i * 7.3 + ring * 2) * 0.016;
        const y0 = 0.315 - ring * 0.035, front = smooth(0.2, 0.9, sa), r1 = r + out + wob, y1 = y0 + 0.035 - ring * 0.02;
        const mid: V = [ca * r1, y1, sa * r1], r2 = r1 + 0.035, y2 = y1 - (0.05 + ring * 0.035) * (1 - front * 0.55);
        const up = cone([ca * r, y0 - 0.03, sa * r], mid, 0.04, 0.038), down = cone(mid, [ca * r2, y2, sa * r2], 0.038, 0.031);
        strands.push((x, y, z) => Math.min(up(x, y, z), down(x, y, z)));
      }
    });
    return (x, y, z) => {
      let d = smin(c(x, y, z), base(x, y, z), 0.04);
      if (y > 0.08) for (const s of strands) d = smin(d, s(x, y, z), 0.012);
      return d;
    };
  }
  if (kind === "cornrows") {
    const c = cap(0.026, 0.165, -0.14, 0.012);
    return (x, y, z) => c(x, y, z) + (0.5 - 0.5 * Math.cos((Math.atan2(x, Math.max(0.02, y + 0.12)) * 38))) * 0.02;
  }
  if (kind === "mohawk") {
    const c = cap(0.013, 0.16, -0.12, 0.012), ridge = ellipsoid([0, 0.2, -0.03], [0.085, 0.22, 0.3]);
    return (x, y, z) => smin(c(x, y, z), smax(ridge(x, y, z), 0.12 - y, 0.03), 0.03) + Math.sin(z * 52) * 0.006;
  }
  if (kind === "long") {
    const c = cap(0.036, 0.155, -0.35), back = ellipsoid([0, -0.13, -0.14], [0.27, 0.27, 0.16]), w = ellipsoid([-0.05, 0.27, 0.12], [0.27, 0.085, 0.2]);
    return (x, y, z) => smin(smin(c(x, y, z), back(x, y, z), 0.05), w(x * 0.97 + y * 0.12, y - x * 0.18, z), 0.03) + grooves(x, z);
  }
  if (kind === "bun") {
    const c = cap(0.024, 0.165, -0.14), knot = ellipsoid([0, 0.27, -0.17], [0.105, 0.1, 0.105]);
    return (x, y, z) => smin(c(x, y, z), knot(x, y, z), 0.025) + grooves(x, z) * 0.7;
  }
  // close to the head all round, a little height on top; a parting and a swept front for "side". Nothing overhangs the
  // brow: a brim there reads as a cap
  const side = kind === "side", top = side ? ellipsoid([-0.035, 0.2, 0.03], [0.215, 0.135, 0.2]) : ellipsoid([0, 0.19, 0.0], [0.205, 0.125, 0.21]);
  return (x, y, z) => {
    const c = smax(shell(0.03)(x, y, z), line(x, z, 0.142 + (side ? x * 0.16 : 0), -0.12) - y, 0.022);
    return smin(c, top(x, side ? y - x * 0.12 : y, z), 0.07) + grooves(x, z) * (side ? 1.2 : 0.8);
  };
};
/** a full beard: a layer on the jaw from ear to ear, open round the mouth */
export const beardSdf = (face: Shape): SDF => {
  const skull = skullOf(face), mouth = ellipsoid([0, -0.135, 0.26], [0.115, 0.075, 0.2]);
  return (x, y, z) => {
    const m = Math.abs(x), upper = -0.075 + smooth(0.12, 0.25, m) * 0.085;
    let d = smax(skull(x, y, z) - 0.026 - Math.sin(x * 60) * Math.sin(y * 50) * 0.003, y - upper, 0.02);
    d = smax(d, -0.02 - z, 0.02);
    return smax(d, -mouth(x, y, z), 0.015);
  };
};
/** a beard with a shape of its own (haircuts.ts), or null when the style is only painted on */
export const beardOf = (style: string, face: Shape): { min: V; max: V; f: SDF } | null => {
  if (style === "full") return { min: [-0.36, -0.42, -0.12], max: [0.36, 0.08, 0.34], f: beardSdf(face) };
  const b = BEARDS[style];
  return b ? { min: b.min, max: b.max, f: b.make(skullOf(face), beardSdf(face)) } : null;
};
/** big hair pushes a headband outwards */
export const bandWide = (kind: string) => (HAIRS[kind] ?? HAIRS.short).min[0] < -0.45;
/** worn over the hair, so it stands a little off the skull */
export const bandSdf = (face: Shape, off: number): SDF => {
  const skull = skullOf(face);
  return (x, y, z) => smax(skull(x, y, z) - off, Math.abs(y - 0.135 - z * 0.12) - 0.034, 0.02);
};
