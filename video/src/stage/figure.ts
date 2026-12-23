// A chunky cartoon footballer: one seamless skinned body (shirt, shorts, legs, socks sculpted together), a big head
// with a face drawn in the shader (any expression, always sharp), sculpted hair, mitten hands or keeper gloves, boots.
// Kit pattern, name and number are projected from the rest pose, so they stay on the cloth and never mirror.
// A pose is a flat list of numbers (pose.ts); `apply` solves arms and legs with two-bone IK and writes the bones.
import * as THREE from "three";
import BODY from "./body-mesh.json";
import type { Kit } from "../recap/types";
import { canvasTexture, inkMat, mat, plain, solid } from "./light";
import type { MatDef } from "./light";
import { clamp, cone, ellipsoid, hash, lerp, sculpt, smax, smin, smooth } from "./sdf";
import type { SDF, V } from "./sdf";
import { HAIRS, beardOf, bandSdf, bandWide, hairSdf, headSdf, shapeOf } from "./head";
import type { Build } from "./head";
import { I } from "./pose";
import type { Pose } from "./pose";

// ------------------------------------------------------------------ proportions (metres, standing, facing +z, left = +x)
export const HIP_X = 0.115, HIP_Y = 0.76, THIGH = 0.345, SHIN = 0.325, ANKLE = 0.095;
const CHEST_Y = 0.95, SH_X = 0.2, SH_Y = 1.16, UPPER = 0.225, FORE = 0.215, NECK_Y = 1.23;
const HEAD_C = 0.31; // head centre above the neck joint
const A = Math.SQRT1_2; // arms rest 45 degrees down
export const HEAD_Y = NECK_Y + HEAD_C;

// ------------------------------------------------------------------ body
const shoulder = (s: number): V => [s * SH_X, SH_Y, 0];
const onArm = (s: number, d: number): V => [s * (SH_X + A * d), SH_Y - A * d, 0];
const BONES = ["pelvis", "chest", "thighL", "shinL", "thighR", "shinR", "armL", "foreL", "armR", "foreR"] as const;
const bytes = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0)).buffer;
const bodies = new Map<boolean, THREE.BufferGeometry>();
/** body, shirt and shorts from tools/blender/body.py: `position` is the cloth as it hangs, `rest` where it was cut,
 *  which is what the kit pattern and the weights go by; `part` is 0 body, 1 shirt, 2 shorts */
const bodyGeo = (gk: boolean) => {
  const hit = bodies.get(gk);
  if (hit) return hit;
  const src = gk ? BODY.keeper : BODY.outfield, g = new THREE.BufferGeometry();
  const vec = (s: string, k: number) => new THREE.BufferAttribute(Float32Array.from(new Int16Array(bytes(s)), (v) => v / k), 3);
  g.setAttribute("position", vec(src.pos, BODY.scale));
  g.setAttribute("rest", vec(src.rest, BODY.scale));
  g.setAttribute("normal", vec(src.nor, 32000));
  g.setAttribute("part", new THREE.BufferAttribute(Float32Array.from(new Uint8Array(bytes(src.part))), 1));
  g.setIndex(new THREE.BufferAttribute(new Uint16Array(bytes(src.idx)), 1));
  bodies.set(gk, g);
  const p = g.getAttribute("rest");
  const si = new Uint16Array(p.count * 4), sw = new Float32Array(p.count * 4);
  for (let i = 0; i < p.count; i++) {
    const x = p.getX(i), y = p.getY(i), s = x >= 0 ? 0 : 1;
    const w = new Array(10).fill(0);
    const d = (Math.abs(x) - SH_X) * A + (SH_Y - y) * A;
    const e = (Math.abs(x) - SH_X) * A - (SH_Y - y) * A; // across the arm
    const arm = y > 0.72 ? smooth(-0.05, 0.06, d) * smooth(-0.2, -0.1, e) * smooth(0.13, 0.2, Math.abs(x)) : 0;
    const fore = smooth(UPPER - 0.05, UPPER + 0.05, d);
    const leg = y < HIP_Y + 0.05 && arm < 0.5 ? smooth(HIP_Y + 0.02, HIP_Y - 0.1, y) * lerp(0.5, 1, smooth(0, 0.07, Math.abs(x))) : 0;
    const shin = smooth(0.43 + 0.055, 0.43 - 0.055, y);
    const up = smooth(0.84, 1.02, y);
    w[6 + s * 2] = arm * (1 - fore);
    w[7 + s * 2] = arm * fore;
    const rest = 1 - arm;
    if (leg > 0) {
      const other = y > 0.6 ? leg * (1 - smooth(0, 0.07, Math.abs(x))) * 0.5 : 0;
      w[2 + s * 2] = rest * leg * (1 - shin);
      w[3 + s * 2] = rest * leg * shin;
      w[2 + (1 - s) * 2] = rest * other;
      w[0] = rest * Math.max(0, 1 - leg - other);
    } else {
      w[1] = rest * up;
      w[0] = rest * (1 - up);
    }
    const o = w.map((v, k) => [v, k]).sort((a, b) => b[0] - a[0]).slice(0, 4);
    const t = o.reduce((a, b) => a + b[0], 0) || 1;
    o.forEach(([v, k], q) => {
      si[i * 4 + q] = k;
      sw[i * 4 + q] = v / t;
    });
  }
  g.setAttribute("skinIndex", new THREE.BufferAttribute(si, 4));
  g.setAttribute("skinWeight", new THREE.BufferAttribute(sw, 4));
  g.setAttribute("uv", new THREE.BufferAttribute(new Float32Array(p.count * 2), 2));
  return g;
};

