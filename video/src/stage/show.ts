// The whole video as one function of time: which scene is on, where everything stands, where the lens is.
import * as THREE from "three";
import { boardAt, ballAt, buildTimeline, onPitch, planAction, replayOf, L, W } from "../recap/plan.mjs";
import type { Plan, Segment, Timeline } from "../recap/plan.mjs";
import { playerOf, shortName } from "../recap/cast";
import type { KeyAction, RecapInput } from "../recap/types";
import { Board, LAMP, Puck } from "./board";
import { bodyParts, FACES, Figure, mixFace } from "./figure";
import type { Face } from "./figure";
import { plain, setMood, solid, U } from "./light";
import { makePlay, sampleActor, w2, yawOf } from "./play";
import type { Play, V3 } from "./play";
import * as P from "./pose";
import type { Pose } from "./pose";
import { Renderer } from "./post";
import type { Lens } from "./post";
import { clamp, hash, lerp, smooth } from "./sdf";
import { BallMesh, Confetti, crowdU, Grass, HL, HW, netState, NIGHT, PITCH_PARS, Stadium } from "./world";

export type Cam = { pos: V3; look: V3; fov: number; roll?: number; /** moves the picture up (+) as a share of half the frame, to clear the text below */ up?: number };
export type Shot = { cam: Cam; lens: Lens; tag?: { id: string; at: V3 } | null };
export const mixV = (a: V3, b: V3, k: number): V3 => [lerp(a[0], b[0], k), lerp(a[1], b[1], k), lerp(a[2], b[2], k)];
const add = (a: V3, b: V3, k = 1): V3 => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
export const project = (c: Cam, p: V3, w: number, h: number): [number, number, number] => {
  const m = new THREE.PerspectiveCamera(c.fov, w / h, 0.1, 500);
  aim(m, c);
  const v = new THREE.Vector3(...p).project(m);
  return [(v.x * 0.5 + 0.5) * w, (0.5 - v.y * 0.5) * h, v.z];
};
export const aim = (m: THREE.PerspectiveCamera, c: Cam) => {
  m.fov = c.fov;
  m.position.set(...c.pos);
  const d = new THREE.Vector3(...c.look).sub(m.position).normalize();
  m.up.set(0, 1, 0).applyAxisAngle(d, ((c.roll ?? 0) * Math.PI) / 180);
  m.lookAt(...c.look);
  m.updateProjectionMatrix();
  m.projectionMatrix.elements[9] = -(c.up ?? 0);
  m.projectionMatrixInverse.copy(m.projectionMatrix).invert();
  m.updateMatrixWorld();
};
export type Must = { p: V3; r: number };
/** turns and zooms a lens standing at `pos` so every point in `pts` (first = the subject) sits inside the clear part of
 *  the picture; `zone` is [half width, bottom, top] in screen units of -1..1 */
export const fit = (pos: V3, pts: Must[], aspect: number, zone: [number, number, number], fovs: [number, number], roll = 0): Cam => {
  const yaw0 = Math.atan2(pts[0].p[2] - pos[2], pts[0].p[0] - pos[0]);
  let x0 = 9, x1 = -9, y0 = 9, y1 = -9;
  for (const { p, r } of pts) {
    const dx = p[0] - pos[0], dz = p[2] - pos[2], d = Math.max(0.6, Math.hypot(dx, dz)), e = Math.atan2(r, d);
    const a = Math.atan2(Math.sin(Math.atan2(dz, dx) - yaw0), Math.cos(Math.atan2(dz, dx) - yaw0)), b = Math.atan2(p[1] - pos[1], d);
    x0 = Math.min(x0, a - e);
    x1 = Math.max(x1, a + e);
    y0 = Math.min(y0, b - e);
    y1 = Math.max(y1, b + e);
  }
  let yaw = yaw0 + (x0 + x1) / 2;
  const pit = (y0 + y1) / 2;
  const hy = Math.max(Math.tan((y1 - y0) / 2) / ((zone[2] - zone[1]) / 2), Math.tan(Math.min(1.2, (x1 - x0) / 2)) / zone[0] / aspect);
  const fov = clamp((Math.atan(hy) * 360) / Math.PI, fovs[0], fovs[1]);
  // more than the lens can hold: the subject stays in, the rest runs out of the picture
  const ha = Math.atan(Math.tan((fov * Math.PI) / 360) * aspect * zone[0]), e0 = Math.min(ha, Math.atan2(pts[0].r, Math.hypot(pts[0].p[0] - pos[0], pts[0].p[2] - pos[2])));
  if ((x1 - x0) / 2 > ha) yaw = clamp(yaw, yaw0 + e0 - ha, yaw0 - e0 + ha);
  return { pos, look: [pos[0] + Math.cos(yaw) * Math.cos(pit) * 6, pos[1] + Math.sin(pit) * 6, pos[2] + Math.sin(yaw) * Math.cos(pit) * 6], fov, roll, up: (zone[1] + zone[2]) / 2 };
};
/** a camera on a steady arm: the mean of where it would point over about half a second around now, never past the ends of its shot */
export const steady = (f: (t: number) => Cam, t: number, lo: number, hi: number, r = 0.3): Cam => {
  const pos: V3 = [0, 0, 0], dir: V3 = [0, 0, 0];
  let fov = 0, roll = 0, up = 0, n = 0;
  for (let i = -5; i <= 5; i++) {
    // near an end the window narrows on both sides, or the camera would lag behind
    const room = Math.max(0, Math.min(t - lo, hi - t)), c = f(clamp(t + (i / 5) * Math.min(r, room + r * 0.35), lo, hi)), k = Math.exp(-(i * i) / 9);
    const l = Math.hypot(c.look[0] - c.pos[0], c.look[1] - c.pos[1], c.look[2] - c.pos[2]) || 1;
    for (const j of [0, 1, 2]) {
      pos[j] += c.pos[j] * k;
      dir[j] += ((c.look[j] - c.pos[j]) / l) * k;
    }
    fov += c.fov * k;
    roll += (c.roll ?? 0) * k;
    up += (c.up ?? 0) * k;
    n += k;
  }
  for (const j of [0, 1, 2]) pos[j] /= n;
  return { pos, look: [pos[0] + (dir[0] / n) * 8, pos[1] + (dir[1] / n) * 8, pos[2] + (dir[2] / n) * 8], fov: fov / n, roll: roll / n, up: up / n };
};
/** a face changes over a fifth of a second, not from one frame to the next */
const faceOver = (f: (t: number) => Face, t: number): Face => {
  let m = f(t - 0.1);
  for (let i = 1; i < 6; i++) {
    const q = f(t - 0.1 + i * 0.04);
    m = m === q ? m : mixFace(m, q, 1 / (i + 1));
  }
  return m;
};
type Stand = { id: string; x: number; z: number; yaw: number; pose: Pose; face: Face; t: number; gaze?: [number, number] };

