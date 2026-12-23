// Writes what Data Hub's character designer shows, from the video engine itself:
//   crates/hub-app/assets/designer/figure.bin.gz   every head, haircut and beard as a mesh, with the shaders
//   crates/hub-app/assets/designer/tiles.jpg       the small pictures of the pickers
// Run it after any change to head.ts, haircuts.ts, styles.json, figure.ts, light.ts or the body mesh:
//   node tools/bake_designer.mjs [--browser /path/to/chrome] [--no-tiles]
import { build } from "esbuild";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";

const video = path.resolve(path.dirname(fileURLToPath(import.meta.url)), ".."), out = path.join(video, "..", "crates", "hub-app", "assets", "designer");
const tmp = mkdtempSync(path.join(os.tmpdir(), "bake-"));
mkdirSync(out, { recursive: true });
// the shirt number is drawn on a canvas the app does not use
const ctx = new Proxy({}, { get: (_, k) => (k === "measureText" ? () => ({ width: 1 }) : () => {}), set: () => true });
globalThis.document ??= { createElement: () => ({ getContext: () => ctx }) };
await build({ entryPoints: [path.join(video, "src/stage/bake.ts")], bundle: true, format: "esm", platform: "node", outfile: path.join(tmp, "bake.mjs"), logLevel: "error" });
const { parts, meta } = (await import(pathToFileURL(path.join(tmp, "bake.mjs")).href)).bake();

// one file: length of the JSON, the JSON, then the numbers. Positions are 1/8192 m, normals 1/127; both and the
// indices column by column, positions and indices as steps from the one before.
const chunks = [], list = {};
let at = 0;
const push = (a) => {
  const b = Buffer.from(a.buffer, a.byteOffset, a.byteLength), o = at;
  chunks.push(b);
  at += b.length;
  if (at % 4) { chunks.push(Buffer.alloc(4 - (at % 4))); at += 4 - (at % 4); }
  return o;
};
const short = (f) => Int16Array.from(f, (v) => Math.round(v * 8192));
// A haircut differs between the four faces only near the jaw. So the four become one mesh: every point once, and the
// triangles in groups by the faces they belong to (bit 0 is the first face).
const faces = meta.styles.faces.map((f) => f.id), groups = new Map();
for (const [k, p] of Object.entries(parts)) {
  const cut = k.lastIndexOf("/"), face = cut > 0 ? faces.indexOf(k.slice(cut + 1)) : -1, name = face >= 0 ? k.slice(0, cut) : k;
  if (!groups.has(name)) groups.set(name, []);
  groups.get(name).push([Math.max(0, face), p]);
}
for (const [name, set] of groups) {
  const seen = new Map(), pos = [], nor = [], rest = [], part = [], tris = new Map();
  for (const [face, p] of set) {
    const P = short(p.pos), R = p.rest && short(p.rest), at = new Int32Array(P.length / 3);
    for (let i = 0; i < at.length; i++) {
      const key = set.length > 1 ? `${P[i * 3]},${P[i * 3 + 1]},${P[i * 3 + 2]}` : i;
      let v = seen.get(key);
      if (v === undefined) {
        seen.set(key, (v = pos.length / 3));
        for (let q = 0; q < 3; q++) { pos.push(P[i * 3 + q]); nor.push(Math.round(p.nor[i * 3 + q] * 127)); if (R) rest.push(R[i * 3 + q]); }
        if (p.part) part.push(p.part[i]);
      }
      at[i] = v;
    }
    for (let i = 0; i < p.idx.length; i += 3) {
      const t = [at[p.idx[i]], at[p.idx[i + 1]], at[p.idx[i + 2]]];
      if (t[0] === t[1] || t[1] === t[2] || t[0] === t[2]) continue;
      const key = t.join();
      tris.set(key, [(tris.get(key)?.[0] ?? 0) | (set.length > 1 ? 1 << face : 15), t]);
    }
  }
  const by = new Map();
  for (const [m, t] of tris.values()) (by.get(m) ?? by.set(m, []).get(m)).push(...t);
  const all = [...by.values()].flat(), step = (a, k) => a.map((v, i) => v - (i >= k ? a[i - k] : 0));
  // the three corners apart, each as steps: neighbours are close, so this packs well
  const cols = [0, 1, 2].flatMap((c) => all.filter((_, i) => i % 3 === c));
  list[name] = { n: pos.length / 3, i: all.length, groups: [...by].map(([m, a]) => [m, a.length]), pos: push(Int16Array.from([0, 1, 2].flatMap((c) => step(pos.filter((_, i) => i % 3 === c), 1)))), nor: push(Int8Array.from([0, 1, 2].flatMap((c) => nor.filter((_, i) => i % 3 === c)))), idx: push(Int32Array.from(step(cols, 1))) };
  if (rest.length) list[name].rest = push(Int16Array.from(rest));
  if (part.length) list[name].part = push(Uint8Array.from(part));
}
const json = Buffer.from(JSON.stringify({ ...meta, parts: list })), head = Buffer.alloc(4);
head.writeUInt32LE(json.length);
const file = gzipSync(Buffer.concat([head, json, ...chunks]), { level: 9 });
writeFileSync(path.join(out, "figure.bin.gz"), file);
console.log(`figure.bin.gz: ${Object.keys(list).length} meshes, ${meta.shaders.length} shaders, ${(file.length / 1e6).toFixed(2)} MB (${(at / 1e6).toFixed(1)} unpacked)`);

if (!process.argv.includes("--no-tiles")) {
  const s = meta.styles, n = 1 + s.hair.length + s.older.length + 1 + s.beards.length, dir = path.join(tmp, "tiles");
  const b = process.argv.indexOf("--browser");
  execFileSync(process.execPath, [path.join(video, "tools", "stills.mjs"), "StyleTile", dir, Array.from({ length: n }, (_, i) => i).join(","), ...(b > 0 ? ["--browser", process.argv[b + 1]] : [])], { cwd: video, stdio: ["ignore", "ignore", "inherit"] });
  if (readdirSync(dir).length !== n) throw new Error("some tiles are missing");
  execFileSync("ffmpeg", ["-loglevel", "error", "-y", "-pattern_type", "glob", "-i", path.join(dir, "*.jpeg"), "-vf", "scale=192:192:flags=area,tile=10x" + Math.ceil(n / 10), "-frames:v", "1", "-q:v", "4", path.join(out, "tiles.jpg")]);
  console.log(`tiles.jpg: ${n} pictures`);
}
rmSync(tmp, { recursive: true, force: true });
