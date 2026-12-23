// The stadium at night: a mown pitch with every line at its true size, goals with nets that give when the ball hits
// them, stands full of small fans who jump when it matters, floodlights, LED boards and drifting haze.
// World metres: x along the pitch (the replayed attack always runs toward +x), y up, z across. Centre spot = origin.
import * as THREE from "three";
import { drawMark } from "../recap/logo";
import { canvasTexture, inkMat, mat, plain, solid } from "./light";
import type { MatDef, Mood } from "./light";
import { hash, lerp } from "./sdf";

export const HL = 52.5, HW = 34, GOAL_W = 7.32, GOAL_H = 2.44;
export const NIGHT: Mood = { key: "#fff3dc", keyI: 1.7, dir: [-0.42, 0.8, 0.5], sky: "#8fb2ff", skyI: 0.5, ground: "#5fae58", groundI: 0.24, rim: "#a9ccff", rimI: 1.05, fog: "#0c1a33", fogD: 0.0072 };

export const PITCH_PARS = /* glsl */ `
  uniform float uFelt;
  float h2(vec2 p) { p = fract(p * vec2(0.1031, 0.1030)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }
  float vn(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f); return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y); }
  float ln(float d, float w) { float a = max(fwidth(d), 1e-4); return clamp((w - d) / a + 0.5, 0.0, 1.0) * min(1.0, w / a * 1.6 + 0.12); }
  float boxl(vec2 p, vec2 c, vec2 b, float w) { vec2 q = abs(p - c) - b; return ln(abs(length(max(q, 0.0)) + min(max(q.x, q.y), 0.0)), w); }
  float marks(vec2 p, float w) {
    vec2 a = vec2(abs(p.x), p.y);
    float m = boxl(p, vec2(0.0), vec2(52.5, 34.0), w);
    if (abs(p.x) < 52.6 && abs(p.y) < 34.1) {
      m = max(m, ln(abs(p.x), w)); m = max(m, ln(abs(length(p) - 9.15), w)); m = max(m, ln(length(p), 0.2 + w * 0.5));
      m = max(m, boxl(a, vec2(52.5 - 8.25, 0.0), vec2(8.25, 20.16), w)); m = max(m, boxl(a, vec2(52.5 - 2.75, 0.0), vec2(2.75, 9.16), w));
      m = max(m, ln(length(a - vec2(41.5, 0.0)), 0.17 + w * 0.5)); if (a.x < 36.0) m = max(m, ln(abs(length(a - vec2(41.5, 0.0)) - 9.15), w));
      m = max(m, ln(abs(length(vec2(a.x, abs(p.y)) - vec2(52.5, 34.0)) - 1.0), w));
    }
    return m;
  }`;
const pitchDef: MatDef = {
  key: "pitch",
  uniforms: { uFelt: { value: 0 } },
  pars: PITCH_PARS,
  surf: /* glsl */ `
    vec2 p = vW.xz;
    float st = floor((p.x + 52.5) / 5.25); float band = mod(st, 2.0); float edge = abs(fract((p.x + 52.5) / 5.25) - 0.5);
    float far = smoothstep(8.0, 45.0, dist);
    float n = vn(p * 1.1) * 0.55 + vn(p * 4.3) * 0.45;
    float bl = vn(vec2(p.x * 46.0, p.y * 17.0)) * 0.5 + vn(vec2(p.x * 21.0 + 7.0, p.y * 63.0)) * 0.5;
    vec3 g = mix(vec3(0.042, 0.165, 0.045), vec3(0.068, 0.235, 0.058), band * smoothstep(0.5, 0.485, edge));
    g *= mix(0.55 + bl * 0.9, 1.0, far) * (0.86 + 0.28 * n);
    g = mix(g, vec3(0.13, 0.27, 0.065) * (0.6 + bl), (1.0 - far) * smoothstep(0.72, 0.95, bl) * 0.55);
    float worn = smoothstep(7.0, 0.0, length((p - vec2(sign(p.x) * 51.0, 0.0)) * vec2(1.6, 0.8))) * n;
    g = mix(g, vec3(0.24, 0.2, 0.1), worn * 0.4);
    float mk = (abs(p.x) < 54.0 && abs(p.y) < 35.5) ? marks(p, 0.06) : 0.0;
    g = mix(g, vec3(0.86, 0.9, 0.84) * mix(0.72 + bl * 0.4, 1.0, far), mk * (0.93 - 0.2 * n));
    float out_ = max(abs(p.x) - 58.0, abs(p.y) - 37.6); g = mix(g, vec3(0.05, 0.058, 0.075), smoothstep(0.0, 0.05, out_));
    alb = g; n = n; spec = 0.0; rim = 0.0;
    vec3 nn = normalize(vec3((bl - 0.5) * 0.35 * (1.0 - far), 1.0, (h2(floor(p * 60.0)) - 0.5) * 0.25 * (1.0 - far)));
    emit = vec3(0.0);`.replace("alb = g; n = n;", "alb = g;").replace("float n = vn(p * 1.1)", "float nz = vn(p * 1.1)").replace("(0.86 + 0.28 * n)", "(0.86 + 0.28 * nz)").replace("* vec2(1.6, 0.8))) * n;", "* vec2(1.6, 0.8))) * nz;").replace("(0.93 - 0.2 * n)", "(0.93 - 0.2 * nz)") + "\n    n = nn;",
};

