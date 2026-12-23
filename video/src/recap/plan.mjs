// The motion planner and the video timeline: plain JavaScript so the render (Remotion) and the command-line tools
// (tools/timeline.mjs, tools/tts.py through it) share one source of truth for every time in the video.
// Types: plan.d.mts. Everything here is a pure function of the input: no Math.random, no Date.
//
// Coordinates are pitch metres, 0..105 along the length, 0..68 across. Inside a plan the attacking team of the key
// action always attacks toward x = 105 (left to right on the wide camera, up the screen on the vertical one); rows of
// the other team are mirrored. `match.coords` says how actions.json is stored:
//   "attacking" (default, WhoScored style): each row in its own team's attacking direction
//   "home": one fixed frame, the home team attacking toward x = 105
// y grows toward the attacker's LEFT (Opta and StatsBomb alike once in that frame): anything that draws a plan has to put
// larger y on the left of a player running toward x = 105, or every move comes out mirrored.

export const L = 105, W = 68;
export const FPS = 30;
const cl = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const ease = (x) => { const t = cl(x); return t * t * (3 - 2 * t); };
const mix = (a, b, k) => a + (b - a) * k;
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const flip = (p) => [L - p[0], W - p[1]];

// ------------------------------------------------------------------ action kinds
/** map a raw actions.json `kind` onto the five ways the board animates an event */
export const motionKind = (kind) => {
  const k = String(kind || "").toLowerCase();
  if (/save|keeper|claim|punch/.test(k)) return "save";
  if (/shot|goal|miss|post|attempt/.test(k)) return "shot";
  if (/carry|dribble|take.?on/.test(k)) return "carry";
  if (/pass|cross|corner|free.?kick|throw|goal.?kick|chip|through/.test(k)) return "pass";
  return "duel"; // tackle, interception, clearance, block, recovery, foul, aerial ...
};
const isGoalRow = (r) => r.goal === true || /^goal$/i.test(String(r.kind || "")) || r.outcome === "goal";

// ------------------------------------------------------------------ frames of reference
const frameRow = (input, row, att) => {
  const mode = input.match.coords || "attacking";
  const own = mode === "attacking" ? row.side === att : att === "home";
  const f = (p) => (own ? p : flip(p));
  const p0 = f([row.x, row.y]);
  const hasEnd = row.end_x != null && row.end_y != null;
  const p1 = hasEnd ? f([row.end_x, row.end_y]) : null;
  return { p0, p1 };
};
/**
 * The rows of a key action's chain, in order. The provider files an own goal under the man who scored it, on the wrong side:
 * here it becomes a shot of the team it counts for, at the end they attack, still struck by him.
 */
const rowsOf = (input, ka) =>
  ka.chain.map((id) => input.actions.find((r) => String(r.id) === String(id))).filter(Boolean).map((r) => {
    if (!r.own_goal) return r;
    const near = (input.match.coords || "attacking") !== "attacking" || r.x >= L / 2;
    const [x, y] = near ? [r.x, r.y] : flip([r.x, r.y]);
    return { ...r, kind: "shot", side: r.side === "home" ? "away" : "home", x, y, end_x: null, end_y: null, goal: true, outcome: "goal", goal_u: cl((y - W / 2) / 12, -0.7, 0.7), goal_z: 0.12, penalty: false, restart: undefined };
  });
/** players on the pitch at `minute`: those with a formation slot whose `on` span covers it, at most 11 a side */
export const onPitch = (input, minute) => {
  const out = { home: [], away: [] };
  for (const p of input.players) {
    if (!p.slot) continue;
    const [a, b] = p.on || [0, 999];
    if (minute >= a && minute < b && out[p.side].length < 11) out[p.side].push(p);
  }
  return out;
};
const slotIn = (p, att) => (p.side === att ? p.slot : flip(p.slot));

// ------------------------------------------------------------------ one key action -> a motion plan
const LEAD = 0.65; // push-in before the first touch
/**
 * Turn one key action (recap.key_actions[i]) into keyframes: ball segments, puck keys for the players in the chain,
 * the list of pucks on the board, and the clip length. Off-ball pucks are not keyed: offball() places them from
 * their formation slot and the ball, which reads as a coach's board, not as tracking data.
 */
