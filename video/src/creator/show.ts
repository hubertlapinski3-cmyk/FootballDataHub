// The pictures of a drawn move: the tactics board with the tracks as they were drawn, the whole move from the touchline,
// then the recap's own cameras for the shot, the replay and the celebration.
import * as THREE from "three";
import type { RecapInput } from "../recap/types";
import { LAMP } from "../stage/board";
import { setMood, U } from "../stage/light";
import { w2 } from "../stage/play";
import { aim, alive, fit, project, Show } from "../stage/show";
import type { Cam, Must, Shot } from "../stage/show";
import type { V3 } from "../stage/play";
import { clamp, smooth } from "../stage/sdf";
import { HW, NIGHT, Trail } from "../stage/world";
import { createdTimeline, makeCreated, trackOf } from "./play";
import type { CreatedLine, CreatedPlays } from "./play";

const BUILD = "build";
export class CreatedShow extends Show {
  line: CreatedLine;
  acts: CreatedPlays;
  runs = new Map<string, Trail>();
  track: Record<string, (t: number) => [number, number]>;
  constructor(canvas: HTMLCanvasElement, w: number, h: number, input: RecapInput) {
    super(canvas, w, h, input);
    this.line = createdTimeline(input);
    this.acts = makeCreated(input, this.line);
    const c = input.created!, ka = input.recap.key_actions[0];
    this.plays[ka.id] = this.acts.end;
    this.plays[BUILD] = this.acts.full;
    this.track = Object.fromEntries(Object.keys(c.players).map((id) => [id, trackOf(c, id)]));
    for (const id of Object.keys(c.players)) {
      const p = this.track[id], a = p(0);
      if (![0.25, 0.5, 0.75, 1].some((k) => Math.hypot(p(c.dur * k)[0] - a[0], p(c.dur * k)[1] - a[1]) > 11) && !c.touches.some((q) => q.player === id)) continue;
      const r = new Trail("#f4f6ef");
      this.runs.set(id, r);
      this.board.group.add(r.mesh);
    }
  }
  /** who has the ball at t, and who is about to */
  private withBall(t: number): string[] {
    const q = this.input.created!.touches;
    let on = q[0].player;
    for (const x of q) {
      if (x.kind !== "pass") continue;
      if (t >= x.t0 && t < x.t1 + 0.25) return [x.to!, x.player];
      if (t >= x.t1) on = x.to!;
    }
    return [on];
  }

  private view: Cam | null = null;
  /** one still view from above that holds every player, the ball and the goal for the whole move */
  private above(dur: number): Cam {
    if (this.view) return this.view;
    const c = this.input.created!, V = this.vertical;
    let x0 = 0, x1 = 54, z0 = 99, z1 = -99;
    for (let t = 0; t <= dur; t += 0.2) {
      const q = c.ball[clamp(Math.round(t * c.fps), 0, c.ball.length - 1)];
      for (const [x, z] of [w2([q[0], q[1]]), ...Object.values(this.track).map((p) => p(t))]) {
        x0 = Math.min(x0, x);
        x1 = Math.max(x1, x);
        z0 = Math.min(z0, z);
        z1 = Math.max(z1, z);
      }
    }
    const edge = [x0 - 3, x1 + 2].flatMap((x) => [z0 - 3, z1 + 3].map((z) => [x, 0, z] as V3));
    const zone = V ? { x: 0.94, y0: -0.6, y1: 0.7 } : { x: 0.94, y0: -0.56, y1: 0.84 }, off: V3 = V ? [-44, 150, 0] : [0, 112, 74];
    let look: V3 = [(x0 + x1) / 2, 0, (z0 + z1) / 2], fov = 40;
    const cam = (): Cam => ({ pos: [look[0] + off[0], off[1], look[2] + off[2]], look, fov, up: (zone.y0 + zone.y1) / 2 });
    // slide and zoom, never turn, until the corners just fill the free part of the picture
    for (let k = 0; k < 14; k++) {
      const q = edge.map((p) => project(cam(), p, this.w, this.h)), xs = q.map((p) => (p[0] / this.w) * 2 - 1), ys = q.map((p) => 1 - (p[1] / this.h) * 2);
      const l = Math.min(...xs), r = Math.max(...xs), lo = Math.min(...ys), hi = Math.max(...ys), far = Math.tan((fov * Math.PI) / 360) * Math.hypot(...off);
      const right = ((l + r) / 2) * far * (this.w / this.h), up = (hi + lo - zone.y0 - zone.y1) / 2 * far;
      look = V ? [look[0] + up, 0, look[2] + right] : [look[0] + right, 0, look[2] - up];
      fov = clamp((Math.atan(Math.tan((fov * Math.PI) / 360) * Math.max((r - l) / 2 / zone.x, (hi - lo) / (zone.y1 - zone.y0))) * 360) / Math.PI, 10, 75);
    }
    return (this.view = cam());
  }

