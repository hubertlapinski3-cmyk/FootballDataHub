// Choreography: one key action's finish as a small play. Where the ball was struck, by which foot, from whose pass, and
// where it crossed the line come from the match data; runs, poses and the goalkeeper's dive are reconstructed around it.
// Everything is baked once into tables, then sampled, so any moment can be drawn at any speed from any angle.
import { boardAt, finishOf, onPitch, planAction } from "../recap/plan.mjs";
import type { Finish } from "../recap/plan.mjs";
import type { KeyAction, Player, RecapInput } from "../recap/types";
import * as THREE from "three";
import { bodyParts } from "./figure";
import type { Part } from "./figure";
import * as P from "./pose";
import type { Pose } from "./pose";
import { clamp, hash, lerp, smooth } from "./sdf";
import { BALL_R, GOAL_H, HL } from "./world";
import type { NetHit } from "./world";

export type V3 = [number, number, number];
type XZ = [number, number];
/** attacking-frame metres to stage metres: the attacker's left is -z */
export const w2 = (p: [number, number]): XZ => [p[0] - 52.5, 34 - p[1]];
const sub = (a: XZ, b: XZ): XZ => [a[0] - b[0], a[1] - b[1]];
const len = (a: XZ) => Math.hypot(a[0], a[1]);
const unit = (a: XZ): XZ => {
  const l = len(a) || 1;
  return [a[0] / l, a[1] / l];
};
const along = (a: XZ, d: XZ, k: number): XZ => [a[0] + d[0] * k, a[1] + d[1] * k];
const turn = (d: XZ, a: number): XZ => [d[0] * Math.cos(a) - d[1] * Math.sin(a), d[0] * Math.sin(a) + d[1] * Math.cos(a)];
export const yawOf = (d: XZ) => Math.atan2(d[0], d[1]);
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));

export type Clip = { t0: number; tin: number; end: number; tout: number; f: (t: number, slip: number) => Pose };
export type Actor = { id: string; path: (t: number) => XZ; look: (t: number) => XZ | null; clips: Clip[]; face: (t: number) => string; ready?: number; gaze?: boolean; /** no follow-through: the hands must meet the ball */ exact?: boolean };
const HZ = 60;
type Baked = { t0: number; x: Float32Array; z: Float32Array; v: Float32Array; yaw: Float32Array; dir: Float32Array; ph: Float32Array; s: Float32Array };
export const bake = (a: Actor, t0: number, t1: number, seed: number): Baked => {
  const n = Math.ceil((t1 - t0) * HZ) + 2;
  const F = () => new Float32Array(n);
  const b: Baked = { t0, x: F(), z: F(), v: F(), yaw: F(), dir: F(), ph: F(), s: F() };
  let ph = hash(seed), s = 0, yaw = 0;
  for (let i = 0; i < n; i++) {
    const t = t0 + i / HZ;
    const p = a.path(t), q = a.path(t + 1 / HZ), o = a.path(t - 1 / HZ);
    const vel: XZ = [((q[0] - o[0]) * HZ) / 2, ((q[1] - o[1]) * HZ) / 2];
    const v = len(vel);
    const lk = a.look(t);
    const run = yawOf(vel), face = lk ? yawOf(sub(lk, p)) : run;
    // fast runners face their run, slow ones face the play
    const want = v < 0.3 ? face : face + wrap(run - face) * smooth(2.2, 4.4, v);
    yaw = i === 0 ? want : yaw + wrap(want - yaw) * 0.13;
    b.x[i] = p[0];
    b.z[i] = p[1];
    b.v[i] = v;
    b.yaw[i] = yaw;
    b.dir[i] = v > 0.2 ? wrap(run - yaw) : 0;
    ph += v / HZ / P.strideLen(v);
    s += v / HZ;
    b.ph[i] = ph;
    b.s[i] = s;
  }
  return b;
};
const at = (a: Float32Array, i: number, k: number) => lerp(a[i], a[Math.min(a.length - 1, i + 1)], k);