// ------------------------------------------------------------------ hands, boots
const handSdf = (glove: boolean): SDF => {
  const k = glove ? 1.42 : 1;
  const palm = ellipsoid([0, -0.045 * k, 0], [0.036 * k, 0.062 * k, 0.05 * k]);
  const thumb = cone([0, -0.02 * k, 0.035 * k], [0, -0.055 * k, 0.072 * k], 0.021 * k, 0.019 * k);
  const cuff = cone([0, 0.03, 0], [0, 0.0, 0], 0.064, 0.064);
  return (x, y, z) => {
    let d = smin(palm(x, y, z), thumb(x, y, z), 0.02);
    d += Math.max(0, Math.cos((z / (0.05 * k)) * 7.5)) * -0.002 * smooth(-0.05 * k, -0.09 * k, y); // finger grooves
    return glove ? smin(d, cuff(x, y, z), 0.015) : d;
  };
};
const bootSdf: SDF = (() => {
  const toe = ellipsoid([0, -0.035, 0.105], [0.066, 0.05, 0.1]), heel = ellipsoid([0, -0.03, -0.01], [0.06, 0.062, 0.078]), cuff = cone([0, 0.0, 0], [0, 0.045, -0.005], 0.062, 0.066);
  return (x, y, z) => smax(smin(smin(toe(x, y, z), heel(x, y, z), 0.05), cuff(x, y, z), 0.03), -0.078 - y, 0.012);
})();

