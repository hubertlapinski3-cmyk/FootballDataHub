// What the app needs to draw the same figure live: every mesh, shader and expression of the character designer, taken
// from the engine itself so the two cannot drift apart. Run by tools/bake_designer.mjs in Node, never in a video.
import * as THREE from "three";
import { FACES, Figure, HEAD_Y, TOY_SKIN } from "./figure";
import type { FigureSpec } from "./figure";
import { bandWide } from "./head";
import { setMood, U } from "./light";
import * as P from "./pose";
import { KIT, STUDIO } from "./studio";
import STYLES from "./styles.json";

export type Part = { pos: Float32Array; nor: Float32Array; idx: Uint32Array; rest?: Float32Array; part?: Float32Array };
const FACE_IDS = STYLES.faces.map((f) => f.id);
// the video's film curve, saturation and gamma (post.ts), applied straight away: the app has no lens passes
const GRADE = `
vec3 graded(vec3 c) {
  c = clamp((c*(2.51*c+0.03))/(c*(2.43*c+0.59)+0.14), 0.0, 1.0);
  float l = dot(c, vec3(0.2126,0.7152,0.0722)); c = max(mix(vec3(l), c, 1.12), 0.0);
  c = mix(c, c*c*(3.0-2.0*c), 0.22); return pow(c, vec3(1.0/2.2));
}
void main() {`;
const source = (m: THREE.ShaderMaterial) => {
  const s = m.fragmentShader, end = /gl_FragColor = vec4\(col, dist\);/;
  if (!end.test(s) || s.split("void main() {").length !== 2) throw new Error("the lighting shader changed: update bake.ts");
  return s.replace("void main() {", GRADE).replace(end, "gl_FragColor = vec4(graded(col), 1.0);");
};
const value = (v: unknown): number | number[] | null => {
  if (typeof v === "number") return v;
  if (v instanceof THREE.Color) return [v.r, v.g, v.b];
  if (v instanceof THREE.Vector2 || v instanceof THREE.Vector3 || v instanceof THREE.Vector4) return v.toArray();
  return null;
};
const uniforms = (m: THREE.ShaderMaterial) => Object.fromEntries(Object.entries(m.uniforms).map(([k, u]) => [k, value(u.value)]).filter(([, v]) => v !== null));
const mesh = (g: THREE.BufferGeometry, at?: THREE.Matrix4): Part => {
  const c = at ? g.clone().applyMatrix4(at) : g;
  return { pos: c.getAttribute("position").array as Float32Array, nor: c.getAttribute("normal").array as Float32Array, idx: Uint32Array.from(c.getIndex()!.array) };
};
/** the body as it stands, skinned here once and for all */
const standing = (f: Figure): Part => {
  const m = f.group.children.find((c) => (c as THREE.SkinnedMesh).isSkinnedMesh) as THREE.SkinnedMesh, g = m.geometry;
  const p = g.getAttribute("position"), n = g.getAttribute("normal"), si = g.getAttribute("skinIndex"), sw = g.getAttribute("skinWeight");
  const pos = new Float32Array(p.count * 3), nor = new Float32Array(p.count * 3), M = new THREE.Matrix4(), v = new THREE.Vector3();
  for (let i = 0; i < p.count; i++) {
    const e = new Array(16).fill(0);
    for (let k = 0; k < 4; k++) {
      const w = sw.getComponent(i, k), b = si.getComponent(i, k) * 16;
      for (let q = 0; q < 16; q++) e[q] += w * f.skeleton.boneMatrices![b + q];
    }
    M.fromArray(e);
    v.fromBufferAttribute(p, i).applyMatrix4(M).toArray(pos, i * 3);
    v.fromBufferAttribute(n, i).transformDirection(M).toArray(nor, i * 3);
  }
  return { pos, nor, idx: Uint32Array.from(g.getIndex()!.array), rest: g.getAttribute("rest").array as Float32Array, part: g.getAttribute("part").array as Float32Array };
};

