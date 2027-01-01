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

import { crew } from "./crew.mjs";

export const L = 105, W = 68;
export const FPS = 60;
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
const rowsOf = (input, ka) => {
  const rows = ka.chain.map((id) => input.actions.find((r) => String(r.id) === String(id))).filter(Boolean).map((r) => {
    if (!r.own_goal) return r;
    const near = (input.match.coords || "attacking") !== "attacking" || r.x >= L / 2;
    const [x, y] = near ? [r.x, r.y] : flip([r.x, r.y]);
    return { ...r, kind: "shot", side: r.side === "home" ? "away" : "home", x, y, end_x: null, end_y: null, goal: true, outcome: "goal", goal_u: cl((y - W / 2) / 12, -0.7, 0.7), goal_z: 0.12, penalty: false, restart: undefined };
  });
  // one move, not two: what happened before a long stop, or more than 14 seconds before the end, is another story
  const last = rows[rows.length - 1];
  let from = 0;
  rows.forEach((r, i) => {
    if (i && r.t != null && rows[i - 1].t != null && (r.t - rows[i - 1].t > 8 || (r.period ?? 0) !== (rows[i - 1].period ?? 0))) from = i;
    else if (i < rows.length - 1 && r.t != null && last.t != null && last.t - r.t > 14) from = i + 1;
  });
  return rows.slice(from);
};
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

// ------------------------------------------------------------------ one key action -> a motion plan
const LEAD = 1.3; // the teams are already moving when the first touch comes
/** a pass at a believable pace, seconds */
const flight = (m) => cl(m / cl(11 + m * 0.33, 12, 22), 0.25, 2);
/**
 * Turn one key action (recap.key_actions[i]) into a plan in clip seconds. Touches keep the time between them that they
 * had in the match (a long move runs up to 1.3 times faster): that is what makes the running look like football.
 * `ball` is the ball in segments, `keys` the touches of the men in the chain, `pucks` the 22 on the board. Everyone's
 * movement comes from crew.mjs, worked out once when it is first asked for.
 */
