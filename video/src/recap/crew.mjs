// Where all 22 players are at every moment of a move, on the tactics board and at the start of the 3D finish.
//
// Event data says where the ball and the man on it are; everyone else is unknown. The gaps are filled with real
// football: the recorded attack (movement.mjs, 102 attacks, all 22 players tracked) whose ball travelled most like ours
// lends its players' movement, man for man by position. A small network, fitted on the same matches, says where a man
// with this position stands for a given ball, and moves the borrowed runs to where our ball is. Then the known
// positions are pinned: a player passes through every place where the data saw him, and the correction fades with time.
// A move that starts with a corner or a free kick into the box starts from a recorded one of those: there the men stand
// where the set piece puts them, not where their position does.
// Last, nobody moves faster or turns harder than a footballer can. No randomness, no clock: same input, same movement.
import { MOVES } from "./movement.mjs";

const L = 105, W = 68, HZ = 10;
const VMAX = 8.2, AMAX = 5, SLACK = 0.5;
const LIFE = 0.8; // how much of the borrowed run is kept on top of the usual place
const cl = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const mix = (a, b, k) => a + (b - a) * k;

// ------------------------------------------------------------------ the recorded attacks
let CLIPS = null;
const clips = () => {
  if (CLIPS) return CLIPS;
  const bin = atob(MOVES.data), u = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
  const v = new Int16Array(u.buffer), n = MOVES.steps, per = 44 + n * 46;
  CLIPS = [];
  for (let c = 0; c < MOVES.n + MOVES.sets; c++) CLIPS.push(v.subarray(c * per, (c + 1) * per));
  return CLIPS;
};
/** who: 0 the ball, 1 to 11 the attackers (1 their keeper), 12 to 22 the defenders (12 the keeper); s seconds into the clip */
const clipAt = (c, who, s, my) => {
  const n = MOVES.steps, q = cl(s * MOVES.hz, 0, n - 1.001), i = Math.floor(q), k = q - i, o = 44 + (i * 23 + who) * 2, p = o + 46;
  const x = mix(c[o], c[p], k) / MOVES.scale, y = mix(c[o + 1], c[p + 1], k) / MOVES.scale;
  return [x, my ? W - y : y];
};
const clipSlot = (c, who, my) => {
  const o = (who - 1) * 2, y = c[o + 1] / MOVES.scale;
  // a defender's slot is kept in his own attacking frame, so for him the mirror is the same flip
  return [c[o] / MOVES.scale, my ? W - y : y];
};
/** the usual place of a man with this slot: all in his own attacking frame, ball at now, -1.2, -3 and +1 seconds */
const usual = (slot, gk, balls, own) => {
  let a = [(slot[0] - 50) / 25, (slot[1] - 34) / 20, gk ? 1 : 0, ...balls.flatMap((b) => [(b[0] - 52.5) / 26, (b[1] - 34) / 17]), own ? 1 : -1];
  const { w, b } = MOVES.net;
  for (let l = 0; l < w.length; l++) a = w[l].map((row, j) => { let s = b[l][j]; for (let i = 0; i < row.length; i++) s += row[i] * a[i]; return l < w.length - 1 ? Math.tanh(s) : s; });
  return [slot[0] + a[0] * 10, slot[1] + a[1] * 10];
};
const AHEAD = [0, -1.2, -3, 1];