// ------------------------------------------------------------------ net
export type NetHit = { y: number; z: number; t: number; power: number } | null;
const netU = { uHit: { value: new THREE.Vector4(1, 0, 0, 0) }, uHitX: { value: 2 } };
const NET_D0 = 0.9, NET_D1 = 2.1;
const netGeo = (() => {
  let g: THREE.BufferGeometry | null = null;
  return () => {
    if (g) return g;
    const pos: number[] = [], uv: number[] = [], idx: number[] = [];
    const sheet = (nu: number, nv: number, f: (u: number, v: number) => [number, number, number], su: number, sv: number) => {
      const b = pos.length / 3;
      for (let j = 0; j <= nv; j++)
        for (let i = 0; i <= nu; i++) {
          pos.push(...f(i / nu, j / nv));
          uv.push((i / nu) * su, (j / nv) * sv);
        }
      for (let j = 0; j < nv; j++)
        for (let i = 0; i < nu; i++) {
          const a = b + i + j * (nu + 1);
          idx.push(a, a + 1, a + nu + 2, a, a + nu + 2, a + nu + 1);
        }
    };
    const W = GOAL_W, H = GOAL_H;
    const sag = (u: number, v: number) => Math.sin(u * Math.PI) * Math.sin(v * Math.PI) * 0.1;
    sheet(44, 22, (u, v) => [lerp(NET_D1, NET_D0, v) + sag(u, v), v * H, (u - 0.5) * W], W, 2.7);
    sheet(44, 6, (u, v) => [v * NET_D0, H - Math.sin(v * Math.PI) * 0.05, (u - 0.5) * W], W, NET_D0);
    for (const s of [-0.5, 0.5]) sheet(12, 16, (u, v) => [u * lerp(NET_D1, NET_D0, v), v * H, s * W + s * 2 * Math.sin(u * Math.PI) * Math.sin(v * Math.PI) * 0.05], 1.6, H);
    g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    g.computeVertexNormals();
    return g;
  };
})();
const netDef = (live: boolean): MatDef => ({
  key: "net",
  transparent: true,
  side: THREE.DoubleSide,
  uniforms: live ? netU : { uHit: { value: new THREE.Vector4(1, 0, 0, 0) }, uHitX: { value: 2 } },
  vpars: "uniform vec4 uHit; uniform float uHitX;",
  vert: /* glsl */ `
    // uHit: height, across, bulge now (m), ripple phase
    float r = length((transformed.yz - uHit.xy) * vec2(1.0, 1.0));
    float back = smoothstep(0.0, 0.8, transformed.x);
    float held = smoothstep(0.0, 0.5, transformed.y) * smoothstep(3.66, 3.0, abs(transformed.z));
    transformed.x += (uHit.z * exp(-r * r / 0.55) + uHit.z * 0.35 * exp(-r * r / 4.0) + sin(r * 5.0 - uHit.w * 13.0) * 0.07 * abs(uHit.z) * exp(-r * 0.6)) * back * mix(0.35, 1.0, held);
    transformed.y += sin(uHit.w * 9.0 + transformed.z * 2.0) * 0.03 * abs(uHit.z) * (1.0 - back);`,
  surf: /* glsl */ `
    vec2 g = vUv * 8.0; vec2 w = fwidth(g); vec2 a = abs(fract(g + 0.5) - 0.5);
    vec2 l = clamp((mix(0.03, 0.075, smoothstep(2.0, 11.0, dist)) - a) / max(w, vec2(1e-4)) + 0.5, 0.0, 1.0) * min(vec2(1.0), 0.15 / max(w, vec2(1e-4)));
    alb = vec3(0.95); emit = vec3(0.22); spec = 0.0; rim = 0.0;
    opacity = max(l.x, l.y) * mix(0.55, 0.9, smoothstep(3.0, 10.0, dist)) * smoothstep(60.0, 15.0, dist) + 0.03;`,
});
/** the net's answer to a ball that hit it `since` seconds ago */
export const netState = (h: NetHit, t: number) => {
  if (!h || t < h.t) return netU.uHit.value.set(1, 0, 0, 0);
  const s = t - h.t;
  const push = s < 0.11 ? Math.sin((s / 0.11) * Math.PI * 0.5) : Math.exp(-(s - 0.11) * 3.6) * Math.cos((s - 0.11) * 9.5);
  return netU.uHit.value.set(h.y, h.z, push * 0.85 * h.power, s);
};
const post = plain("#f7f8fa", 0.6);
const goalGroup = (live: boolean) => {
  const g = new THREE.Group();
  const cyl = (r: number, len: number) => new THREE.CylinderGeometry(r, r, len, 16);
  const add = (r: number, len: number, p: [number, number, number], e: [number, number, number] = [0, 0, 0], d = post, ink = true) => {
    const m = solid(g, cyl(r, len), d, { ink });
    m.position.set(...p);
    m.rotation.set(...e);
  };
  for (const s of [-1, 1]) add(0.065, GOAL_H + 0.06, [0, GOAL_H / 2 + 0.03, (s * (GOAL_W + 0.12)) / 2]);
  add(0.065, GOAL_W + 0.24, [0, GOAL_H + 0.06, 0], [Math.PI / 2, 0, 0]);
  const steel = plain("#9aa3b0", 0.4);
  add(0.03, GOAL_W, [NET_D1, 0.03, 0], [Math.PI / 2, 0, 0], steel, false);
  for (const s of [-1, 1]) {
    add(0.03, NET_D1, [NET_D1 / 2, 0.03, (s * GOAL_W) / 2], [0, 0, Math.PI / 2], steel, false);
    add(0.025, NET_D0, [NET_D0 / 2, GOAL_H, (s * GOAL_W) / 2], [0, 0, Math.PI / 2], steel, false);
  }
  const net = solid(g, netGeo(), netDef(live), { cast: false });
  net.renderOrder = 5;
  return g;
};

