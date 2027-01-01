// The tactics board: a felt pitch at 1 metre of pitch = 1 centimetre of board, on a wooden frame, on a dark desk under one
// warm lamp (the 1-metre pitch look). Scene units are 10 cm of the real desk, so one pitch metre is S = 0.1 units and
// the board is 10.5 x 6.8 units: the room-scale lights, fog and shadow box of the engine work unchanged.
//   pitch (x, y) metres -> scene [ (x - 52.5) S, h, (y - 34) S ]; the felt top is y = 0, the desk top is y = DESK.
// Pieces: DeskWorld (desk, lamp, cup, chalk, pencil), Board (frame, felt, chalk lines that draw on, goals, ad boards),
// Puck, Ball, RunPaint (grey board with the colour wiped back in behind the ball, plus a glowing run line), NameRise.
import React from "react";
import * as THREE from "three";
import { M, boxG, canvasTex, coreMat, cylG, sphG, torG } from "../inkbeat/core/kit";
import type { V3 } from "../inkbeat/types";
import { L, W } from "./plan.mjs";

export const S = 0.1;
export const DESK = -0.2;
export const pw = (x: number, y: number, h = 0): V3 => [(x - L / 2) * S, h, (y - W / 2) * S];

// felt is a little larger than the pitch so the lines have run-off; the canvas maps the whole felt
const FM = 4; // metres of felt beyond each line
const FW = L + 2 * FM, FH = W + 2 * FM;
const PX = 18; // canvas pixels per pitch metre
const CW = Math.round(FW * PX), CH = Math.round(FH * PX);
const cx = (x: number) => (x + FM) * PX, cy = (y: number) => (y + FM) * PX;

// deterministic noise for fibres and chalk
const hash = (n: number) => {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
};

// ------------------------------------------------------------------ felt
const feltDraw = (grey: boolean) => (g: CanvasRenderingContext2D, w: number, h: number) => {
  const base = grey ? ["#4b4d4a", "#545653"] : ["#1d5530", "#22603a"];
  const n = 14; // mowing stripes across the length
  for (let i = 0; i < n; i++) {
    g.fillStyle = base[i % 2];
    g.fillRect((i * w) / n, 0, w / n + 1, h);
  }
  // fibres: thousands of short soft strokes, lighter and darker
  for (let i = 0; i < 26000; i++) {
    const x = hash(i) * w, y = hash(i + 0.5) * h, a = hash(i + 0.25) * Math.PI;
    const l = 2 + hash(i + 0.75) * 5;
    g.strokeStyle = hash(i * 3.1) > 0.5 ? "rgba(255,255,255,0.05)" : "rgba(0,0,0,0.08)";
    g.lineWidth = 1;
    g.beginPath();
    g.moveTo(x, y);
    g.lineTo(x + Math.cos(a) * l, y + Math.sin(a) * l);
    g.stroke();
  }
  // a faint darker rim where hands never smooth the felt
  const gr = g.createRadialGradient(w / 2, h / 2, h * 0.3, w / 2, h / 2, w * 0.62);
  gr.addColorStop(0, "rgba(0,0,0,0)");
  gr.addColorStop(1, "rgba(0,0,0,0.28)");
  g.fillStyle = gr;
  g.fillRect(0, 0, w, h);
};
export const feltTex = (grey = false) => canvasTex(grey ? "felt-grey" : "felt-green", CW, CH, feltDraw(grey));