export const planAction = (input, ka) => {
  const rows = rowsOf(input, ka);
  if (!rows.length) throw new Error(`key action ${ka.id}: no chain rows found in actions`);
  // the clip attacks with the team that had the ball when the chain began (a save or a tackle ends the other team's attack)
  const att = rows[0].side;
  const ev = rows.map((r) => ({ row: r, kind: motionKind(r.kind), ...frameRow(input, r, att) }));
  const ball = []; // { t0, t1, a, b, arc, kind }
  const keys = {}; // player id -> [{ t, p }]
  const key = (id, t, p) => { if (id == null) return; (keys[id] = keys[id] || []).push({ t, p }); };
  const starts = []; // clip time at which each chain row begins
  let t = LEAD, prev = ev[0].p0, goalAt = null, shotEnd = null;
  ev.forEach((e, i) => {
    starts.push(t);
    const r = e.row;
    const nxt = ev[i + 1];
    if (dist(prev, e.p0) > 1.5) {
      // the ball runs on to where the next touch is: the player meets it there
      const d = cl(dist(prev, e.p0) / 14, 0.2, 0.8);
      ball.push({ t0: t, t1: t + d, a: prev, b: e.p0, arc: 0, kind: "roll" });
      t += d;
    }
    let end = e.p1 || e.p0, d = 0.45, arc = 0;
    if (e.kind === "pass") {
      const m = dist(e.p0, end);
      d = cl(0.4 + m / 45, 0.4, 1.2);
      arc = m > 28 ? Math.min(8, m * 0.18) : m > 15 ? 1 : 0.3;
    } else if (e.kind === "carry") {
      d = cl(dist(e.p0, end) / 9, 0.5, 2.2);
    } else if (e.kind === "shot") {
      const goal = isGoalRow(r);
      if (!e.p1 || goal) end = [goal ? L + 1.4 : L, cl(e.p1 ? e.p1[1] : W / 2, 30.8, 37.2)];
      const m = dist(e.p0, end);
      d = cl(0.3 + m / 60, 0.35, 0.7);
      arc = goal ? 1.6 : 1.0;
      if (goal) goalAt = t + d;
      shotEnd = end;
    } else if (e.kind === "save") {
      end = e.p1 || e.p0;
      d = 0.4;
    } else {
      end = e.p1 || e.p0;
      d = 0.45;
    }
    key(r.player, t, e.p0);
    if (e.kind === "carry") key(r.player, t + d, end);
    if (e.kind === "save") key(r.player, t + d * 0.6, end);
    ball.push({ t0: t, t1: t + d, a: e.p0, b: end, arc, kind: e.kind });
    if (e.kind === "pass" && nxt && nxt.row.side === r.side && nxt.row.player !== r.player) key(nxt.row.player, t + d, end);
    // real gaps between touches are kept short: a quarter of the real pause, 0.08 to 0.5 s
    const realGap = nxt ? (nxt.row.t ?? 0) - (r.t ?? 0) : 0;
    const hold = nxt ? cl(realGap * 0.25 - d * 0.25, 0.08, 0.5) : 0;
    t += d + hold;
    prev = end;
  });
  const out = goalAt != null ? 2.2 : 1.3;
  const dur = t + out;
  const minute = ka.minute ?? rows[0].minute ?? 0;
  const squad = onPitch(input, minute);
  const pucks = [...squad.home, ...squad.away].map((p) => p.id);
  for (const r of rows) if (r.player != null && !pucks.includes(r.player)) pucks.push(r.player);
  for (const id of Object.keys(keys)) keys[id].sort((a, b) => a.t - b.t);
  const scorer = goalAt != null ? rows.filter((r) => motionKind(r.kind) === "shot").pop()?.player ?? ka.player : null;
  return { id: ka.id, att, dur, lead: LEAD, ball, keys, pucks, goalAt, shotEnd, scorer, minute, starts };
};