  private plan(u: number, T: number, dur: number): Shot {
    const c = this.input.created!, V = this.vertical, on = this.withBall(u)[0];
    const i = Math.min(c.ball.length - 1, Math.round(u * c.fps)), b = c.ball[i];
    const hot = (id: string) => (id === on ? 1 : 0);
    this.boardAll(Object.keys(c.players).map((id) => ({ id, p: [this.track[id](u)[0] + 52.5, 34 - this.track[id](u)[1]] as [number, number], on: true })), () => 0, hot, 0, this.vertical ? 1 : 1.25);
    this.board.lines.value = 1;
    const still = this.above(dur);
    const cam: Cam = { ...still, fov: still.fov * (1 + 0.05 * (1 - smooth(0, 1.2, u))) };
    const w = w2([b[0], b[1]]), h = b[2] * 2.2 + 1.5;
    // the puck covers the man: his ball lies at the edge of it, on the side he attacks
    const held = b[2] === 0 ? 1.9 : 0;
    this.board.ball.group.visible = true;
    this.board.ball.group.scale.setScalar(5);
    this.board.ball.group.position.set(w[0] + held, h, w[1]);
    this.board.ball.group.rotation.set(u * 5, 0, -u * 7);
    const pts: THREE.Vector3[] = [];
    for (let j = 0; j < 60; j++) {
      const q = c.ball[clamp(i - j, 0, c.ball.length - 1)], v = w2([q[0], q[1]]);
      pts.push(new THREE.Vector3(v[0], 0.35 + q[2] * 2.2, v[1]));
    }
    this.boardLine(pts, cam.pos);
    for (const [id, r] of this.runs) {
      const way: THREE.Vector3[] = [];
      for (let j = 0; j < r.N; j++) {
        const q = this.track[id](Math.max(0, u - j * 0.075));
        way.push(new THREE.Vector3(q[0], 0.3, q[1]));
      }
      r.set(way, new THREE.Vector3(...cam.pos), way[0].distanceTo(way[way.length - 1]) > 1 ? 0.45 : 0, 0.5);
    }
    const p = this.track[on](u);
    return { cam: alive(cam, T, 0.003), lens: { focus: Math.hypot(cam.pos[0] - w[0], cam.pos[1], cam.pos[2] - w[1]), blur: 4, vig: 0.5 }, tag: u < dur - 0.4 ? { id: on, at: V ? [p[0] + 2.6, 1.5, p[1]] : [p[0], 1.5, p[1] - 2.6] } : null };
  }