// ------------------------------------------------------------------ chalk lines at true measurements, drawing on in order
type Stroke = (g: CanvasRenderingContext2D, k: number) => void;
const line = (pts: [number, number][]): Stroke => (g, k) => {
  // a polyline drawn up to fraction k of its length
  const seg = pts.slice(1).map((p, i) => Math.hypot(p[0] - pts[i][0], p[1] - pts[i][1]));
  const tot = seg.reduce((a, b) => a + b, 0);
  let left = tot * k;
  g.beginPath();
  g.moveTo(cx(pts[0][0]), cy(pts[0][1]));
  for (let i = 0; i < seg.length && left > 0; i++) {
    const f = Math.min(1, left / seg[i]);
    const a = pts[i], b = pts[i + 1];
    g.lineTo(cx(a[0] + (b[0] - a[0]) * f), cy(a[1] + (b[1] - a[1]) * f));
    left -= seg[i];
  }
  g.stroke();
};
const arc = (x: number, y: number, r: number, a0: number, a1: number): Stroke => (g, k) => {
  if (k <= 0) return;
  g.beginPath();
  g.arc(cx(x), cy(y), r * PX, a0, a0 + (a1 - a0) * k);
  g.stroke();
};
const spot = (x: number, y: number): Stroke => (g, k) => {
  if (k <= 0) return;
  g.beginPath();
  g.arc(cx(x), cy(y), 0.22 * PX * Math.min(1, k * 2), 0, Math.PI * 2);
  g.fill();
};
const box = (x0: number, depth: number, width: number, dir: 1 | -1): Stroke => {
  const y0 = W / 2 - width / 2, y1 = W / 2 + width / 2, x1 = x0 + dir * depth;
  return line([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
};
const penArc = (x: number, dir: 1 | -1): Stroke => {
  // the part of the 9.15 m circle round the spot that lies outside the 16.5 m box
  const a = Math.acos((16.5 - 11) / 9.15);
  return dir === 1 ? arc(x, W / 2, 9.15, -a, a) : arc(x, W / 2, 9.15, Math.PI - a, Math.PI + a);
};
const STROKES: Stroke[] = [
  line([[0, 0], [L, 0], [L, W], [0, W], [0, 0]]), // touchlines and goal lines
  line([[L / 2, 0], [L / 2, W]]),
  arc(L / 2, W / 2, 9.15, 0, Math.PI * 2),
  spot(L / 2, W / 2),
  box(0, 16.5, 40.32, 1),
  box(L, 16.5, 40.32, -1),
  box(0, 5.5, 18.32, 1),
  box(L, 5.5, 18.32, -1),
  spot(11, W / 2),
  spot(L - 11, W / 2),
  penArc(11, 1),
  penArc(L - 11, -1),
  arc(0, 0, 1, 0, Math.PI / 2),
  arc(L, 0, 1, Math.PI / 2, Math.PI),
  arc(L, W, 1, Math.PI, Math.PI * 1.5),
  arc(0, W, 1, Math.PI * 1.5, Math.PI * 2),
];
/** chalk texture with the first `k` (0..1) of the markings drawn; quantized to 24 steps so it caches */
export const chalkTex = (k: number) => {
  const q = Math.round(Math.max(0, Math.min(1, k)) * 24);
  return canvasTex(`chalk${q}`, CW, CH, (g, w, h) => {
    g.strokeStyle = "rgba(244,240,228,0.92)";
    g.fillStyle = "rgba(244,240,228,0.92)";
    g.lineWidth = 0.12 * PX * 1.4; // 12 cm lines, a little wider so they survive the 1080 px frame
    g.lineCap = "round";
    g.lineJoin = "round";
    // each marking starts a little after the one before and takes 0.3 of the whole draw
    STROKES.forEach((s, i) => s(g, Math.max(0, Math.min(1, (q / 24 - (i / STROKES.length) * 0.7) / 0.3))));
    // drawn, not printed: rub some chalk away and dust a little around the lines
    g.globalCompositeOperation = "destination-out";
    for (let i = 0; i < 9000; i++) {
      g.fillStyle = `rgba(0,0,0,${0.25 + hash(i * 1.7) * 0.5})`;
      g.fillRect(hash(i) * w, hash(i + 0.3) * h, 1 + hash(i + 0.6) * 3, 1 + hash(i + 0.9) * 2);
    }
    g.globalCompositeOperation = "source-over";
    g.fillStyle = "rgba(240,236,224,0.05)";
    for (let i = 0; i < 4000; i++) g.fillRect(hash(i + 7) * w, hash(i + 9) * h, 2, 2);
  });
};

// ------------------------------------------------------------------ the desk world
const woodDesk = "#4a2e1c";
/** an architect's lamp at the top left, its warm pool on the board, plus cup, chalk and pencil for scale */
export const DeskWorld: React.FC<{ lamp?: number }> = ({ lamp = 1 }) => {
  const head: V3 = [-6.6, 4.6, -4.4];
  return (
    <>
      <M g={boxG(26, 0.5, 15)} c={woodDesk} tex="wood" ts={0.6} p={[0, DESK - 0.25, 0]} />
      <M g={boxG(80, 0.1, 80)} c="#07060a" p={[0, -9, 0]} cast={false} />
      {/* the lamp: heavy base, two arms, a cone shade with a glowing bulb */}
      <group>
        <M g={cylG(0.55, 0.65, 0.18, 24)} c="#1c1a1e" p={[-9.2, DESK + 0.09, -5.6]} />
        <M g={cylG(0.06, 0.06, 3.4, 10)} c="#2a272c" p={[-8.8, DESK + 1.7, -5.3]} r={[0.1, 0, -0.32]} />
        <M g={cylG(0.06, 0.06, 3.0, 10)} c="#2a272c" p={[-7.5, 4.0, -4.8]} r={[0.2, 0, 1.0]} />
        <group position={head} rotation={[0.25, 0, 0.75]}>
          <M g={cylG(0.18, 0.62, 0.8, 28, true)} c="#1a181c" side={THREE.DoubleSide} />
          <mesh geometry={sphG(0.22, 16)} material={coreMat("#ffd49a", 2.2 * lamp)} position={[0, -0.2, 0]} userData={{ outline: false }} />
        </group>
        <pointLight position={[head[0] + 0.4, head[1] - 0.5, head[2] + 0.4]} color="#ffb46a" intensity={60 * lamp} distance={22} decay={2} />
      </group>
      {/* coffee cup with a handle and a dark surface */}
      <group position={[7.4, DESK, -3.6]}>
        <M g={cylG(0.42, 0.36, 0.95, 28, true)} c="#ece6da" p={[0, 0.475, 0]} side={THREE.DoubleSide} />
        <M g={cylG(0.36, 0.36, 0.04, 28)} c="#ece6da" p={[0, 0.02, 0]} />
        <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.82, 0]} userData={{ outline: false }}>
          <circleGeometry args={[0.39, 28]} />
          <meshLambertMaterial color="#2a160c" />
        </mesh>
        <M g={torG(0.22, 0.05, Math.PI * 1.2)} c="#ece6da" p={[0.44, 0.5, 0]} r={[0, 0, -Math.PI * 0.6]} />
      </group>
      {/* chalk sticks and a pencil */}
      <M g={cylG(0.07, 0.07, 0.8, 12)} c="#f2efe6" p={[6.4, DESK + 0.07, 4.3]} r={[0, 0.5, Math.PI / 2]} />
      <M g={cylG(0.07, 0.07, 0.5, 12)} c="#f2efe6" p={[6.9, DESK + 0.07, 4.7]} r={[0, -0.3, Math.PI / 2]} />
      <group position={[-7.2, DESK + 0.05, 4.4]} rotation={[0, 0.35, Math.PI / 2]}>
        <M g={cylG(0.05, 0.05, 1.8, 6)} c="#e8b830" />
        <M g={cylG(0.0, 0.05, 0.22, 6)} c="#e6c9a0" p={[0, 1.01, 0]} />
      </group>
    </>
  );
};