const FACE_GLSL = /* glsl */ `
  uniform vec3 uSkin, uHair, uIris; uniform vec4 uEye, uMouth, uBrow, uFeat; uniform float uLips; uniform float uBeard, uChin, uTache, uFlush, uGlasses, uBrowW;
  float seg(vec2 p, vec2 a, vec2 b, float r0, float r1) { vec2 d = b - a; float h = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0); return length(p - a - d * h) - mix(r0, r1, h); }
  float cov(float d) { float w = max(fwidth(d), 1e-5); return clamp(0.5 - d / w, 0.0, 1.0); }
  void face(inout vec3 alb, inout float spec, inout float gloss, vec3 p) {
    if (p.z < 0.02) return;
    vec2 q = p.xy; float m = abs(q.x);
    // beard and shade under it
    if (uBeard > 0.0) { float b = max(-(q.y + 0.045 - m * m * 1.6) , -0.2) ; float d = uBeard > 0.9 ? q.y + 0.055 - smoothstep(0.13, 0.25, m) * 0.085 : q.y + 0.112 - smoothstep(0.14, 0.215, m) * 0.045 - smoothstep(0.215, 0.255, m) * 0.12; d = max(d, -(length((q - vec2(0.0, -0.125)) * vec2(1.0, 1.35)) - 0.062)); if (uChin > 0.5) d = max(d, length((q - vec2(0.0, -0.215)) * vec2(1.0, 0.72)) - 0.078); 
      // stubble: the skin still shows through, greyed and speckled; without that it reads as a brown mask
      vec2 c = floor(vec2(atan(p.x, p.z) * 0.3, p.y) * 170.0); float r = fract(sin(dot(c, vec2(12.99, 78.23))) * 43758.5);
      float cut = uBeard > 0.83 ? cov(d) * 0.94 * uBeard : smoothstep(0.012, -0.02, d) * uBeard * mix(0.78, 1.0, r);
      float g = dot(alb, vec3(0.3, 0.59, 0.11)); alb = mix(mix(alb, vec3(g), uBeard > 0.83 ? 0.0 : 0.45 * smoothstep(0.012, -0.02, d)), uHair * 0.8, cut); }
    // cheeks
    alb = mix(alb, alb * vec3(1.12, 0.62, 0.55), (0.30 + uFlush * 0.35) * smoothstep(0.075, 0.0, length((vec2(m, q.y) - vec2(0.165, -0.075)) * vec2(1.0, 1.25))));
    // eyes: x open 0..1, yz gaze, w happy arc 0..1
    vec2 e = (vec2(m, q.y) - vec2(0.098 + uFeat.x * 0.007, 0.04)) / (1.0 + uFeat.y * 0.07); float sx = q.x > 0.0 ? 1.0 : -1.0;
    float open = uEye.x;
    float hy = 0.072 * max(open, 0.04);
    float ey = length(e / vec2(0.056, hy)) - 1.0; ey *= min(0.056, hy) ;
    if (uEye.w < 0.5 && open > 0.12) {
      alb = mix(alb, vec3(0.03, 0.02, 0.03), cov(ey - 0.0075));
      float white = cov(ey);
      vec2 g = vec2(e.x * sx, e.y) - uEye.yz * vec2(0.02, 0.022);
      vec3 ec = vec3(0.95);
      ec *= 0.78 + 0.22 * smoothstep(0.07, 0.02, e.y);
      ec = mix(ec, uIris * 0.45, cov(length(g * vec2(1.0, 0.92)) - 0.037));
      ec = mix(ec, uIris, cov(length(g * vec2(1.0, 0.92)) - 0.032));
      ec = mix(ec, vec3(0.012), cov(length(g) - 0.0205));
      ec = mix(ec, vec3(1.7), cov(length(g - vec2(0.012, 0.016)) - 0.0105));
      ec = mix(ec, vec3(0.9), cov(length(g - vec2(-0.012, -0.013)) - 0.005));
      alb = mix(alb, ec, white); spec = mix(spec, 0.6, white); gloss = mix(gloss, 90.0, white);
    } else {
      // closed or laughing: one thick curve
      float k = uEye.w > 0.5 ? 1.0 : -0.45; float yy = e.y - k * (0.018 - e.x * e.x * 9.0);
      alb = mix(alb, vec3(0.03, 0.02, 0.03), cov(max(abs(yy) - 0.0095, abs(e.x) - 0.052)));
    }
    // brows: x height, y angle (+ angry), z thickness, w asymmetry
    vec2 bi = vec2(0.045 + uFeat.x * 0.005, 0.128 + uFeat.z * 0.008 + uBrow.x - uBrow.y * 0.035 + uBrow.w * 0.02 * sx), bo = vec2(0.158 + uFeat.x * 0.006, 0.122 + uFeat.z * 0.008 + uBrow.x + uBrow.y * 0.03 + uBrow.w * 0.02 * sx);
    alb = mix(alb, uHair * 0.7, cov(seg(vec2(m, q.y), bi, bo, 0.0165 * uBrow.z * uBrowW, 0.0085 * uBrow.z * uBrowW)));
    // mouth: x open, y half width, z curve (+ smile), w teeth clenched
    vec2 c = vec2(q.x, q.y + 0.128); float w = uMouth.y * (1.0 + uFeat.w * 0.09);
    float bend = uMouth.z * (c.x * c.x / (w * w) - 0.5) * w * 0.55; float my = c.y - bend;
    float h = uMouth.x * 0.085;
    if (uMouth.x > 0.06) {
      float up = uMouth.z > 0.0 ? 0.35 : 1.0; // a laugh is flat on top, a shout is round
      float ry = my > 0.0 ? h * up : h; float dm = (length(vec2(c.x / w, my / max(ry, 1e-3))) - 1.0) * min(w, ry);
      alb = mix(alb, vec3(0.05, 0.015, 0.02), cov(dm - 0.007));
      vec3 mc = vec3(0.24, 0.02, 0.035);
      mc = mix(mc, vec3(0.86, 0.25, 0.27), cov(length((vec2(c.x, my + h * 0.95)) / vec2(w * 0.7, h * 0.75)) - 1.0));
      float teeth = uMouth.w > 0.5 ? cov(abs(my) - h) * (1.0 - cov(abs(my) - 0.003)) * (1.0 - cov(abs(mod(c.x + 0.013, 0.026) - 0.013) - 0.0015) * 0.8) : cov(-(my - h * up * 0.25) + 0.0);
      mc = mix(mc, vec3(0.93), teeth);
      float in_ = cov(dm); alb = mix(alb, mc, in_); spec = mix(spec, 0.05, in_);
    } else {
      // lips, then the line between them
      float lp = 0.013 + uLips * 0.0045; alb = mix(alb, mix(uSkin * vec3(0.78, 0.42, 0.4), vec3(0.42, 0.13, 0.12), 0.35), 0.85 * cov(length(vec2(c.x / (w * 1.02), my / lp)) * lp - lp));
      alb = mix(alb, vec3(0.12, 0.03, 0.03), cov(max(abs(my) - 0.0042, abs(c.x) - w)));
    }
    if (uTache > 0.0) alb = mix(alb, uHair * 0.8, (uBeard > 0.0 && uBeard < 0.83 ? uBeard : 1.0) * cov(min(seg(vec2(m, q.y), vec2(0.012, -0.078), vec2(0.088, -0.098), 0.022, 0.008), 1.0)));
    if (uGlasses > 0.0) { float gl = abs(length(e / vec2(1.05, 1.0)) - 0.079) - 0.008; gl = min(gl, max(abs(q.y - 0.05) - 0.007, m - 0.03)); alb = mix(alb, vec3(0.02), cov(gl)); }
  }`;