/** piecewise path: [time, point] knots joined by a smooth curve (velocity-continuous) */
export const through = (k: Array<[number, XZ]>) => (t: number): XZ => {
  const n = k.length;
  if (n === 1 || t <= k[0][0]) return k[0][1];
  if (t >= k[n - 1][0]) return k[n - 1][1];
  let i = 0;
  while (t > k[i + 1][0]) i++;
  const [ta, a] = k[i], [tb, b] = k[i + 1];
  const h = tb - ta, u = (t - ta) / h;
  const slope = (j: number, d: 0 | 1) => (j <= 0 || j >= n - 1 ? 0 : (k[j + 1][1][d] - k[j - 1][1][d]) / (k[j + 1][0] - k[j - 1][0]));
  const f = (d: 0 | 1) => {
    const u2 = u * u, u3 = u2 * u;
    return (2 * u3 - 3 * u2 + 1) * a[d] + (u3 - 2 * u2 + u) * h * slope(i, d) + (-2 * u3 + 3 * u2) * b[d] + (u3 - u2) * h * slope(i + 1, d);
  };
  return [f(0), f(1)];
};
/** a run that is already under way at t = 0 and passes `p` at `tp` along `d`, slowing to a stop after it */
const runInto = (p: XZ, d: XZ, tp: number, v: number, vHit: number, after: number) => (t: number): XZ => {
  // speed v until 0.45 s before, easing to vHit at tp, then dying away over `after` metres
  const u = t - tp;
  if (u >= 0) return along(p, d, after * (1 - Math.exp((-u * vHit) / after)));
  const w = 0.45;
  const e = Math.max(u, -w);
  const s = vHit * e - ((v - vHit) * e * e) / (2 * w); // integral of the speed ramp
  return along(p, d, s + (u < -w ? (u + w) * v : 0));
};

export type Play = {
  fin: Finish;
  ids: string[];
  actors: Record<string, { a: Actor; b: Baked }>;
  ball: (t: number) => V3;
  hit: NetHit;
  S: V3;
  goalDir: XZ;
  target: V3;
  keeper: string | null;
  t1: number;
};
/** the player who is not on the ball: where he ends up is his place on the board, out of the way of the play */
const spread = (ps: Array<{ id: string; p: XZ }>, fixed: Array<{ a: XZ; b: XZ; r: number }>) => {
  for (let it = 0; it < 14; it++) {
    for (const q of ps)
      for (const f of fixed) {
        const ab = sub(f.b, f.a), l2 = ab[0] * ab[0] + ab[1] * ab[1] || 1e-6;
        const k = clamp(((q.p[0] - f.a[0]) * ab[0] + (q.p[1] - f.a[1]) * ab[1]) / l2);
        const c = along(f.a, ab, k), d = sub(q.p, c), l = len(d);
        if (l < f.r) {
          const o = l > 0.05 ? unit(d) : unit([-ab[1], ab[0]]);
          q.p = along(c, o, f.r + 0.01);
        }
      }
    for (let i = 0; i < ps.length; i++)
      for (let j = i + 1; j < ps.length; j++) {
        const d = sub(ps[j].p, ps[i].p), l = len(d) || 0.01;
        if (l < 1.5) {
          const o = unit(d), m = (1.5 - l) / 2;
          ps[i].p = along(ps[i].p, o, -m);
          ps[j].p = along(ps[j].p, o, m);
        }
      }
    for (const q of ps) q.p = [Math.min(q.p[0], HL - 1), clamp(q.p[1], -32, 32)];
  }
};

/** the clear air a beaten keeper leaves around the ball, metres: enough to see from any seat */
const AIR = 0.3;
const clearance = (p: THREE.Vector3, c: Part) => {
  const ab = c.b.clone().sub(c.a), k = clamp(p.clone().sub(c.a).dot(ab) / (ab.lengthSq() || 1e-9));
  return p.distanceTo(ab.multiplyScalar(k).add(c.a)) - c.r - BALL_R;
};

