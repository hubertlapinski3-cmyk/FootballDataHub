// A drawn move as a play for the 3D stage. The recap reconstructs the last pass and the shot around two points; here every
// player follows the track that was drawn for him (crates/hub-core/src/creator.rs worked it out in time) and the whole
// move is acted: each pass is kicked, each dribble pushed along. The shot, the keeper and the net come from the recap's
// own finish, moved to the moment the drawn shot happens.
import type { Finish } from "../recap/plan.mjs";
import type { Created, KeyAction, RecapInput, XY } from "../recap/types";
import { FPS, finishOf, replayOf, SEG } from "../recap/plan.mjs";
import { bake, makePlay, mirrorFoot, w2, yawOf } from "../stage/play";
import type { Actor, Clip, Play, V3 } from "../stage/play";
import * as P from "../stage/pose";
import { clamp, hash, lerp, smooth } from "../stage/sdf";
import { BALL_R } from "../stage/world";

type XZ = [number, number];
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const mix2 = (a: XZ, b: XZ, k: number): XZ => [lerp(a[0], b[0], k), lerp(a[1], b[1], k)];
const gap = (a: XZ, b: XZ) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const at = (v: XY[], t: number, fps: number): XY => {
  const x = clamp(t * fps, 0, v.length - 1), i = Math.floor(x), k = x - i, a = v[i], b = v[Math.min(v.length - 1, i + 1)];
  return [lerp(a[0], b[0], k), lerp(a[1], b[1], k)];
};
/** where a player is at t, in stage metres; the average of a tenth of a second, so 30 positions a second run smoothly */
export const trackOf = (c: Created, id: string) => (t: number): XZ => {
  let x = 0, z = 0;
  for (const [o, w] of [[-0.05, 0.25], [0, 0.5], [0.05, 0.25]]) {
    const q = w2(at(c.players[id], t + o, c.fps));
    x += q[0] * w;
    z += q[1] * w;
  }
  return [x, z];
};

export type CreatedSeg = { kind: "action" | "build" | "finish" | "replay" | "react"; start: number; dur: number; action: string };
export type CreatedLine = { segments: CreatedSeg[]; total: number; frames: number; /** move time at which the finish cameras take over */ cut: number; shot: Finish | null; tShot: number };
const keyOf = (input: RecapInput): KeyAction => input.recap.key_actions[0];

/** the finish of the drawn move on the move's own clock */
const finishAt = (input: RecapInput): Finish | null => {
  const c = input.created!, i = c.touches.findIndex((q) => q.kind === "shot");
  const base = i < 0 ? null : finishOf(input, keyOf(input));
  if (!base) return null;
  const tShot = c.touches[i].t0, tEnd = tShot + base.tEnd - base.tShot;
  // the pass that made it, when the shooter hit it soon after
  let k = i - 1;
  while (k >= 0 && c.touches[k].kind === "dribble") k--;
  const ps = k >= 0 && c.touches[k].kind === "pass" && tShot - c.touches[k].t1 < 1.4 ? c.touches[k] : null;
  const pt = (t: number): XY => {
    const q = at(c.ball.map((b) => [b[0], b[1]]), t, c.fps);
    return q;
  };
  const from = Math.max(0, tShot - 1.2);
  return { ...base, tShot, tEnd, live: tEnd + base.live - base.tEnd, passer: ps ? ps.player : null, A: ps ? pt(ps.t0) : null, recv: ps ? pt(ps.t1) : pt(from), tPass: ps ? ps.t0 : from, tRecv: ps ? ps.t1 : from };
};

export const createdTimeline = (input: RecapInput): CreatedLine => {
  const c = input.created!, ka = keyOf(input), fin = finishAt(input), segments: CreatedSeg[] = [];
  let t = 0;
  const add = (kind: CreatedSeg["kind"], dur: number) => {
    segments.push({ kind, start: t, dur, action: ka.id });
    t += dur;
  };
  let cut = fin ? Math.max(0, fin.passer ? fin.tPass - 0.5 : fin.tShot - 1.5) : c.dur;
  if (cut < 1.2) cut = fin ? 0 : c.dur;
  if (c.board) add("action", (fin ? fin.tEnd : c.dur) + 0.45);
  if (cut > 0) add("build", cut);
  if (fin) {
    add("finish", fin.live - cut);
    add("replay", replayOf(fin).dur);
    add("react", ka.kind === "goal" ? SEG.party : SEG.react);
  }
  return { segments, total: t, frames: Math.ceil(t * FPS), cut, shot: fin, tShot: fin ? fin.tShot : 1e6 };
};