/** toy skin: one warm tone for everybody unless the data gives one, so no player's looks are guessed from a name */
export const TOY_SKIN = "#e3a878";
/** light from the lens on skin turned away from the floodlights, so a pale man in shade does not turn into a dark one */
const SKIN_FILL = "emit += alb * max(dot(n, v), 0.0) * mix(0.08, 0.62, smoothstep(0.45, -0.2, dot(n, uKeyDir)));";
/** a skin tone measured in a photo, made ready for the floodlights: they brighten it and push it towards orange */
const litSkin = (hex: string) => {
  const c = new THREE.Color(hex), l = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b, k = lerp(0.62, 0.92, smooth(0.05, 0.45, l));
  return "#" + new THREE.Color(lerp(c.r, l, 0.24) * k, lerp(c.g, l, 0.24) * k, lerp(c.b, l, 0.24) * k).getHexString();
};
export type FigureSpec = { id: string; name: string; number: number; kit: Kit; gk: boolean; hair?: string; hairColor?: string; facial?: string; hairTips?: string; beard?: number; beardStyle?: string; brows?: number; eyes?: string; face?: string; build?: Build; headband?: string; glasses?: boolean; skin?: string; hero?: boolean; /** size of the sculpting grid in metres, when neither of the two usual ones fits */ detail?: number };
export type Face = { eye: [number, number, number, number]; mouth: [number, number, number, number]; brow: [number, number, number, number]; flush?: number };
export const FACES: Record<string, Face> = {
  calm: { eye: [0.92, 0, 0, 0], mouth: [0, 0.05, 0.35, 0], brow: [0, 0, 1, 0] },
  focus: { eye: [0.72, 0, 0, 0], mouth: [0, 0.045, -0.2, 0], brow: [-0.018, 0.9, 1.15, 0] },
  strain: { eye: [0.5, 0, 0, 0], mouth: [0.42, 0.078, -0.1, 1], brow: [-0.02, 1.1, 1.15, 0], flush: 0.6 },
  joy: { eye: [1, 0, 0, 1], mouth: [1.0, 0.105, 0.55, 0], brow: [0.03, -0.35, 1, 0], flush: 0.6 },
  roar: { eye: [0.8, 0, 0, 0], mouth: [1.15, 0.098, 0.15, 0], brow: [0.0, 0.9, 1.2, 0], flush: 1 },
  shock: { eye: [1.18, 0, 0.1, 0], mouth: [0.7, 0.048, 0, 0], brow: [0.045, -0.5, 1, 0] },
  sad: { eye: [0.6, 0, -0.5, 0], mouth: [0, 0.052, -0.9, 0], brow: [0.012, -1.3, 1, 0] },
  pain: { eye: [0.04, 0, 0, 0], mouth: [0.4, 0.075, -0.4, 1], brow: [-0.012, -0.9, 1.1, 0], flush: 0.5 },
  smug: { eye: [0.6, 0.3, 0, 0], mouth: [0, 0.062, 0.8, 0], brow: [0.01, 0.2, 1.05, 0.9] },
};
export const mixFace = (a: Face, b: Face, k: number): Face => {
  const m = (x: number[], y: number[]) => x.map((v, i) => lerp(v, y[i], k)) as Face["eye"];
  return { eye: m(a.eye, b.eye), mouth: m(a.mouth, b.mouth), brow: m(a.brow, b.brow), flush: lerp(a.flush ?? 0, b.flush ?? 0, k) };
};

const lum = (c: string) => {
  const q = new THREE.Color(c);
  return 0.2126 * q.r + 0.7152 * q.g + 0.0722 * q.b;
};
const shirtTex = (s: FigureSpec) => {
  // number colour: the trim, unless it would vanish on the shirt
  const base = lum(s.kit.shirt), tr = lum(s.kit.trim);
  const ink = s.kit.pattern && s.kit.pattern !== "plain" ? "#15161c" : Math.abs(base - tr) > 0.12 ? s.kit.trim : base > 0.25 ? "#101218" : "#f6f4ee";
  const edge = s.kit.pattern && s.kit.pattern !== "plain" ? "#ffffff" : null;
  return canvasTexture(`shirt${s.id}${s.name}${s.number}${ink}`, 512, 512, (g, w) => {
    g.clearRect(0, 0, w, w);
    g.textAlign = "center";
    g.fillStyle = ink;
    g.lineJoin = "round";
    const t = (txt: string, y: number, size: number, max: number) => {
      g.font = `800 ${size}px Poppins`;
      const k = Math.min(1, max / g.measureText(txt).width);
      g.save();
      g.translate(w / 2, y);
      g.scale(k, 1);
      if (edge) {
        g.strokeStyle = edge;
        g.lineWidth = size * 0.16;
        g.strokeText(txt, 0, 0);
      }
      g.fillText(txt, 0, 0);
      g.restore();
    };
    t(s.name.toUpperCase(), 92, 76, 400);
    t(String(s.number), 400, 350, 430);
  });
};
const bodyDef = (s: FigureSpec): MatDef => {
  const pat = { plain: 0, stripes: 1, hoops: 2, sash: 3 }[s.kit.pattern ?? "plain"];
  const c = (h: string) => ({ value: new THREE.Color(h) });
  return {
    key: "body" + s.id,
    uniforms: { uSkin: c(s.skin ?? TOY_SKIN), uShirt: c(s.kit.shirt), uTrim: c(s.kit.trim), uShorts: c(s.kit.shorts), uSocks: c(s.kit.socks), uSecond: c(s.kit.second ?? s.kit.trim), uPat: { value: pat }, uGk: { value: s.gk ? 1 : 0 }, uNum: { value: shirtTex(s) } },
    pars: /* glsl */ `varying float vPart; uniform vec3 uSkin, uShirt, uTrim, uShorts, uSocks, uSecond; uniform float uPat, uGk; uniform sampler2D uNum;
      float ed(float d) { float w = max(fwidth(d), 1e-5); return clamp(0.5 + d / w, 0.0, 1.0); }`,
    vpars: "attribute vec3 rest; attribute float part; varying float vPart;",
    vert: "vP = rest; vPart = part;",
    surf: /* glsl */ `
      float m = abs(vP.x), y = vP.y;
      float d = (m - ${SH_X}) * ${A} + (${SH_Y} - y) * ${A}, across = (m - ${SH_X}) * ${A} - (${SH_Y} - y) * ${A};
      bool arm = d > 0.03 && m > 0.2 && y > 0.7 && across > -0.125;
      float sl = uGk > 0.5 ? 0.42 : 0.185;
      spec = 0.05; gloss = 14.0; rim = 0.75;
      if (vPart > 1.5) {
        alb = uShorts; float sd = abs(vP.z) - 0.013;
        alb = mix(alb, uTrim, ed(-sd) * step(0.12, m)); alb = mix(alb, uShorts * 0.72, ed(0.0025 - abs(y - 0.535)));
        ao = mix(0.6, 1.0, smoothstep(0.76, 0.7, y)) * mix(0.62, 1.0, smoothstep(0.0, 0.055, m));
      } else if (vPart > 0.5) {
        vec3 shirt = uShirt;
        if (uPat > 0.5 && uPat < 1.5) shirt = mix(uShirt, uSecond, ed(sin((arm ? across : vP.x) * 44.0 + 1.5708) * -0.02));
        else if (uPat > 1.5 && uPat < 2.5) shirt = mix(uShirt, uSecond, ed(sin(y * 40.0) * 0.02));
        else if (uPat > 2.5 && !arm) shirt = mix(uShirt, uSecond, ed(0.045 - abs(vP.x * 0.75 + (y - 1.0) * 0.7)));
        alb = shirt;
        if (arm) alb = mix(alb, uTrim, ed(d - (sl - 0.022)));
        else {
          vec2 u = vec2(vP.z < 0.0 ? 0.5 - vP.x / 0.36 : 0.5 + vP.x / 0.36, (y - 0.79) / 0.36);
          if (vP.z >= 0.0) { u = vec2(0.5 + vP.x / 0.30, (y - 0.845) / 0.30); if (u.y > 0.72) u.x = -1.0; }
          if (u.x > 0.0 && u.x < 1.0 && u.y > 0.0 && u.y < 1.0) { vec4 t = texture2D(uNum, u); alb = mix(alb, pow(clamp(t.rgb / max(t.a, 0.01), 0.0, 1.0), vec3(2.2)), smoothstep(0.25, 0.75, t.a)); }
          alb = mix(alb, uTrim, ed(y + vP.z * 0.16 - 1.222) * step(m, 0.17));
          alb = mix(alb, uTrim, ed(0.768 - y) * 0.9);
        }
        ao = mix(0.6, 1.0, smoothstep(-0.02, 0.05, abs(across + 0.1) + (y > 1.05 || y < 0.85 ? 1.0 : 0.0)));
      } else if (y > 0.43 || arm) { alb = uSkin; spec = 0.12; gloss = 20.0; ao = arm ? smoothstep(sl - 0.03, sl + 0.05, d) * 0.5 + 0.5 : y < 0.8 ? mix(0.45, 1.0, smoothstep(0.0, 0.1, 0.545 - y)) : mix(0.45, 1.0, smoothstep(1.32, 1.2, y)); ${SKIN_FILL} }
      else { alb = uSocks; float b = abs(y - 0.372) - 0.014; alb = mix(alb, uTrim, ed(-b)); }
    `,
  };
};

