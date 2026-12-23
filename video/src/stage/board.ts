// The tactics board, in the stadium's own metres (a puck is 3 m wide): a dark felt pitch in a wooden frame under a desk
// lamp, glossy pucks with shirt numbers, a glowing run line behind the ball. The camera can fall from here straight to
// the same spot on the grass.
import * as THREE from "three";
import type { Kit } from "../recap/types";
import { canvasTexture, plain, solid } from "./light";
import type { MatDef, Mood } from "./light";
import { hash } from "./sdf";
import { BallMesh, Trail } from "./world";

export const LAMP: Mood = { key: "#ffdcae", keyI: 2.5, dir: [-0.45, 0.85, -0.3], sky: "#7f97d8", skyI: 0.32, ground: "#3a2418", groundI: 0.3, rim: "#9cc0ff", rimI: 0.7, fog: "#07080d", fogD: 0.0018 };
const feltDef = (u: Record<string, { value: unknown }>, pars: string): MatDef => ({
  key: "felt",
  uniforms: u,
  pars: `uniform float uLines, uLit; ${pars}`,
  surf: /* glsl */ `
    vec2 p = vW.xz; float band = mod(floor((p.x + 52.5) / 7.5), 2.0);
    float fib = vn(p * vec2(9.0, 3.0)) * 0.5 + vn(p * vec2(3.5, 11.0)) * 0.5; float big = vn(p * 0.35);
    vec3 g = mix(vec3(0.028, 0.105, 0.062), vec3(0.038, 0.135, 0.078), band) * (0.72 + fib * 0.55) * (0.85 + big * 0.3);
    float order = clamp((length(p) / 62.0), 0.0, 1.0); float drawn = smoothstep(order - 0.02, order + 0.05, uLines * 1.1);
    float chalk = marks(p, 0.13) * drawn * (0.62 + 0.38 * step(0.22, vn(p * 7.0)));
    g = mix(g, vec3(0.86, 0.88, 0.8), chalk * 0.9);
    alb = g; spec = 0.0; rim = 0.12; n = normalize(vec3((fib - 0.5) * 0.25, 1.0, (big - 0.5) * 0.1));`,
});
const wood = (dark: string, lite: string, sc: number): MatDef => ({
  key: "wood" + dark,
  uniforms: { uA: { value: new THREE.Color(dark) }, uB: { value: new THREE.Color(lite) } },
  pars: `uniform vec3 uA, uB; float hw(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); } float nw(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f); return mix(mix(hw(i), hw(i + vec2(1, 0)), f.x), mix(hw(i + vec2(0, 1)), hw(i + vec2(1, 1)), f.x), f.y); }`,
  surf: `vec2 q = vW.xz * ${sc.toFixed(3)}; float pl = floor(q.y / 1.6); float g1 = nw(vec2(q.x * 0.35 + pl * 7.3, q.y * 6.0)); float g2 = nw(vec2(q.x * 1.6 + pl * 3.1, q.y * 26.0)); float ring = 0.5 + 0.5 * sin((q.y * 5.0 + g1 * 5.0 + pl * 2.0) * 3.0); alb = mix(uA, uB, clamp(0.15 + 0.45 * g1 + 0.25 * g2 + 0.2 * ring, 0.0, 1.0)); alb *= 1.0 - 0.6 * smoothstep(0.04, 0.0, abs(fract(q.y / 1.6) - 0.5) * -1.0 + 0.5); spec = 0.16; gloss = 24.0; rim = 0.15;`,
});