// ------------------------------------------------------------------ the board
const adTex = (text: string) =>
  canvasTex(`ad${text}`, 2048, 64, (g, w, h) => {
    g.fillStyle = "#15171c";
    g.fillRect(0, 0, w, h);
    g.fillStyle = "#e9e4d8";
    g.font = "800 40px Poppins";
    g.textBaseline = "middle";
    const step = g.measureText(text + "      ").width;
    for (let x = 20; x < w; x += step) g.fillText(text, x, h / 2 + 2);
  });
const netMat = new THREE.MeshBasicMaterial({ color: "#f4f1ea", wireframe: true, transparent: true, opacity: 0.35 });
const Goal: React.FC<{ end: 0 | 1 }> = ({ end }) => {
  const x = end ? L : 0, s = end ? 1 : -1;
  const gw = 7.32 * S, gh = 2.44 * S * 1.4, gd = 2 * S; // a little taller than true so the frame reads from above
  const [X, , Z] = pw(x, W / 2);
  return (
    <group position={[X, 0, Z]}>
      <M g={cylG(0.018, 0.018, gh, 8)} c="#f4f1ea" p={[0, gh / 2, -gw / 2]} />
      <M g={cylG(0.018, 0.018, gh, 8)} c="#f4f1ea" p={[0, gh / 2, gw / 2]} />
      <M g={cylG(0.018, 0.018, gw, 8)} c="#f4f1ea" p={[0, gh, 0]} r={[Math.PI / 2, 0, 0]} />
      <mesh position={[s * gd, gh / 2, 0]} material={netMat} userData={{ outline: false }}>
        <boxGeometry args={[gd * 2, gh, gw, 3, 3, 8]} />
      </mesh>
    </group>
  );
};
/** the board: frame, felt (green, or grey when `grey`), chalk lines drawn to `lines` (0..1), goals and ad boards */
export const Board: React.FC<{ lines?: number; grey?: boolean; ads?: string }> = ({ lines = 1, grey = false, ads = "MATCHDAY RECAP  //  DATA HUB" }) => {
  const fw = FW * S, fh = FH * S, rim = 0.42;
  return (
    <>
      {/* frame: a slab with a raised bevelled rim */}
      <M g={boxG(fw + rim * 2, 0.2, fh + rim * 2)} c="#5a3a22" tex="wood" p={[0, -0.1, 0]} />
      {[-1, 1].map((s) => (
        <React.Fragment key={s}>
          <M g={boxG(fw + rim * 2, 0.09, rim)} c="#6a4628" tex="wood" p={[0, 0.045, s * (fh / 2 + rim / 2)]} />
          <M g={boxG(rim, 0.09, fh)} c="#6a4628" tex="wood" p={[s * (fw / 2 + rim / 2), 0.045, 0]} />
          <M g={boxG(fw + rim * 0.6, 0.03, 0.06)} c="#8a6038" p={[0, 0.1, s * (fh / 2 + 0.05)]} />
        </React.Fragment>
      ))}
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.001, 0]} receiveShadow userData={{ outline: false }}>
        <planeGeometry args={[fw, fh]} />
        <meshLambertMaterial map={feltTex(grey)} />
      </mesh>
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.004, 0]} receiveShadow userData={{ outline: false }}>
        <planeGeometry args={[fw, fh]} />
        <meshLambertMaterial map={chalkTex(lines)} transparent depthWrite={false} />
      </mesh>
      {/* low advertising boards along the long sides, inside the frame */}
      {[-1, 1].map((s) => (
        <mesh key={s} position={[0, 0.06, s * (fh / 2 - 0.12)]} rotation={[0, s > 0 ? 0 : Math.PI, 0]} userData={{ outline: false }}>
          <planeGeometry args={[L * S * 0.9, 0.12]} />
          <meshLambertMaterial map={adTex(ads)} side={THREE.DoubleSide} />
        </mesh>
      ))}
      <Goal end={0} />
      <Goal end={1} />
    </>
  );
};