// ------------------------------------------------------------------ small tools on tracks (arrays of [x, y] at HZ)
const gauss = (tr, sd) => {
  const r = Math.ceil(sd * 2.5), k = [];
  let sum = 0;
  for (let i = -r; i <= r; i++) { k.push(Math.exp(-(i * i) / (2 * sd * sd))); sum += k[k.length - 1]; }
  return tr.map((_, i) => {
    let x = 0, y = 0;
    for (let j = -r; j <= r; j++) {
      // past the ends the track goes on as it was going
      const q = i + j, n = tr.length - 1, a = q < 0 ? [2 * tr[0][0] - tr[Math.min(n, -q)][0], 2 * tr[0][1] - tr[Math.min(n, -q)][1]] : q > n ? [2 * tr[n][0] - tr[Math.max(0, 2 * n - q)][0], 2 * tr[n][1] - tr[Math.max(0, 2 * n - q)][1]] : tr[q];
      x += a[0] * k[j + r]; y += a[1] * k[j + r];
    }
    return [x / sum, y / sum];
  });
};
/** weights that make a smooth correction pass through every pinned point */
const pull = (pins, base) => {
  const ker = (d) => 0.75 * Math.exp(-(d * d) / (2 * 6 * 6)) + 0.25 * Math.exp(-(d * d) / (2 * 1.6 * 1.6)), n = pins.length;
  if (!n) return () => [0, 0];
  const M = pins.map((p, i) => [...pins.map((q, j) => ker(p.t - q.t) + (i === j ? 0.004 : 0)), p.p[0] - base(p.t)[0], p.p[1] - base(p.t)[1]]);
  for (let i = 0; i < n; i++) {
    let m = i;
    for (let j = i + 1; j < n; j++) if (Math.abs(M[j][i]) > Math.abs(M[m][i])) m = j;
    [M[i], M[m]] = [M[m], M[i]];
    for (let j = 0; j < n; j++) if (j !== i) { const f = M[j][i] / M[i][i]; for (let k = i; k < n + 2; k++) M[j][k] -= f * M[i][k]; }
  }
  const wx = M.map((r, i) => r[n] / r[i]), wy = M.map((r, i) => r[n + 1] / r[i]);
  return (t) => { let x = 0, y = 0; for (let i = 0; i < n; i++) { const k = ker(t - pins[i].t); x += k * wx[i]; y += k * wy[i]; } return [x, y]; };
};
/** no step longer than a sprint and no kick in the pace; a pinned point may give way by a foot's length, no more */
const human = (tr, held, rate) => {
  const step = (VMAX * rate) / HZ, acc = (AMAX * rate * rate) / HZ / HZ, n = tr.length;
  for (let it = 0; it < 120; it++) {
    for (let i = 1; i < n - 1; i++) {
      const dx = tr[i - 1][0] - 2 * tr[i][0] + tr[i + 1][0], dy = tr[i - 1][1] - 2 * tr[i][1] + tr[i + 1][1], a = Math.hypot(dx, dy);
      if (a > acc) { const k = (0.5 * (a - acc)) / a; tr[i][0] += dx * k; tr[i][1] += dy * k; }
    }
    for (let i = 0; i < n - 1; i++) {
      const dx = tr[i + 1][0] - tr[i][0], dy = tr[i + 1][1] - tr[i][1], d = Math.hypot(dx, dy);
      if (d <= step) continue;
      const k = (0.5 * (d - step)) / d;
      tr[i][0] += dx * k; tr[i][1] += dy * k; tr[i + 1][0] -= dx * k; tr[i + 1][1] -= dy * k;
    }
    for (const h of held) {
      const dx = tr[h.i][0] - h.p[0], dy = tr[h.i][1] - h.p[1], d = Math.hypot(dx, dy);
      if (d > SLACK) { tr[h.i][0] = h.p[0] + (dx * SLACK) / d; tr[h.i][1] = h.p[1] + (dy * SLACK) / d; }
    }
  }
  return tr;
};

/**
 * Tracks for everybody. `men`: { id, att, gk, slot } with the slot in his own team's attacking frame; `pins`: { id, t, p } the
 * known positions; `ball(t)`: [x, y]. Positions are in the frame of the attack, times in clip seconds; `rate` is
 * how much faster than the match the clip runs.
 * Returns { at(id, t) }.
 */