const makePlan = (input, ka) => {
  const rows = rowsOf(input, ka);
  if (!rows.length) throw new Error(`key action ${ka.id}: no chain rows found in actions`);
  // the clip attacks with the team that had the ball when the chain began (a save or a tackle ends the other team's attack)
  const att = rows[0].side;
  const ev = rows.map((r) => ({ row: r, kind: motionKind(r.kind), ...frameRow(input, r, att) }));
  // ---- match time of every touch; rows without a time get one from the distance
  const at = [0];
  for (let i = 1; i < ev.length; i++) {
    const a = ev[i - 1], b = ev[i], real = b.row.t != null && a.row.t != null ? b.row.t - a.row.t : NaN, m = dist(a.p0, b.p0);
    const least = a.kind === "pass" ? Math.min(0.35, m / 25) : m / 9;
    at.push(at[i - 1] + (real >= 0 ? Math.max(real, least * 0.6) : a.kind === "pass" ? flight(m) + 0.3 : Math.max(0.4, m / 6)));
  }
  const rate = cl(at[at.length - 1] / 9, 1, 1.3), starts = at.map((t) => LEAD + t / rate);
  const ball = []; // { t0, t1, a, b, arc, kind }
  const keys = {}; // player id -> [{ t, p }]
  const pins = []; // { id, t, p }
  const pin = (id, t, p) => { if (id != null && !pins.some((q) => q.id === id && Math.abs(q.t - t) < 0.12)) pins.push({ id, t, p }); };
  const key = (id, t, p) => { if (id == null) return; (keys[id] = keys[id] || []).push({ t, p }); pin(id, t, p); };
  /** the ball at a man's feet: he is wherever it is */
  const dribble = (id, t0, t1, a, b) => {
    if (t1 - t0 < 0.02) return;
    ball.push({ t0, t1, a, b, arc: 0, kind: "roll" });
    if (dist(a, b) > 1.5) for (let t = t0 + 0.2; t < t1 - 0.05; t += 0.2) pin(id, t, [mix(a[0], b[0], (t - t0) / (t1 - t0)), mix(a[1], b[1], (t - t0) / (t1 - t0))]);
  };
  let goalAt = null, shotEnd = null, t = LEAD;
  ev.forEach((e, i) => {
    const r = e.row, nxt = ev[i + 1], t0 = starts[i], next = nxt ? starts[i + 1] : Infinity;
    let end = e.p1 || e.p0, d = 0.3, arc = 0;
    key(r.player, t0, e.p0);
    if (e.kind === "carry") {
      end = nxt ? nxt.p0 : end;
      d = nxt ? next - t0 : cl(dist(e.p0, end) / 6, 0.4, 2.2);
      dribble(r.player, t0, t0 + d, e.p0, end);
      if (!nxt) key(r.player, t0 + d, end);
      t = t0 + d;
      return;
    }
    if (e.kind === "pass") {
      const m = dist(e.p0, end);
      d = flight(m) / rate;
      arc = m > 28 ? Math.min(8, m * 0.18) : m > 15 ? 1 : 0.3;
    } else if (e.kind === "shot") {
      const goal = isGoalRow(r);
      if (!e.p1 || goal) end = [goal ? L + 1.4 : L, cl(e.p1 ? e.p1[1] : W / 2, 30.8, 37.2)];
      d = cl(0.3 + dist(e.p0, end) / 60, 0.35, 0.7);
      arc = goal ? 1.6 : 1.0;
      if (goal) goalAt = t0 + d;
      shotEnd = end;
    }
    d = Math.min(d, next - t0);
    ball.push({ t0, t1: t0 + d, a: e.p0, b: end, arc, kind: e.kind });
    t = t0 + d;
    if (!nxt) return;
    const on = nxt.row.player;
    // a loose ball he only got to later: he was not where the pass ended
    const loose = dist(end, nxt.p0) > 7 * rate * (next - t) + 1;
    if (e.kind === "pass" && nxt.row.side === r.side && on !== r.player && next - t > 0.15 && !loose) key(on, t, end);
    // the ball at the next man's feet until his own touch
    if (e.kind !== "shot") dribble(loose ? null : e.kind === "pass" ? on : r.player === on ? on : null, t, next, end, nxt.p0);
  });
  const dur = t + (goalAt != null ? 2.2 : 1.3);
  const minute = ka.minute ?? rows[0].minute ?? 0;
  const squad = onPitch(input, minute);
  // a man in the move who came on or went off that very minute takes the place of the team-mate nearest to his own
  for (const id of new Set(rows.map((r) => r.player))) {
    const p = input.players.find((q) => q.id === id), team = p && squad[p.side];
    if (!p || team.some((q) => q.id === id)) continue;
    const inMove = new Set(rows.map((r) => r.player)), free = team.filter((q) => !inMove.has(q.id) && (q.pos === "GK") === (p.pos === "GK"));
    if (team.length >= 11 && free.length) team.splice(team.indexOf(free.sort((a, b) => dist(a.slot, p.slot ?? [52, 34]) - dist(b.slot, p.slot ?? [52, 34]))[0]), 1);
    team.push(p);
  }
  const men = [...squad.home, ...squad.away];
  for (const id of Object.keys(keys)) keys[id].sort((a, b) => a.t - b.t);
  // ---- everyone the data saw during the move, chain or not, and any extra positions that came with the input
  const t00 = rows[0].t, clock = (x) => LEAD + (x - t00) / rate, used = new Set(rows.map((r) => String(r.id)));
  if (t00 != null)
    for (const r of [...(input.actions ?? []), ...(input.positions ?? [])]) {
      if (r.player == null || r.x == null || r.t == null || used.has(String(r.id)) || r.own_goal || (r.period ?? 0) !== (rows[0].period ?? 0)) continue;
      const c = clock(r.t), who = men.find((m) => m.id === r.player);
      if (c > -2 && c < dur + 1 && who) pin(r.player, c, frameRow(input, { ...r, side: r.side ?? who.side }, att).p0);
    }
  const scorer = goalAt != null ? rows.filter((r) => motionKind(r.kind) === "shot").pop()?.player ?? ka.player : null;
  const plan = { id: ka.id, att, dur, lead: LEAD, rate, ball, keys, pucks: men.map((m) => m.id), goalAt, shotEnd, scorer, minute, starts };
  // the move starts with a corner, or a free kick close enough to be sent into the box
  const k0 = ev.findIndex((e) => e.row.side === att && (e.row.restart === "corner" || (e.row.restart === "free_kick" && e.kind === "pass" && e.p0[0] > 62 && (e.p1 ?? e.p0)[0] > 84)));
  const kicked = k0 >= 0 ? starts[k0] : null;
  let tracks = null;
  Object.defineProperty(plan, "crew", { enumerable: false, value: () => (tracks ??= crew({
    men: men.map((m) => ({ id: m.id, att: m.side === att, gk: m.pos === "GK", slot: m.slot ?? [50, 34] })),
    kick: kicked, pins, t0: -0.5, t1: dur + 0.5, rate,
    ball: (x) => { const q = ballAt(plan, x); return [cl(q[0], 0, L), q[1]]; },
  })) });
  return plan;
};
const PLANS = new WeakMap();
export const planAction = (input, ka) => {
  let m = PLANS.get(input);
  if (!m) PLANS.set(input, (m = new Map()));
  if (!m.has(ka)) m.set(ka, makePlan(input, ka));
  return m.get(ka);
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
      const kp = g.kind === "pass" || g.kind === "shot" ? 1 - Math.pow(1 - k, 1.25) : k;
      return [mix(g.a[0], g.b[0], kp), mix(g.a[1], g.b[1], kp), g.arc * 4 * k * (1 - k)];
    }
  }
  return [...s[s.length - 1].b, 0];
};
/** any puck at clip time t; `on` is true for the men who touch the ball in this move */
export const puckAt = (input, plan, id, t) => ({ p: plan.crew().at(id, t) ?? [L / 2, W / 2], on: !!plan.keys[id] });
/** all 22 pucks at t */
export const boardAt = (input, plan, t) => plan.pucks.map((id) => ({ id, ...puckAt(input, plan, id, t) }));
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
  // one steady half speed, like a television replay: a[1] is the strike, b[1] the moment it goes in or is stopped
  const v = 0.5, cut = 1.3, dur = 3.1, hit = 0.9, end = 2.1;
  const a = [[0, fin.tShot - hit * v], [hit, fin.tShot], [cut, fin.tShot + (cut - hit) * v]];
  const b = [[cut, fin.tEnd - (end - cut) * v], [end, fin.tEnd], [dur, fin.tEnd + (dur - end) * v]];
  return { a, b, cut, dur };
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