export const bake = () => {
  setMood({ ...STUDIO, fogD: 0 });
  const parts: Record<string, Part> = {}, shaders: string[] = [];
  const shader = (m: THREE.ShaderMaterial) => { const s = source(m), i = shaders.indexOf(s); return i >= 0 ? i : shaders.push(s) - 1; };
  let made = 0;
  const make = (o: Partial<FigureSpec>) => new Figure({ id: `b${made++}`, name: "", number: 10, gk: false, kit: KIT, build: {}, detail: 0.02, ...o }); // a middle size: the finest one doubles the file
  const kids = (f: Figure) => f.head.children as Array<THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>>;
  const hair: Record<string, { shader: number; uniforms: object; band: number } | null> = {}, beards: Record<string, { shader: number; mesh: boolean; uniforms: object }> = {};
  const plainOf: Record<string, { shader: number; uniforms: object }> = {};
  const hairs = [STYLES.bald, ...STYLES.hair, ...STYLES.older].map((h) => h.id), chins = [STYLES.clean, ...STYLES.beards].map((b) => b.id);
  let skinShader = 0, faceUniforms = {};
  for (const face of FACE_IDS) {
    for (const h of hairs) {
      const f = make({ face, hair: h, headband: "#ffffff" }), k = kids(f), band = k[k.length - 1];
      if (h === "none") {
        parts[`head/${face}`] = mesh(k[0].geometry);
        skinShader = shader(k[0].material);
        faceUniforms = uniforms(k[0].material);
        hair[h] = null;
      } else {
        parts[`hair/${h}/${face}`] = mesh(k[1].geometry);
        hair[h] = { shader: shader(k[1].material), uniforms: uniforms(k[1].material), band: 0 };
      }
      // a band sits closer or further out with the hair under it: two sizes are enough
      const b = mesh(band.geometry), wide = bandWide(h) ? 1 : 0;
      parts[`band${wide}/${face}`] ??= b;
      if (hair[h]) hair[h]!.band = wide;
      plainOf.band = { shader: shader(band.material), uniforms: uniforms(band.material) };
    }
    for (const b of chins) {
      const k = kids(make({ face, hair: "none", beardStyle: b })), u = uniforms(k[0].material) as Record<string, number>;
      if (k[1]) parts[`beard/${b}/${face}`] = mesh(k[1].geometry);
      if (k[1]) plainOf.beard = { shader: shader(k[1].material), uniforms: uniforms(k[1].material) };
      beards[b] = { shader: 0, mesh: !!k[1], uniforms: { uBeard: u.uBeard, uChin: u.uChin, uTache: u.uTache } };
    }
  }
  const f = make({ skin: undefined });
  f.apply(0, 0, 0, 0, P.pose({}));
  f.skeleton.update();
  parts.body = standing(f);
  const body = f.group.children.find((c) => (c as THREE.SkinnedMesh).isSkinnedMesh) as THREE.SkinnedMesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
  plainOf.body = { shader: shader(body.material), uniforms: uniforms(body.material) };
  [0, 1].forEach((i) => {
    const hand = f.hands[i].children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>, boot = f.boots[i].children[0] as typeof hand;
    // a boot is painted by where a point lies in the boot itself
    const local = (m: typeof hand) => m.geometry.getAttribute("position").array as Float32Array;
    parts[`hand${i}`] = { ...mesh(hand.geometry, f.hands[i].matrix), rest: local(hand) };
    parts[`boot${i}`] = { ...mesh(boot.geometry, f.boots[i].matrix), rest: local(boot) };
    plainOf.hand = { shader: shader(hand.material), uniforms: uniforms(hand.material) };
    plainOf.boot = { shader: shader(boot.material), uniforms: uniforms(boot.material) };
  });
  const light = Object.fromEntries(Object.entries(U).map(([k, u]) => [k, value(u.value)]).filter(([, v]) => v !== null));
  return { parts, meta: { styles: STYLES, headY: f.headPos.y, headZ: f.headPos.z, restHeadY: HEAD_Y, toySkin: TOY_SKIN, light, shaders, skinShader, faceUniforms, hair, beards, plain: plainOf, faces: FACES } };
};