// ------------------------------------------------------------------ pieces
const numTex = (n: number, shirt: string, trim: string) =>
  canvasTex(`num${n}${shirt}${trim}`, 128, 128, (g, w, h) => {
    g.fillStyle = shirt;
    g.beginPath();
    g.arc(w / 2, h / 2, w / 2, 0, Math.PI * 2);
    g.fill();
    g.strokeStyle = trim;
    g.lineWidth = 9;
    g.beginPath();
    g.arc(w / 2, h / 2, w / 2 - 8, 0, Math.PI * 2);
    g.stroke();
    g.fillStyle = trim;
    g.font = `800 ${n > 9 ? 58 : 70}px Poppins`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.fillText(String(n), w / 2, h / 2 + 4);
  });
const PR = 1.5 * S, PH = 0.055;
/** a 3 cm magnetic puck in the kit colour with the shirt number on top; `drop` 0..1 lifts it for the settle */
export const Puck: React.FC<{ p: V3; shirt: string; trim: string; n: number; drop?: number; glow?: number; dim?: number }> = ({ p, shirt, trim, n, drop = 0, glow = 0, dim = 0 }) => {
  const lift = drop * 0.9;
  const col = dim > 0 ? new THREE.Color(shirt).lerp(new THREE.Color("#5a5a5a"), dim * 0.55).getStyle() : shirt;
  return (
    <group position={p}>
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.006, 0]} userData={{ outline: false }}>
        <circleGeometry args={[PR * (1.25 + lift * 0.6), 24]} />
        <meshBasicMaterial color="#000" transparent opacity={0.45 * (1 - drop * 0.7)} depthWrite={false} />
      </mesh>
      {glow > 0 ? (
        <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.007, 0]} material={coreMat("#ffe08a", 1.1, 0.55 * glow)} userData={{ outline: false }}>
          <ringGeometry args={[PR * 1.15, PR * 1.6, 32]} />
        </mesh>
      ) : null}
      <group position={[0, lift, 0]}>
        <M g={cylG(PR, PR, PH, 32)} c={col} p={[0, PH / 2, 0]} />
        <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, PH + 0.002, 0]} userData={{ outline: false }}>
          <circleGeometry args={[PR * 0.98, 32]} />
          <meshLambertMaterial map={numTex(n, col, trim)} />
        </mesh>
      </group>
    </group>
  );
};
/** the ball: z is its height in pitch metres (drawn 3x so a lob reads from above) */
export const Ball: React.FC<{ x: number; y: number; z: number }> = ({ x, y, z }) => {
  const r = 0.07, h = z * S * 3;
  const [X, , Z] = pw(x, y);
  return (
    <group position={[X, 0, Z]}>
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.008, 0]} userData={{ outline: false }}>
        <circleGeometry args={[r * (1.1 + h * 0.4), 20]} />
        <meshBasicMaterial color="#000" transparent opacity={0.5 / (1 + h * 2)} depthWrite={false} />
      </mesh>
      <M g={sphG(r, 18)} c="#fbfaf4" p={[0, r + h, 0]} />
    </group>
  );
};

