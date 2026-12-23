// One lighting model for everything on the stage: a soft key with a shadow map, sky / ground bounce, a cool rim and a
// small highlight, in linear HDR. Colours are uniforms shared by every material, so a mood is one object.
// Alpha of the scene target holds the distance from the camera (metres), which the lens blur reads.
import * as THREE from "three";

export const U = {
  uTime: { value: 0 },
  uKeyDir: { value: new THREE.Vector3(0.4, 0.8, 0.45).normalize() },
  uKey: { value: new THREE.Color(1, 1, 1) },
  uSky: { value: new THREE.Color(0.3, 0.4, 0.6) },
  uGround: { value: new THREE.Color(0.1, 0.25, 0.1) },
  uRim: { value: new THREE.Color(0.5, 0.7, 1) },
  uFog: { value: new THREE.Color(0.02, 0.03, 0.06) },
  uFogD: { value: 0.006 },
  uShadow: { value: null as THREE.Texture | null },
  uShadowM: { value: new THREE.Matrix4() },
  uShadowPx: { value: 1 / 2048 },
  uInkPx: { value: new THREE.Vector2(1, 1) },
  uInkW: { value: 1.6 },
};
export type Mood = { key: string; keyI: number; dir: [number, number, number]; sky: string; skyI: number; ground: string; groundI: number; rim: string; rimI: number; fog: string; fogD: number };
export const setMood = (m: Mood) => {
  U.uKeyDir.value.set(...m.dir).normalize();
  U.uKey.value.set(m.key).multiplyScalar(m.keyI);
  U.uSky.value.set(m.sky).multiplyScalar(m.skyI);
  U.uGround.value.set(m.ground).multiplyScalar(m.groundI);
  U.uRim.value.set(m.rim).multiplyScalar(m.rimI);
  U.uFog.value.set(m.fog);
  U.uFogD.value = m.fogD;
};

export const FRAG_PARS = /* glsl */ `
  precision highp float;
  uniform float uTime, uFogD, uShadowPx;
  uniform vec3 uKeyDir, uKey, uSky, uGround, uRim, uFog;
  uniform highp sampler2D uShadow;
  uniform mat4 uShadowM;
  float shTap(vec2 uv, float z) { return step(z, texture2D(uShadow, uv).r); }
  float shadowAt(vec3 wp, vec3 n) {
    vec4 q = uShadowM * vec4(wp + n * 0.03, 1.0);
    vec3 c = q.xyz * 0.5 + 0.5;
    if (c.x < 0.002 || c.y < 0.002 || c.x > 0.998 || c.y > 0.998 || c.z > 1.0) return 1.0;
    float s = 0.0, z = c.z - 0.0009;
    for (int i = 0; i < 5; i++) {
      vec2 o = i == 0 ? vec2(0.0) : i == 1 ? vec2(1.4, 0.55) : i == 2 ? vec2(-0.55, 1.4) : i == 3 ? vec2(-1.4, -0.55) : vec2(0.55, -1.4);
      vec2 uv = c.xy / uShadowPx + o - 0.5;
      vec2 f = fract(uv), b = (floor(uv) + 0.5) * uShadowPx;
      s += mix(mix(shTap(b, z), shTap(b + vec2(uShadowPx, 0.0), z), f.x), mix(shTap(b + vec2(0.0, uShadowPx), z), shTap(b + vec2(uShadowPx), z), f.x), f.y);
    }
    return s / 5.0;
  }
  vec3 fogged(vec3 c, float d) { return mix(uFog, c, exp(-pow(d * uFogD, 1.6))); }
  vec3 lit(vec3 alb, vec3 n, vec3 wp, vec3 v, float spec, float gloss, float rimK, float ao) {
    float nl = dot(n, uKeyDir);
    float sh = shadowAt(wp, n);
    // half-wrapped with a firm terminator: round like clay, graphic like a cartoon
    float d = mix(clamp(nl, 0.0, 1.0), smoothstep(-0.08, 0.42, nl), 0.7) * mix(0.12, 1.0, sh);
    vec3 amb = mix(uGround, uSky, n.y * 0.5 + 0.5) * ao;
    // light bleeding warm through the terminator
    vec3 bleed = alb * alb * (smoothstep(-0.25, 0.2, nl) - smoothstep(0.1, 0.55, nl)) * 0.35 * sh;
    vec3 col = alb * (uKey * d + amb) + bleed * uKey;
    vec3 h = normalize(uKeyDir + v);
    col += uKey * pow(max(dot(n, h), 0.0), gloss) * spec * sh;
    float fr = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    col += uRim * fr * rimK * smoothstep(-0.5, 0.6, n.y + 0.35) * mix(0.55, 1.0, sh);
    return col;
  }
`;
const DEPTH_FRAG = /* glsl */ `precision highp float; void main() { gl_FragColor = vec4(gl_FragCoord.z, 0.0, 0.0, 1.0); }`;

/** options every stage material shares. `vert` may use skinning and instancing chunks and must set vP (rest position),
 * vN (world normal) and vW (world position); `surf` fills alb, n, spec, gloss, rim, ao and may add emit. */