export class Show {
  r: Renderer;
  cam = new THREE.PerspectiveCamera(40, 1, 0.1, 600);
  tl: Timeline;
  plans: Record<string, Plan> = {};
  plays: Record<string, Play | null> = {};
  vertical: boolean;
  stage = new THREE.Scene();
  desk = new THREE.Scene();
  board: Board;
  figs = new Map<string, Figure>();
  figBox = new THREE.Group();
  ball = new BallMesh();
  grass = new Grass();
  papers: Record<string, Confetti> = {};
  trophy = new THREE.Group();
  constructor(canvas: HTMLCanvasElement, public w: number, public h: number, public input: RecapInput) {
    this.vertical = h > w;
    this.r = new Renderer(canvas, w, h);
    this.cam.aspect = w / h;
    this.tl = buildTimeline(input);
    for (const k of input.recap.key_actions) {
      this.plans[k.id] = planAction(input, k);
      this.plays[k.id] = makePlay(input, k);
    }
    const { home, away } = input.match;
    const c = (t: typeof home) => [t.kit.shirt, t.kit.second ?? t.kit.trim] as const;
    const st = new Stadium({ home: c(home)[0], homeB: c(home)[1], away: c(away)[0], awayB: c(away)[1], flip: false }, [home.name, away.name]);
    this.stage.add(st.group, this.figBox, this.ball.group, this.grass.mesh, this.trophy);
    for (const s of ["home", "away"] as const) {
      const k = input.match[s].kit;
      this.papers[s] = new Confetti([k.shirt, k.shirt, k.second ?? k.trim, "#ffffff", "#b8f400"], 1100);
      this.papers[s].mesh.visible = false;
      this.stage.add(this.papers[s].mesh);
    }
    const gold = { ...plain("#f0b429", 0.9), surf: "alb = uC; spec = 1.1; gloss = 26.0; rim = 1.4;" };
    const cup = new THREE.LatheGeometry([[0, 0], [0.13, 0], [0.13, 0.05], [0.05, 0.09], [0.035, 0.17], [0.07, 0.22], [0.155, 0.3], [0.18, 0.42], [0.17, 0.47], [0.15, 0.46], [0.13, 0.33], [0, 0.26]].map(([x, y]) => new THREE.Vector2(x, y)), 36);
    solid(this.trophy, cup, gold, { ink: true });
    for (const s of [-1, 1]) {
      const m = solid(this.trophy, new THREE.TorusGeometry(0.085, 0.018, 8, 20), gold, { ink: true });
      m.position.set(s * 0.19, 0.36, 0);
    }
    this.board = new Board(PITCH_PARS);
    this.desk.add(this.board.group);
  }
  /** a player's figure, built on first use; people in close-up get the finer sculpt */
  fig(id: string): Figure {
    let f = this.figs.get(id);
    if (!f) {
      const p = playerOf(this.input, id), t = this.input.match[p.side], lk = p.look ?? {};
      const hero = this.input.recap.player_of_match.player === id || this.input.recap.key_actions.some((k) => k.player === id || k.assist === id || this.plays[k.id]?.keeper === id);
      f = new Figure({ id, name: shortName(p), number: p.number, gk: p.pos === "GK", kit: p.pos === "GK" ? t.keeper : t.kit, ...lk, hero });
      this.figs.set(id, f);
      this.figBox.add(f.group);
    }
    return f;
  }
  protected put(id: string, x: number, y: number, z: number, yaw: number, pose: Pose, face: Face, t: number, gaze: [number, number] = [0, 0]) {
    const f = this.fig(id);
    f.group.visible = true;
    f.apply(x, y, z, yaw, pose);
    f.setFace(face, t, gaze);
    return f;
  }
  protected clear() {
    for (const f of this.figs.values()) f.group.visible = false;
    this.trophy.visible = false;
    this.ball.group.visible = true;
    for (const p of Object.values(this.papers)) p.mesh.visible = false;
    netState(null, 0);
    crowdU.uWild.value = crowdU.uWildAway.value = 0.12;
  }
  protected setBall(p: V3, travel: number, dir: [number, number]) {
    this.ball.group.position.set(...p);
    this.ball.group.quaternion.setFromAxisAngle(new THREE.Vector3(dir[1], 0, -dir[0]).normalize(), travel / 0.15);
  }

