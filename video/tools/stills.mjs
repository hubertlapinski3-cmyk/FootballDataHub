// Render stills quickly while working on the look: bundles once, opens one browser, then draws each frame.
//   node tools/stills.mjs <composition> <out dir> <frame,frame,...> [--props file.json] [--scale 0.5] [--browser /path/to/chrome]
import { bundle } from "@remotion/bundler";
import { openBrowser, renderStill, selectComposition } from "@remotion/renderer";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import path from "node:path";

const [id, dir, list, ...rest] = process.argv.slice(2);
const opt = (k, d) => (rest.includes("--" + k) ? rest[rest.indexOf("--" + k) + 1] : d);
const props = opt("props") ? JSON.parse(readFileSync(opt("props"), "utf8")) : {};
const chrome = opt("browser", ["/usr/bin/google-chrome", "/usr/bin/chromium"].find(existsSync));
mkdirSync(dir, { recursive: true });
const o = { chromiumOptions: { gl: "angle" }, browserExecutable: chrome, chromeMode: "chrome-for-testing", timeoutInMilliseconds: 240000, onBrowserLog: (l) => (l.type === "error" || opt("log")) && console.log(l.type, l.text) };
const serveUrl = await bundle({ entryPoint: path.resolve("src/index.ts"), rspack: true });
const browser = await openBrowser("chrome", o);
const composition = await selectComposition({ serveUrl, id, inputProps: props, puppeteerInstance: browser, ...o });
for (const f of list.split(",").map(Number)) {
  const t = Date.now();
  await renderStill({ composition, serveUrl, output: path.join(dir, `f${String(f).padStart(5, "0")}.jpeg`), frame: Math.min(f, composition.durationInFrames - 1), inputProps: props, puppeteerInstance: browser, imageFormat: "jpeg", jpegQuality: 88, scale: +opt("scale", 1), ...o });
  console.log("frame", f, Date.now() - t, "ms");
}
await browser.close({ silent: true });
process.exit(0);