// ------------------------------------------------------------------ sampling a plan
/** the ball at clip time t: [x, y, z] in metres (z is height) */
export const ballAt = (plan, t) => {
  const s = plan.ball;
  if (t <= s[0].t0) return [...s[0].a, 0];
  for (let i = 0; i < s.length; i++) {
    const g = s[i];
    if (t < g.t0) return [...s[i - 1].b, 0];
    if (t <= g.t1) {
      const k = cl((t - g.t0) / (g.t1 - g.t0 || 1));
      const kp = g.kind === "pass" || g.kind === "shot" ? 1 - Math.pow(1 - k, 1.5) : ease(k);
      return [mix(g.a[0], g.b[0], kp), mix(g.a[1], g.b[1], kp), g.arc * 4 * k * (1 - k)];
    }
  }
  return [...s[s.length - 1].b, 0];
};
const ballSoft = (plan, t) => {
  const a = ballAt(plan, t - 0.5), b = ballAt(plan, t), c = ballAt(plan, t + 0.5);
  return [(a[0] + 2 * b[0] + c[0]) / 4, (a[1] + 2 * b[1] + c[1]) / 4];
};
/** a player who is not on the ball: formation slot moved with the ball (block shift 40-45 %, ball-side shift 22 %) */
export const offball = (input, plan, p, t) => {
  const s = slotIn(p, plan.att);
  const b = ballSoft(plan, t);
  const gk = p.pos === "GK";
  const kx = gk ? 0.08 : p.side === plan.att ? 0.45 : 0.4;
  const ky = gk ? 0.15 : 0.22;
  return [cl(s[0] + (b[0] - L / 2) * kx, 1.5, L - 1.5), cl(s[1] + (b[1] - W / 2) * ky, 1.5, W - 1.5)];
};
/** any puck at clip time t; `on` is true while the player is part of the chain (keyed) */
export const puckAt = (input, plan, id, t) => {
  const p = input.players.find((x) => x.id === id);
  const ks = plan.keys[id];
  const free = p && p.slot ? offball(input, plan, p, t) : ks ? ks[0].p : [L / 2, W / 2];
  if (!ks) return { p: free, on: false };
  const RUN = 1.2;
  if (t <= ks[0].t) {
    const k = ease((t - (ks[0].t - RUN)) / RUN);
    return { p: [mix(free[0], ks[0].p[0], k), mix(free[1], ks[0].p[1], k)], on: k > 0 };
  }
  for (let i = 0; i < ks.length - 1; i++) {
    const a = ks[i], b = ks[i + 1];
    if (t <= b.t) {
      const k = ease((t - a.t) / (b.t - a.t || 1));
      return { p: [mix(a.p[0], b.p[0], k), mix(a.p[1], b.p[1], k)], on: true };
    }
  }
  const z = ks[ks.length - 1];
  const k = ease((t - z.t) / 3) * 0.35; // after the last touch the player drifts a little back into shape
  return { p: [mix(z.p[0], free[0], k), mix(z.p[1], free[1], k)], on: true };
};
/** every puck on the board at t, pushed apart so no two overlap (a puck is 3 m wide at 1:100) */
export const boardAt = (input, plan, t, minGap = 3.4) => {
  const ps = plan.pucks.map((id) => ({ id, ...puckAt(input, plan, id, t) }));
  for (let it = 0; it < 3; it++)
    for (let i = 0; i < ps.length; i++)
      for (let j = i + 1; j < ps.length; j++) {
        const a = ps[i], b = ps[j];
        const dx = b.p[0] - a.p[0], dy = b.p[1] - a.p[1], d = Math.hypot(dx, dy) || 0.01;
        if (d >= minGap || (a.on && b.on)) continue;
        const push = (minGap - d) / d;
        const wa = a.on ? 0 : b.on ? 1 : 0.5, wb = 1 - wa;
        a.p = [a.p[0] - dx * push * wa, a.p[1] - dy * push * wa];
        b.p = [b.p[0] + dx * push * wb, b.p[1] + dy * push * wb];
      }
  return ps;
};
/** the run so far: ball path points up to t, for the colour wipe and the glowing line */
export const trailTo = (plan, t, step = 1 / 15) => {
  const out = [];
  for (let s = plan.ball[0].t0; s <= t; s += step) out.push(ballAt(plan, s));
  if (t > plan.ball[0].t0) out.push(ballAt(plan, t));
  return out;
};

// ------------------------------------------------------------------ the 3D finish: what happens when, and where
export const GOAL_HALF = 3.66, BAR = 2.44;
/**
 * The last pass and the shot of a key action, timed at believable speeds, in the attacking frame (x to 105, y grows to
 * the attacker's left, z up, metres). Null when the action has no shot (a tackle or an interception stays on the board).
 *   lead .. tPass     the passer runs up          tPass .. tRecv   the pass
 *   tRecv .. tShot    the shooter carries it      tShot .. tEnd    the shot, tEnd = line, keeper, blocker or post
 */