  // ---------------------------------------------------------------- a play at time t
  protected playAt(ka: KeyAction, t: number) {
    const pl = this.plays[ka.id]!;
    const ball = pl.ball(t);
    pl.ids.forEach((id, i) => {
      const s = sampleActor(pl.actors[id], t, i * 1.7, ball);
      this.put(id, s.x, s.y, s.z, s.yaw, s.pose, faceOver((q) => FACES[pl.actors[id].a.face(q)], t), t, s.gaze);
    });
    const b0 = pl.ball(t - 0.02);
    const d: [number, number] = [ball[0] - b0[0], ball[2] - b0[2]];
    let trav = 0;
    for (let q = 0; q < t; q += 0.04) {
      const a = pl.ball(q), b = pl.ball(Math.min(t, q + 0.04));
      trav += Math.hypot(b[0] - a[0], b[2] - a[2]);
    }
    this.setBall(ball, trav, Math.hypot(...d) > 1e-4 ? d : pl.goalDir);
    const { tShot, tEnd } = pl.fin;
    netState(pl.hit, t);
    const goal = pl.fin.outcome === "goal";
    const w = goal ? smooth(tEnd, tEnd + 0.3, t) : 0.25 * smooth(tShot, tShot + 0.2, t);
    const base = lerp(0.12, 0.34, smooth(0, tShot, t));
    const mineHome = pl.fin.att === "home";
    crowdU.uWild.value = Math.max(base, mineHome ? w : goal ? 0.05 : w);
    crowdU.uWildAway.value = Math.max(base, mineHome ? (goal ? 0.05 : w) : w);
    return { pl, ball };
  }
  protected hidden = new Map<string, Set<string>>();
  /** who would stand in the way: near the lens, or between it and what it is looking at, at any moment of the shot */
  protected clearView(key: string, pl: Play, keep: string[], at: Array<{ t: number; pos: V3; see: V3[] }>) {
    let h = this.hidden.get(key);
    if (!h) {
      h = new Set();
      for (const id of pl.ids) {
        if (keep.includes(id)) continue;
        for (const { t, pos, see } of at) {
          const s = sampleActor(pl.actors[id], t, 0), px = s.x - pos[0], pz = s.z - pos[2];
          let bad = Math.hypot(px, pz) < 2.4;
          for (const q of see) {
            const dx = q[0] - pos[0], dz = q[2] - pos[2], l2 = dx * dx + dz * dz || 1, k = (px * dx + pz * dz) / l2;
            if (k > 0 && k < 0.93 && Math.hypot(px - dx * k, pz - dz * k) < 0.95) bad = true;
          }
          if (bad) {
            h.add(id);
            break;
          }
        }
      }
      this.hidden.set(key, h);
    }
    for (const id of h) this.fig(id).group.visible = false;
  }
  /** head to boots of a man of this play at any moment, whether drawn or not */
  protected bodyAt(pl: Play, id: string, t: number, w = 1, to?: V3): Must[] {
    const q = sampleActor(pl.actors[id], t, 0), { head } = bodyParts(q.x, q.z, q.yaw, q.pose, id === pl.keeper);
    const pts: Must[] = [{ p: [head.x, head.y + 0.1, head.z], r: 0.42 }, { p: [q.x, 0.05, q.z], r: 0.35 }];
    return to ? pts.map((o) => ({ p: mixV(to, o.p, w), r: o.r * w })) : pts;
  }
  /** head to boots of a figure as it stands now */
  protected body(id: string, w = 1, to?: V3): Must[] {
    const f = this.fig(id), x = f.root.x, z = f.root.z;
    const pts: Must[] = [{ p: [f.headPos.x, f.headPos.y + 0.1, f.headPos.z], r: 0.42 }, { p: [x, 0.05, z], r: 0.35 }];
    return to ? pts.map((q) => ({ p: mixV(to, q.p, w), r: q.r * w })) : pts;
  }
  protected softBall(pl: Play, t: number, r = 0.28): V3 {
    let s: V3 = [0, 0, 0];
    const w = [0.1, 0.2, 0.4, 0.2, 0.1];
    for (let i = 0; i < 5; i++) s = add(s, pl.ball(Math.min(pl.fin.tEnd + 0.05, t + (i - 2) * r * 0.5)), w[i]);
    return s;
  }