// ------------------------------------------------------------------ the rig
const V3 = THREE.Vector3;
const tmpM = new THREE.Matrix4();
const basis = (out: THREE.Matrix4, y: THREE.Vector3, zRef: THREE.Vector3, at: THREE.Vector3) => {
  // a frame whose -y axis runs down the bone and whose z axis leans to zRef
  const x = new V3().crossVectors(y, zRef);
  if (x.lengthSq() < 1e-8) x.set(1, 0, 0);
  x.normalize();
  const z = new V3().crossVectors(x, y).normalize();
  return out.makeBasis(x, y, z).setPosition(at);
};
const ik = (a: THREE.Vector3, target: THREE.Vector3, l1: number, l2: number, pole: THREE.Vector3) => {
  const d = target.clone().sub(a);
  const L = clamp(d.length(), Math.abs(l1 - l2) + 0.02, (l1 + l2) * 0.998);
  d.normalize();
  const c = clamp((l1 * l1 + L * L - l2 * l2) / (2 * l1 * L), -1, 1);
  const p = pole.clone().addScaledVector(d, -pole.dot(d));
  if (p.lengthSq() < 1e-8) p.set(0, 0, 1);
  p.normalize();
  const mid = a.clone().addScaledVector(d, l1 * c).addScaledVector(p, l1 * Math.sqrt(1 - c * c));
  return { mid, end: a.clone().addScaledVector(d, L), bend: p };
};
const rot = (x: number, y: number, z: number) => new THREE.Matrix4().makeRotationFromEuler(new THREE.Euler(x, y, z, "YXZ"));