  // ---------------------------------------------------------------- the whole move, seen from the touchline
  private side = 0;
  private middle(t: number): V3 {
    const pl = this.acts.full, s: V3 = [0, 0, 0];
    let n = 0;
    for (let i = -6; i <= 6; i++) {
      const k = Math.exp(-(i * i) / 14), b = pl.ball(clamp(t + i * 0.16, 0, this.line.tShot));
      for (const j of [0, 1, 2]) s[j] += b[j] * k;
      n += k;
    }
    return [s[0] / n, s[1] / n, s[2] / n];
  }
  private stand(t: number): V3 {
    if (!this.side) {
      let z = 0;
      for (let i = 0; i <= 8; i++) z += this.middle((this.line.cut * i) / 8)[2];
      this.side = z >= 0 ? 1 : -1;
    }
    const m = this.middle(t);
    return this.vertical ? [m[0] - 10.5, 4.6, clamp(m[2] + this.side * 3.4, -HW - 2, HW + 2)] : [m[0] - 5.5, 3.5, clamp(m[2] + this.side * 11.5, -HW - 2.6, HW + 2.6)];
  }
  private frameAt(t: number): Cam {
    const pl = this.acts.full, pos = this.stand(t), b = pl.ball(t), next = pl.ball(Math.min(t + 0.7, this.line.tShot)), pts: Must[] = [{ p: b, r: 0.7 }, { p: next, r: 0.7 }];
    for (const id of this.withBall(t)) {
      const q = this.track[id](t);
      pts.push({ p: [q[0], 1.7, q[1]], r: 0.5 }, { p: [q[0], 0.1, q[1]], r: 0.4 });
    }
    return fit(pos, pts, this.w / this.h, this.vertical ? [0.8, -0.34, 0.6] : [0.74, -0.5, 0.62], this.vertical ? [44, 74] : [30, 58]);
  }
  private build(u: number, T: number): Shot {
    const pos = this.stand(u), look: V3 = [0, 0, 0];
    let fov = 0, up = 0, n = 0;
    // the operator turns and zooms smoothly: the average of where he should point over the second around now
    for (let i = -5; i <= 5; i++) {
      const c = this.frameAt(clamp(u + i * 0.11, 0, this.line.tShot)), k = Math.exp(-(i * i) / 9), l = Math.hypot(c.look[0] - c.pos[0], c.look[1] - c.pos[1], c.look[2] - c.pos[2]) || 1;
      for (const j of [0, 1, 2]) look[j] += ((c.look[j] - c.pos[j]) / l) * k;
      fov += c.fov * k;
      up += (c.up ?? 0) * k;
      n += k;
    }
    const cam = alive({ pos, look: [pos[0] + (look[0] / n) * 8, pos[1] + (look[1] / n) * 8, pos[2] + (look[2] / n) * 8], fov: fov / n, up: up / n }, T, 0.005);
    const ka = { ...this.input.recap.key_actions[0], id: BUILD };
    const { ball } = this.playAt(ka, u, pos);
    const steps = Math.ceil(this.line.cut / 0.35);
    this.clearView(BUILD, this.acts.full, [], Array.from({ length: steps + 1 }, (_, i) => ({ t: i * 0.35, pos: this.stand(i * 0.35), see: [] as V3[] })));
    const id = this.withBall(u)[0], f = this.fig(id), d = Math.hypot(pos[0] - ball[0], pos[1] - ball[1], pos[2] - ball[2]);
    const l = new THREE.Vector3(ball[0] - pos[0], 0, ball[2] - pos[2]).normalize();
    this.grass.at(pos[0] + l.x * 6, pos[2] + l.z * 6);
    return { cam, lens: { focus: d, blur: 3.5, vig: 0.4 }, tag: { id, at: [f.headPos.x, f.headPos.y + 0.62, f.headPos.z] } };
  }

  override draw(T: number, frame: number): Shot {
    const s = this.line.segments;
    let i = 0;
    while (i < s.length - 1 && T >= s[i + 1].start - 1e-6) i++;
    const seg = s[i], u = T - seg.start, ka = this.input.recap.key_actions[0], board = seg.kind === "action";
    U.uTime.value = T;
    let shot: Shot, at = new THREE.Vector3(), R = 95;
    if (board) {
      setMood(LAMP);
      shot = this.plan(u, T, seg.dur);
    } else {
      setMood(NIGHT);
      this.clear();
      shot = seg.kind === "build" ? this.build(u, T) : seg.kind === "finish" ? this.finish(ka, u, T) : seg.kind === "replay" ? this.replay(ka, u, T) : this.react(ka, u, T);
      const c = shot.cam, l = new THREE.Vector3(c.look[0] - c.pos[0], 0, c.look[2] - c.pos[2]);
      R = seg.kind === "build" ? 24 : seg.kind === "finish" ? 15 : 8;
      at = new THREE.Vector3(c.pos[0], 0, c.pos[2]).addScaledVector(l.normalize(), R * 0.85);
    }
    aim(this.cam, shot.cam);
    if (!board) {
      const fr = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(this.cam.projectionMatrix, this.cam.matrixWorldInverse));
      for (const f of this.figs.values()) if (f.group.visible) f.group.visible = fr.intersectsSphere(new THREE.Sphere(new THREE.Vector3(f.headPos.x, 0.9, f.headPos.z), 2.4));
    }
    this.r.render(board ? this.desk : this.stage, this.cam, shot.lens, at, R, frame);
    return shot;
  }
}