// ------------------------------------------------------------------ the run: colour wipe and glowing line (per-frame canvases)
const useDynTex = (w: number, h: number) =>
  React.useMemo(() => {
    const c = document.createElement("canvas");
    c.width = w;
    c.height = h;
    const t = new THREE.CanvasTexture(c);
    t.colorSpace = THREE.SRGBColorSpace;
    return { c, t };
  }, [w, h]);
const MW = 512, MH = Math.round((512 * FH) / FW);
const mx = (x: number) => ((x + FM) / FW) * MW, my = (y: number) => ((y + FM) / FH) * MH;
/**
 * Prompt 06 of the pack: the board is grey, and the colour wipes back in behind the ball with a soft edge; a thin
 * glowing line in `color` follows the run. `path` is the ball path so far (pitch metres, from trailTo()).
 */
export const RunPaint: React.FC<{ path: [number, number, number][]; color: string; wipe?: number }> = ({ path, color, wipe = 1 }) => {
  const mask = useDynTex(MW, MH);
  const glow = useDynTex(MW * 2, MH * 2);
  {
    const g = mask.c.getContext("2d")!;
    g.fillStyle = "#000";
    g.fillRect(0, 0, MW, MH);
    if (path.length > 1 && wipe > 0) {
      g.filter = "blur(10px)";
      g.strokeStyle = "#fff";
      g.lineCap = "round";
      g.lineJoin = "round";
      g.lineWidth = 16 * (MW / FW) * wipe;
      g.beginPath();
      path.forEach((p, i) => (i ? g.lineTo(mx(p[0]), my(p[1])) : g.moveTo(mx(p[0]), my(p[1]))));
      g.stroke();
      g.filter = "none";
    }
    mask.t.needsUpdate = true;
  }
  {
    const g = glow.c.getContext("2d")!;
    g.clearRect(0, 0, glow.c.width, glow.c.height);
    if (path.length > 1) {
      g.lineCap = "round";
      g.lineJoin = "round";
      const draw = (wdt: number, a: number, blur: number) => {
        g.filter = blur ? `blur(${blur}px)` : "none";
        g.globalAlpha = a;
        g.strokeStyle = color;
        g.lineWidth = wdt;
        g.beginPath();
        path.forEach((p, i) => (i ? g.lineTo(2 * mx(p[0]), 2 * my(p[1])) : g.moveTo(2 * mx(p[0]), 2 * my(p[1]))));
        g.stroke();
      };
      draw(9, 0.45, 6);
      draw(2.5, 0.9, 0);
      g.filter = "none";
      g.globalAlpha = 1;
    }
    glow.t.needsUpdate = true;
  }
  const fw = FW * S, fh = FH * S;
  return (
    <>
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.002, 0]} receiveShadow userData={{ outline: false }}>
        <planeGeometry args={[fw, fh]} />
        <meshLambertMaterial map={feltTex(false)} alphaMap={mask.t} transparent depthWrite={false} />
      </mesh>
      <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.005, 0]} userData={{ outline: false }}>
        <planeGeometry args={[fw, fh]} />
        <meshBasicMaterial map={glow.t} transparent depthWrite={false} toneMapped={false} blending={THREE.AdditiveBlending} />
      </mesh>
    </>
  );
};