  /** the man nearest the ball when the shot is stopped, keeper and shooter aside */
  protected blocker(pl: Play): string {
    const c = pl.ball(pl.fin.tEnd), far = (id: string) => {
      const q = sampleActor(pl.actors[id], pl.fin.tEnd, 0);
      return Math.hypot(q.x - c[0], q.z - c[2]);
    };
    return pl.ids.filter((id) => id !== pl.fin.shooter && id !== pl.keeper).sort((a, b) => far(a) - far(b))[0] ?? "";
  }
  protected finishPos(pl: Play, u: number): V3 {
    const { fin, S, goalDir: g } = pl, V = this.vertical;
    const side: [number, number] = [-g[1], g[0]];
    // behind and beside the shooter, on the open side: away from where the ball comes from
    const from = fin.A ? w2(fin.A) : w2(fin.recv);
    const cross = (from[0] - S[0]) * side[0] + (from[1] - S[2]) * side[1];
    const sg = Math.abs(cross) > 1 ? -Math.sign(cross) : S[2] > 0 ? -1 : 1;
    const k = smooth(0, fin.tShot + 0.1, u), E = pl.ball(fin.tEnd), dx = E[0] - S[0], dz = E[2] - S[2], l = Math.hypot(dx, dz) || 1;
    // one take: beside and behind him while he waits for it, then a slow push after the ball toward the goal
    const e = smooth(fin.tShot - 0.15, fin.tEnd + 1.1, u), back = lerp(6.0, V ? 4.6 : 4.4, k), off = lerp(2.6, 2.1, k) * sg;
    const pos: V3 = [S[0] - g[0] * back + side[0] * off, lerp(2.0, 1.6, k), S[2] - g[1] * back + side[1] * off];
    // running with him while the ball is on its way
    const q = sampleActor(pl.actors[fin.shooter], Math.min(u, fin.tShot), 0), h = smooth(fin.tShot - 0.9, fin.tShot, u);
    pos[0] += (q.x - S[0]) * (1 - h);
    pos[2] += (q.z - S[2]) * (1 - h);
    const go = e * (back + l * 0.3);
    return [pos[0] + (dx / l) * go, pos[1], clamp(pos[2] + (dz / l) * go, -HW - 2.6, HW + 2.6)];
  }
  /** where the lens has to look at u to hold the scorer, then the ball, the goal and the keeper */
  private finishView(pl: Play, u: number): Cam {
    const { fin } = pl, V = this.vertical, pos = this.finishPos(pl, u);
    const k2 = smooth(fin.tShot, Math.max(fin.tShot + 0.45, fin.tEnd), u);
    const me = this.bodyAt(pl, fin.shooter, u), b = this.softBall(pl, u);
    const near = smooth(11, 5, Math.hypot(b[0] - me[1].p[0], b[2] - me[1].p[2]));
    const ball: V3 = mixV(mixV(me[1].p, b, near), pl.ball(Math.min(u, fin.tEnd + 0.3)), k2);
    const pts: Must[] = [0, 1].map((i) => ({ p: mixV(me[i].p, ball, k2), r: lerp(me[i].r, 0.4, k2) }));
    pts.push({ p: ball, r: 0.35 });
    // the goal comes into the picture as he shapes to hit it; with the ball on its way, the post it heads for and the keeper
    const kg = smooth(fin.tShot - 0.9, fin.tShot + 0.1, u), T1: V3 = [HL, 1.5, clamp(pl.target[2], -3.3, 3.3)];
    pts.push({ p: mixV(pts[0].p, T1, kg), r: lerp(0.5, 1.1, k2) * kg });
    if (pl.keeper) pts.push(...this.bodyAt(pl, pl.keeper, u, 0.8 * k2, T1).map((q) => ({ p: mixV(pts[0].p, q.p, k2), r: q.r * k2 })));
    return fit(pos, pts, this.w / this.h, V ? [0.86, lerp(-0.6, -0.34, k2), 0.66] : [0.8, -0.72, 0.7], V ? [lerp(40, 30, k2), 90] : [lerp(28, 20, k2), 66]);
  }
  protected finish(ka: KeyAction, u: number, T: number): Shot {
    const pl = this.plays[ka.id]!, { fin, goalDir: g } = pl;
    void T;
    this.playAt(ka, u);
    const cam = steady((t) => this.finishView(pl, t), u, 0, fin.live), pos = cam.pos;
    const at = [0, 0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3].map((x) => {
      // 0 to 1 up to the shot, 1 to 2 its flight, then what follows
      const t = x <= 1 ? x * fin.tShot : x <= 2 ? lerp(fin.tShot, fin.tEnd, x - 1) : fin.tEnd + (x - 2), q = sampleActor(pl.actors[fin.shooter], t, 0), b = pl.ball(Math.min(t, fin.tEnd));
      return { t, pos: this.finishPos(pl, t), see: (t > fin.tShot + 0.1 ? [b] : [[q.x, 1, q.z], b]) as V3[] };
    });
    this.clearView("f" + ka.id, pl, [fin.shooter, fin.passer ?? "", pl.keeper ?? "", fin.outcome === "blocked" ? this.blocker(pl) : ""], at);
    const f = this.fig(fin.shooter);
    // the lens never goes through a head
    if (u > fin.tShot && Math.hypot(f.headPos.x - pos[0], f.headPos.y - pos[1], f.headPos.z - pos[2]) < 1.1) f.group.visible = false;
    this.grass.at(pos[0] + g[0] * 5, pos[2] + g[1] * 5);
    return { cam, lens: {}, tag: u < fin.tShot + 0.05 ? { id: fin.shooter, at: [f.headPos.x, f.headPos.y + 0.62, f.headPos.z] } : null };
  }

  protected replay(ka: KeyAction, u: number, T: number): Shot {
    const pl = this.plays[ka.id]!, { fin, S, goalDir: g } = pl, V = this.vertical, asp = this.w / this.h;
    void T;
    const rp = replayOf(fin);
    const map = (kn: [number, number][], x: number) => {
      for (let i = 1; i < kn.length; i++) if (x <= kn[i][0]) return lerp(kn[i - 1][1], kn[i][1], (x - kn[i - 1][0]) / (kn[i][0] - kn[i - 1][0]));
      return kn[kn.length - 1][1];
    };
    const side: [number, number] = [-g[1], g[0]];
    const zone: [number, number, number] = V ? [0.84, -0.3, 0.64] : [0.8, -0.62, 0.62];
    if (u < rp.cut) {
      // low in front of the striker as he hits it
      const sg = fin.foot === "left" ? 1 : -1, y = fin.header ? 1.4 : 0.42;
      const at = (k: number): V3 => [S[0] + g[0] * lerp(3.6, 3.2, k) + side[0] * lerp(2.0, 1.6, k) * sg, y, S[2] + g[1] * lerp(3.6, 3.2, k) + side[1] * lerp(2.0, 1.6, k) * sg];
      const view = (x: number): Cam => {
        const t = map(rp.a, x), me = this.bodyAt(pl, fin.shooter, t), b = pl.ball(Math.min(t, fin.tShot + 0.02));
        return fit(at(x / rp.cut), [...me, { p: mixV(me[1].p, b, 1 - smooth(1.6, 2.6, Math.hypot(b[0] - S[0], b[2] - S[2]))), r: 0.2 }], asp, zone, V ? [38, 74] : [26, 52]);
      };
      this.playAt(ka, map(rp.a, u));
      this.clearView("a" + ka.id, pl, [fin.shooter], [0, 0.5, 1].map((x) => ({ t: map(rp.a, x * rp.cut), pos: at(x), see: [S, sampleActor(pl.actors[fin.shooter], map(rp.a, x * rp.cut), 0)].map((q) => (Array.isArray(q) ? q : [q.x, 1, q.z])) as V3[] })));
      this.grass.at(S[0], S[2]);
      return { cam: steady(view, u, 0, rp.cut), lens: {} };
    }
    const z = pl.hit?.z ?? pl.target[2], ty = clamp(pl.hit?.y ?? pl.target[1], 0.3, 2.3), part = (x: number) => (x - rp.cut) / (rp.dur - rp.cut);
    const goal = fin.outcome === "goal", blocked = fin.outcome === "blocked";
    const c = pl.ball(fin.tEnd), s = z > 0 ? 1 : -1, zz = clamp(z, -3.4, 3.4), ke = blocked ? this.blocker(pl) : pl.keeper ?? "";
    // a goal from behind the net, the ball coming at the lens; else in front of the post he dives to, or beside the man who blocks it
    const at = (q: number): V3 => (goal ? [HL + lerp(5.2, 4.8, q), lerp(1.2, 1.4, q), clamp(z * 0.75, -2.6, 2.6)]
      : blocked ? [c[0] - g[0] * 0.6 + side[0] * s * lerp(4.6, 4.2, q), 0.8, c[2] - g[1] * 0.6 + side[1] * s * lerp(4.6, 4.2, q)]
      : [HL - lerp(6.2, 5.4, q), 0.8, zz + s * lerp(3.0, 2.5, q)]);
    const view = (x: number): Cam => {
      const t = map(rp.b, x), pos = at(part(x));
      if (goal) {
        const b = mixV(pl.ball(t), mixV(pl.ball(t - 0.06), pl.ball(t + 0.06), 0.5), 0.5), pts: Must[] = [{ p: b, r: 0.5 }, { p: [HL + 1, ty, z], r: 0.5 }, { p: [HL + 1, 0.1, z], r: 0.1 }];
        if (pl.keeper) pts.push(...this.bodyAt(pl, pl.keeper, t, V ? 0.7 : 0.85, [HL, 1, z]));
        return fit(pos, pts, asp, zone, V ? [46, 74] : [32, 56]);
      }
      const now = pl.ball(t), nb = 1 - smooth(1.2, 3, Math.hypot(now[0] - c[0], now[2] - c[2]));
      return fit(pos, [{ p: mixV(c, now, nb), r: 0.4 }, ...(ke ? this.bodyAt(pl, ke, t, 1, c) : []), { p: c, r: 0.4 }, ...(blocked ? this.bodyAt(pl, fin.shooter, t, 0.6, c) : [])], asp, zone, V ? [44, 76] : [30, 54]);
    };
    this.playAt(ka, map(rp.b, u));
    this.clearView("b" + ka.id, pl, [ke], [0, 0.33, 0.66, 1].map((x) => ({ t: map(rp.b, lerp(rp.cut, rp.dur, x)), pos: at(x), see: (goal ? [[HL, ty, z]] : blocked ? [c] : [c, [HL - 1, 1, zz * 0.3]]) as V3[] })));
    this.grass.at(HL - 2, z);
    return { cam: steady(view, u, rp.cut, rp.dur), lens: {} };
  }