export type MatDef = {
  key: string;
  pars?: string;
  vpars?: string;
  vert?: string;
  surf: string;
  uniforms?: Record<string, { value: unknown }>;
  side?: THREE.Side;
  transparent?: boolean;
  additive?: boolean;
  skinned?: boolean;
};
const VERT = (d: MatDef, mode: "main" | "ink" | "depth") => /* glsl */ `
  #include <common>
  #include <skinning_pars_vertex>
  uniform float uTime, uInkW;
  uniform vec2 uInkPx;
  varying vec3 vP, vN, vW;
  varying vec2 vUv;
  ${d.vpars ?? ""}
  void main() {
    vP = position;
    vUv = uv;
    vec3 objectNormal = normal, transformed = position;
    #include <skinbase_vertex>
    #include <skinnormal_vertex>
    #include <skinning_vertex>
    ${d.vert ?? ""}
    #ifdef USE_INSTANCING
      vec4 wp = modelMatrix * instanceMatrix * vec4(transformed, 1.0);
      vN = normalize(mat3(modelMatrix) * mat3(instanceMatrix) * objectNormal);
    #else
      vec4 wp = modelMatrix * vec4(transformed, 1.0);
      vN = normalize(mat3(modelMatrix) * objectNormal);
    #endif
    vW = wp.xyz;
    gl_Position = projectionMatrix * viewMatrix * wp;
    ${mode === "ink" ? "vec2 nn = (projectionMatrix * viewMatrix * vec4(vN, 0.0)).xy; nn /= max(length(nn), 1e-4); float w = uInkW * clamp(9.0 / gl_Position.w, 0.35, 1.5); gl_Position.xy += nn * uInkPx * w * gl_Position.w; gl_Position.z += 0.0004 * gl_Position.w;" : ""}
  }`;
const uv0 = (d: MatDef) => ({ ...U, ...(d.uniforms ?? {}) });
export const mat = (d: MatDef) => {
  const m = new THREE.ShaderMaterial({
    uniforms: uv0(d),
    vertexShader: VERT(d, "main"),
    fragmentShader: `${FRAG_PARS}
      varying vec3 vP, vN, vW; varying vec2 vUv;
      ${d.pars ?? ""}
      void main() {
        vec3 n = normalize(vN) * (gl_FrontFacing ? 1.0 : -1.0), v = normalize(cameraPosition - vW), alb = vec3(0.8), emit = vec3(0.0);
        float spec = 0.15, gloss = 28.0, rim = 0.6, ao = 1.0, opacity = 1.0, dist = distance(cameraPosition, vW);
        ${d.surf}
        vec3 col = ${d.additive ? "emit" : "fogged(lit(alb, n, vW, v, spec, gloss, rim, ao) + emit, dist)"};
        gl_FragColor = vec4(col${d.additive ? " * opacity" : ""}, ${d.transparent || d.additive ? "opacity" : "dist"});
      }`,
    side: d.side ?? THREE.FrontSide,
  });
  if (d.transparent || d.additive) {
    m.transparent = true;
    m.depthWrite = false;
    m.blending = THREE.CustomBlending;
    m.blendSrc = d.additive ? THREE.OneFactor : THREE.SrcAlphaFactor;
    m.blendDst = d.additive ? THREE.OneFactor : THREE.OneMinusSrcAlphaFactor;
    m.blendSrcAlpha = THREE.ZeroFactor; // keep the distance underneath
    m.blendDstAlpha = THREE.OneFactor;
  }
  return m;
};
export const inkMat = (d: MatDef, color = "#0a0a12") =>
  new THREE.ShaderMaterial({
    uniforms: { ...uv0(d), uInk: { value: new THREE.Color(color) } },
    vertexShader: VERT(d, "ink"),
    fragmentShader: `${FRAG_PARS} uniform vec3 uInk; varying vec3 vP, vN, vW; void main() { float dist = distance(cameraPosition, vW); gl_FragColor = vec4(fogged(uInk, dist), dist); }`,
    side: THREE.BackSide,
  });
export const depthMat = (d: MatDef) => new THREE.ShaderMaterial({ uniforms: uv0(d), vertexShader: VERT(d, "depth"), fragmentShader: DEPTH_FRAG, side: THREE.DoubleSide });

/** a mesh with its ink hull and shadow twin: layer 0 is the picture, layer 1 the shadow pass */
export const SHADOW_LAYER = 1;
export const solid = (parent: THREE.Object3D, geo: THREE.BufferGeometry, d: MatDef, o: { ink?: boolean | string; cast?: boolean; m?: THREE.ShaderMaterial } = {}) => {
  if (!geo.getAttribute("uv")) geo.setAttribute("uv", new THREE.Float32BufferAttribute(new Float32Array(geo.getAttribute("position").count * 2), 2));
  const m = new THREE.Mesh(geo, o.m ?? mat(d));
  m.frustumCulled = false;
  parent.add(m);
  if (o.ink) {
    const k = new THREE.Mesh(geo, inkMat(d, typeof o.ink === "string" ? o.ink : undefined));
    k.frustumCulled = false;
    m.add(k);
  }
  if (o.cast !== false) {
    const s = new THREE.Mesh(geo, depthMat(d));
    s.layers.set(SHADOW_LAYER);
    s.frustumCulled = false;
    m.add(s);
  }
  return m;
};
/** flat colour definition */
export const plain = (color: string, spec = 0.12, extra: Partial<MatDef> = {}): MatDef => ({
  key: color + spec,
  uniforms: { uC: { value: new THREE.Color(color) } },
  pars: "uniform vec3 uC;",
  surf: `alb = uC; spec = ${spec.toFixed(3)};`,
  ...extra,
});

export const canvasTexture = (() => {
  const c = new Map<string, THREE.CanvasTexture>();
  return (key: string, w: number, h: number, draw: (g: CanvasRenderingContext2D, w: number, h: number) => void) => {
    const hit = c.get(key);
    if (hit) return hit;
    const cv = document.createElement("canvas");
    cv.width = w;
    cv.height = h;
    draw(cv.getContext("2d")!, w, h);
    const t = new THREE.CanvasTexture(cv);
    t.colorSpace = THREE.NoColorSpace;
    t.generateMipmaps = true;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.anisotropy = 4;
    c.set(key, t);
    return t;
  };
})();