// ------------------------------------------------------------------ crowd
export const crowdU = { uWild: { value: 0 }, uWildAway: { value: 0 } };
const fanGeo = (() => {
  let g: THREE.BufferGeometry | null = null;
  return () => {
    if (g) return g;
    const parts: Array<[THREE.BufferGeometry, number]> = [];
    const body = new THREE.CapsuleGeometry(0.2, 0.34, 2, 7).translate(0, 0.42, 0);
    const head = new THREE.SphereGeometry(0.19, 8, 6).translate(0, 0.98, 0.02);
    const hair = new THREE.SphereGeometry(0.2, 7, 3, 0, Math.PI * 2, 0, Math.PI * 0.48).translate(0, 1.01, -0.015);
    const arm = (s: number) => new THREE.CylinderGeometry(0.055, 0.065, 0.42, 5, 1, true).translate(0, 0.2, 0).rotateZ(-s * 0.25).translate(s * 0.23, 0.62, 0.02);
    parts.push([body, 0], [head, 1], [hair, 2], [arm(1), 3], [arm(-1), 4]);
    const pos: number[] = [], nor: number[] = [], uv: number[] = [], idx: number[] = [];
    for (const [q, id] of parts) {
      const o = pos.length / 3, p = q.getAttribute("position"), m = q.getAttribute("normal"), ix = q.getIndex()!;
      for (let i = 0; i < p.count; i++) {
        pos.push(p.getX(i), p.getY(i), p.getZ(i));
        nor.push(m.getX(i), m.getY(i), m.getZ(i));
        uv.push(id, 0);
      }
      for (let i = 0; i < ix.count; i++) idx.push(ix.getX(i) + o);
    }
    g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nor, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    return g;
  };
})();
const fanDef: MatDef = {
  key: "fan",
  uniforms: crowdU,
  vpars: "attribute vec3 aCol; attribute vec4 aSeed; varying vec3 vCol; varying float vPart; uniform float uWild, uWildAway;",
  vert: /* glsl */ `
    vPart = uv.x; float wild = aSeed.w > 0.5 ? uWildAway : uWild;
    float e = clamp(wild * 1.35 - aSeed.y * 0.35, 0.0, 1.0);
    float ph = uTime * (7.0 + aSeed.x * 3.0) + aSeed.x * 6.283;
    float j = max(0.0, sin(ph)) * 0.34 * e + (sin(uTime * 1.6 + aSeed.x * 6.283) * 0.5 + 0.5) * 0.025;
    float sway = sin(uTime * 2.0 + aSeed.x * 6.283) * 0.05;
    if (vPart > 2.5) { float s = vPart > 3.5 ? -1.0 : 1.0; vec3 c = vec3(s * 0.23, 0.62, 0.02); vec3 d = transformed - c; float a = mix(2.75 - aSeed.z * 0.5, 0.1 + 0.35 * sin(ph * 0.5), step(0.25, e) * e) * s; float ca = cos(a), sa = sin(a);
      d.xy = vec2(ca * d.x + sa * d.y, -sa * d.x + ca * d.y); transformed = c + d; objectNormal.xy = vec2(ca * objectNormal.x + sa * objectNormal.y, -sa * objectNormal.x + ca * objectNormal.y); }
    transformed.y += j; transformed.x += sway * transformed.y;
    vCol = vPart < 0.5 || vPart > 2.5 ? aCol : vPart < 1.5 ? mix(vec3(0.75, 0.42, 0.24), vec3(0.42, 0.2, 0.1), aSeed.z) : mix(vec3(0.05, 0.03, 0.02), vec3(0.35, 0.2, 0.07), fract(aSeed.z * 7.0));`,
  pars: "varying vec3 vCol; varying float vPart;",
  surf: "alb = vCol; spec = 0.0; rim = 0.5; ao = mix(0.25, 1.0, smoothstep(0.1, 0.8, vP.y));",
};
export type StadiumColors = { home: string; homeB: string; away: string; awayB: string; flip: boolean };