export class Figure {
  group = new THREE.Group();
  bones: THREE.Bone[] = [];
  skeleton: THREE.Skeleton;
  head = new THREE.Group();
  hands = [new THREE.Group(), new THREE.Group()];
  boots = [new THREE.Group(), new THREE.Group()];
  faceU: Record<string, { value: THREE.Vector4 | number }>;
  seed: number;
  headPos = new V3();
  /** where the body was put this frame */
  root = new V3();
  chestPos = new V3();
  handPos = [new V3(), new V3()];
  spec: FigureSpec;
  constructor(given: FigureSpec) {
    const spec = (this.spec = { ...given, skin: given.skin && litSkin(given.skin) });
    this.seed = [...spec.id].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 9973, 7);
    const h = spec.detail ?? (spec.hero ? 0.0165 : 0.024);
    const skin = spec.skin ?? TOY_SKIN;
    // rest frames: -y runs down each bone, z is the way the joint bends
    const rest = BONES.map((n) => {
      const s = n.endsWith("L") ? 1 : -1;
      const m = new THREE.Matrix4();
      const Z = new V3(0, 0, 1), up = new V3(0, 1, 0), armUp = new V3(-s * A, A, 0);
      if (n === "pelvis") return m.setPosition(0, HIP_Y, 0);
      if (n === "chest") return m.setPosition(0, CHEST_Y, 0);
      if (n.startsWith("thigh")) return basis(m, up, Z, new V3(s * HIP_X, HIP_Y, 0));
      if (n.startsWith("shin")) return basis(m, up, Z, new V3(s * HIP_X, HIP_Y - THIGH, 0));
      if (n.startsWith("arm")) return basis(m, armUp, Z, new V3(...shoulder(s)));
      return basis(m, armUp, Z, new V3(...onArm(s, UPPER)));
    });
    this.bones = BONES.map(() => new THREE.Bone());
    this.skeleton = new THREE.Skeleton(this.bones, rest.map((m) => m.clone().invert()));
    const def = bodyDef(spec);
    const geo = bodyGeo(spec.gk);
    const skinned = (m: THREE.ShaderMaterial, layer = 0) => {
      const k = new THREE.SkinnedMesh(geo, m);
      k.bindMode = "detached";
      k.bind(this.skeleton, new THREE.Matrix4());
      k.frustumCulled = false;
      k.layers.set(layer);
      this.group.add(k);
    };
    skinned(mat(def));
    skinned(inkMat(def));
    skinned(new THREE.ShaderMaterial({ vertexShader: "#include <common>\n#include <skinning_pars_vertex>\nvoid main(){ vec3 transformed = position; vec3 objectNormal = normal;\n#include <skinbase_vertex>\n#include <skinning_vertex>\n gl_Position = projectionMatrix * viewMatrix * vec4(transformed, 1.0); }", fragmentShader: "precision highp float; void main(){ gl_FragColor = vec4(gl_FragCoord.z, 0.0, 0.0, 1.0); }", side: THREE.DoubleSide }), 1);
    this.faceU = { uEye: { value: new THREE.Vector4(1, 0, 0, 0) }, uMouth: { value: new THREE.Vector4(0, 0.05, 0.3, 0) }, uBrow: { value: new THREE.Vector4(0, 0, 1, 0) }, uFlush: { value: 0 } };
    const hairC = new THREE.Color(spec.hairColor ?? "#3a2a1c");
    // the beard is painted on the skin; a full one is sculpted as well
    const style = spec.beardStyle ?? (spec.facial === "moustache" ? "moustache" : (spec.beard ?? (spec.facial ? 1 : 0)) > 0.8 ? "full" : (spec.beard ?? 0) > 0 ? "short" : "none");
    const paint = { none: 0, moustache: 0, stubble: 0.28, short: 0.68, goatee: 0.85, full: 1, long: 1, braided: 1 }[style] ?? 0;
    const shape = shapeOf(spec.face, spec.build), B = spec.build ?? {};
    const fd: MatDef = {
      key: "head" + spec.id,
      uniforms: {
        ...this.faceU, uSkin: { value: new THREE.Color(skin) }, uHair: { value: hairC }, uFeat: { value: new THREE.Vector4(clamp(B.eyes ?? 0, -2, 2), clamp(B.eyeSize ?? 0, -2, 2), clamp(B.brow ?? 0, -2, 2), clamp(B.mouth ?? 0, -2, 2)) }, uLips: { value: clamp(B.lips ?? 0, -2, 2.6) }, uIris: { value: new THREE.Color(spec.eyes ?? "#70503a") }, uBeard: { value: paint }, uChin: { value: style === "goatee" ? 1 : 0 },
        uTache: { value: style === "moustache" || style === "goatee" || paint === 1 || style === "short" ? 1 : 0 }, uGlasses: { value: spec.glasses ? 1 : 0 }, uBrowW: { value: clamp(spec.brows ?? 1, 0.6, 1.7) },
      },
      pars: FACE_GLSL,
      surf: `alb = uSkin; spec = 0.16; gloss = 22.0; rim = 0.8; ao = mix(0.6, 1.0, smoothstep(-0.32, -0.12, vP.y)); face(alb, spec, gloss, vP); ${SKIN_FILL}`,
    };
    solid(this.head, sculpt(`head${shape.key}${h}`, headSdf(shape), [-0.36, -0.39, -0.34], [0.36, 0.36, 0.36], h * 0.95), fd, { ink: true });
    const kind = HAIRS[spec.hair ?? "short"] ? spec.hair ?? "short" : "short", H = HAIRS[kind], hs = hairSdf(kind, shape);
    if (hs) {
      const tips = new THREE.Color(spec.hairTips ?? hairC);
      solid(this.head, sculpt(`hair${kind}${shape.key}${h}`, hs, H.min, H.max, H.fine ? h * 0.8 : h), {
        key: `hair${spec.id}${kind}`,
        uniforms: { uC: { value: hairC }, uTips: { value: tips }, uSkin: { value: new THREE.Color(skin) } },
        pars: "uniform vec3 uC, uTips, uSkin;",
        // shaved sides let the skin through; dyed ends sit furthest from the scalp
        surf: `alb = mix(uC, uTips, smoothstep(0.355, 0.385, length(vP - vec3(0.0, 0.02, 0.0)))); alb = mix(alb, uSkin, ${H.fade.toFixed(2)} * ${H.at ? `smoothstep(${H.at[0].toFixed(3)}, ${H.at[1].toFixed(3)}, vP.y)` : "smoothstep(0.1, -0.13, vP.y)"} * mix(0.15, 1.0, smoothstep(0.12, 0.25, abs(vP.x)))${H.at ? " * smoothstep(1.24, 1.12, length((vP - vec3(0.0, 0.015, 0.0)) / vec3(0.285, 0.295, 0.27)))" : ""});${H.bare ? ` alb = mix(alb, uSkin, ${H.bare});` : ""}${H.thin ? ` alb = mix(alb, uSkin, ${H.thin.toFixed(2)});` : ""} alb *= 0.82 + 0.3 * smoothstep(-0.1, 0.35, vP.y); spec = ${H.matt ? "0.045" : "0.055"}; gloss = ${H.matt ? "7.0" : "9.0"}; rim = ${H.matt ? "0.35" : "0.4"};`,
      }, { ink: true });
    }
    const beard = beardOf(style, shape);
    if (beard) solid(this.head, sculpt(`beard${style}${shape.key}${h}`, beard.f, beard.min, beard.max, h * (paint === 1 ? 0.8 : 0.6)), plain("#" + hairC.getHexString(), 0.05, { surf: "alb = uC; spec = 0.05; gloss = 8.0; rim = 0.12;", key: "beard" + hairC.getHexString() }), { ink: true });
    if (spec.headband) solid(this.head, sculpt(`band${shape.key}${kind}${h}`, bandSdf(shape, bandWide(kind) ? 0.075 : 0.036), [-0.4, -0.02, -0.4], [0.4, 0.3, 0.4], h * 0.7), plain(spec.headband, 0.08), { ink: true });
    [0, 1].forEach((i) => {
      solid(this.hands[i], sculpt(`hand${spec.gk}`, handSdf(spec.gk), [-0.11, -0.19, -0.11], [0.11, 0.11, 0.15], 0.0125), spec.gk ? { ...plain("#f4f4f0"), surf: "alb = vP.y > -0.005 ? vec3(0.72, 0.95, 0.0) : uC; spec = 0.1;" } : plain(skin, 0.12, { key: "hand" + skin, surf: `alb = uC; spec = 0.12; ${SKIN_FILL}` }), { ink: true });
      solid(this.boots[i], sculpt("boot", bootSdf, [-0.12, -0.12, -0.13], [0.12, 0.13, 0.25], 0.0125), { ...plain(["#f2f2ee", "#b8f400", "#ff5a36", "#22c1ff"][Math.floor(hash(this.seed) * 4)]), surf: "alb = vP.y < -0.06 ? vec3(0.05) : uC; alb = mix(alb, vec3(0.04), step(0.0, 0.012 - abs(vP.y + 0.018 + (vP.z - 0.05) * 0.5)) * step(abs(vP.x), 0.2) * step(0.03, abs(vP.x)) * step(vP.z, 0.1)); spec = 0.5; gloss = 50.0;" }, { ink: true });
      this.group.add(this.hands[i], this.boots[i]);
    });
    this.group.add(this.head);
    this.group.traverse((o) => {
      o.matrixAutoUpdate = false;
    });
  }
  setFace(f: Face, t: number, gaze: [number, number] = [0, 0], blink = true) {
    const P = 3.1 + hash(this.seed) * 1.4, ph = (t + hash(this.seed + 1) * P) % P;
    const b = blink && ph < 0.13 && f.eye[3] < 0.5 ? Math.abs(ph / 0.065 - 1) : 1;
    (this.faceU.uEye.value as THREE.Vector4).set(f.eye[0] * b, clamp(f.eye[1] + gaze[0], -1, 1), clamp(f.eye[2] + gaze[1], -1, 1), f.eye[3]);
    (this.faceU.uMouth.value as THREE.Vector4).set(...f.mouth);
    (this.faceU.uBrow.value as THREE.Vector4).set(...f.brow);
    this.faceU.uFlush.value = f.flush ?? 0;
  }
  /** place the figure: world position of the soles, heading (0 = facing +z), and a pose */
  apply(x: number, y: number, z: number, yaw: number, p: Pose) {
    this.root.set(x, y, z);
    const root = new THREE.Matrix4().makeRotationY(yaw).setPosition(x, y, z);
    // whole-body tilt about the ground point (dives, slides, leans), then a lift
    root.multiply(new THREE.Matrix4().makeTranslation(p[I.dx], p[I.dy], p[I.dz])).multiply(rot(p[I.tiltX], 0, p[I.tiltZ]));
    const pel = root.clone().multiply(new THREE.Matrix4().makeTranslation(p[I.px], p[I.py], p[I.pz])).multiply(rot(p[I.pX], p[I.pY], p[I.pZ]));
    const chest = pel.clone().multiply(new THREE.Matrix4().makeTranslation(0, CHEST_Y - HIP_Y, 0)).multiply(rot(p[I.cX], p[I.cY], p[I.cZ]));
    const set = (i: number, m: THREE.Matrix4) => {
      this.bones[i].matrixWorld.copy(m);
    };
    set(0, pel);
    set(1, chest);
    const dirIn = (m: THREE.Matrix4, v: THREE.Vector3) => v.transformDirection(m);
    for (let i = 0; i < 2; i++) {
      const s = i === 0 ? 1 : -1;
      // legs
      const o = i === 0 ? I.lfx : I.rfx;
      const hip = new V3(s * HIP_X, 0, 0).applyMatrix4(pel);
      const foot = new V3(p[o], p[o + 1] + ANKLE, p[o + 2]).applyMatrix4(root);
      const pole = dirIn(root, new V3(s * p[I.knee], 0.12, 1)).lerp(dirIn(pel, new V3(s * p[I.knee], 0, 1)), 0.4).normalize();
      const L = ik(hip, foot, THIGH, SHIN, pole);
      const up1 = hip.clone().sub(L.mid).normalize(), up2 = L.mid.clone().sub(L.end).normalize();
      set(2 + i * 2, basis(new THREE.Matrix4(), up1, L.bend, hip));
      set(3 + i * 2, basis(new THREE.Matrix4(), up2, L.bend, L.mid));
      const toe = p[o + 3];
      const fwd = dirIn(root, new V3(s * p[I.toeOut] * 0.6, 0, 1));
      const shinF = new V3().crossVectors(new V3().crossVectors(up2, fwd), up2).normalize();
      const fz = fwd.clone().lerp(shinF, p[I.ankleFree]).normalize();
      const upv = new V3().crossVectors(fz, new V3().crossVectors(p[I.ankleFree] > 0.5 ? up2 : dirIn(root, new V3(0, 1, 0)), fz)).normalize();
      const bm = new THREE.Matrix4().makeBasis(new V3().crossVectors(upv, fz).normalize(), upv, fz).setPosition(L.end).multiply(rot(toe, 0, 0));
      this.put(this.boots[i], bm);
      // arms: hand targets relative to the shoulder in chest space, in arm lengths
      const a = i === 0 ? I.lhx : I.rhx;
      const sh = new V3(s * SH_X, SH_Y - CHEST_Y, 0).applyMatrix4(chest);
      const st = 1 + p[i === 0 ? I.stL : I.stR], R = (UPPER + FORE) * st;
      const hand = new V3(s * (SH_X + p[a] * R), SH_Y - CHEST_Y + p[a + 1] * R, p[a + 2] * R).applyMatrix4(chest);
      const ep = dirIn(chest, new V3(s * 0.55, -0.35 + p[I.elbowUp], -0.9).normalize());
      const Q = ik(sh, hand, UPPER * st, FORE * st, ep);
      const u1 = sh.clone().sub(Q.mid).normalize(), u2 = Q.mid.clone().sub(Q.end).normalize();
      const bend = Q.bend.clone().multiplyScalar(-1);
      const long = new THREE.Matrix4().makeScale(1 - (st - 1) * 0.3, st, 1 - (st - 1) * 0.3);
      set(6 + i * 2, basis(new THREE.Matrix4(), u1, bend, sh).multiply(long));
      const fm = basis(new THREE.Matrix4(), u2, bend, Q.mid);
      set(7 + i * 2, fm.clone().multiply(long));
      this.handPos[i].copy(Q.end);
      this.put(this.hands[i], (this.spec.gk ? fm.clone() : fm.clone().scale(new V3(1.32, 1.32, 1.32))).setPosition(Q.end.clone().addScaledVector(u2, this.spec.gk ? -0.01 : -0.03)));
    }
    const neck = chest.clone().multiply(new THREE.Matrix4().makeTranslation(0, NECK_Y - CHEST_Y, 0)).multiply(rot(p[I.hX], p[I.hY], p[I.hZ])).multiply(tmpM.makeTranslation(0, HEAD_C, 0.012));
    this.put(this.head, neck);
    this.headPos.setFromMatrixPosition(neck);
    this.chestPos.setFromMatrixPosition(chest);
    this.skeleton.update();
    if (this.skeleton.boneTexture) this.skeleton.boneTexture.needsUpdate = true;
  }
  private put(g: THREE.Object3D, m: THREE.Matrix4) {
    g.matrix.copy(m);
    g.matrixWorldNeedsUpdate = true;
  }
}