// ------------------------------------------------------------------ the name rising out of the grass
const nameTex = (text: string, fill: string) =>
  canvasTex(`rise${text}${fill}`, 1024, 256, (g, w, h) => {
    g.font = "800 150px Poppins";
    g.textAlign = "center";
    g.textBaseline = "middle";
    (g as unknown as { letterSpacing: string }).letterSpacing = "6px";
    let fs = 150;
    while (g.measureText(text).width > w * 0.92 && fs > 40) g.font = `800 ${(fs -= 6)}px Poppins`;
    g.lineJoin = "round";
    g.lineWidth = 18;
    g.strokeStyle = "#0b0a0e";
    g.strokeText(text, w / 2, h / 2);
    g.fillStyle = fill;
    g.fillText(text, w / 2, h / 2);
  });
/** 3D-looking letters (a stack of cards, the back ones darker) rising from the felt at `p`, turned toward `cam` */
export const NameRise: React.FC<{ text: string; p: V3; cam: V3; k: number; color: string; w?: number }> = ({ text, p, cam, k, color, w = 3.2 }) => {
  if (k <= 0) return null;
  const h = w / 4;
  const e = 1 - Math.pow(1 - Math.min(1, k), 3);
  const yaw = Math.atan2(cam[0] - p[0], cam[2] - p[2]);
  const dark = new THREE.Color(color).multiplyScalar(0.45).getStyle();
  return (
    <group position={[p[0], p[1] - h * 0.6 * (1 - e), p[2]]} rotation={[0, yaw, 0]}>
      {[0.05, 0.04, 0.03, 0.02, 0.01, 0].map((d, i) => (
        <mesh key={i} position={[0, h / 2, -d]} userData={{ outline: false }}>
          <planeGeometry args={[w, h]} />
          <meshBasicMaterial map={nameTex(text, i < 5 ? dark : color)} transparent alphaTest={0.3} toneMapped={false} opacity={Math.min(1, k * 3)} />
        </mesh>
      ))}
    </group>
  );
};