export const finishOf = (input, ka) => {
  const rows = rowsOf(input, ka);
  let si = -1;
  rows.forEach((r, i) => { if (motionKind(r.kind) === "shot") si = i; });
  if (si < 0) return null;
  const shot = rows[si], att = shot.side;
  const fr = (r) => frameRow(input, r, att);
  const S = fr(shot).p0;
  const outcome = shot.outcome && shot.outcome !== true ? shot.outcome : isGoalRow(shot) ? "goal" : ka.kind === "save" ? "saved" : "off_target";
  const p1 = fr(shot).p1;
  let u = shot.goal_u ?? (p1 ? (p1[1] - W / 2) / GOAL_HALF : 0.3), z = shot.goal_z ?? (outcome === "off_target" ? 0.5 : 0.25);
  if (outcome === "goal" || outcome === "saved") { u = cl(u, -0.93, 0.93); z = cl(z, 0.05, 0.9); }
  if (outcome === "off_target" && Math.abs(u) <= 1.12 && z <= 1.08) { if (z > 0.75) z = 1.3; else u = (u < 0 ? -1 : 1) * 1.32; }
  if (outcome === "woodwork") { if (z > 0.8) z = 1.03; else u = (u < 0 ? -1 : 1) * 1.02; }
  const T = [L, W / 2 + u * GOAL_HALF, Math.max(0.15, z * BAR)];
  const penalty = !!shot.penalty || shot.restart === "penalty";
  const setPiece = penalty || shot.restart === "free_kick";
  const header = shot.body === "head";
  // back to the pass that made the chance, over the shooter's own carries
  let k = si - 1, from = si;
  if (!setPiece) {
    while (k >= 0 && rows[k].side === att && rows[k].player === shot.player && motionKind(rows[k].kind) !== "pass") from = k--;
    if (k >= 0 && rows[k].side === att && motionKind(rows[k].kind) === "pass" && rows[k].player !== shot.player && rows[k].player != null) from = k;
  }
  let pass = from < si && motionKind(rows[from].kind) === "pass" ? rows[from] : null;
  let recv = pass ? fr(pass).p1 ?? S : from < si ? fr(rows[from]).p0 : S;
  let carry = dist(recv, S);
  const MAXC = 9;
  if (header || carry < 1.6 || shot.own_goal) { recv = S; carry = 0; } // an own goal comes straight off the cross
  if (carry > MAXC) {
    // a long run: pick it up on its last metres, the board has shown the rest
    const f = MAXC / carry;
    recv = [mix(S[0], recv[0], f), mix(S[1], recv[1], f)];
    carry = MAXC;
    pass = null;
  }
  const A = pass ? fr(pass).p0 : null;
  const dp = A ? dist(A, recv) : 0;
  if (dp < 2.5) pass = null;
  const lofted = !!pass && (header || dp > 26 || pass.head);
  const dPass = pass ? cl(dp / cl(11 + dp * 0.33, 12, 22), 0.45, lofted ? 1.7 : 1.5) : 0;
  const dCarry = carry ? cl(carry / 6.2, 0.35, 1.45) : 0;
  const lead = pass ? 0.5 : setPiece ? 1.25 : carry ? 0.15 : 0.7;
  const tPass = lead, tRecv = lead + dPass, tShot = tRecv + dCarry;
  const range = Math.hypot(T[0] - S[0], T[1] - S[1]);
  const block = outcome === "blocked" ? Math.min(3.2, range * 0.35) / range : 1;
  const save = outcome === "saved" ? 1 - Math.min(1.3, range * 0.2) / range : 1;
  const dShot = cl(range / (header ? 14 : 21), 0.42, 1.15) * (outcome === "blocked" ? Math.max(block, 0.3) : save);
  const tEnd = tShot + dShot;
  return { att, from, own: !!shot.own_goal, shooter: shot.player, passer: pass ? pass.player : null, S, T, A: pass ? A : null, recv, outcome, header, foot: shot.body === "left" ? "left" : "right", penalty, setPiece, lofted, range, reach: outcome === "blocked" ? block : save, tPass, tRecv, tShot, tEnd, live: tEnd + (outcome === "goal" ? 1.3 : 0.9) };
};