  // ---------------------------------------------------------------- what it meant to them
  protected react(ka: KeyAction, u: number, T: number): Shot {
    const pl = this.plays[ka.id], V = this.vertical, side = ka.side, home = side === "home";
    const seed = ka.minute + ka.player.length * 3 + Number(ka.player.replace(/\D/g, "").slice(-3));
    this.ball.group.visible = false;
    const mates = (n: number) => onPitch(this.input, ka.minute)[side].filter((p) => p.id !== ka.player && p.pos !== "GK").sort((a, b) => Number(b.id === ka.assist) - Number(a.id === ka.assist) || hash(a.number + seed) - hash(b.number + seed)).slice(0, n);
    if (ka.kind === "goal" && !ka.own_goal) {
      // three goals, three celebrations: arms out at the lens, the leaping punch, the bouncing huddle
      const nth = this.input.recap.key_actions.filter((q) => q.kind === "goal").indexOf(ka), kind = [1, 2, 0][nth % 3];
      const s = (pl?.S[2] ?? 1) >= 0 ? 1 : -1;
      // toward the corner in front of the fans; the lens runs ahead of him
      const O: [number, number] = [37, s * 23], d: [number, number] = [-0.35, -s * 0.94];
      const v = 6.2;
      const run = kind === 0 ? (x: number) => (x < 0.7 ? v * x : v * 0.7 + 1.5 * (1 - Math.exp(-(x - 0.7) * 3))) : kind === 1 ? (x: number) => (x < 1.9 ? v * 0.82 * x : v * 0.82 * 1.9 + (x - 1.9) * 1.6) : (x: number) => (x < 0.62 ? v * x : v * 0.62 + 1.7 * (1 - Math.exp(-(x - 0.62) * 3)));
      const at = (x: number, o = 0): [number, number] => [O[0] + d[0] * x - d[1] * o, O[1] + d[1] * x + d[0] * o];
      const yaw = yawOf(d);
      const roar = mixFace(FACES.joy, FACES.roar, kind === 1 ? 0 : smooth(1.2, 1.45, u)), crew = mates(kind === 0 ? 5 : 4);
      /** everyone in the party at x seconds: the scorer first */
      const party = (x: number): Array<Omit<Stand, "id" | "face" | "t">> => {
        const ph = run(x) / 1.9, p = at(run(x));
        const pose = kind === 0 ? P.mixPose(P.plane(6, ph, x), P.cheerJump(x - 0.7), smooth(0.4, 0.85, x)) : kind === 1 ? P.plane(5, ph, x) : P.mixPose(P.plane(6, ph, x), P.punch(x - 0.62), smooth(0.36, 0.6, x));
        return [{ x: p[0], z: p[1], yaw, pose }, ...crew.map((_, i) => {
          const o = [1.2, -1.25, 2.3, -2.35, 1.9][i], lag = [2.6, 3.3, 4.6, 5.2, 6.4][i], reach = [0.35, 0.5, 1.1, 1.3, 2.4][i], end = run(9) - reach;
          const free = run(Math.min(x, 0.7)) - lag + Math.max(0, x - 0.7) * 5, way = kind === 1 ? run(x) - lag * 0.7 : end - Math.log1p(Math.exp((end - free) * 2.2)) / 2.2;
          // he slows as he gets there and starts to jump
          const stop = kind === 1 ? 0 : smooth(1.6, 0.2, end - way), q = at(way, o), legs = way / 1.9 + i * 0.3;
          return { x: q[0], z: q[1], yaw: yaw - o * lerp(0.08, 0.5, stop), pose: P.mixPose(P.mixPose(P.move(5, legs, x), P.plane(5, legs, x), i === 1 ? 1 : 0.35), P.cheerJump(x, i * 0.4), stop), gaze: [-o * 0.4, 0] as [number, number] };
        })];
      };
      const w5 = [1, 3, 4, 3, 1], near = w5.map((_, j) => party(u + (j - 2) * 0.05));
      near[2].forEach((q, i) => {
        const mean = (f: (o: (typeof near)[0][0]) => number) => near.reduce((a, l, j) => a + f(l[i]) * w5[j], 0) / 12;
        this.put(i ? crew[i - 1].id : ka.player, mean((o) => o.x), 0, mean((o) => o.z), mean((o) => o.yaw), P.meanPose(near.map((l) => l[i].pose), w5), i === 0 ? roar : i === 3 ? FACES.roar : FACES.joy, u, q.gaze);
      });
      crowdU.uWild.value = home ? 1 : 0.05;
      crowdU.uWildAway.value = home ? 0.05 : 1;
      // the crowd behind him is his own end's
      const lead = V ? 4.7 : 4.6;
      const view = (x: number): Cam => {
        const p = at(run(x)), c = at(run(x) + lead - smooth(0.6, 2.8, x) * 1.2, lerp(-1.4, -0.5, smooth(0, 2.8, x)));
        return { pos: [c[0], lerp(0.7, 0.9, smooth(0, 2.4, x)), c[1]], look: [p[0], 1.2 + (V ? 0.1 : 0), p[1]], fov: V ? 52 : 36, up: V ? 0.34 : 0 };
      };
      const p = at(run(u));
      this.grass.at(p[0] + d[0] * 2, p[1] + d[1] * 2);
      return { cam: steady(view, u, 0, 9, 0.45), lens: {} };
    }
    // a miss or a save: one man alone with it
    const save = ka.kind === "save", chance = ka.kind === "chance" || ka.own_goal;
    const X = HL - (save ? 3.5 : 12), Z = clamp((pl?.S[2] ?? 0) * 0.4, -5, 5);
    const yaw = save ? -Math.PI / 2 + 0.35 : -Math.PI / 2 - 0.3;
    const pose = save ? P.soft((x) => P.mixPose(P.pose({ py: 0.6, cX: 0.4, hX: -0.3 }), P.fists(x), smooth(0, 0.5, x)), u) : chance ? P.headInHands(u) : P.fists(u * 0.8);
    const face = save ? FACES.roar : chance ? mixFace(FACES.shock, FACES.pain, smooth(0.5, 0.8, u)) : FACES.focus;
    this.put(ka.player, X, 0, Z, yaw, pose, face, u);
    const other = save ? pl?.fin.shooter : pl?.keeper;
    if (other && other !== ka.player) {
      const ps = save || ka.own_goal ? P.headInHands(u + 0.4) : P.fists(u + 0.3);
      this.put(other, X + (save ? -0.2 : 4.5), 0, Z + (save ? 2.6 : 2.4), yaw + (save ? 0.5 : 0.1), ps, save || ka.own_goal ? FACES.pain : FACES.roar, u + 2);
    }
    crowdU.uWild.value = crowdU.uWildAway.value = 0.3;
    if (save || ka.own_goal) (home ? crowdU.uWild : crowdU.uWildAway).value = 0.8;
    const a = lerp(-0.25, 0.12, smooth(0, 2, u));
    const R = V ? 4.7 : 4.4;
    const cam: Cam = { pos: [X - Math.cos(a) * R, 1.0, Z + 0.7 + Math.sin(a) * R], look: [X, V ? 1.12 : 1.0, Z + (V ? 0.35 : -0.7)], fov: (V ? 46 : 32) - u * 1.2, up: V ? 0.32 : 0 };
    this.grass.at(X - 2, Z);
    return { cam, lens: {} };
  }