const led = (a: string, b: string): MatDef => ({
  key: "led",
  uniforms: { uT: { value: canvasTexture(`led${a}${b}`, 2048, 64, (g, w, h) => {
    g.fillStyle = "#05060a";
    g.fillRect(0, 0, w, h);
    g.font = "800 44px Poppins";
    g.textBaseline = "middle";
    const items: Array<[string, string]> = [["DATA HUB", "#b8f400"], [a, "#ffffff"], ["MATCH RECAP", "#b8f400"], [b, "#ffffff"]];
    let x = 30;
    for (let i = 0; x < w - 200; i++) {
      const [t, c] = items[i % items.length];
      if (t === "DATA HUB") {
        drawMark(g, x, h / 2 - 25, 50);
        x += 62;
      }
      g.fillStyle = c;
      g.fillText(t, x, h / 2 + 3);
      x += g.measureText(t).width + 70;
      g.fillStyle = "#b8f400";
      g.fillRect(x - 44, h / 2 - 5, 18, 10);
    }
  }) } },
  pars: "uniform sampler2D uT;",
  surf: "vec3 c = texture2D(uT, vec2(fract(vUv.x - uTime * 0.012), vUv.y)).rgb; alb = vec3(0.02); emit = c * c * 1.15; if (!gl_FrontFacing) { emit = vec3(0.0); alb = vec3(0.05); } spec = 0.0;",
  side: THREE.DoubleSide,
});