// ------------------------------------------------------------------ the video timeline
export const SEG = { hook: 2.6, party: 2.7, react: 2.0, potm: 3.8, end: 2.6 };
const WPS = 2.5; // words per second the writer is told to aim for
/** the slow-motion replay: [video seconds, play time] knots for its two angles */
export const replayOf = (fin) => {
  const a = [[0, fin.tShot - 0.34], [0.85, fin.tShot - 0.02], [1.15, fin.tShot + 0.06]];
  // slow in, almost still for a moment as it is saved or goes in, then away
  const b = [[1.15, Math.max(fin.tShot + 0.04, fin.tEnd - (fin.outcome === "goal" ? 0.2 : 0.12))], [1.95, fin.tEnd - 0.03], [2.2, fin.tEnd + 0.01], [2.95, fin.tEnd + 0.4]];
  return { a, b, cut: 1.15, dur: 2.95 };
};
/**
 * Segments of the whole video in order: hook, then for each key action (match order) the build-up on the board, the
 * finish in 3D, a slow-motion replay (goals, saves and big chances) and the players' reaction, then player of the match
 * and the end card. Voiceover lines start 0.25 s into their segment and must end before the segment does (`max`).
 */
export const buildTimeline = (input) => {
  const kas = [...input.recap.key_actions].sort((a, b) => (a.minute ?? 0) - (b.minute ?? 0));
  const segs = [];
  let t = 0;
  const add = (s) => { segs.push({ ...s, start: t }); t += s.dur; };
  const busy = kas.filter((k) => k.kind === "goal").length > 4; // a goal feast drops the lesser replays to stay watchable
  add({ kind: "hook", dur: SEG.hook });
  kas.forEach((ka, i) => {
    const plan = planAction(input, ka), fin = finishOf(input, ka);
    const o = { action: ka.id, index: i };
    if (!fin) {
      add({ kind: "action", dur: plan.dur, ...o });
    } else {
      add({ kind: "action", dur: Math.max(1.5, plan.starts[fin.from] + 0.1), ...o });
      add({ kind: "finish", dur: fin.live, ...o });
      if (!busy || ka.kind === "goal") add({ kind: "replay", dur: replayOf(fin).dur, ...o });
    }
    if (ka.react !== false) add({ kind: "react", dur: ka.kind === "goal" && !ka.own_goal ? SEG.party : SEG.react, ...o });
  });
  add({ kind: "potm", dur: SEG.potm });
  add({ kind: "end", dur: SEG.end });
  const copy = input.copy || {};
  const lines = [];
  const line = (id, text, seg, room) => { if (text) lines.push({ id, text, start: +(seg.start + 0.25).toFixed(3), max: +room.toFixed(3) }); };
  for (let i = 0; i < segs.length; i++) {
    const s = segs[i];
    if (s.kind === "hook") line("hook", copy.hook_vo, s, s.dur - 0.35);
    if (s.kind === "action") {
      const c = (copy.actions || []).find((a) => a.id === s.action);
      const r = segs.filter((x) => x.action === s.action && x !== s).reduce((a, x) => a + x.dur, 0);
      line(s.action, c && c.voiceover, s, s.dur + r - 0.45); // a line may run on over the finish and the reaction
    }
    if (s.kind === "potm") line("potm", copy.potm_line, s, s.dur + 1.0); // may run a second into the end card
  }
  return { fps: FPS, total: t, frames: Math.ceil(t * FPS), segments: segs, lines, wps: WPS };
};
/** when a goal lands, in video seconds */
export const goalTime = (tl, input, ka) => {
  const fin = finishOf(input, ka);
  const s = tl.segments.find((x) => x.kind === (fin ? "finish" : "action") && x.action === ka.id);
  return s ? s.start + (fin ? fin.tEnd : planAction(input, ka).goalAt ?? s.dur * 0.7) : 0;
};
/** word timings for captions when there is no aligned voiceover yet: each line read at WPS from its start */
export const estimateWords = (tl) => {
  const out = [];
  for (const ln of tl.lines) {
    const ws = ln.text.split(/\s+/).filter(Boolean);
    const per = Math.min(1 / WPS, ln.max / Math.max(1, ws.length));
    ws.forEach((w, i) => out.push([w, +(ln.start + i * per).toFixed(3), +(ln.start + (i + 1) * per - 0.02).toFixed(3)]));
  }
  return out;
};
/** the score shown at time T of the video (goals land when the ball crosses the line) */
export const scoreAt = (input, tl, T) => {
  const kas = input.recap.key_actions;
  let s = input.recap.score_before ? [...input.recap.score_before] : [0, 0];
  const goals = [];
  for (const ka of kas) if (ka.score_after) goals.push({ at: goalTime(tl, input, ka), score: ka.score_after });
  goals.sort((a, b) => a.at - b.at);
  for (const g of goals) if (T >= g.at) s = g.score;
  if (T >= tl.segments.find((x) => x.kind === "potm").start) s = input.match.score;
  return s;
};