export const makePlay = (input: RecapInput, ka: KeyAction): Play | null => {
  const fin = finishOf(input, ka);
  if (!fin) return null;
  const plan = planAction(input, ka);
  const S2 = w2(fin.S), T2 = w2([fin.T[0], fin.T[1]]);
  const T: V3 = [T2[0], Math.max(BALL_R, fin.T[2]), T2[1]];
  const hs = fin.header ? 1.95 : BALL_R;
  const S: V3 = [S2[0], hs, S2[1]];
  const g = unit(sub(T2, S2));
  const { tPass, tRecv, tShot, tEnd } = fin;
  const goal = fin.outcome === "goal";
  const t1 = fin.live + 0.8;
  const recv = w2(fin.recv), A = fin.A ? w2(fin.A) : null;
  const seed = Number(String(ka.id).replace(/\D/g, "")) + ka.minute * 7;

  // ---------------------------------------------------------------- the ball
  const curl = (hash(seed) - 0.5) * 2 * Math.min(1.1, fin.range * 0.045) * (fin.header ? 0.2 : 1);
  const side: XZ = [-g[1], g[0]];
  const dShot = tEnd - tShot;
  const full = dShot / fin.reach; // flight time to the goal line itself
  const loft = fin.header ? 0.1 : Math.min(1.1, fin.range * 0.03) * (T[1] > 0.9 ? 1 : 0.35);
  const fly = (k: number): V3 => {
    const b = 4 * k * (1 - k);
    return [lerp(S[0], T[0], k) + side[0] * curl * b * 0.5, Math.max(BALL_R, lerp(S[1], T[1], k) + loft * b), lerp(S[2], T[2], k) + side[1] * curl * b * 0.5];
  };
  const E = fly(fin.reach);
  const E0 = fly(Math.max(0, fin.reach - 0.03));
  const vEnd: V3 = [0, 1, 2].map((i) => (E[i] - E0[i]) / (0.03 * full)) as V3;
  /** loose ball: launched from p with velocity v, bouncing on the grass */
  const loose = (p: V3, v: V3, t: number, wallX = 1e9): V3 => {
    let [x, y, z] = p, [vx, vy, vz] = v;
    const dt = 1 / 120;
    for (let s = 0; s < t; s += dt) {
      vy -= 9.8 * dt;
      x += vx * dt;
      y += vy * dt;
      z += vz * dt;
      if (y < BALL_R) {
        y = BALL_R;
        vy = Math.abs(vy) > 0.6 ? -vy * 0.55 : 0;
        vx *= vy ? 0.8 : 1 - 1.1 * dt;
        vz *= vy ? 0.8 : 1 - 1.1 * dt;
      }
      if (x > wallX) {
        x = wallX;
        vx *= -0.3;
      }
    }
    return [x, y, z];
  };
  const netX = (y: number) => HL + lerp(2.1, 0.9, clamp(y / GOAL_H)) - BALL_R;
  let hit: NetHit = null;
  let after: (s: number) => V3;
  if (goal) {
    const dx = netX(E[1]) - E[0], tn = dx / Math.max(8, vEnd[0]);
    const N: V3 = [netX(E[1]), clamp(E[1] + vEnd[1] * tn - 0.05, BALL_R, 2.2), clamp(E[2] + vEnd[2] * tn, -3.45, 3.45)];
    hit = { y: N[1], z: N[2], t: tEnd + tn, power: 1 };
    after = (s) => {
      if (s < tn) return [0, 1, 2].map((i) => lerp(E[i], N[i], s / tn)) as V3;
      const u = s - tn;
      if (u < 0.11) return [N[0] + 0.62 * Math.sin((u / 0.11) * Math.PI * 0.5), N[1], N[2]];
      return loose([N[0] + 0.62, N[1], N[2]], [-2.3, 0.4, -N[2] * 0.12], u - 0.11);
    };
  } else if (fin.outcome === "saved") {
    const out = Math.sign(E[2] || 1);
    after = (s) => loose(E, [-2.6, E[1] > 1.3 ? 3.2 : 2.0, out * 6.2], s, HL + 5);
  } else if (fin.outcome === "woodwork") after = (s) => loose(E, [-7, T[1] > 2 ? 4 : 1.2, -vEnd[2] * 0.5 + 1.5 * Math.sign(-E[2])], s);
  else if (fin.outcome === "blocked") after = (s) => loose(E, [-g[0] * 3 + 1, 4.6, -g[1] * 3 + (hash(seed + 3) > 0.5 ? 4 : -4)], s);
  else after = (s) => loose(E, [vEnd[0] * 0.92, vEnd[1] * 0.8 + (T[1] > 2 ? 2 : 0.6), vEnd[2]], s, HL + 5.4);
  const passH = fin.lofted ? clamp(len(A ? sub(recv, A) : [0, 0]) * 0.13, 1.6, 4.4) : 0.12;
  const goalSide = S2[1] >= 0 ? -1 : 1;

  // ---------------------------------------------------------------- the shooter
  const foot = fin.foot === "left" ? -1 : 1;
  const open = fin.header ? 0 : 0.28 * foot;
  const face = turn(g, open); // hips a little open to the target
  const left: XZ = [face[1], -face[0]];
  const root = fin.header ? along(S2, g, -0.42) : along(along(S2, face, -0.43), left, 0.11 * foot);
  const inDir: XZ = len(sub(S2, recv)) > 0.5 ? unit(sub(S2, recv)) : turn(g, clamp((A ? wrap(yawOf(sub(S2, A)) - yawOf(g)) : 0.4) * 0.35, -0.6, 0.6) * -1);
  const approach = fin.penalty ? turn(g, 0.5 * foot) : inDir;
  const kickPath = runInto(root, approach, tShot, fin.penalty ? 4.2 : 5.6, 2.6, 1.7);
  const party0 = tEnd + 0.12;
  const away: XZ = unit([-0.35, S2[1] >= 0 ? 1 : -1]);
  const shooterPath = (t: number): XZ => {
    const p = kickPath(Math.max(t, fin.penalty ? tShot - 1.0 : -9));
    if (!goal || t < party0) return p;
    const u = t - party0;
    return along(p, away, 3.2 * u * u * smooth(0, 0.7, u) + 0);
  };
  const mir = foot < 0;
  const kickClip = (tk: number, power: number, left_: boolean): Clip => ({ t0: tk, tin: 0.34, end: 0.3, tout: 0.22, f: (u, slip) => (left_ ? P.mirror(P.kick(u, power, slip)) : P.kick(u, power, slip)) });
  const shooter: Actor = {
    id: fin.shooter,
    path: shooterPath,
    look: () => [root[0] + face[0] * 12, root[1] + face[1] * 12],
    clips: [fin.header ? { t0: tShot, tin: 0.44, end: 0.45, tout: 0.2, f: (u) => P.header(u) } : kickClip(tShot, clamp(0.72 + fin.range * 0.018, 0.75, 1.08), mir)],
    face: (t) => (t < tShot - 0.45 ? "focus" : t < tShot + 0.12 ? "strain" : goal && !fin.own ? (t < tEnd ? "shock" : "joy") : t < tEnd ? "shock" : "pain"),
  };
  if (goal && !fin.own) shooter.clips.push({ t0: tEnd + 0.1, tin: 0.0, end: 9, tout: 0.1, f: (u) => mixArms(u) });
  else shooter.clips.push({ t0: tEnd + 0.25, tin: 0.0, end: 9, tout: 0.1, f: (u) => P.headInHands(u + 0.3) });

  const ballAtFeet = (t: number): V3 => {
    // dribbling: pushed ahead, caught up again, always in front of the runner
    const p = kickPath(t), k = clamp((t - tRecv) / Math.max(0.01, tShot - tRecv));
    const q = 0.55 + 0.4 * Math.abs(Math.sin(k * Math.PI * Math.max(1, Math.round((tShot - tRecv) / 0.42))));
    const e = smooth(0.8, 1, k);
    const f = along(p, approach, q);
    return [lerp(f[0], S[0], e), BALL_R, lerp(f[1], S[2], e)];
  };
  const recvAt = fin.passer && tShot > tRecv ? ballAtFeet(tRecv) : ([S[0], hs, S[2]] as V3);
  const ball = (t: number): V3 => {
    if (t >= tEnd) return after(t - tEnd);
    if (t >= tShot) return fly((t - tShot) / full);
    if (t >= tRecv) return tShot > tRecv && !fin.setPiece ? ballAtFeet(t) : S;
    if (A) {
      if (t < tPass) {
        const back = unit(sub(recv, A));
        const p = along(A, back, (t - tPass) * 2.2 - Math.max(0, tPass - t - 0.2) * 1.5);
        return [p[0], BALL_R, p[1]];
      }
      const k = (t - tPass) / (tRecv - tPass), e = 1 - Math.pow(1 - k, 1.25);
      return [lerp(A[0], recvAt[0], e), lerp(BALL_R, recvAt[1], e) + passH * 4 * k * (1 - k), lerp(A[1], recvAt[2], e)];
    }
    return S;
  };
  const b2 = (t: number): XZ => {
    const b = ball(t);
    return [b[0], b[2]];
  };

  // ---------------------------------------------------------------- everyone else
  const squad = onPitch(input, plan.minute);
  const def = fin.att === "home" ? squad.away : squad.home;
  const gk: Player | undefined = def.find((p) => p.pos === "GK" && p.id !== fin.shooter);
  const actors: Actor[] = [shooter];
  if (A && fin.passer) {
    const d = unit(sub(recv, A));
    const lk = mirrorFoot(fin.passer);
    const L_: XZ = [d[1], -d[0]];
    const r = along(along(A, d, -0.43), L_, lk ? -0.11 : 0.11);
    actors.push({
      id: fin.passer,
      path: runInto(r, turn(d, 0.25 * goalSide), tPass, 4.4, 2.2, 2.4),
      look: (t) => (t < tPass + 0.5 ? [r[0] + d[0] * 9, r[1] + d[1] * 9] : b2(t)),
      clips: [kickClip(tPass, fin.lofted ? 0.85 : 0.6, lk), ...(goal ? [{ t0: tEnd + 0.18, tin: 0, end: 9, tout: 0, f: (u: number) => P.cheerJump(u, 0.3) }] : [])],
      face: (t) => (t < tPass + 0.2 ? "focus" : goal && t > tEnd ? "joy" : "calm"),
      gaze: true,
    });
  }
  let keeper: string | null = null;
  if (gk) {
    keeper = gk.id;
    const C: XZ = [HL, 0];
    const dg = len(sub(S2, C));
    const off = fin.penalty ? 0.15 : clamp(dg * 0.16, 0.9, 2.8);
    const K = along(C, unit(sub(S2, C)), off);
    // where the ball passes the keeper
    let kk = 1, cross: V3 = T;
    for (let k = 0.3; k <= 1; k += 0.01) {
      const q = fly(k);
      if (q[0] >= K[0] + (fin.outcome === "saved" ? 0.15 : 0.35)) {
        kk = k;
        cross = q;
        break;
      }
    }
    if (fin.outcome === "saved") cross = E;
    const tk = fin.outcome === "saved" ? tEnd : tShot + kk * full;
    const lat = cross[2] - K[1], s = Math.sign(lat || 1), beat = fin.outcome === "saved" ? 0 : 0.5;
    const jump = clamp((cross[1] - 0.3) * 0.36, 0.02, 0.6);
    const ang = clamp(Math.acos(clamp((cross[1] - jump) / P.REACH, -0.05, 0.98)), 0.35, 1.52);
    const need = Math.abs(lat) - P.REACH * Math.sin(ang) - beat;
    const close = Math.abs(lat) < 0.75;
    const start = Math.max(tShot + 0.06, tk - 0.36 + (beat ? 0.07 : 0));
    const rate = clamp(0.36 / Math.max(0.12, tk - start), 1, 2.1);
    const far = fin.outcome === "off_target" && (Math.abs(lat) > 4.6 || cross[1] > 3);
    const act = (setAt: XZ, clip: Clip): Actor => ({
      id: gk.id,
      path: through([[-1, along(K, [0, 1], (recv[1] - K[1]) * 0.06)], [tShot * 0.5, K], [tShot - 0.1, setAt], [t1 + 1, setAt]]),
      look: (t) => (t < tShot ? b2(t) : [S[0], S[2]]),
      ready: 1,
      exact: true,
      clips: [clip],
      face: (t) => (t < tShot + 0.05 ? "focus" : t < tEnd + 0.1 ? "strain" : goal ? "pain" : "roar"),
      gaze: true,
    });
    const turnTo: Clip = { t0: tShot + 0.2, tin: 0.2, end: 1.2, tout: 0.3, f: (u) => P.mixPose(P.set(u), P.pose({ hY: 0.6 * s, cY: 0.3 * s, py: 0.7, lhx: 0.6, rhx: 0.6, lhy: -0.3, rhy: -0.3 }), smooth(0, 0.4, u)) };
    const leap = (t0: number, quick: number, a: number, up: number, out: number, left: boolean): Clip => ({ t0, tin: 0.16, end: 9, tout: 0, f: (u) => { const q = P.dive(u * quick, a, up, out); return left ? q : P.mirror(q); } });
    if (fin.outcome === "saved" || fin.outcome === "blocked" || far) {
      const setAt: XZ = along(K, [0, 1], clamp(need, -0.4, 0.5) * s * 0.3);
      actors.push(act(setAt, far ? turnTo : close ? { t0: tk, tin: 0.3, end: 9, tout: 0, f: (u) => P.smother(u * 1.2, cross[1], lat, false) } : leap(start, rate, ang, jump, clamp(need, -0.6, 1.9), s > 0)));
    } else actors.push(beaten(K));

    /** he is beaten: of many honest tries (a step out of place, a dive that falls short, the wrong way) the plainest one that
     *  leaves clear air between the ball and every part of him */
    function beaten(K: XZ): Actor {
      const f = unit(sub(S2, K)), n: XZ = [f[1], -f[0]]; // his left
      const flight = Array.from({ length: Math.ceil((tEnd + 0.3 - tShot) * 90) }, (_, i) => { const t = tShot + 0.02 + i / 90; return { t, b: ball(t) }; });
      let best: Actor | null = null, room = -9, price = 1e9;
      for (const off of [0, 0.25, 0.5, 0.75, 1, 1.3, 1.6, 2, 2.4])
        for (const short of [0.45, 0.7, 1])
          for (const wrong of [false, true]) {
            const cost = off + (short - 0.45) * 0.8 + (wrong ? (fin!.penalty ? 0.1 : 0.8) : 0);
            if (room >= AIR && cost >= price) continue;
            // the ball in his own frame as it goes by
            const by = (at: XZ) => flight.reduce((a, q) => { const d: XZ = [q.b[0] - at[0], q.b[2] - at[1]], h = d[0] * f[0] + d[1] * f[1]; return h > 0.1 ? { t: q.t, y: q.b[1], lat: d[0] * n[0] + d[1] * n[1] } : a; }, { t: tShot + 0.05, y: 1, lat: 0 });
            const side0 = Math.sign(by(K).lat || 1), at: XZ = along(K, n, -off * side0);
            if (Math.abs(at[1]) > 3.3) continue;
            const q = by(at), way = (Math.sign(q.lat || side0) || 1) * (wrong ? -1 : 1);
            const up = clamp((q.y - 0.3) * 0.36, 0.02, 0.6), tip = wrong ? 1.25 : clamp(Math.acos(clamp((q.y - up) / P.REACH, -0.05, 0.98)), 0.35, 1.52);
            const out = wrong ? 0.5 : clamp(Math.abs(q.lat) - P.REACH * Math.sin(tip) - short, -0.6, 1.9);
            const t0 = Math.max(tShot + 0.06, q.t - 0.29), quick = clamp(0.36 / Math.max(0.12, q.t - t0), 1, 1.7);
            const a = act(at, leap(t0, quick, tip, up, out, way > 0)), e = { a, b: bake(a, -0.6, t1 + 0.5, 1) };
            let air = 9;
            for (const { t, b } of flight) {
              const w = sampleActor(e, t, 0);
              if (Math.hypot(w.x - b[0], w.z - b[2]) > 3.2) continue;
              const p = new THREE.Vector3(...b);
              for (const c of bodyParts(w.x, w.z, w.yaw, w.pose, true).parts) air = Math.min(air, clearance(p, c));
              if (air < 0) break;
            }
            if (room >= AIR ? air >= AIR && cost < price : air >= AIR || air > room) {
              best = a;
              room = air;
              price = cost;
            }
          }
      return best!;
    }
  }
  const taken = new Set(actors.map((a) => a.id));
  const placed = boardAt(input, plan, plan.starts[plan.starts.length - 1]).filter((q) => !taken.has(q.id));
  const mates = (id: string) => input.players.find((x) => x.id === id)!;
  const list = placed.map((q) => {
    const p = mates(q.id);
    let w = w2(q.p);
    const d = sub(S2, w), l = len(d);
    if (p.pos !== "GK") {
      const mine = p.side === fin.att;
      // the nearest ones close in on the box: defenders goal side of the ball, team-mates arriving
      const pull = mine ? 0.25 : 0.42;
      if (l < 34) w = along(w, unit(d), l * pull * smooth(34, 10, l));
      if (!mine && l < 25) w = [Math.max(w[0], S2[0] - 3 + hash(q.id.length + p.number) * 6), w[1]];
      if (fin.penalty) w = [Math.min(w[0], HL - 17.2 - hash(p.number) * 1.6), clamp(w[1], -13, 13)];
    }
    return { id: q.id, p: w };
  });
  const pathStart = shooterPath(0);
  const fixed = [{ a: S2, b: along(T2, g, 1), r: 1.25 }, { a: pathStart, b: S2, r: 1.35 }, ...(A ? [{ a: along(A, unit(sub(recv, A)), -2), b: recv, r: 1.1 }] : []), { a: [HL - 2.5, 0] as XZ, b: [HL, 0] as XZ, r: 2.2 }];
  spread(list, fixed);
  // a defender throws himself at it: on a blocked shot he gets there, otherwise he is a stride late
  const foes = list.filter((q) => mates(q.id).side !== fin.att && mates(q.id).pos !== "GK").sort((a, b) => len(sub(a.p, S2)) - len(sub(b.p, S2)));
  const hero = foes[0]?.id;
  // nobody runs through the man who shoots: the big heads need about a metre and a half between them
  const clear = (f: (t: number) => XZ) => (t: number): XZ => {
    const w = f(t), o = shooterPath(t), d = sub(w, o), l = len(d), R = 1.5;
    if (l >= R * 1.6) return w;
    const away = l > 0.05 ? unit(d) : side;
    return along(o, away, R + (l * l) / (R * 1.6 * R * 1.6) * (R * 0.6));
  };
  for (const q of list) {
    const p = mates(q.id), mine = p.side === fin.att, h = hash(p.number * 3.7 + (mine ? 0 : 50));
    const isHero = q.id === hero && !fin.penalty && !fin.setPiece;
    const run: XZ = mine ? unit([1, (h - 0.5) * 0.9]) : unit([0.9, -Math.sign(q.p[1] || 1) * 0.35]);
    const v = fin.setPiece ? 0.2 : (p.pos === "GK" ? 0.3 : 1.6 + h * 2.4) * smooth(45, 18, len(sub(q.p, S2)));
    let end = q.p, clips: Clip[] = [], start = along(end, run, -v * tShot);
    if (isHero && fin.outcome === "blocked") {
      end = along([E[0], E[2]], g, 0.3);
      start = along(end, turn(g, 0.8 * goalSide), 4);
      clips = [{ t0: tEnd, tin: 0.25, end: 0.5, tout: 0.2, f: (u) => P.block(u) }];
    } else if (isHero) {
      const across = along(along(S2, g, 1.5), side, 1.25 * (len(sub(along(S2, side, 2), q.p)) < len(sub(along(S2, side, -2), q.p)) ? 1 : -1));
      const dir = unit(sub(across, q.p));
      end = across;
      start = along(across, dir, -Math.min(6.5, 1.5 + 4.6 * tShot));
      if (!fin.header) clips = [{ t0: tShot - 0.02, tin: 0.22, end: 1.6, tout: 0.4, f: (u) => P.slide(u) }];
    }
    const tStop = isHero ? tShot + 0.05 : tShot + 0.5;
    const glide = isHero ? along(end, unit(sub(end, start)), 0.9) : along(end, run, v * 0.5);
    const dv = len(sub(glide, start)) / (tStop + 0.35);
    void dv;
    if (goal && mine) clips = [...clips, { t0: tEnd + 0.15 + h * 0.35, tin: 0, end: 9, tout: 0, f: (u) => P.cheerJump(u, h) }];
    if (goal && !mine) clips = [...clips, { t0: tEnd + 0.4 + h * 0.4, tin: 0, end: 9, tout: 0, f: (u) => (h > 0.5 ? P.headInHands(u) : P.slump(u)) }];
    const from: XZ = along(start, unit(sub(start, end)), 0.001);
    actors.push({
      id: q.id,
      path: clear(isHero ? through([[-1, along(start, unit(sub(end, start)), -4.4)], [0, start], [tShot, end], [tShot + 0.55, glide], [tShot + 2, glide]]) : through([[-1, along(from, run, -v)], [0, from], [tShot, end], [tShot + 0.9, along(end, run, v * 0.45)], [tShot + 9, along(end, run, v * 0.45)]])),
      look: b2,
      clips,
      ready: mine ? 0.15 : 0.45,
      face: (t) => (t < tShot ? "focus" : t < tEnd ? "shock" : goal ? (mine ? "joy" : "sad") : mine ? "sad" : "calm"),
      gaze: true,
    });
  }
  const T0 = -0.6;
  return { fin, ids: actors.map((a) => a.id), actors: Object.fromEntries(actors.map((a, i) => [a.id, { a, b: bake(a, T0, t1 + 0.5, i + seed) }])), ball, hit, S, goalDir: g, target: T, keeper, t1 };
};
export const mirrorFoot = (id: string) => [...id].reduce((a, c) => a + c.charCodeAt(0), 0) % 4 === 0;
/** wheeling away: arms going up while the legs still run */
const mixArms = (u: number): Pose => {
  const p = P.move(Math.min(5, 1 + u * 6), u * 2.4, u);
  const k = smooth(0, 0.25, u), c = P.cheerJump(0.2, 0);
  for (const n of ["lhx", "lhy", "lhz", "rhx", "rhy", "rhz", "elbowUp"] as const) p[P.I[n]] = lerp(p[P.I[n]], c[P.I[n]], k);
  p[P.I.hX] = -0.2;
  return p;
};