export class Stadium {
  group = new THREE.Group();
  constructor(c: StadiumColors, names: [string, string], detail = 1) {
    const G = this.group;
    const ground = solid(G, new THREE.PlaneGeometry(260, 200).rotateX(-Math.PI / 2), pitchDef, { cast: false });
    ground.position.y = 0;
    const g1 = goalGroup(true);
    g1.position.x = HL;
    const g0 = goalGroup(false);
    g0.position.x = -HL;
    g0.rotation.y = Math.PI;
    G.add(g1, g0);
    // corner flags
    for (const sx of [-1, 1])
      for (const sz of [-1, 1]) {
        const p = solid(G, new THREE.CylinderGeometry(0.02, 0.02, 1.5, 8), plain("#f2f2f2", 0.3), { ink: true });
        p.position.set(sx * HL, 0.75, sz * HW);
        const f = solid(G, new THREE.PlaneGeometry(0.42, 0.3, 8, 2), { ...plain("#b8f400"), side: THREE.DoubleSide, vert: "transformed.z += sin(uTime * 7.0 + position.x * 9.0) * 0.05 * (position.x + 0.21) * 2.4;" });
        f.position.set(sx * HL + 0.22, 1.32, sz * HW);
      }
    // LED boards
    const L = led(names[0].toUpperCase(), names[1].toUpperCase());
    const board = (len: number, x: number, z: number, ry: number) => {
      const p = new THREE.PlaneGeometry(len, 0.92);
      const uv = p.getAttribute("uv");
      for (let i = 0; i < uv.count; i++) uv.setX(i, uv.getX(i) * (len / 29));
      const m = solid(G, p, L, { cast: true });
      m.position.set(x, 0.5, z);
      m.rotation.y = ry;
    };
    board(104, 0, -HW - 3.4, 0);
    board(104, 0, HW + 3.4, Math.PI);
    board(66, HL + 5.6, 0, -Math.PI / 2);
    board(66, -HL - 5.6, 0, Math.PI / 2);
    // stands: stepped concrete, a front wall, and the people
    const conc = plain("#2b3244", 0.05), wall = plain("#151a28", 0.05);
    const fans: Array<{ m: THREE.Matrix4; away: boolean; q: number }> = [];
    const ROWS = 17, RISE = 0.52, RUN = 0.86;
    const stand = (len: number, x: number, z: number, ry: number, off: number, id: number) => {
      const s = new THREE.Group();
      s.position.set(x, 0, z);
      s.rotation.y = ry;
      const prof = new THREE.Shape();
      prof.moveTo(0, 0);
      prof.lineTo(0, 1.25);
      for (let r = 0; r < ROWS; r++) {
        prof.lineTo(-(r + 1) * RUN, 1.25 + r * RISE);
        prof.lineTo(-(r + 1) * RUN, 1.25 + (r + 1) * RISE);
      }
      prof.lineTo(-ROWS * RUN - 1, 1.25 + ROWS * RISE);
      prof.lineTo(-ROWS * RUN - 1, 0);
      const e = new THREE.ExtrudeGeometry(prof, { depth: len, bevelEnabled: false }).translate(0, 0, -len / 2).rotateY(-Math.PI / 2);
      solid(s, e, conc, { cast: false });
      const w = solid(s, new THREE.BoxGeometry(len, 1.5, 0.12), wall, { cast: false });
      w.position.set(0, 0.75, 0.1);
      // roof with a bright fascia
      const roof = solid(s, new THREE.BoxGeometry(len + 4, 0.35, 15), plain("#0d1220", 0.05), { cast: false });
      roof.position.set(0, 15.2, -11);
      const fas = solid(s, new THREE.BoxGeometry(len + 4, 0.22, 0.1), { ...plain("#b8f400"), surf: "alb = vec3(0.0); emit = uC * 1.3;" }, { cast: false });
      fas.position.set(0, 15.1, -3.4);
      const back = solid(s, new THREE.PlaneGeometry(len + 4, 7), { ...plain("#0f1a33"), surf: "alb = uC; emit = vec3(0.02, 0.045, 0.11) * smoothstep(3.5, -3.5, vP.y);" }, { cast: false });
      back.position.set(0, 12, -ROWS * RUN - 1);
      G.add(s);
      s.updateMatrixWorld(true);
      const step = 0.62 / detail;
      for (let r = 0; r < ROWS; r++)
        for (let i = 0; i < len / step; i++) {
          const q = id * 9000 + r * 400 + i;
          const px = (i + 0.5) * step - len / 2;
          if (Math.abs(((px + 200) % 14) - 7) < 0.55) continue; // aisles
          if (hash(q) < 0.04) continue;
          const m = new THREE.Matrix4().makeRotationY((hash(q + 0.3) - 0.5) * 0.5).scale(new THREE.Vector3(1, 0.93 + hash(q + 0.7) * 0.16, 1)).setPosition(px + (hash(q + 0.1) - 0.5) * 0.16, 1.25 + r * RISE, -(r + 0.55) * RUN);
          fans.push({ m: m.premultiply(s.matrixWorld), away: id === 3 ? true : id !== 1 && px * off > len * 0.28, q });
        }
    };
    stand(74, HL + 8.6, 0, -Math.PI / 2, 1, 1); // behind the goal being attacked: the attackers' end
    stand(114, 0, -HW - 5.4, 0, -1, 2);
    stand(74, -HL - 8.6, 0, Math.PI / 2, 1, 3);
    stand(114, 0, HW + 5.4, Math.PI, 1, 4);
    const pal = (h: string, b: string) => [h, h, h, b, h, "#e9e9ee", "#22283a"].map((x) => new THREE.Color(x));
    const P0 = pal(c.home, c.homeB), P1 = pal(c.away, c.awayB);
    const chunk = 1400; // split so stands outside the lens are skipped
    fans.sort((a, b) => a.m.elements[12] + a.m.elements[14] * 3 - (b.m.elements[12] + b.m.elements[14] * 3));
    for (let o = 0; o < fans.length; o += chunk) {
      const part = fans.slice(o, o + chunk);
      const g = fanGeo().clone();
      const col = new Float32Array(part.length * 3), sd = new Float32Array(part.length * 4);
      const m = new THREE.InstancedMesh(g, mat(fanDef), part.length);
      part.forEach((f, i) => {
        const k = (f.away ? P1 : P0)[Math.floor(hash(f.q + 0.9) * 7)];
        const v = 0.7 + hash(f.q + 0.8) * 0.5;
        col.set([k.r * v, k.g * v, k.b * v], i * 3);
        sd.set([hash(f.q + 0.2), hash(f.q + 0.4), hash(f.q + 0.6), f.away ? 1 : 0], i * 4);
        m.setMatrixAt(i, f.m);
      });
      g.setAttribute("aCol", new THREE.InstancedBufferAttribute(col, 3));
      g.setAttribute("aSeed", new THREE.InstancedBufferAttribute(sd, 4));
      m.computeBoundingSphere();
      m.frustumCulled = true;
      G.add(m);
    }
    // floodlight masts: a grid of lamps, a glow and a shaft of light through the haze
    for (const sx of [-1, 1])
      for (const sz of [-1, 1]) {
        const x = sx * 58, z = sz * 47;
        const mast = solid(G, new THREE.CylinderGeometry(0.3, 0.5, 27, 8), plain("#1a2030"), { cast: false });
        mast.position.set(x, 13, z);
        const rig = new THREE.Group();
        rig.position.set(x, 27, z);
        rig.lookAt(0, 0, 0);
        const panel = solid(rig, new THREE.PlaneGeometry(7, 4.4), { key: "lamps", surf: "vec2 g = fract(vUv * vec2(6.0, 4.0)) - 0.5; float d = smoothstep(0.42, 0.3, length(g)); alb = vec3(0.02); emit = vec3(1.0, 0.96, 0.86) * d * 9.0;", side: THREE.DoubleSide }, { cast: false });
        void panel;
        G.add(rig);
        const cone = solid(G, new THREE.CylinderGeometry(2.2, 15, 52, 20, 1, true).translate(0, -26, 0), { key: "shaft", additive: true, side: THREE.DoubleSide, surf: "float f = pow(abs(dot(n, v)), 2.2); opacity = f * smoothstep(1.0, 0.2, 1.0 - vUv.y) * 0.035; emit = vec3(0.75, 0.86, 1.0);" }, { cast: false });
        cone.position.set(x, 27, z);
        cone.quaternion.setFromUnitVectors(new THREE.Vector3(0, -1, 0), new THREE.Vector3(sx * 18 - x, -27, sz * 6 - z).normalize());
      }
    // night sky
    solid(G, new THREE.SphereGeometry(300, 24, 16), { key: "sky", side: THREE.BackSide, surf: "vec3 d = normalize(vP); float h = d.y; vec3 c = mix(vec3(0.03, 0.075, 0.17), vec3(0.008, 0.014, 0.045), smoothstep(0.0, 0.55, h)); vec2 q = floor(d.xz / max(h, 0.05) * 90.0); float s = fract(sin(dot(q, vec2(12.98, 78.2))) * 43758.5); c += vec3(0.8, 0.9, 1.0) * step(0.9965, s) * smoothstep(0.1, 0.35, h) * 0.7; alb = vec3(0.0); rim = 0.0; spec = 0.0; emit = c; dist = 1.0;" }, { cast: false }).position.y = -10;
  }
}