const HZ = 60;
/** the ball while it is played along the ground or through the air, before the shot */
const ballOf = (c: Created, track: Record<string, (t: number) => XZ>, S: { t: number; p: V3 } | null) => {
  const goal: XZ = [52.5, 0];
  type Held = { id: string; a: number; b: number; p: XZ[] };
  const held: Held[] = [];
  const flights: Array<{ a: number; b: number; from: XZ; to: XZ; h: number }> = [];
  const end = c.dur + 4;
  let id = c.touches[0].player, from = -1, inDir: XZ | null = null;
  const hold = (id: string, a: number, b: number, next: ((p: XZ) => XZ) | null, came: XZ | null) => {
    // the ball lies in front of him: where he runs, where it came from, and toward the target as he shapes to play it
    const tr = track[id], out: XZ[] = [];
    const p0 = tr(a), g0: XZ = [goal[0] - p0[0], goal[1] - p0[1]];
    let ang = yawOf(came ? [-came[0], -came[1]] : g0), run = 0;
    for (let i = 0; i <= Math.ceil((b - a) * HZ); i++) {
      const t = a + i / HZ, p = tr(t), q = tr(t + 0.1), o = tr(t - 0.1), v: XZ = [(q[0] - o[0]) * 5, (q[1] - o[1]) * 5], s = Math.hypot(...v);
      const soon = next ? smooth(b - 0.5, b - 0.12, t) : 0;
      if (s > 0.8) ang += wrap(yawOf(v) - ang) * 0.14 * (1 - soon);
      if (next && soon > 0) ang += wrap(yawOf(next(p)) - ang) * 0.2 * soon;
      run += s / HZ;
      const push = 0.42 * smooth(1.5, 4, s) * Math.abs(Math.sin((run / 1.7) * Math.PI)) * (1 - soon);
      out.push([p[0] + Math.sin(ang) * (0.46 + push), p[1] + Math.cos(ang) * (0.46 + push)]);
    }
    held.push({ id, a, b, p: out });
    return out[out.length - 1];
  };
  for (const q of c.touches) {
    if (q.kind === "dribble") continue;
    if (q.kind === "shot") {
      hold(id, from, q.t0, S ? (p) => [S.p[0] + (goal[0] - p[0]) * 0.05 - p[0], S.p[2] + (goal[1] - p[1]) * 0.05 - p[1]] : null, inDir);
      break;
    }
    const to = track[q.to!], P1 = w2(at(c.ball.map((b) => [b[0], b[1]]), q.t1, c.fps));
    const a = hold(id, from, q.t0, (p) => [P1[0] - p[0], P1[1] - p[1]], inDir);
    const l = gap(a, P1) || 1, d: XZ = [(P1[0] - a[0]) / l, (P1[1] - a[1]) / l];
    const land: XZ = [P1[0] - d[0] * 0.46, P1[1] - d[1] * 0.46];
    flights.push({ a: q.t0, b: q.t1, from: a, to: land, h: q.lofted ? clamp(l * 0.13, 1.6, 4.4) : 0.1 });
    // a ball played too far ahead waits for him
    let t = q.t1;
    while (t < end && gap(to(t), P1) > 0.9) t += 1 / HZ;
    from = t;
    id = q.to!;
    inDir = d;
  }
  if (!c.touches.some((q) => q.kind === "shot")) hold(id, from, end, null, inDir);
  const lastPass = c.touches.length > 1 ? c.touches[c.touches.length - 2] : null;
  const direct = S && lastPass?.kind === "pass" && S.t - lastPass.t1 < 0.25;
  return (t: number): V3 => {
    let p: V3 = [0, BALL_R, 0];
    const f = flights.find((q) => t >= q.a && t < q.b);
    if (f) {
      const k = (t - f.a) / (f.b - f.a), e = 1 - Math.pow(1 - k, 1.25), last = direct && f === flights[flights.length - 1];
      const to: V3 = last ? S!.p : [f.to[0], BALL_R, f.to[1]];
      return [lerp(f.from[0], to[0], e), lerp(BALL_R, to[1], e) + f.h * 4 * k * (1 - k), lerp(f.from[1], to[2], e)];
    }
    const h = held.find((q) => t >= q.a && t <= q.b);
    if (h) {
      const x = clamp((t - h.a) * HZ, 0, h.p.length - 1), i = Math.floor(x), q = mix2(h.p[i], h.p[Math.min(h.p.length - 1, i + 1)], x - i);
      p = [q[0], BALL_R, q[1]];
    } else {
      const g = [...flights].reverse().find((q) => t >= q.b);
      if (g) p = [g.to[0], BALL_R, g.to[1]];
    }
    if (S) {
      const k = direct && t >= lastPass!.t1 ? 1 : smooth(S.t - 0.22, S.t, t);
      p = [lerp(p[0], S.p[0], k), lerp(p[1], S.p[1], k), lerp(p[2], S.p[2], k)];
    }
    return p;
  };
};

