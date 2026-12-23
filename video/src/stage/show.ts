// The whole video as one function of time: which scene is on, where everything stands, where the lens is.
import * as THREE from "three";
import { boardAt, ballAt, buildTimeline, onPitch, planAction, replayOf, L, W } from "../recap/plan.mjs";
import type { Finish, Plan, Segment, Timeline } from "../recap/plan.mjs";
import { playerOf, shortName } from "../recap/cast";
import type { KeyAction, RecapInput } from "../recap/types";
import { Board, LAMP, Puck } from "./board";
import { FACES, Figure, mixFace } from "./figure";
import type { Face } from "./figure";
import { plain, setMood, solid, U } from "./light";
import { makePlay, sampleActor, w2, yawOf } from "./play";
import type { Play, V3 } from "./play";
import * as P from "./pose";
import type { Pose } from "./pose";
import { Renderer } from "./post";
import type { Lens } from "./post";
import { clamp, hash, lerp, smooth } from "./sdf";
import { BallMesh, Confetti, crowdU, Grass, HL, HW, netState, NIGHT, PITCH_PARS, Stadium, Trail } from "./world";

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
/** the finish starts on the passer and cuts to the scorer just after the ball has left */
export const cutAt = (fin: Finish) => (fin.passer ? fin.tPass + Math.min(0.36, (fin.tRecv - fin.tPass) * 0.5) : -1);
/** hand-held drift, plus a kick that dies away after a hit */
export const alive = (c: Cam, t: number, amt = 0.012, hits: Array<[number, number]> = []): Cam => {
  const d = Math.hypot(c.look[0] - c.pos[0], c.look[1] - c.pos[1], c.look[2] - c.pos[2]);
  let k = 0;
  for (const [age, s] of hits) if (age >= 0 && age < 0.6) k += s * Math.exp(-age * 9);
  const n = (f: number, o: number) => Math.sin(t * f + o) * 0.6 + Math.sin(t * f * 2.3 + o * 1.7) * 0.4;
  const sh = (o: number) => Math.sin(t * 71 + o) * k;
  return { ...c, look: [c.look[0] + (n(0.9, 1) * amt + sh(0) * 0.05) * d * 0.5, c.look[1] + (n(1.1, 4) * amt * 0.7 + sh(2) * 0.05) * d * 0.5, c.look[2] + (n(0.8, 2) * amt + sh(4) * 0.05) * d * 0.5], roll: (c.roll ?? 0) + n(0.7, 3) * amt * 25 + sh(1) * 1.2 };
};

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
  trail = new Trail("#dff3ff");
  grass = new Grass();
  turf = new Confetti(["#3f7d2a", "#6a4a22", "#2f6a20", "#8a6a3a"], 90, 0.035);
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
    this.stage.add(st.group, this.figBox, this.ball.group, this.trail.mesh, this.grass.mesh, this.turf.mesh, this.trophy);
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
    this.trail.mesh.visible = false;
    this.turf.mesh.visible = false;
    for (const p of Object.values(this.papers)) p.mesh.visible = false;
    netState(null, 0);
    crowdU.uWild.value = crowdU.uWildAway.value = 0.12;
  }
  protected setBall(p: V3, travel: number, dir: [number, number]) {
    this.ball.group.position.set(...p);
    this.ball.group.quaternion.setFromAxisAngle(new THREE.Vector3(dir[1], 0, -dir[0]).normalize(), travel / 0.15);
  }

  // ---------------------------------------------------------------- a play at time t
  protected playAt(ka: KeyAction, t: number, camPos: V3) {
    const pl = this.plays[ka.id]!;
    const ball = pl.ball(t);
    pl.ids.forEach((id, i) => {
      const s = sampleActor(pl.actors[id], t, i * 1.7, ball);
      const prev = pl.actors[id].a.face(t - 0.09);
      this.put(id, s.x, s.y, s.z, s.yaw, s.pose, mixFace(FACES[prev], FACES[s.face], 0.5), t, s.gaze);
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
    if (t > tShot) {
      const pts: THREE.Vector3[] = [];
      for (let i = 0; i < 26; i++) pts.push(new THREE.Vector3(...pl.ball(Math.max(tShot, Math.min(t, tEnd + 0.1) - i * 0.011))));
      this.trail.set(pts, new THREE.Vector3(...camPos), smooth(tShot, tShot + 0.06, t) * (1 - smooth(tEnd + 0.05, tEnd + 0.35, t)), 0.15);
    }
    if (!pl.fin.header) this.turf.set(t - tShot, [pl.S[0], 0.03, pl.S[2]], 1, 1);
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
    const k = smooth(0, fin.tShot + 0.1, u), k2 = smooth(fin.tShot, fin.tEnd + 0.4, u);
    const back = lerp(6.4, V ? 4.6 : 4.4, k) - k2 * 0.7, off = lerp(2.8, 1.9, k) * sg;
    let pos: V3 = [S[0] - g[0] * back + side[0] * off, lerp(2.6, 1.55, k) - k2 * 0.15, S[2] - g[1] * back + side[1] * off];
    if (fin.A && fin.passer) {
      const A = w2(fin.A), R = w2(fin.recv), d = Math.hypot(R[0] - A[0], R[1] - A[1]) || 1, dx = (R[0] - A[0]) / d, dz = (R[1] - A[1]) / d;
      if (u < cutAt(fin)) {
        // over the passer's shoulder, creeping in
        const r = lerp(3.9, 3.3, smooth(0, cutAt(fin), u));
        pos = [A[0] - dx * r - dz * 1.15 * sg, 1.2, A[1] - dz * r + dx * 1.15 * sg];
      } else {
        // then behind the man it is meant for, running with him while it arrives
        const q = sampleActor(pl.actors[fin.shooter], u, 0), h = smooth(fin.tShot - 0.55, fin.tShot, u);
        pos = [pos[0] + (q.x - S[0]) * (1 - h), lerp(1.15, pos[1], h), pos[2] + (q.z - S[2]) * (1 - h)];
      }
    }
    pos[2] = clamp(pos[2], -HW - 2.6, HW + 2.6);
    // once it is struck the lens leaves the shooter and chases the ball to the goal, to see it go in (or not)
    const E = pl.ball(fin.tEnd), dx = E[0] - S[0], dz = E[2] - S[2], l = Math.hypot(dx, dz) || 1, c = smooth(fin.tShot + 0.02, fin.tShot + 0.34, u);
    const gap = Math.min(4.6, Math.max(3.2, l * 0.55)), near = Math.max(0.6, 1 - 0.06 * Math.max(0, u - fin.tEnd));
    // on the side the keeper is not
    const kq = pl.keeper ? sampleActor(pl.actors[pl.keeper], fin.tEnd, 0) : null;
    const kx = kq ? (kq.x - E[0]) * (-dz / l) + (kq.z - E[2]) * (dx / l) : 0, sd = fin.outcome === "goal" && Math.abs(kx) > 0.3 ? -Math.sign(kx) * 1.5 : sg * 1.1;
    // never past the ball: always a few metres behind where it is now
    const bn = this.softBall(pl, u, 0.2), run = clamp((bn[0] - S[0]) * (dx / l) + (bn[2] - S[2]) * (dz / l), 0, l) - gap * near;
    const la = lerp(sg * 1.7, sd, smooth(fin.tShot + 0.25, Math.max(fin.tShot + 0.5, fin.tEnd), u));
    const end: V3 = [S[0] + (dx / l) * run + (-dz / l) * la, 1.55, S[2] + (dz / l) * run + (dx / l) * la];
    return mixV(pos, end, c);
  }
  protected finish(ka: KeyAction, u: number, T: number): Shot {
    const pl = this.plays[ka.id]!, { fin, goalDir: g } = pl, V = this.vertical;
    const pos = this.finishPos(pl, u);
    this.playAt(ka, u, pos);
    const at = [0, 0.25, 0.5, 0.75, 1, 1.15, 1.35, 1.6, 1.8, 2, 2.4].map((x) => {
      // 0 to 1 up to the shot, 1 to 2 its flight, then what follows
      const t = x <= 1 ? x * fin.tShot : x <= 2 ? lerp(fin.tShot, fin.tEnd, x - 1) : fin.tEnd + 0.5, q = sampleActor(pl.actors[fin.shooter], t, 0), b = pl.ball(Math.min(t, fin.tEnd));
      return { t, pos: this.finishPos(pl, t), see: (t > fin.tShot + 0.1 || (fin.passer && t < cutAt(fin)) ? [b] : [[q.x, 1, q.z], b]) as V3[] };
    });
    this.clearView("f" + ka.id, pl, [fin.shooter, fin.passer ?? "", pl.keeper ?? "", fin.outcome === "blocked" ? this.blocker(pl) : ""], at);
    if (pl.keeper && u > fin.tShot) {
      // no one the lens flies past fills the picture
      for (const id of [pl.keeper, fin.shooter]) {
        const q = this.fig(id);
        if (Math.hypot(q.headPos.x - pos[0], q.headPos.y - pos[1], q.headPos.z - pos[2]) < 1.9) q.group.visible = false;
      }
    }
    const k2 = smooth(fin.tShot + 0.05, Math.min(fin.tShot + 0.4, fin.tEnd), u);
    const me = this.body(fin.shooter), b = this.softBall(pl, u), c0 = me[0].p;
    // before the cut: the passer and the ball. After it: the man who will hit it, and the ball once it is near
    const first = !!fin.passer && u < cutAt(fin), him = first ? this.body(fin.passer!) : me;
    const near = first ? 1 - smooth(4, 7, Math.hypot(b[0] - him[1].p[0], b[2] - him[1].p[2])) : smooth(11, 6, Math.hypot(b[0] - me[1].p[0], b[2] - me[1].p[2]));
    const real = pl.ball(Math.min(u, fin.tEnd + 0.3)), ball: V3 = mixV(mixV(him[1].p, b, near), real, k2);
    const pts: Must[] = [0, 1].map((i) => ({ p: mixV(him[i].p, ball, k2), r: lerp(him[i].r, 0.4, k2) }));
    pts.push({ p: ball, r: 0.35 });
    // the goal comes into the picture as he shapes to hit it; with the ball on its way, the post it heads for and the keeper
    const kg = first ? 0 : smooth(fin.tShot - 0.7, fin.tShot, u);
    const T1: V3 = [HL, 1.5, clamp(pl.target[2], -3.3, 3.3)];
    pts.push({ p: mixV(pts[0].p, T1, kg), r: lerp(0.5, 1.1, k2) * kg });
    const kr = pl.keeper ? this.fig(pl.keeper).root : null, kd = kr ? smooth(2.6, 4.2, Math.hypot(kr.x - pos[0], kr.z - pos[2])) : 0;
    if (pl.keeper) pts.push(...this.body(pl.keeper, 0.75 * k2 * kd, T1).map((q) => ({ p: mixV(pts[0].p, q.p, k2), r: q.r * k2 })));
    const f0 = fit(pos, pts, this.w / this.h, V ? [0.86, lerp(-0.6, -0.34, k2), 0.66] : [0.8, -0.72, 0.7], V ? [40, first ? 62 : 90] : [28, first ? 48 : 66], 1.5);
    const cam = alive(f0, T, 0.008, [[u - fin.tShot, 0.5], [u - fin.tEnd, fin.outcome === "off_target" ? 0 : 1]]);
    const d = Math.hypot(pos[0] - c0[0], pos[1] - 1, pos[2] - c0[2]);
    this.grass.at(pos[0] + g[0] * 5, pos[2] + g[1] * 5);
    const speed = smooth(fin.tShot, fin.tShot + 0.06, u) * (1 - smooth(fin.tShot + 0.12, fin.tShot + 0.36, u));
    const c = project(cam, pl.ball(u), 1, 1);
    const f = this.fig(fin.shooter);
    return { cam, lens: { focus: lerp(d, Math.hypot(pos[0] - ball[0], pos[2] - ball[2]) + 0.3, k2), blur: 5, streak: Math.max(speed * 0.09, 0.3 * (1 - smooth(0, 0.3, u))), streakAt: u < 0.3 ? [0.5, 0.5] : [c[0], 1 - c[1]], flash: 0.28 * Math.max(0, 1 - Math.abs(u - fin.tEnd - 0.03) / 0.07) * (fin.outcome === "goal" ? 1 : 0) }, tag: !first && u < fin.tShot + 0.05 ? { id: fin.shooter, at: [f.headPos.x, f.headPos.y + 0.62, f.headPos.z] } : null };
  }

  protected replay(ka: KeyAction, u: number, T: number): Shot {
    const pl = this.plays[ka.id]!, { fin, S, goalDir: g } = pl, V = this.vertical, asp = this.w / this.h;
    const rp = replayOf(fin);
    const map = (kn: [number, number][], x: number) => {
      for (let i = 1; i < kn.length; i++) if (x <= kn[i][0]) return lerp(kn[i - 1][1], kn[i][1], (x - kn[i - 1][0]) / (kn[i][0] - kn[i - 1][0]));
      return kn[kn.length - 1][1];
    };
    const side: [number, number] = [-g[1], g[0]];
    const zone: [number, number, number] = V ? [0.84, -0.3, 0.64] : [0.8, -0.62, 0.62];
    let cam: Cam, t: number, focus: number;
    if (u < rp.cut) {
      // low in front of the striker as he hits it
      t = map(rp.a, u);
      const sg = fin.foot === "left" ? 1 : -1, y = fin.header ? 1.4 : 0.42;
      const at = (k: number): V3 => [S[0] + g[0] * lerp(3.6, 3.0, k) + side[0] * lerp(2.1, 1.4, k) * sg, y, S[2] + g[1] * lerp(3.6, 3.0, k) + side[1] * lerp(2.1, 1.4, k) * sg];
      const pos = at(u / rp.cut);
      this.playAt(ka, t, pos);
      this.clearView("a" + ka.id, pl, [fin.shooter], [0, 0.5, 1].map((x) => ({ t: map(rp.a, x * rp.cut), pos: at(x), see: [S, sampleActor(pl.actors[fin.shooter], map(rp.a, x * rp.cut), 0)].map((q) => (Array.isArray(q) ? q : [q.x, 1, q.z])) as V3[] })));
      const me = this.body(fin.shooter), b = pl.ball(Math.min(t, fin.tShot + 0.02));
      const near = 1 - smooth(1.6, 2.6, Math.hypot(b[0] - S[0], b[2] - S[2]));
      cam = fit(pos, [...me, { p: mixV(me[1].p, b, near), r: 0.2 }], asp, zone, V ? [38, 74] : [26, 52], -sg * 4);
      focus = Math.hypot(pos[0] - me[0].p[0], pos[2] - me[0].p[2]) + 0.2;
      this.grass.at(pos[0] - g[0] * 3, pos[2] - g[1] * 3);
    } else {
      t = map(rp.b, u);
      const k = (u - rp.cut) / (rp.dur - rp.cut), z = pl.hit?.z ?? pl.target[2], ty = clamp(pl.hit?.y ?? pl.target[1], 0.3, 2.3);
      const nth = this.input.recap.key_actions.filter((q) => q.kind === "goal").indexOf(ka);
      if (fin.outcome === "goal") {
        // behind the net, the ball coming at the lens
        const at = (q: number): V3 => [HL + lerp(5.2, 4.8, q), lerp(1.2, 1.4, q), clamp(z * 0.55, -2.6, 2.6) + (nth % 2 ? -Math.sign(z || 1) * 1.6 : 0)];
        const pos = at(k);
        this.playAt(ka, t, pos);
        this.clearView("b" + ka.id, pl, [pl.keeper ?? ""], [0, 0.5, 1].map((x) => ({ t: map(rp.b, lerp(rp.cut, rp.dur, x)), pos: at(x), see: [[HL, ty, z]] as V3[] })));
        const b = this.softBall(pl, t, 0.2), pts: Must[] = [{ p: b, r: 0.5 }, { p: mixV(b, [HL + 1.4, ty, z], 0.8), r: 0.5 }, { p: [HL + 1, 0.1, z], r: 0.1 }];
        if (pl.keeper) pts.push(...this.body(pl.keeper, V ? 0.7 : 0.85, [HL, 1, z]));
        cam = fit(pos, pts, asp, zone, V ? [46, 74] : [32, 56], z > 0 ? 3 : -3);
        focus = 5.6;
      } else {
        // in front of the post he dives to (or beside the man who blocks it), the whole reach coming at the lens
        const s = z > 0 ? 1 : -1, zz = clamp(z, -3.4, 3.4);
        const c = pl.ball(fin.tEnd), blocked = fin.outcome === "blocked";
        const ke = blocked ? this.blocker(pl) : pl.keeper ?? "";
        const at = (q: number): V3 => (blocked ? [c[0] - g[0] * 0.6 + side[0] * s * lerp(4.6, 4.0, q), 0.8, c[2] - g[1] * 0.6 + side[1] * s * lerp(4.6, 4.0, q)] : [HL - lerp(6.2, 5.2, q), 0.8, zz + s * lerp(3.0, 2.4, q)]);
        const pos = at(k);
        this.playAt(ka, t, pos);
        this.clearView("b" + ka.id, pl, [ke], [0, 0.33, 0.66, 1].map((x) => ({ t: map(rp.b, lerp(rp.cut, rp.dur, x)), pos: at(x), see: (blocked ? [c] : [c, [HL - 1, 1, zz * 0.3]]) as V3[] })));
        const now = pl.ball(t), nb = 1 - smooth(1.2, 3, Math.hypot(now[0] - c[0], now[2] - c[2]));
        cam = fit(pos, [{ p: mixV(c, now, nb), r: 0.4 }, ...(ke ? this.body(ke, 1, c) : []), { p: c, r: 0.4 }, ...(blocked ? this.body(fin.shooter, 0.6, c) : [])], asp, zone, V ? [44, 76] : [30, 54], s * 2);
        focus = Math.hypot(pos[0] - c[0], pos[2] - c[2]) + 0.4;
      }
      this.grass.at(HL - 2, z);
    }
    cam = alive(cam, T, 0.006, [[(t - fin.tEnd) * 2.2, 0.8]]);
    return { cam, lens: { focus, blur: u < rp.cut ? 9 : 6, flash: u < rp.cut ? 0 : 0.22 * Math.max(0, 1 - Math.abs(t - fin.tEnd - 0.015) / 0.03), sat: 1.06, vig: 0.5, warm: 0.6 } };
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
      const ph = run(u) / 1.9;
      const pose = kind === 0 ? (u < 0.5 ? P.plane(6, ph, u) : P.mixPose(P.plane(6, ph, u), P.cheerJump(u - 0.7), smooth(0.5, 0.72, u))) : kind === 1 ? P.plane(5, ph, u) : u < 0.42 ? P.plane(6, ph, u) : P.mixPose(P.plane(6, ph, u), P.punch(u - 0.62), smooth(0.42, 0.56, u));
      const p = at(run(u));
      const roar = mixFace(FACES.joy, FACES.roar, kind === 1 ? 0 : smooth(1.2, 1.45, u));
      const f = this.put(ka.player, p[0], 0, p[1], yaw + (kind === 2 ? 0 : 0), pose, roar, u);
      mates(kind === 0 ? 5 : 4).forEach((m, i) => {
        const o = [1.2, -1.25, 2.3, -2.35, 1.9][i], lag = [2.6, 3.3, 4.6, 5.2, 6.4][i];
        const reach = [0.35, 0.5, 1.1, 1.3, 2.4][i];
        const end = run(9) - reach;
        const x = Math.min(run(Math.min(u, 0.7)) - lag + Math.max(0, u - 0.7) * 5, kind === 1 ? run(u) - lag * 0.7 : end);
        const stop = kind !== 1 && x >= end - 0.01;
        const q = at(x, o);
        const go = P.move(5, x / 1.9 + i * 0.3, u);
        const ps = stop ? P.cheerJump(u, i * 0.4) : P.mixPose(go, P.plane(5, x / 1.9 + i * 0.3, u), i === 1 ? 1 : 0.35);
        this.put(m.id, q[0], 0, q[1], yaw - o * (stop ? 0.5 : 0.08), ps, i === 2 ? FACES.roar : FACES.joy, u, [-o * 0.4, 0]);
      });
      const paper = this.papers[side];
      paper.set(u + 0.7, [p[0] - d[0] * 2, 0, p[1] - d[1] * 2], 9);
      crowdU.uWild.value = home ? 1 : 0.05;
      crowdU.uWildAway.value = home ? 0.05 : 1;
      // the crowd behind him is his own end's
      const lead = V ? 4.7 : 4.6;
      const cx = at(lerp(run(u), run(u + 0.25), 0.5) + lead - smooth(0.9, 2.6, u) * 1.5, lerp(-1.5, -0.4, smooth(0, 2.4, u)));
      const cam = alive({ pos: [cx[0], lerp(0.55, 0.85, smooth(0, 2, u)), cx[1]], look: [f.headPos.x * 0.6 + p[0] * 0.4, lerp(f.headPos.y, 0.95, 0.45) + (V ? 0.1 : 0), f.headPos.z * 0.6 + p[1] * 0.4], fov: V ? 52 : 36, roll: lerp(-5, 2, smooth(0, 2.4, u)), up: V ? 0.34 : 0 }, T, 0.016, [[u - 0.72, kind === 1 ? 0 : 0.5]]);
      this.grass.at(p[0] + d[0] * 2, p[1] + d[1] * 2);
      return { cam, lens: { focus: Math.hypot(cam.pos[0] - f.headPos.x, cam.pos[2] - f.headPos.z), blur: 11, bloom: 0.95 } };
    }
    // a miss or a save: one man alone with it
    const save = ka.kind === "save", chance = ka.kind === "chance" || ka.own_goal;
    const X = HL - (save ? 3.5 : 12), Z = clamp((pl?.S[2] ?? 0) * 0.4, -5, 5);
    const yaw = save ? -Math.PI / 2 + 0.35 : -Math.PI / 2 - 0.3;
    const pose = save ? P.mixPose(P.pose({ py: 0.6, cX: 0.4, hX: -0.3 }), P.fists(u), smooth(0, 0.35, u)) : chance ? P.headInHands(u) : P.fists(u * 0.8);
    const face = save ? FACES.roar : chance ? mixFace(FACES.shock, FACES.pain, smooth(0.5, 0.8, u)) : FACES.focus;
    const f = this.put(ka.player, X, 0, Z, yaw, pose, face, u);
    const other = save ? pl?.fin.shooter : pl?.keeper;
    if (other && other !== ka.player) {
      const ps = save || ka.own_goal ? P.headInHands(u + 0.4) : P.fists(u + 0.3);
      this.put(other, X + (save ? -0.2 : 4.5), 0, Z + (save ? 2.6 : 2.4), yaw + (save ? 0.5 : 0.1), ps, save || ka.own_goal ? FACES.pain : FACES.roar, u + 2);
    }
    crowdU.uWild.value = crowdU.uWildAway.value = 0.3;
    if (save || ka.own_goal) (home ? crowdU.uWild : crowdU.uWildAway).value = 0.8;
    const a = lerp(-0.25, 0.12, smooth(0, 2, u));
    const R = V ? 4.7 : 4.4;
    const cam = alive({ pos: [X - Math.cos(a) * R, 1.0, Z + 0.7 + Math.sin(a) * R], look: [f.headPos.x, V ? 1.12 : 1.0, f.headPos.z + (V ? 0.35 : -0.7)], fov: (V ? 46 : 32) - u * 1.2, roll: 2, up: V ? 0.32 : 0 }, T, 0.014);
    this.grass.at(X - 2, Z);
    return { cam, lens: { focus: R, blur: 10 } };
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
    // the fall: over the last third of a second the lens drops toward the player who will finish it
    const fin = this.plays[ka.id];
    let fall = 0;
    if (fin) {
      const e = clamp((u - (seg.dur - 0.36)) / 0.36), k = (fall = e * e * e);
      const q = ballAt(plan, seg.dur), c = w2([q[0], q[1]]);
      const to: V3 = [c[0], 1, c[1]];
      cam = { pos: mixV(cam.pos, add(to, [this.vertical ? -9 : -3, 9, this.vertical ? 0 : 8]), k), look: mixV(cam.look, to, Math.min(1, e * 1.3)), fov: cam.fov + 16 * k, roll: 10 * k, up: (cam.up ?? 0) * (1 - k) };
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
    return { cam: alive(cam, T, 0.004), lens: { focus: Math.hypot(cam.pos[0] - w[0], cam.pos[1], cam.pos[2] - w[1]), blur: 6, vig: 0.55, streak: fall * 0.35 }, tag };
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
    const cam: Cam = { pos: mixV(add(o.pos, this.vertical ? [30, 20, 34] : [38, 14, 10]), mixV(o.pos, o.look, 0.08), k), look: o.look, fov: o.fov + 3 * (1 - k), roll: lerp(this.vertical ? 5 : 3, 0, k) };
    return { cam: alive(cam, T, 0.003), lens: { focus: Math.hypot(...cam.pos), blur: 4, vig: 0.55 } };
  }

  protected potm(u: number, T: number): Shot {
    const id = this.input.recap.player_of_match.player, p = playerOf(this.input, id), V = this.vertical;
    this.ball.group.visible = false;
    // he faces away from his own end, so his own people fill the picture behind him
    const h = p.side === "home" ? 1 : -1;
    setMood({ ...NIGHT, keyI: 1.9, dir: [-0.75 * h, 0.62, 0.35], groundI: 0.2 });
    const f = this.put(id, -6 * h, 0, 0, (Math.PI / 2) * -h, P.lift(u), mixFace(FACES.smug, FACES.joy, smooth(0.4, 0.7, u)), u + 1);
    this.trophy.visible = true;
    const a = f.handPos[0];
    this.trophy.position.set(a.x, a.y + 0.03, a.z);
    this.trophy.rotation.set(0, Math.PI / 2, 0);
    this.papers[p.side].set(u - 0.4, [-7 * h, 0, 0], 4);
    crowdU.uWild.value = p.side === "home" ? 1 : 0.15;
    crowdU.uWildAway.value = p.side === "away" ? 1 : 0.15;
    const an = lerp(-0.75, 0.32, smooth(-0.6, 3.8, u)), R = lerp(V ? 5.6 : 5.0, V ? 4.7 : 4.1, smooth(0, 3.4, u));
    const cam = alive({ pos: [(-6 - Math.cos(an) * R) * h, 0.75, Math.sin(an) * R], look: [-6 * h, V ? 1.12 : 1.22, V ? 0 : -0.95 * h], fov: V ? 50 : 36, roll: lerp(-4, 1, smooth(0, 3, u)), up: V ? 0.3 : 0 }, T, 0.01);
    this.grass.at(-7.5 * h, 0);
    return { cam, lens: { focus: R, blur: 9, bloom: 1 } };
  }
  protected end(u: number, T: number): Shot {
    const o = this.overview();
    // the pucks are swept off the board: the score stands on its own
    this.boardAll([], () => 0, () => 0, 0);
    this.board.ball.group.visible = false;
    this.board.line.mesh.visible = false;
    this.board.lines.value = 1;
    return { cam: alive({ ...o, pos: mixV(mixV(o.pos, o.look, 0.12), o.pos, smooth(0, 2.6, u)) }, T, 0.003), lens: { focus: Math.hypot(...o.pos), blur: 14, exposure: 0.5, vig: 0.7 } };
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
    this.r.render(this.stage, this.cam, { focus: 5.2, blur: 6, bloom: 0.6 }, new THREE.Vector3(), 6, frame);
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
    this.r.render(onBoard ? this.desk : this.stage, this.cam, shot.lens, at, R, frame);
    return shot;
  }
}
