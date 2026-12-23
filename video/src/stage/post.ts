// The camera's grade: a multisampled HDR scene through a filmic curve, a little saturation and a soft vignette. The picture is
// kept plain on purpose: no lens blur, bloom, flashes or grain. Every frame renders alone.
import * as THREE from "three";
import { SHADOW_LAYER, U } from "./light";

export type Lens = { exposure?: number; vig?: number };
const FS = "varying vec2 q; void main(){ q = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }";
const pass = (frag: string, uniforms: Record<string, { value: unknown }>) => new THREE.ShaderMaterial({ vertexShader: FS, fragmentShader: "precision highp float; varying vec2 q;\n" + frag, uniforms, depthTest: false, depthWrite: false });

export class Renderer {
  gl: THREE.WebGLRenderer;
  hdr: THREE.WebGLRenderTarget;
  sh: THREE.WebGLRenderTarget;
  shCam = new THREE.OrthographicCamera(-10, 10, 10, -10, 1, 120);
  quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
  qs = new THREE.Scene();
  qc = new THREE.Camera();
  mOut = pass(
    `uniform sampler2D t; uniform float expo, vig;
     vec3 film(vec3 x){ return clamp((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14), 0.0, 1.0); }
     void main(){
       vec3 c = film(texture2D(t, q).rgb * expo);
       float l = dot(c, vec3(0.2126,0.7152,0.0722));
       c = max(mix(vec3(l), c, 1.12), 0.0);
       c = mix(c, c*c*(3.0-2.0*c), 0.22);
       c *= 1.0 - vig*smoothstep(0.55, 1.5, length((q-0.5)*2.0));
       c = pow(c, vec3(1.0/2.2));
       // a still, invisible dither keeps the sky free of bands
       c += (fract(sin(dot(q*917.0, vec2(12.9898,78.233)))*43758.5453)-0.5)*0.008;
       gl_FragColor = vec4(c, 1.0); }`,
    { t: { value: null }, expo: { value: 1 }, vig: { value: 0.2 } },
  );
  constructor(canvas: HTMLCanvasElement, public w: number, public h: number) {
    this.gl = new THREE.WebGLRenderer({ canvas, antialias: false, preserveDrawingBuffer: true, alpha: false, powerPreference: "high-performance" });
    this.gl.setPixelRatio(1);
    this.gl.setSize(w, h, false);
    this.gl.outputColorSpace = THREE.LinearSRGBColorSpace;
    this.gl.autoClear = false;
    const T = { type: THREE.HalfFloatType, format: THREE.RGBAFormat, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter };
    this.hdr = new THREE.WebGLRenderTarget(w, h, { ...T, samples: 4 });
    this.sh = new THREE.WebGLRenderTarget(2048, 2048, { type: THREE.FloatType, format: THREE.RedFormat, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
    this.qs.add(this.quad);
    this.quad.frustumCulled = false;
  }
  private blit(m: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget | null) {
    this.quad.material = m;
    this.gl.setRenderTarget(to);
    this.gl.render(this.qs, this.qc);
  }
  render(scene: THREE.Scene, cam: THREE.PerspectiveCamera, lens: Lens, shadowAt: THREE.Vector3, shadowR: number) {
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
    const O = this.mOut.uniforms;
    O.t.value = this.hdr.texture;
    O.expo.value = lens.exposure ?? 1;
    O.vig.value = lens.vig ?? 0.2;
    this.blit(this.mOut, null);
  }
}