/** the same play with its clock started at `by` */
const shifted = (p: Play, by: number): Play => {
  const f = p.fin, fin = { ...f, tPass: f.tPass - by, tRecv: f.tRecv - by, tShot: f.tShot - by, tEnd: f.tEnd - by, live: f.live - by };
  const move = (a: Actor): Actor => ({ ...a, path: (t) => a.path(t + by), look: (t) => a.look(t + by), face: (t) => a.face(t + by), clips: a.clips.map((c) => ({ ...c, t0: c.t0 - by })) });
  return { ...p, fin, t1: p.t1 - by, ball: (t) => p.ball(t + by), hit: p.hit ? { ...p.hit, t: p.hit.t - by } : null, actors: Object.fromEntries(Object.entries(p.actors).map(([id, e]) => [id, { a: move(e.a), b: { ...e.b, t0: e.b.t0 - by } }])) };
};

export type CreatedPlays = { full: Play; end: Play | null };
export const makeCreated = (input: RecapInput, line: CreatedLine): CreatedPlays => {
  const c = input.created!, ka = keyOf(input), base = line.shot ? makePlay(input, ka) : null, fin = line.shot;
  const D = fin && base ? fin.tShot - base.fin.tShot : 0; // the recap's finish happens this much later here
  const track: Record<string, (t: number) => XZ> = Object.fromEntries(Object.keys(c.players).map((id) => [id, trackOf(c, id)]));
  const soft = ballOf(c, track, fin && base ? { t: fin.tShot, p: base.S } : null);
  const ball = (t: number): V3 => (fin && base && t >= fin.tShot ? base.ball(t - D) : soft(t));
  const b2 = (t: number): XZ => {
    const b = ball(t);
    return [b[0], b[2]];
  };
  const goal = fin?.outcome === "goal", tEnd = fin ? fin.tEnd : 1e6, tShot = fin ? fin.tShot : 1e6;
  const S2: XZ | null = base ? [base.S[0], base.S[2]] : null;
  // the defender next to the shot throws himself at it, from where he was drawn
  const foes = S2 ? input.players.filter((p) => p.side !== c.att && p.pos !== "GK" && p.id !== fin!.shooter && base!.actors[p.id]?.a.clips.length).map((p) => p.id) : [];
  const near = foes.sort((a, b) => gap(track[a](tShot), S2!) - gap(track[b](tShot), S2!))[0];
  const E = base ? base.ball(base.fin.tEnd) : null;
  const blocker = fin?.outcome === "blocked" ? Object.keys(base!.actors).filter((id) => id !== fin.shooter && id !== base!.keeper && base!.actors[id].a.clips.some((q) => Math.abs(q.t0 - base!.fin.tEnd) < 0.01)).sort((a, b) => gap(base!.actors[a].a.path(base!.fin.tEnd), [E![0], E![2]]) - gap(base!.actors[b].a.path(base!.fin.tEnd), [E![0], E![2]]))[0] : undefined;
  const actors: Actor[] = input.players.map((p) => {
    const tr = track[p.id], mine = p.side === c.att, h = hash(p.number * 3.7 + (mine ? 0 : 50)), left = mirrorFoot(p.id);
    const passes = c.touches.filter((q) => q.kind === "pass" && q.player === p.id);
    const clips: Clip[] = passes.map((q) => ({ t0: q.t0, tin: 0.34, end: 0.3, tout: 0.22, f: (u, slip) => (left ? P.mirror(P.kick(u, q.lofted ? 0.85 : 0.62, slip)) : P.kick(u, q.lofted ? 0.85 : 0.62, slip)) }));
    const target = (t: number): XZ | null => {
      const q = passes.find((x) => t > x.t0 - 0.45 && t < x.t0 + 0.35);
      return q ? w2(at(c.ball.map((b) => [b[0], b[1]]), q.t1, c.fps)) : null;
    };
    const mood = (t: number) => (passes.some((q) => Math.abs(t - q.t0) < 0.2) ? "focus" : t < tShot ? (p.pos === "GK" || !mine ? "focus" : "calm") : t < tEnd ? "shock" : goal ? (mine ? "joy" : "sad") : mine ? "sad" : "calm");
    const own: Actor = { id: p.id, path: tr, look: (t) => target(t) ?? b2(t), clips, face: mood, ready: p.pos === "GK" ? 1 : mine ? 0.15 : 0.45, gaze: true };
    const lead = p.id === fin?.shooter ? [0.45, 0.05] : p.id === base?.keeper ? [1.1, 0.25] : p.id === blocker ? [1.3, 0.1] : p.id === near && fin?.outcome !== "blocked" && gap(tr(tShot), S2!) < 3.2 ? [0.9, 0.05] : null;
    const src = lead && base ? base.actors[p.id]?.a : undefined;
    if (lead && src) {
      // these few take over the recap's own acting: the strike, the dive, the block, the late slide
      const w = (t: number) => smooth(tShot - lead[0], tShot - lead[1], t);
      return { ...own, exact: src.exact, ready: src.ready, gaze: src.gaze ?? p.id !== fin?.shooter, path: (t) => mix2(tr(t), src.path(t - D), w(t)), look: (t) => (t < tShot - lead[0] ? own.look(t) : src.look(t - D)), face: (t) => (t < tShot - 0.5 ? mood(t) : src.face(t - D)), clips: [...clips, ...src.clips.map((q) => ({ ...q, t0: q.t0 + D }))] };
    }
    if (goal && p.pos !== "GK") clips.push({ t0: tEnd + 0.2 + h * 0.4, tin: 0, end: 9, tout: 0, f: (u) => (mine ? P.cheerJump(u, h) : h > 0.5 ? P.headInHands(u) : P.slump(u)) });
    return own;
  });
  const t1 = (fin ? fin.live : c.dur) + 0.8;
  const none: Finish = { att: c.att, from: 0, own: false, shooter: c.touches[0].player, passer: null, S: [52.5, 34], T: [105, 34, 1], A: null, recv: [52.5, 34], outcome: "off_target", header: false, foot: "right", penalty: false, setPiece: false, lofted: false, range: 50, reach: 1, tPass: 1e6, tRecv: 1e6, tShot: 1e6, tEnd: 1e6, live: 1e6 };
  const full: Play = {
    fin: fin ?? none,
    ids: actors.map((a) => a.id),
    actors: Object.fromEntries(actors.map((a, i) => [a.id, { a, b: bake(a, -0.6, t1 + 0.5, i + 3) }])),
    ball,
    hit: base?.hit ? { ...base.hit, t: base.hit.t + D } : null,
    S: base?.S ?? [0, 0, 0],
    goalDir: base?.goalDir ?? [1, 0],
    target: base?.target ?? [52.5, 1, 0],
    keeper: base?.keeper ?? null,
    t1,
  };
  return { full, end: fin ? shifted(full, line.cut) : null };
};