// ------------------------------------------------------------------ a rubber stamp that slams onto the board
const back = (x: number) => {
  const t = Math.max(0, Math.min(1, x)), c = 2.2;
  return 1 + (c + 1) * Math.pow(t - 1, 3) + c * Math.pow(t - 1, 2);
};
const stampTex = (text: string, color: string) =>
  canvasTex(`stamp${text}${color}`, 1024, 300, (g, w, h) => {
    g.fillStyle = "#fbf6ea";
    g.fillRect(0, 0, w, h);
    g.strokeStyle = color;
    g.fillStyle = color;
    g.lineWidth = 26;
    g.strokeRect(22, 22, w - 44, h - 44);
    g.textAlign = "center";
    g.textBaseline = "middle";
    let fs = 200;
    g.font = `800 ${fs}px Poppins`;
    while (g.measureText(text).width > w * 0.82 && fs > 20) g.font = `800 ${(fs -= 8)}px Poppins`;
    g.fillText(text, w / 2, h / 2 + 10);
  });
/** a stamp card that pops in (k 0..1, overshooting) standing on the board, turned toward the camera */
export const Stamp: React.FC<{ text: string; p: V3; w: number; k: number; cam: V3; color?: string; roll?: number }> = ({ text, p, w, k, cam, color = "#c2251f", roll = -0.1 }) =>
  k <= 0 ? null : (
    <group position={p} rotation={[0, Math.atan2(cam[0] - p[0], cam[2] - p[2]), roll]} scale={0.001 + back(k)}>
      <mesh castShadow>
        <boxGeometry args={[w, w * 0.293, 0.03]} />
        <meshToonMaterial color="#fbf6ea" />
      </mesh>
      <mesh position={[0, 0, 0.018]} userData={{ outline: false }}>
        <planeGeometry args={[w, w * 0.293]} />
        <meshBasicMaterial map={stampTex(text, color)} toneMapped={false} />
      </mesh>
    </group>
  );

/** soft additive slabs of light (a spotlight beam), from `from` toward `to` */
const shaftMats = new Map<string, THREE.MeshBasicMaterial>();
export const Shafts: React.FC<{ from: V3; to: V3; w: number; color?: string; op?: number; n?: number }> = ({ from, to, w, color = "#ffd8a0", op = 0.06, n = 3 }) => {
  const key = color + op;
  let m = shaftMats.get(key);
  if (!m) {
    const map = canvasTex("shaft", 64, 256, (g, cw, ch) => {
      const im = g.createImageData(cw, ch);
      for (let y = 0; y < ch; y++) for (let x = 0; x < cw; x++) {
        const a = Math.pow(Math.sin((Math.PI * (x + 0.5)) / cw), 2) * Math.pow(1 - y / ch, 0.7);
        const i = (y * cw + x) * 4;
        im.data[i] = im.data[i + 1] = im.data[i + 2] = 255;
        im.data[i + 3] = Math.round(255 * a);
      }
      g.putImageData(im, 0, 0);
    });
    m = new THREE.MeshBasicMaterial({ color, map, transparent: true, opacity: op, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide, toneMapped: false });
    shaftMats.set(key, m);
  }
  const d = new THREE.Vector3(to[0] - from[0], to[1] - from[1], to[2] - from[2]);
  const len = d.length();
  const mid: V3 = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2, (from[2] + to[2]) / 2];
  const q = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), d.clone().normalize());
  return (
    <group position={mid} quaternion={q}>
      {Array.from({ length: n }, (_, i) => (
        <mesh key={i} position={[0, 0, (i - (n - 1) / 2) * 0.14]} material={m} userData={{ outline: false }}>
          <planeGeometry args={[w * (1 - i * 0.05), len]} />
        </mesh>
      ))}
    </group>
  );
};