const numTex = (n: number, kit: Kit) =>
  canvasTexture(`puck${n}${kit.shirt}${kit.trim}${kit.pattern}`, 256, 256, (g, w) => {
    g.fillStyle = kit.shirt;
    g.fillRect(0, 0, w, w);
    if (kit.pattern && kit.pattern !== "plain") {
      g.fillStyle = kit.second ?? kit.trim;
      if (kit.pattern === "stripes") for (let i = 0; i < 4; i++) g.fillRect(24 + i * 60, 0, 28, w);
      if (kit.pattern === "hoops") for (let i = 0; i < 4; i++) g.fillRect(0, 24 + i * 60, w, 28);
      if (kit.pattern === "sash") {
        g.save();
        g.translate(w / 2, w / 2);
        g.rotate(-0.7);
        g.fillRect(-w, -26, w * 2, 52);
        g.restore();
      }
    }
    const c = new THREE.Color(kit.shirt), t = new THREE.Color(kit.trim);
    const L = (q: THREE.Color) => 0.2126 * q.r + 0.7152 * q.g + 0.0722 * q.b;
    const plainK = !kit.pattern || kit.pattern === "plain";
    const ink = plainK ? (Math.abs(L(c) - L(t)) > 0.12 ? kit.trim : L(c) > 0.25 ? "#101218" : "#f6f4ee") : "#101218";
    g.font = `800 ${n > 9 ? 128 : 148}px Poppins`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.lineJoin = "round";
    if (!plainK) {
      g.strokeStyle = "#ffffff";
      g.lineWidth = 30;
      g.strokeText(String(n), w / 2, w / 2 + 8);
    }
    g.fillStyle = ink;
    g.fillText(String(n), w / 2, w / 2 + 8);
  });
const puckGeo = new THREE.LatheGeometry([[0, 0], [1.45, 0], [1.56, 0.1], [1.58, 0.3], [1.5, 0.5], [1.36, 0.6], [1.3, 0.56], [0, 0.56]].map(([x, y]) => new THREE.Vector2(x, y)), 48);
export class Puck {
  group = new THREE.Group();
  dim = { value: 0 };
  ring: THREE.Mesh;
  glow = { value: 0 };
  constructor(n: number, kit: Kit) {
    solid(this.group, puckGeo, {
      key: "puck",
      uniforms: { uS: { value: new THREE.Color(kit.shirt) }, uT: { value: new THREE.Color(kit.trim) }, uN: { value: numTex(n, kit) }, uDim: this.dim, uRot: { value: 0 } },
      pars: "uniform vec3 uS, uT; uniform sampler2D uN; uniform float uDim, uRot;",
      surf: "float r = length(vP.xz); alb = uS; if (vP.y > 0.5) { float a = uRot; vec2 q = vec2(cos(a) * vP.x + sin(a) * vP.z, -sin(a) * vP.x + cos(a) * vP.z); vec2 u = vec2(q.x, -q.y) / 2.6 + 0.5;  if (r < 1.3) alb = texture2D(uN, u).rgb; else alb = uT; } alb = mix(alb, vec3(dot(alb, vec3(0.3, 0.5, 0.2))) * 0.55 + 0.02, uDim * 0.62); alb *= 1.0 - uDim * 0.25; spec = 0.35 * (1.0 - uDim * 0.6); gloss = 36.0; rim = 0.5;",
    }, { ink: true });
    this.ring = solid(this.group, new THREE.RingGeometry(1.7, 2.7, 48).rotateX(-Math.PI / 2), { key: "halo", additive: true, uniforms: { uG: this.glow }, pars: "uniform float uG;", surf: "float r = length(vP.xz); opacity = uG * smoothstep(2.7, 1.75, r); emit = vec3(0.5, 0.75, 0.05) * 1.5;" }, { cast: false });
    this.ring.position.y = 0.06;
  }
  /** `rot` turns the number so it reads upright for the camera */
  rot(a: number) {
    this.group.traverse((o) => {
      const m = (o as THREE.Mesh).material as THREE.ShaderMaterial | undefined;
      if (m?.uniforms?.uRot) m.uniforms.uRot.value = a;
    });
  }
}