  // ---------------------------------------------------------------- the board
  protected boardAll(list: Array<{ id: string; p: [number, number]; on?: boolean }>, drop: (i: number) => number, glow: (id: string) => number, dim: number, size = 1) {
    for (const p of this.board.pucks.values()) p.group.visible = false;
    list.forEach((q, i) => {
      let k = this.board.pucks.get(q.id);
      if (!k) {
        const p = playerOf(this.input, q.id), t = this.input.match[p.side];
        k = new Puck(p.number, p.pos === "GK" ? t.keeper : t.kit);
        k.rot(this.vertical ? Math.PI / 2 : 0);
        this.board.pucks.set(q.id, k);
        this.board.group.add(k.group);
      }
      const w = w2(q.p), y = drop(i);
      k.group.visible = true;
      k.group.position.set(w[0], y * 14, w[1]);
      k.group.rotation.set(y * 0.5 * Math.sin(i), 0, y * 0.5 * Math.cos(i * 2));
      const g = glow(q.id);
      k.glow.value = g;
      k.dim.value = q.on ? 0 : dim;
      k.group.scale.setScalar(size * (1 + g * 0.14));
    });
  }
  protected overview(): Cam {
    return this.vertical ? { pos: [-128, 158, 0], look: [2, 0, 0], fov: 38 } : { pos: [0, 92, 98], look: [0, 0, 3], fov: 38 };
  }
  protected views = new Map<string, Cam>();
  /** the board from above, framed on everywhere the 22 and the ball go in this move, clear of the caption */
  protected whole(ka: KeyAction, plan: Plan, dur: number): Cam {
    let c = this.views.get(ka.id);
    if (!c) {
      let x0 = 99, x1 = -99, z0 = 99, z1 = -99;
      for (let t = 0; t <= dur; t += 0.25)
        for (const q of [...boardAt(this.input, plan, t).map((m) => m.p), ballAt(plan, t)]) {
          const [x, z] = w2([q[0], q[1]]);
          x0 = Math.min(x0, x); x1 = Math.max(x1, x); z0 = Math.min(z0, z); z1 = Math.max(z1, z);
        }
      // the goal they attack is always in the picture
      x1 = Math.max(x1, 54);
      const mx = (x0 + x1) / 2, mz = (z0 + z1) / 2, V = this.vertical;
      const edge = [x0 - 2.6, x1 + 2.6].flatMap((x) => [z0 - 2.6, z1 + 2.6].map((z) => [x, 0, z] as V3)), zone = V ? [0.96, -0.8, 0.5] : [0.95, -0.52, 0.8];
      const cam: Cam = { pos: V ? [mx - 44, 150, 0] : [mx * 0.7, 118, mz + 62], look: [mx, 0, mz], fov: 40, up: (zone[1] + zone[2]) / 2 };
      // aim and zoom until the four corners just fill the free part of the picture
      for (let k = 0; k < 12; k++) {
        const q = edge.map((p) => project(cam, p, this.w, this.h)), xs = q.map((p) => (p[0] / this.w) * 2 - 1), ys = q.map((p) => 1 - (p[1] / this.h) * 2);
        const wide = Math.max(...xs) - Math.min(...xs), tall = Math.max(...ys) - Math.min(...ys), offX = (Math.max(...xs) + Math.min(...xs)) / 2, offY = (Math.max(...ys) + Math.min(...ys)) / 2 - cam.up!;
        const far = Math.tan((cam.fov * Math.PI) / 360) * Math.hypot(cam.pos[0] - cam.look[0], cam.pos[1], cam.pos[2] - cam.look[2]), asp = this.w / this.h;
        if (V) cam.pos = [cam.pos[0], cam.pos[1], cam.look[2] + offX * far * asp]; // straight above the middle, so the touchlines stand upright
        cam.look = V ? [cam.look[0] + offY * far, 0, cam.look[2] + offX * far * asp] : [cam.look[0] + offX * far * asp, 0, cam.look[2] - offY * far];
        cam.fov = clamp((Math.atan(Math.tan((cam.fov * Math.PI) / 360) * Math.max(wide / (2 * zone[0]), tall / (zone[2] - zone[1]))) * 360) / Math.PI, 12, 75);
      }
      c = cam;
      this.views.set(ka.id, c);
    }
    return c;
  }
  protected boardShot(ka: KeyAction, seg: Segment, u: number, T: number): Shot {
    const plan = this.plans[ka.id];
    const b = ballAt(plan, u);
    // one still view that holds all 22 for the whole move: nobody is ever cut off, so nobody comes or goes
    let cam = this.whole(ka, plan, seg.dur);
    cam = { ...cam, fov: cam.fov * (1 + 0.05 * (1 - smooth(0, 1.2, u))) };
    // toward the end of the move the lens leans in on the man who will finish it
    if (this.plays[ka.id]) {
      const k = 0.3 * smooth(seg.dur - 1.1, seg.dur + 0.2, u), q = ballAt(plan, seg.dur), c = w2([q[0], q[1]]);
      cam = { ...cam, pos: mixV(cam.pos, [c[0] + (cam.pos[0] - cam.look[0]), cam.pos[1], c[1] + (cam.pos[2] - cam.look[2])], k), look: mixV(cam.look, [c[0], 0, c[1]], k), fov: cam.fov * (1 - 0.6 * k) };
    }
    const men = boardAt(this.input, plan, u);
    // how close the ball is to a man of this move, 1 at his feet: he glows for as long as he has it, runs with the ball included
    const has = Object.fromEntries(men.map((m) => [m.id, plan.keys[m.id] ? 1 - smooth(1, 3.2, Math.hypot(m.p[0] - b[0], m.p[1] - b[1])) : 0]));
    const near = Math.max(0, ...Object.values(has));
    const glow = (id: string) => (has[id] === near ? near : 0);
    this.boardAll(men, () => 0, glow, 0, 1.4);
    this.board.lines.value = 1;
    const w = w2([b[0], b[1]]);
    const h = b[2] * 2.2 + 1.5;
    this.board.ball.group.visible = true;
    // the ball lies just ahead of the man who has it, so it never hides his number and never gets lost on a white puck
    this.board.ball.group.position.set(w[0] + 2.9 * near, h, w[1]);
    this.board.ball.group.scale.setScalar(8.5);
    this.board.ball.group.rotation.set(u * 5, 0, -u * 7);
    const pts: THREE.Vector3[] = [];
    const t0 = plan.ball[0].t0;
    for (let i = 0; i < 90; i++) {
      const q = ballAt(plan, Math.max(t0, u - i * 0.045)), v = w2([q[0], q[1]]);
      pts.push(new THREE.Vector3(v[0], 0.35 + q[2] * 2.2, v[1]));
    }
    this.boardLine(pts, cam.pos);
    // who has it
    let tag: Shot["tag"] = null;
    let best = 0.05;
    for (const id of Object.keys(plan.keys)) {
      const g = glow(id);
      if (g > best && u < seg.dur - 0.3) {
        best = g;
        const p = boardAt(this.input, plan, u).find((q) => q.id === id);
        if (p) {
          const c = w2(p.p);
          tag = { id, at: this.vertical ? [c[0] + 5.6, 1.5, c[1]] : [c[0], 1.5, c[1] - 4.6] };
        }
      }
    }
    return { cam, lens: { vig: 0.3 }, tag };
  }
  protected boardLine(pts: THREE.Vector3[], cam: V3) {
    // resample to the ribbon's own length so a long move is drawn whole
    const n = this.board.line.N, out: THREE.Vector3[] = [];
    for (let i = 0; i < n; i++) out.push(pts[Math.round((i / (n - 1)) * (pts.length - 1))]);
    this.board.line.set(out, new THREE.Vector3(...cam), pts[0].distanceTo(pts[pts.length - 1]) > 0.5 ? 1 : 0, 0.75);
  }