export type Placed = { x: number; y: number; z: number; yaw: number; pose: Pose; face: string; gaze: [number, number] };
export const sampleActor = (e: { a: Actor; b: Baked }, t: number, seed: number, ball?: V3): Placed => {
  const { a, b } = e;
  const q = clamp((t - b.t0) * HZ, 0, b.x.length - 1.001), i = Math.floor(q), k = q - i;
  const v = at(b.v, i, k), yaw = b.yaw[i] + wrap(b.yaw[Math.min(b.yaw.length - 1, i + 1)] - b.yaw[i]) * k;
  const poseAt = (lag: number) => {
    const tt = t - lag;
    let q = P.move(v, at(b.ph, i, k) - (lag * v) / P.strideLen(v), tt, at(b.dir, i, k), seed, (a.ready ?? 0) * smooth(2.5, 0.5, v));
    for (const c of a.clips) {
      const u = tt - c.t0;
      const r = c.tin > 0 ? Math.max(0.12, c.tin * 0.65) : 0.32;
      const w = u < -c.tin ? 0 : u < -c.tin + r ? smooth(-c.tin - 0.001, -c.tin + r, u) : u < c.end ? 1 : 1 - smooth(c.end, c.end + c.tout, u);
      if (w > 0) {
        const j = clamp((c.t0 - b.t0) * HZ, 0, b.s.length - 1);
        q = P.mixPose(q, c.f(u, at(b.s, i, k) - b.s[Math.floor(j)]), w);
      }
    }
    return q;
  };
  // no corners: every pose is the mean of the tenth of a second around it, narrower at the moment a foot or a hand meets the
  // ball. Follow-through: hips lead, chest, arms and head arrive a moment later. A diving keeper needs his hands on time
  const hit = Math.max(0, ...a.clips.map((c) => (c.tin > 0 ? 1 - smooth(0.02, 0.12, Math.abs(t - c.t0)) : 0)));
  const step = 0.03, n0 = 3, n1 = a.exact ? 3 : 6;
  const near: Pose[] = [];
  for (let j = -n0; j <= n1; j++) near.push(poseAt(j * step));
  const around = (lag: number) => P.meanPose(near, near.map((_, j) => { const d = ((j - n0) * step - lag) / lerp(0.036, 0.014, hit); return Math.exp(-0.5 * d * d); }));
  const pose = around(0);
  if (!a.exact) {
    const late = around(0.045), last = around(0.075);
    for (const n of ["cX", "cY", "cZ"] as const) pose[P.I[n]] = lerp(pose[P.I[n]], late[P.I[n]], 0.8);
    for (const n of ["lhx", "lhy", "lhz", "rhx", "rhy", "rhz", "elbowUp"] as const) pose[P.I[n]] = late[P.I[n]];
    for (const n of ["hX", "hY", "hZ"] as const) pose[P.I[n]] = last[P.I[n]];
  }
  const x = at(b.x, i, k), z = at(b.z, i, k);
  let gaze: [number, number] = [0, 0];
  if (ball && a.gaze) {
    // eyes lead, the head follows part of the way
    const d = wrap(yawOf([ball[0] - x, ball[2] - z]) - yaw);
    const e2 = Math.atan2(ball[1] - 1.5, Math.hypot(ball[0] - x, ball[2] - z));
    gaze = [clamp(d * 1.2, -1, 1), clamp(e2 * 1.6, -1, 1)];
    if (Math.abs(d) < 2.2) pose[P.I.hY] += clamp(d, -0.9, 0.9) * 0.6 - pose[P.I.cY] * 0.3;
  }
  return { x, y: 0, z, yaw, pose, face: a.face(t), gaze };
};