export type Part = { a: THREE.Vector3; b: THREE.Vector3; r: number };
type Bare = Pick<Figure, "bones" | "head" | "hands" | "boots" | "headPos" | "root" | "chestPos" | "handPos" | "apply">;
let bare: Bare | null = null;
/** the head and the capsules of a body in this pose, for planning: nothing is sculpted or drawn */
export const bodyParts = (x: number, z: number, yaw: number, p: Pose, gk = false): { head: THREE.Vector3; parts: Part[] } => {
  bare ??= Object.assign(Object.create(Figure.prototype), {
    bones: BONES.map(() => new THREE.Bone()), skeleton: { update: () => {}, boneTexture: null }, head: new THREE.Group(),
    hands: [new THREE.Group(), new THREE.Group()], boots: [new THREE.Group(), new THREE.Group()],
    headPos: new V3(), root: new V3(), chestPos: new V3(), handPos: [new V3(), new V3()], spec: { gk },
  }) as Bare;
  const f = bare;
  f.apply(x, 0, z, yaw, p);
  const o = (i: number) => new V3().setFromMatrixPosition(f.bones[i].matrixWorld), head = f.headPos.clone();
  const parts: Part[] = [{ a: head, b: head, r: 0.4 }, { a: o(0), b: o(1).lerp(head, 0.3), r: 0.24 }];
  for (const i of [0, 1]) {
    const hand = f.handPos[i].clone(), boot = new V3().setFromMatrixPosition(f.boots[i].matrix), hip = o(2 + i * 2), knee = o(3 + i * 2), sh = o(6 + i * 2), elbow = o(7 + i * 2);
    parts.push({ a: hip, b: knee, r: 0.11 }, { a: knee, b: boot, r: 0.11 }, { a: boot, b: boot, r: 0.15 }, { a: sh, b: elbow, r: 0.08 }, { a: elbow, b: hand, r: 0.08 }, { a: hand, b: hand, r: 0.13 });
  }
  return { head, parts };
};
