// The camera's lens and grade: multisampled HDR scene, lens blur from the distance in alpha, bloom, a filmic curve,
// saturation, vignette and a trace of grain. Everything is a function of the frame, so any frame renders alone.
import * as THREE from "three";
import { SHADOW_LAYER, U } from "./light";

export type Lens = { focus: number; blur: number; bloom?: number; exposure?: number; sat?: number; vig?: number; flash?: number; streak?: number; streakAt?: [number, number]; warm?: number };
const FS = "varying vec2 q; void main(){ q = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }";
const pass = (frag: string, uniforms: Record<string, { value: unknown }>) => new THREE.ShaderMaterial({ vertexShader: FS, fragmentShader: "precision highp float; varying vec2 q;\n" + frag, uniforms, depthTest: false, depthWrite: false });

export class Renderer {
  gl: THREE.WebGLRenderer;
  hdr: THREE.WebGLRenderTarget;
  half: THREE.WebGLRenderTarget;
  a: THREE.WebGLRenderTarget;
  b: THREE.WebGLRenderTarget;
  bl1: THREE.WebGLRenderTarget;
  bl2: THREE.WebGLRenderTarget;
  sh: THREE.WebGLRenderTarget;
  shCam = new THREE.OrthographicCamera(-10, 10, 10, -10, 1, 120);
  quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
  qs = new THREE.Scene();
  qc = new THREE.Camera();
  mDown = pass(`uniform sampler2D t; uniform vec2 px; uniform float th; void main(){ vec4 c = vec4(0.0); for(int i=0;i<4;i++){ vec2 o = vec2(i<2?-1.0:1.0, (i==0||i==2)?-1.0:1.0); vec4 s = texture2D(t, q + o*px); c += vec4(min(s.rgb, vec3(12.0)), s.a); } c *= 0.25; if (th > 0.0) { float l = max(c.r, max(c.g, c.b)); c.rgb *= smoothstep(th, th * 2.0, l); } gl_FragColor = c; }`, { t: { value: null }, px: { value: new THREE.Vector2() }, th: { value: 0 } });
  mBlur = pass(`uniform sampler2D t; uniform vec2 d; void main(){ vec3 c = vec3(0.0); float w = 0.0; for(int i=-6;i<=6;i++){ float g = exp(-float(i*i)/14.0); c += texture2D(t, q + d*float(i)).rgb*g; w += g; } gl_FragColor = vec4(c/w, 1.0); }`, { t: { value: null }, d: { value: new THREE.Vector2() } });
  mDof = pass(
    `uniform sampler2D t; uniform vec2 px; uniform float focus, blur;
     float coc(float d){ return clamp(abs(1.0/max(d,0.2) - 1.0/focus) * focus * 1.25 - 0.10, 0.0, 1.0) * blur; }
     void main(){ vec4 c0 = texture2D(t, q); float r0 = coc(c0.a); vec3 c = c0.rgb; float w = 1.0;
       for(int i=1;i<20;i++){ float f = float(i); float a = f*2.39996, r = sqrt(f/19.0); vec4 s = texture2D(t, q + vec2(cos(a), sin(a))*r*blur*px);
         float cs = coc(s.a); float k = smoothstep(r*blur - 1.0, r*blur + 1.0, s.a < c0.a ? cs : min(cs, r0*1.5)); c += min(s.rgb, vec3(6.0))*k; w += k; }
       gl_FragColor = vec4(c/w, r0/max(blur, 0.001)); }`,
    { t: { value: null }, px: { value: new THREE.Vector2() }, focus: { value: 5 }, blur: { value: 0 } },
  );
  mOut = pass(
    `uniform sampler2D t, d, b1, b2; uniform float bloom, expo, sat, vig, flash, seed, asp, blur, warm, streak; uniform vec2 sc;
     vec3 film(vec3 x){ return clamp((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14), 0.0, 1.0); }
     void main(){
       vec3 c = texture2D(t, q).rgb;
       if (blur > 0.0) { vec4 bb = texture2D(d, q); c = mix(c, bb.rgb, smoothstep(0.02, 0.22, bb.a)); }
       if (streak > 0.0) { vec2 dir = (q - sc) * streak; vec3 s = vec3(0.0); for (int i = 1; i <= 7; i++) s += texture2D(d, q - dir * float(i) / 7.0).rgb; c = mix(c, s / 7.0, smoothstep(0.12, 0.55, length((q - sc) * vec2(asp, 1.0)))); }
       c += (texture2D(b1, q).rgb*0.55 + texture2D(b2, q).rgb*0.6)*bloom;
       c *= expo * mix(vec3(1.0), vec3(1.08, 1.0, 0.9), warm);
       c = film(c);
       float l = dot(c, vec3(0.2126,0.7152,0.0722));
       c = max(mix(vec3(l), c, sat), 0.0);
       c = mix(c, c*c*(3.0-2.0*c), 0.22);
       vec2 p = (q-0.5)*vec2(min(asp,1.0),min(1.0/asp,1.0))*2.0; c *= 1.0 - vig*smoothstep(0.55, 1.5, length((q-0.5)*2.0));
       c = pow(c, vec3(1.0/2.2));
       c += (fract(sin(dot(q*917.0+seed, vec2(12.9898,78.233)))*43758.5453)-0.5)*0.012;
       c = mix(c, vec3(1.0), flash);
       gl_FragColor = vec4(c, 1.0); }`,
    { t: { value: null }, d: { value: null }, b1: { value: null }, b2: { value: null }, bloom: { value: 1 }, expo: { value: 1 }, sat: { value: 1.1 }, vig: { value: 0.4 }, flash: { value: 0 }, seed: { value: 0 }, asp: { value: 1 }, blur: { value: 0 }, warm: { value: 0 }, streak: { value: 0 }, sc: { value: new THREE.Vector2(0.5, 0.5) } },
  );
  constructor(canvas: HTMLCanvasElement, public w: number, public h: number) {
    this.gl = new THREE.WebGLRenderer({ canvas, antialias: false, preserveDrawingBuffer: true, alpha: false, powerPreference: "high-performance" });
    this.gl.setPixelRatio(1);
    this.gl.setSize(w, h, false);
    this.gl.outputColorSpace = THREE.LinearSRGBColorSpace;
    this.gl.autoClear = false;
    const T = { type: THREE.HalfFloatType, format: THREE.RGBAFormat, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter };
    this.hdr = new THREE.WebGLRenderTarget(w, h, { ...T, samples: 4 });
    const n = { ...T, depthBuffer: false };
    const s = (k: number) => new THREE.WebGLRenderTarget(Math.ceil(w / k), Math.ceil(h / k), n);
    this.half = s(2);
    this.a = s(2);
    this.b = s(4);
    this.bl1 = s(4);
    this.bl2 = s(16);
    this.sh = new THREE.WebGLRenderTarget(2048, 2048, { type: THREE.FloatType, format: THREE.RedFormat, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
    this.qs.add(this.quad);
    this.quad.frustumCulled = false;
  }
  private blit(m: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget | null) {
    this.quad.material = m;
    this.gl.setRenderTarget(to);
    this.gl.render(this.qs, this.qc);
  }
  private tmp = new Map<THREE.WebGLRenderTarget, THREE.WebGLRenderTarget>();
  private gauss(t: THREE.WebGLRenderTarget, r: number) {
    let u = this.tmp.get(t);
    if (!u) this.tmp.set(t, (u = t.clone()));
    this.mBlur.uniforms.t.value = t.texture;
    this.mBlur.uniforms.d.value.set(r / t.width, 0);
    this.blit(this.mBlur, u);
    this.mBlur.uniforms.t.value = u.texture;
    this.mBlur.uniforms.d.value.set(0, r / t.height);
    this.blit(this.mBlur, t);
  }
  render(scene: THREE.Scene, cam: THREE.PerspectiveCamera, lens: Lens, shadowAt: THREE.Vector3, shadowR: number, seed: number) {
    const gl = this.gl;
    // the shadow box follows the action, snapped to its own texels so shadows never crawl
    const c = this.shCam;
    c.left = c.bottom = -shadowR;
    c.right = c.top = shadowR;
    c.position.copy(shadowAt).addScaledVector(U.uKeyDir.value, 60);
    c.lookAt(shadowAt);
    c.updateMatrixWorld();
    const px = (shadowR * 2) / 2048, o = new THREE.Vector3().applyMatrix4(c.matrixWorldInverse);
    const m = c.matrixWorld;
    const ax = new THREE.Vector3().setFromMatrixColumn(m, 0), ay = new THREE.Vector3().setFromMatrixColumn(m, 1);
    c.position.addScaledVector(ax, (o.x % px) * 1).addScaledVector(ay, (o.y % px) * 1);
    c.updateMatrixWorld();
    c.updateProjectionMatrix();
    c.layers.set(SHADOW_LAYER);
    U.uShadowM.value.multiplyMatrices(c.projectionMatrix, c.matrixWorldInverse);
    U.uShadow.value = null;
    gl.setRenderTarget(this.sh);
    gl.setClearColor(0xffffff, 1);
    gl.clear();
    gl.render(scene, c);
    U.uShadow.value = this.sh.texture;
    U.uInkPx.value.set(2 / this.w, 2 / this.h);
    U.uInkW.value = 1.7 * (Math.min(this.w, this.h) / 1080);
    cam.layers.set(0);
    gl.setRenderTarget(this.hdr);
    gl.setClearColor(0x000000, 1);
    gl.clear();
    gl.render(scene, cam);
    const D = this.mDown.uniforms;
    D.t.value = this.hdr.texture;
    D.px.value.set(0.5 / this.w, 0.5 / this.h);
    D.th.value = 0;
    this.blit(this.mDown, this.half);
    D.t.value = this.half.texture;
    D.px.value.set(1 / this.half.width, 1 / this.half.height);
    D.th.value = 1.35;
    this.blit(this.mDown, this.bl1);
    this.gauss(this.bl1, 1.0);
    D.th.value = 0;
    D.t.value = this.bl1.texture;
    D.px.value.set(1.5 / this.bl1.width, 1.5 / this.bl1.height);
    this.blit(this.mDown, this.bl2);
    this.gauss(this.bl2, 1.2);
    const k = Math.min(this.w, this.h) / 1080;
    const streak = lens.streak ?? 0;
    const blur = lens.blur * k * 0.5;
    if (blur > 0.2 || streak > 0) {
      const F = this.mDof.uniforms;
      F.t.value = this.half.texture;
      F.px.value.set(1 / this.half.width, 1 / this.half.height);
      F.focus.value = lens.focus;
      F.blur.value = Math.max(blur, 0.01);
      this.blit(this.mDof, this.a);
    }
    const O = this.mOut.uniforms;
    O.t.value = this.hdr.texture;
    O.d.value = this.a.texture;
    O.b1.value = this.bl1.texture;
    O.b2.value = this.bl2.texture;
    O.bloom.value = lens.bloom ?? 0.8;
    O.expo.value = lens.exposure ?? 1;
    O.sat.value = lens.sat ?? 1.12;
    O.vig.value = lens.vig ?? 0.35;
    O.flash.value = lens.flash ?? 0;
    O.warm.value = lens.warm ?? 0;
    O.streak.value = streak;
    O.sc.value.set(...(lens.streakAt ?? [0.5, 0.5]));
    O.blur.value = blur > 0.2 ? blur : 0;
    O.seed.value = seed % 97;
    O.asp.value = this.w / this.h;
    this.blit(this.mOut, null);
  }
}
