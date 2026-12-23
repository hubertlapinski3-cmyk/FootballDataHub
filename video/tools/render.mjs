// Render a video in parts, each in its own browser: on a machine without a graphics card this is about four times as fast
// as one browser with four tabs. The sound is rendered once, on its own, and the parts are joined without re-encoding.
//   node tools/render.mjs <composition> <out.mp4> --props file.json [--frames 0-599] [--jobs 4] [--crf 18] [--browser /path/to/chrome]
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { selectComposition } from "@remotion/renderer";

const [id, out, ...rest] = process.argv.slice(2);
const opt = (k, d) => (rest.includes("--" + k) ? rest[rest.indexOf("--" + k) + 1] : d);
const props = path.resolve(opt("props")), jobs = +opt("jobs", Math.max(1, os.cpus().length)), crf = opt("crf", "18");
const chrome = opt("browser", ["/usr/bin/google-chrome", "/usr/bin/chromium"].find(existsSync));
const cli = path.join(path.dirname(createRequire(import.meta.url).resolve("@remotion/cli/package.json")), "remotion-cli.js");
const dir = mkdtempSync(path.join(os.tmpdir(), "render-")), bundle = path.join(dir, "bundle");
const common = ["--gl=angle", "--chrome-mode=chrome-for-testing", "--timeout=240000", "--log=error", ...(chrome ? [`--browser-executable=${chrome}`] : [])];
const run = (args, env = {}) => new Promise((ok, bad) => {
  const c = spawn(process.execPath, [cli, ...args], { stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, ...env } });
  c.on("exit", (code) => (code ? bad(new Error(`remotion ${args[0]} stopped with ${code}`)) : ok()));
});
const must = (r) => { if (r.status) throw new Error(String(r.stderr)); return String(r.stdout); };

await run(["bundle", "src/index.ts", `--out-dir=${bundle}`, "--log=error"]);
let [from, to] = opt("frames", "").split("-").map(Number);
if (!opt("frames")) {
  const c = await selectComposition({ serveUrl: bundle, id, inputProps: JSON.parse(readFileSync(props, "utf8")), browserExecutable: chrome, chromeMode: "chrome-for-testing", chromiumOptions: { gl: "angle" }, timeoutInMilliseconds: 240000, logLevel: "error" });
  [from, to] = [0, c.durationInFrames - 1];
}
const n = to - from + 1, cut = (i) => from + Math.round((n * i) / jobs), t0 = Date.now();
const part = (i) => path.join(dir, `part${i}.mp4`), sound = path.join(dir, "sound.wav");
await Promise.all([
  ...Array.from({ length: jobs }, (_, i) => run(["render", bundle, id, part(i), `--props=${props}`, `--frames=${cut(i)}-${cut(i + 1) - 1}`, "--muted", "--concurrency=1", `--crf=${crf}`, "--jpeg-quality=92", ...common]).then(() => console.log(`part ${i + 1} of ${jobs}, ${Math.round((Date.now() - t0) / 1000)} s`))),
  run(["render", bundle, id, sound, `--props=${props}`, `--frames=${from}-${to}`, "--codec=wav", "--concurrency=1", ...common], { REMOTION_SOUND_ONLY: "1" }).then(() => console.log("sound")),
]);
writeFileSync(path.join(dir, "parts.txt"), Array.from({ length: jobs }, (_, i) => `file '${part(i)}'`).join("\n"));
must(spawnSync("ffmpeg", ["-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", path.join(dir, "parts.txt"), "-i", sound, "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", path.resolve(out)]));
rmSync(dir, { recursive: true });
console.log(out, n, "frames in", Math.round((Date.now() - t0) / 1000), "s");