  protected hook(u: number, T: number): Shot {
    const sq = onPitch(this.input, 0);
    const list = [...sq.home.map((p) => ({ id: p.id, p: p.slot!, on: true })), ...sq.away.map((p) => ({ id: p.id, p: [L - p.slot![0], W - p.slot![1]] as [number, number], on: true }))].sort((a, b) => a.p[0] - b.p[0]);
    const fall = (i: number) => {
      const x = clamp((u - 0.25 - i * 0.035) / 0.42);
      return x < 0.62 ? 1 - Math.pow(x / 0.62, 2) : x < 0.86 ? 0.07 * Math.sin(((x - 0.62) / 0.24) * Math.PI) : 0;
    };
    this.boardAll(list, fall, () => 0, 0);
    this.board.lines.value = smooth(0, 1.1, u);
    this.board.ball.group.visible = u > 1.2;
    this.board.ball.group.scale.setScalar(6.2);
    this.board.ball.group.position.set(0, 1.0 + 12 * (1 - smooth(1.2, 1.5, u)), 0);
    this.board.line.mesh.visible = false;
    const o = this.overview(), k = smooth(0, 2.6, u);
    const cam: Cam = { pos: mixV(add(o.pos, this.vertical ? [30, 20, 34] : [38, 14, 10]), mixV(o.pos, o.look, 0.08), k), look: o.look, fov: o.fov + 3 * (1 - k) };
    return { cam, lens: { vig: 0.3 } };
  }