// ------------------------------------------------------------------ small things that move
/** grass blades round the subject: real geometry where the lens is close to the ground */
export class Grass {
  mesh: THREE.InstancedMesh;
  u = { uC0: { value: new THREE.Vector2() } };
  constructor(n = 15000, r = 5.5) {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute([-0.011, 0, 0, 0.011, 0, 0, 0, 0.062, 0.012], 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute([0, 1, 0.1, 0, 1, 0.1, 0, 1, 0.1], 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute([0, 0, 0, 0, 0, 1], 2));
    this.mesh = new THREE.InstancedMesh(
      g,
      mat({
        key: "grass",
        side: THREE.DoubleSide,
        uniforms: { ...this.u, uFelt: { value: 0 } },
        vpars: `uniform vec2 uC0; varying float vH, vA; varying vec2 vB; attribute vec4 aB;`,
        vert: `vH = uv.y; vec2 cell = aB.xy * ${(r * 2).toFixed(1)}; vec2 c = cell + floor((uC0 - cell) / ${(r * 2).toFixed(1)} + 0.5) * ${(r * 2).toFixed(1)};
          float edge = smoothstep(${r.toFixed(1)}, ${(r * 0.7).toFixed(1)}, max(abs(c.x - uC0.x), abs(c.y - uC0.y))); vA = aB.w; vB = c;
          float a = aB.z * 6.283; transformed.xz = mat2(cos(a), -sin(a), sin(a), cos(a)) * transformed.xz; transformed *= edge * (0.6 + aB.w * 0.8) * step(max(abs(c.x) - 55.5, abs(c.y) - 37.3), 0.0);
          transformed.x += vH * (sin(uTime * 1.7 + c.x * 0.6 + c.y) * 0.008 + (aB.w - 0.5) * 0.05); transformed.xz += c;`,
        pars: `varying float vH, vA; varying vec2 vB; ${PITCH_PARS}`,
        surf: "float band = mod(floor((vB.x + 52.5) / 5.25), 2.0); alb = mix(vec3(0.055, 0.2, 0.045), vec3(0.085, 0.28, 0.062), band) * (0.62 + vH * 0.85) * (0.75 + vA * 0.5); float mk = marks(vB, 0.06); alb = mix(alb, vec3(0.88, 0.92, 0.86), step(0.5, mk)); n = vec3(0.0, 1.0, 0.0); spec = 0.0; rim = 0.0;",
      }),
      n,
    );
    const a = new Float32Array(n * 4);
    for (let i = 0; i < n; i++) a.set([hash(i), hash(i + 0.33), hash(i + 0.55), hash(i + 0.77)], i * 4);
    g.setAttribute("aB", new THREE.InstancedBufferAttribute(a, 4));
    const id = new THREE.Matrix4();
    for (let i = 0; i < n; i++) this.mesh.setMatrixAt(i, id);
    this.mesh.frustumCulled = false;
  }
  at(x: number, z: number) {
    this.u.uC0.value.set(x, z);
  }
}
/** paper confetti and turf spray share one instanced cloud each; both are closed-form in time */
export class Confetti {
  mesh: THREE.InstancedMesh;
  u = { uAge: { value: -1 }, uAt: { value: new THREE.Vector3() }, uSpread: { value: 9 }, uMode: { value: 0 } };
  constructor(colors: string[], n = 900, size = 0.055) {
    const g = new THREE.PlaneGeometry(size, size * 1.7);
    this.mesh = new THREE.InstancedMesh(
      g,
      mat({
        key: "confetti",
        side: THREE.DoubleSide,
        uniforms: this.u,
        vpars: "attribute vec4 aS; attribute vec3 aCol; varying vec3 vCol; uniform float uAge, uSpread, uMode; uniform vec3 uAt;",
        vert: `vCol = aCol; float a = uAge - aS.w * (uMode > 0.5 ? 0.05 : 0.5); float on = step(0.0, a); a = max(a, 0.0);
          vec3 vel, pos; float ang = aS.x * 6.283;
          if (uMode > 0.5) { vel = vec3(cos(ang) * (0.6 + aS.y * 2.2), 1.4 + aS.z * 3.2, sin(ang) * (0.6 + aS.y * 2.2)); pos = uAt + vel * a + vec3(0.0, -4.9 * a * a, 0.0); on *= step(0.0, pos.y); }
          else { float rr = sqrt(aS.y) * uSpread; float k = 1.0 - exp(-a * 1.8); pos = uAt + vec3(cos(ang) * rr, 5.0 + aS.z * 5.0, sin(ang) * rr) + vec3(sin(a * 2.0 + aS.x * 20.0) * 0.4, k * 1.2 - a * (0.9 + aS.w * 0.5), cos(a * 1.7 + aS.z * 20.0) * 0.4); on *= smoothstep(0.0, 0.1, pos.y); }
          float r = a * (5.0 + aS.w * 7.0) + aS.x * 20.0; mat3 rx = mat3(1, 0, 0, 0, cos(r), -sin(r), 0, sin(r), cos(r)); mat3 ry = mat3(cos(r * 0.7), 0, sin(r * 0.7), 0, 1, 0, -sin(r * 0.7), 0, cos(r * 0.7));
          transformed = ry * rx * transformed * on; objectNormal = ry * rx * objectNormal; transformed += pos;`,
        pars: "varying vec3 vCol;",
        surf: "alb = vCol; spec = 0.35; gloss = 12.0; emit = vCol * 0.12;",
      }),
      n,
    );
    const s = new Float32Array(n * 4), c = new Float32Array(n * 3);
    const cs = colors.map((x) => new THREE.Color(x));
    const id = new THREE.Matrix4();
    for (let i = 0; i < n; i++) {
      s.set([hash(i + 0.1), hash(i + 0.2), hash(i + 0.4), hash(i + 0.6)], i * 4);
      const k = cs[Math.floor(hash(i + 0.9) * cs.length)];
      c.set([k.r, k.g, k.b], i * 3);
      this.mesh.setMatrixAt(i, id);
    }
    g.setAttribute("aS", new THREE.InstancedBufferAttribute(s, 4));
    g.setAttribute("aCol", new THREE.InstancedBufferAttribute(c, 3));
    this.mesh.frustumCulled = false;
  }
  set(age: number, at: [number, number, number], spread = 9, mode = 0) {
    this.mesh.visible = age >= 0 && age < 9;
    this.u.uAge.value = age;
    this.u.uAt.value.set(...at);
    this.u.uSpread.value = spread;
    this.u.uMode.value = mode;
  }
}
/** the ball: white with dark pentagons and stitched seams, a little larger than life so it reads */
export const BALL_R = 0.15;
const ballDef: MatDef = {
  key: "ball",
  pars: "float cv(float d) { float w = max(fwidth(d), 1e-5); return clamp(0.5 - d / w, 0.0, 1.0); }",
  surf: /* glsl */ `
    vec3 q = normalize(vP); float a = 0.0, b = 0.0; const float g = 1.618034; vec3 best = vec3(0.0);
    for (int i = 0; i < 12; i++) { float s1 = (i & 1) == 0 ? 1.0 : -1.0, s2 = (i & 2) == 0 ? 1.0 : -1.0; int k = i / 4; vec3 p = k == 0 ? vec3(0.0, s1, s2 * g) : k == 1 ? vec3(s1, s2 * g, 0.0) : vec3(s2 * g, 0.0, s1); float d = dot(q, normalize(p)); if (d > a) { b = a; a = d; best = normalize(p); } else if (d > b) b = d; }
    float ang = acos(clamp(a, -1.0, 1.0));
    alb = mix(vec3(0.93), vec3(0.025, 0.028, 0.04), cv(ang - 0.335));
    alb = mix(alb, vec3(0.35), cv(abs(a - b) - 0.012) * step(0.335, ang) * 0.75);
    spec = 0.45; gloss = 40.0; rim = 0.6;`,
};
export class BallMesh {
  group = new THREE.Group();
  constructor() {
    solid(this.group, new THREE.SphereGeometry(BALL_R, 32, 24), ballDef, { ink: true });
  }
}
/** a ribbon behind a fast ball */
export class Trail {
  mesh: THREE.Mesh;
  geo = new THREE.BufferGeometry();
  N = 26;
  constructor(color: string) {
    this.geo.setAttribute("position", new THREE.BufferAttribute(new Float32Array(this.N * 6), 3));
    this.geo.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(this.N * 6).fill(0.577), 3));
    const uv = new Float32Array(this.N * 4), idx: number[] = [];
    for (let i = 0; i < this.N; i++) {
      uv.set([i / (this.N - 1), 0, i / (this.N - 1), 1], i * 4);
      if (i) idx.push(i * 2 - 2, i * 2 - 1, i * 2, i * 2 - 1, i * 2 + 1, i * 2);
    }
    this.geo.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
    this.geo.setIndex(idx);
    this.mesh = new THREE.Mesh(this.geo, mat({ key: "trail", additive: true, side: THREE.DoubleSide, uniforms: { uC: { value: new THREE.Color(color) }, uK: { value: 1 } }, pars: "uniform vec3 uC; uniform float uK;", surf: "float e = 1.0 - abs(vUv.y * 2.0 - 1.0); float f = (1.0 - vUv.x); opacity = pow(e, 0.8) * f * f * uK; emit = mix(uC * 1.3, vec3(1.8), pow(e, 5.0) * f);" }));
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = 6;
  }
  set(pts: THREE.Vector3[], cam: THREE.Vector3, k: number, w = 0.13) {
    this.mesh.visible = k > 0.01;
    if (!this.mesh.visible) return;
    ((this.mesh.material as THREE.ShaderMaterial).uniforms.uK.value as number) = k;
    const p = this.geo.getAttribute("position") as THREE.BufferAttribute;
    const at = (i: number) => pts[Math.min(i, pts.length - 1)];
    for (let i = 0; i < this.N; i++) {
      const a = at(i), d = at(Math.max(0, i - 1)).clone().sub(at(i + 1));
      const s = new THREE.Vector3().crossVectors(d.lengthSq() > 1e-9 ? d : new THREE.Vector3(1, 0, 0), cam.clone().sub(a)).normalize().multiplyScalar(w * (1 - (i / this.N) * 0.75));
      p.setXYZ(i * 2, a.x + s.x, a.y + s.y, a.z + s.z);
      p.setXYZ(i * 2 + 1, a.x - s.x, a.y - s.y, a.z - s.z);
    }
    p.needsUpdate = true;
  }
}
export { inkMat };