export const crew = ({ men, pins, ball, t0, t1, rate = 1, kick = null }) => {
  const span = t1 - t0, n = Math.ceil(span * HZ) + 1, len = (MOVES.steps - 1) / MOVES.hz, T = (i) => t0 + i / HZ;
  const inOwn = (p, att) => (att ? p : [L - p[0], W - p[1]]);
  // ---- the recorded attack whose ball did most the same
  const probe = [];
  for (let t = t0; t <= t1 + 1e-6; t += 0.5) probe.push([t - t0, ball(t)]);
  let best = null;
  clips().slice(0, MOVES.n).forEach((c) => {
    for (const my of [false, true])
      for (let s = 0; s <= Math.max(0, len - span * rate); s += 0.5) {
        let e = 0;
        for (const [u, b] of probe) { const q = clipAt(c, 0, s + u * rate, my); e += Math.hypot(q[0] - b[0], (q[1] - b[1]) * 0.8) ** 1.5; }
        if (!best || e < best.e) best = { e, c, my, s };
      }
  });
  const { c, my, s } = best, bc = (t) => clipAt(c, 0, s + (t - t0) * rate, my);
  const model = (slot, gk, att, b, t) => inOwn(usual(slot, gk, AHEAD.map((d) => inOwn(b(cl(t + d / rate, t0, t1)), att)), att), att);
  // ---- a set piece: the recorded one struck from the most similar place, to the most similar place
  let set = null;
  if (kick != null)
    clips().slice(MOVES.n).forEach((c) => {
      for (const my of [false, true]) {
        const far = (u) => { const q = clipAt(c, 0, MOVES.kick + u * rate, my), b = ball(cl(kick + u, t0, t1)); return Math.hypot(q[0] - b[0], q[1] - b[1]); };
        const e = far(-0.1) + 0.5 * far(1.3);
        if (!set || e < set.e) set = { e, c, my, s: MOVES.kick - (kick - t0) * rate };
      }
    });
  /** how much of the set piece still holds at t: the teams are back in their usual shape some 10 s after the kick */
  const still = (t) => { const k = cl(((t - kick) * rate - 4) / 6); return 1 - k * k * (3 - 2 * k); };
  /** until the kick the other team keeps the 9.15 m the laws ask for */
  const clearOf = (p, t, att) => {
    const b = ball(cl(Math.min(t, kick), t0, t1)), d = Math.hypot(p[0] - b[0], p[1] - b[1]), k = 1 - cl((t - kick) * rate - 0.2);
    if (att || k <= 0 || d >= 9.6) return p;
    // away from the ball, and never over the goal line
    const u = d > 0.5 ? [(p[0] - b[0]) / d, (p[1] - b[1]) / d] : [0, b[1] < W / 2 ? 1 : -1], q = [b[0] + u[0] * 9.6, b[1] + u[1] * 9.6];
    return [mix(p[0], cl(q[0], 1.2, L - 1.2), k), mix(p[1], cl(q[1], 1.2, W - 1.2), k)];
  };
  // ---- who plays whom: same line and side of the team, and near where we know him to be
  const tr = {}, byId = Object.fromEntries(men.map((m) => [m.id, m])), mine = (id) => pins.filter((p) => p.id === id).sort((a, b) => a.t - b.t);
  for (const att of [true, false]) {
    const team = men.filter((m) => m.att === att), first = att ? 1 : 12, keeper = team.find((m) => m.gk), out = team.filter((m) => m !== keeper);
    const first11 = Array.from({ length: 10 }, (_, j) => first + 1 + j);
    /** the best share-out of the ten recorded men among ours: cost[i][j] for our man i as recorded man j */
    const share = (cost) => {
      const who = out.map((_, i) => i % 10);
      for (let go = true, k = 0; go && k < 60; k++) {
        go = false;
        for (let i = 0; i < out.length; i++) for (let j = i + 1; j < out.length; j++) if (cost[i][who[j]] + cost[j][who[i]] < cost[i][who[i]] + cost[j][who[j]] - 1e-6) { [who[i], who[j]] = [who[j], who[i]]; go = true; }
      }
      return who;
    };
    const miss = (ps, f) => ps.reduce((e, p) => { const q = f(p.t); return e + (Math.hypot(q[0] - p.p[0], q[1] - p.p[1]) * 0.7) / ps.length; }, 0);
    const base = (m, who) => {
      const cs = clipSlot(c, who, my), g = who === first;
      return (t) => {
        const r = clipAt(c, who, s + (t - t0) * rate, my), a = model(m.slot, m.gk, att, ball, t), b = model(cs, g, att, bc, t);
        return [a, [r[0] - b[0], r[1] - b[1]]];
      };
    };
    /** where our man usually stands for this ball, and on top of it the run of the man he borrows from */
    const carried = (m, who) => {
      const f = base(m, who), all = Array.from({ length: n }, (_, i) => f(T(i))), g = gauss(all.map((q) => q[0]), 5 / rate);
      return (t) => { const i = cl(Math.round((t - t0) * HZ), 0, n - 1); return [g[i][0] + LIFE * all[i][1][0], g[i][1] + LIFE * all[i][1][1]]; };
    };
    const near = (c, my, m, w) => { const cs = clipSlot(c, w, my); return Math.hypot(cs[0] - m.slot[0], cs[1] - m.slot[1]); };
    const who = share(out.map((m) => first11.map((w) => near(c, my, m, w) + miss(mine(m.id), carried(m, w)))));
    const spot = (w) => (t) => clipAt(set.c, w, set.s + (t - t0) * rate, set.my);
    const role = set && share(out.map((m) => first11.map((w) => 0.6 * near(set.c, set.my, m, w) + 2 * miss(mine(m.id).filter((p) => p.t < kick + 4), spot(w)))));
    for (const m of team) {
      const i = out.indexOf(m), run = carried(m, m === keeper ? first : first11[who[i]]), from = set && spot(m === keeper ? first : first11[role[i]]);
      const f = from ? (t) => { const a = run(t), b = from(t), k = still(t); return clearOf([mix(a[0], b[0], k), mix(a[1], b[1], k)], t, att); } : run;
      const ps = mine(m.id), fix = pull(ps, f);
      tr[m.id] = gauss(Array.from({ length: n }, (_, i) => { const q = f(T(i)), d = fix(T(i)); return [q[0] + d[0], q[1] + d[1]]; }), 2);
    }
  }
  // ---- pins exact, and room between men: two pucks never lie on each other
  const held = Object.fromEntries(men.map((m) => [m.id, mine(m.id).map((p) => ({ i: Math.round((p.t - t0) * HZ), p: p.p })).filter((h) => h.i >= 0 && h.i < n)]));
  const inside = (q) => [cl(q[0], 1.2, L - 1.2), cl(q[1], 1.2, W - 1.2)];
  // the touchline is soft: a run that would leave the pitch bends along it
  const bend = (v, hi) => { const e = 4; return v < e ? 1.2 + (e - 1.2) * Math.exp((v - e) / (e - 1.2)) : v > hi - e ? hi - 1.2 - (e - 1.2) * Math.exp((hi - e - v) / (e - 1.2)) : v; };
  for (const m of men) tr[m.id] = human(tr[m.id].map((q) => [bend(q[0], L), bend(q[1], W)]), held[m.id], rate);
  const GAP = 4.2;
  const close = Object.fromEntries(men.map((m) => [m.id, Array.from({ length: n }, (_, i) => mine(m.id).some((p) => Math.abs(p.t - T(i)) < 0.8))]));
  for (let round = 0; round < 12; round++) {
    const push = Object.fromEntries(men.map((m) => [m.id, Array.from({ length: n }, () => [0, 0])]));
    for (let a = 0; a < men.length; a++)
      for (let b = a + 1; b < men.length; b++) {
        const A = tr[men[a].id], B = tr[men[b].id], rel = A.map((q, i) => [B[i][0] - q[0], B[i][1] - q[1]]);
        if (!rel.some((q) => q[0] * q[0] + q[1] * q[1] < GAP * GAP)) continue;
        // one steady side to pass each other on, or two men who cross would be pushed both ways
        const way = gauss(rel, 7), ca = close[men[a].id], cb = close[men[b].id], pa = push[men[a].id], pb = push[men[b].id];
        // two men who run past each other along the touchline: the free one passes on the inside
        const cross = (i) => { const p = rel[Math.max(0, i - 6)][0], q = rel[Math.min(n - 1, i + 6)][0]; return p * q < 0; };
        for (let i = 0; i < n; i++) {
          const edge = Math.min(A[i][1], W - A[i][1], B[i][1], W - B[i][1]) < 6;
          if (edge && cross(i) && Math.hypot(rel[i][0], rel[i][1]) < GAP + 1) {
            const inn = A[i][1] < W / 2 ? 1 : -1, bIn = cb[i] ? false : ca[i] ? true : (way[i][1] * inn >= 0), y = rel[i][1] * inn * (bIn ? 1 : -1), k = Math.max(0, GAP - y) * 0.6;
            (bIn ? pb : pa)[i][1] += inn * k;
            continue;
          }
          const d = Math.hypot(rel[i][0], rel[i][1]), l = Math.hypot(way[i][0], way[i][1]);
          if (d >= GAP) continue;
          const wall = Math.min(A[i][1], W - A[i][1]) < 4 && !cross(i), u = l > 0.2 && !wall ? [way[i][0] / l, way[i][1] / l] : wall ? [rel[i][0] < 0 ? -1 : 1, 0] : [0, 1], along = rel[i][0] * u[0] + rel[i][1] * u[1], k = Math.min(GAP, Math.max(0, GAP - along)) * 0.8, wa = ca[i] ? (cb[i] ? 0.5 : 0) : cb[i] ? 1 : 0.5;
          pa[i][0] -= u[0] * k * wa; pa[i][1] -= u[1] * k * wa; pb[i][0] += u[0] * k * (1 - wa); pb[i][1] += u[1] * k * (1 - wa);
        }
      }
    for (const m of men) {
      const g = gauss(push[m.id], 4);
      tr[m.id] = human(tr[m.id].map((q, i) => inside([q[0] + g[i][0], q[1] + g[i][1]])), held[m.id], rate);
    }
  }
  for (const m of men) tr[m.id] = gauss(tr[m.id], 1.4);
  for (const m of men) tr[m.id] = tr[m.id].map((q) => [cl(q[0], 0.3, L - 0.3), cl(q[1], 0.3, W - 0.3)]);
  return {
    clip: best,
    at: (id, t) => {
      const a = tr[id];
      if (!a || !byId[id]) return null;
      // a curve through the points, so a puck never jerks between two of them
      const q = cl((t - t0) * HZ, 0, n - 1.001), i = Math.floor(q), k = q - i, P = (j) => a[cl(j, 0, n - 1)];
      const h = (d) => { const p0 = P(i - 1)[d], p1 = P(i)[d], p2 = P(i + 1)[d], p3 = P(i + 2)[d]; return p1 + 0.5 * k * (p2 - p0 + k * (2 * p0 - 5 * p1 + 4 * p2 - p3 + k * (3 * (p1 - p2) + p3 - p0))); };
      return [h(0), h(1)];
    },
  };
};