  protected potm(u: number, T: number): Shot {
    const id = this.input.recap.player_of_match.player, p = playerOf(this.input, id), V = this.vertical;
    this.ball.group.visible = false;
    // he faces away from his own end, so his own people fill the picture behind him
    const h = p.side === "home" ? 1 : -1;
    setMood({ ...NIGHT, keyI: 1.9, dir: [-0.75 * h, 0.62, 0.35], groundI: 0.2 });
    const f = this.put(id, -6 * h, 0, 0, (Math.PI / 2) * -h, P.soft(P.lift, u), mixFace(FACES.smug, FACES.joy, smooth(0.4, 0.7, u)), u + 1);
    this.trophy.visible = true;
    const a = f.handPos[0];
    this.trophy.position.set(a.x, a.y + 0.03, a.z);
    this.trophy.rotation.set(0, Math.PI / 2, 0);
    this.papers[p.side].set(u - 0.4, [-7 * h, 0, 0], 4);
    crowdU.uWild.value = p.side === "home" ? 1 : 0.15;
    crowdU.uWildAway.value = p.side === "away" ? 1 : 0.15;
    const an = lerp(-0.75, 0.32, smooth(-0.6, 3.8, u)), R = lerp(V ? 5.6 : 5.0, V ? 4.7 : 4.1, smooth(0, 3.4, u));
    const cam: Cam = { pos: [(-6 - Math.cos(an) * R) * h, 0.75, Math.sin(an) * R], look: [-6 * h, V ? 1.12 : 1.22, V ? 0 : -0.95 * h], fov: V ? 50 : 36, up: V ? 0.3 : 0 };
    this.grass.at(-7.5 * h, 0);
    return { cam, lens: {} };
  }
  protected end(u: number, T: number): Shot {
    const o = this.overview();
    // the pucks are swept off the board: the score stands on its own
    this.boardAll([], () => 0, () => 0, 0);
    this.board.ball.group.visible = false;
    this.board.line.mesh.visible = false;
    this.board.lines.value = 1;
    return { cam: { ...o, pos: mixV(mixV(o.pos, o.look, 0.12), o.pos, smooth(0, 2.6, u)) }, lens: { exposure: 0.4, vig: 0.4 } };
  }

  segAt(T: number): { seg: Segment; u: number } {
    const s = this.tl.segments;
    let i = 0;
    while (i < s.length - 1 && T >= s[i + 1].start - 1e-6) i++;
    return { seg: s[i], u: T - s[i].start };
  }
  /** up to six players side by side in close-up, to check their looks (the Lineup composition) */
  lineup(ids: string[], frame: number) {
    setMood({ ...NIGHT, keyI: 1.9, dir: [0.35, 0.62, 0.75], groundI: 0.2 });
    U.uTime.value = 1;
    this.clear();
    this.ball.group.visible = false;
    ids.forEach((id, i) => this.put(id, (i - (ids.length - 1) / 2) * 0.82, 0, 0, 0, P.lift(0), FACES.calm, 1));
    const cam: Cam = { pos: [0, 1.5, 5.2], look: [0, 1.05, 0], fov: 30 };
    aim(this.cam, cam);
    this.r.render(this.stage, this.cam, {}, new THREE.Vector3(), 6);
  }
  draw(T: number, frame: number): Shot {
    const { seg, u } = this.segAt(T);
    const ka = this.input.recap.key_actions.find((k) => k.id === seg.action)!;
    U.uTime.value = T;
    const onBoard = seg.kind === "hook" || seg.kind === "action" || seg.kind === "end";
    let shot: Shot;
    let at = new THREE.Vector3(), R = 9;
    if (onBoard) {
      setMood(LAMP);
      shot = seg.kind === "hook" ? this.hook(u, T) : seg.kind === "end" ? this.end(u, T) : this.boardShot(ka, seg, u, T);
      R = 95;
    } else {
      setMood(NIGHT);
      this.clear();
      shot = seg.kind === "finish" ? this.finish(ka, u, T) : seg.kind === "replay" ? this.replay(ka, u, T) : seg.kind === "potm" ? this.potm(u, T) : this.react(ka, u, T);
      const c = shot.cam, l = new THREE.Vector3(c.look[0] - c.pos[0], 0, c.look[2] - c.pos[2]);
      R = seg.kind === "finish" ? 15 : 8;
      at = new THREE.Vector3(c.pos[0], 0, c.pos[2]).addScaledVector(l.normalize(), R * 0.85);
    }
    aim(this.cam, shot.cam);
    if (!onBoard) {
      // people the lens cannot see are not drawn (the margin keeps their shadows)
      const fr = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(this.cam.projectionMatrix, this.cam.matrixWorldInverse));
      for (const f of this.figs.values()) if (f.group.visible) f.group.visible = fr.intersectsSphere(new THREE.Sphere(new THREE.Vector3(f.headPos.x, 0.9, f.headPos.z), 2.4));
    }
    this.r.render(onBoard ? this.desk : this.stage, this.cam, shot.lens, at, R);
    return shot;
  }
}