export class Board {
  group = new THREE.Group();
  lines = { value: 1 };
  lit = { value: 1 };
  ball = new BallMesh();
  line = new Trail("#b8f400");
  pucks = new Map<string, Puck>();
  constructor(pitchPars: string) {
    const G = this.group;
    const felt = solid(G, new THREE.PlaneGeometry(116, 79).rotateX(-Math.PI / 2), feltDef({ uLines: this.lines, uLit: this.lit, uFelt: { value: 1 } }, pitchPars), { cast: false });
    felt.position.y = 0;
    const fr = wood("#2a160b", "#6b3d1e", 0.55);
    const bar = (w: number, h: number, d: number, x: number, z: number) => {
      const m = solid(G, new THREE.BoxGeometry(w, h, d), fr, { ink: true });
      m.position.set(x, h / 2 - 1.6, z);
    };
    for (const s of [-1, 1]) {
      bar(126, 3, 4.6, 0, s * 41.8);
      bar(4.6, 3, 79, s * 60.3, 0);
    }
    const desk = solid(G, new THREE.PlaneGeometry(520, 420).rotateX(-Math.PI / 2), wood("#130b08", "#3a2114", 0.16), { cast: false });
    desk.position.y = -1.6;
    // goals, a mug, a whistle-red marker and a stack of spare pucks for scale
    for (const s of [-1, 1]) {
      const g = new THREE.Group();
      const w = plain("#f4f6f2", 0.4);
      const p = (len: number, x: number, y: number, z: number, rx = 0) => {
        const m = solid(g, new THREE.CylinderGeometry(0.2, 0.2, len, 10), w, { ink: true });
        m.position.set(x, y, z);
        m.rotation.x = rx;
      };
      p(4, 0, 2, -5);
      p(4, 0, 2, 5);
      p(10.4, 0, 4, 0, Math.PI / 2);
      const net = solid(g, new THREE.BoxGeometry(3.4, 4, 10, 1, 1, 1).translate(1.7, 2, 0), { key: "bnet", transparent: true, side: THREE.DoubleSide, surf: "vec3 q = vP * 1.6; vec3 w3 = fwidth(q); vec3 a = abs(fract(q) - 0.5); vec3 l = clamp((0.06 - (0.5 - a)) / max(w3, vec3(1e-4)) + 0.5, 0.0, 1.0); l *= step(vec3(1e-4), w3); alb = vec3(0.95); emit = vec3(0.1); opacity = max(l.x, max(l.y, l.z)) * 0.6 + 0.03;" }, { cast: false });
      net.renderOrder = 4;
      g.position.set(s * 52.5, 0, 0);
      if (s < 0) g.rotation.y = Math.PI;
      G.add(g);
    }
    const mug = new THREE.Group();
    const cup = new THREE.LatheGeometry([[0, 0], [7.5, 0], [8.3, 1], [8.6, 18], [8.0, 18.4], [7.6, 18], [7.4, 14.5], [0, 14.5]].map(([x, y]) => new THREE.Vector2(x, y)), 40);
    solid(mug, cup, { ...plain("#e8e4da", 0.4), surf: "alb = vP.y > 14.0 && length(vP.xz) < 7.45 ? vec3(0.07, 0.03, 0.015) : uC; if (abs(vP.y - 9.0) < 2.2 && length(vP.xz) > 8.0) alb = vec3(0.48, 0.9, 0.0); spec = 0.5; gloss = 40.0;" }, { ink: true });
    const h = solid(mug, new THREE.TorusGeometry(5, 1.2, 12, 28), plain("#e8e4da", 0.4), { ink: true });
    h.position.set(-9.5, 9.5, 0);
    mug.position.set(78, -1.6, -44);
    mug.rotation.y = 0.7;
    G.add(mug);
    const pen = solid(G, new THREE.CapsuleGeometry(1.1, 26, 6, 16).rotateZ(Math.PI / 2), { ...plain("#101319", 0.5), surf: "alb = vP.x > 6.0 ? vec3(0.48, 0.9, 0.0) : uC; spec = 0.6; gloss = 50.0;" }, { ink: true });
    pen.position.set(-74, -0.5, 20);
    pen.rotation.y = 1.1;
    for (let i = 0; i < 4; i++) {
      const m = solid(G, puckGeo, plain(i % 2 ? "#e9e6dc" : "#b8f400", 0.35), { ink: true });
      m.position.set(-73 + hash(i) * 0.5, -1.6 + i * 0.6, -36 + hash(i + 3) * 0.6);
      m.scale.setScalar(1.05);
    }
    this.ball.group.scale.setScalar(6.2);
    G.add(this.ball.group, this.line.mesh);
  }
}
