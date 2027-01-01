// Football moods. Same factory as the engine's act moods (mk), pushed dark: one warm lamp, cool rim, deep vignette.
//   DESK      the tactics board at night: a 3000 K architect's lamp from the top left, blue moonlight rim from behind
//   FLOOD     the puppet shots and player of the match: a hard white floodlight from above, a green bounce off the felt
import { mk } from "../inkbeat/core/moods";
import type { MoodPreset } from "../inkbeat/core/moods";

const dark = (m: MoodPreset, vig: number): MoodPreset => ({
  ...m,
  post: {
    ...m.post,
    vignette: { amount: vig, softness: 0.62, color: "#040506" },
    grade: { ...m.post.grade, lift: "#0a0c0e" },
    bloom: { ...m.post.bloom, threshold: 0.95, strength: 0.8, radiusPx: 56 },
  },
});
const SKY = { top: "#040506", mid: "#07090c", bottom: "#0a0d12", cloudColor: "#07090c", cloudLit: "#141a22", clouds: 0, stars: 0, rays: 0, horizon: 0.16, brush: 0.05, sun: { dir: [-0.6, 0.12, -1] as [number, number, number], color: "#ffd9a0", size: 7 }, sunOn: 0, moon: { dir: [-0.4, 0.45, -1] as [number, number, number], color: "#e6eaff", size: 4 }, moonOn: 0 };

export const DESK = dark(
  mk({
    note: "tactics board at night, desk lamp vs moonlight", hemi: ["#2a3448", "#0a0a0c", 0.22], key: ["#ffc489", 1.15, [-0.55, 0.85, -0.35]], rim: ["#7f9cff", 1.1, [0.6, 0.45, 0.7]],
    fill: ["#4a5a8a", 0.14, [0.8, 0.25, 0.4]], prac: ["#ffb050", 8, "#ffe0a0"], fog: ["#06070a", 0.012],
    sky: SKY,
    toon: { shadowTint: [0.72, 0.78, 1.12], hiTint: [1.1, 1.0, 0.86], rimColor: "#9fb2ff" },
    grade: { exposure: 0.98, contrast: 1.26, saturation: 1.04, shadowTint: "#12204a", highlightTint: "#ffd09a", gain: "#fff2e2" }, bloomTint: "#ffb868", ink: "#060608",
    camFill: ["#8090c0", 0.06], cast: { rim: ["#8fa6ff", 1.4], fill: ["#ffb070", 0.4] },
  }),
  0.6,
);
export const FLOOD = dark(
  mk({
    note: "floodlight from above, green bounce", hemi: ["#3a4a5a", "#0f2a18", 0.28], key: ["#f4f6ff", 1.25, [0.2, 0.95, 0.3]], rim: ["#8fb0ff", 1.5, [-0.6, 0.4, -0.7]],
    fill: ["#4fbf6a", 0.22, [0.0, -0.4, 0.6]], prac: ["#ffffff", 8, "#ffffff"], fog: ["#05070a", 0.02],
    sky: SKY,
    toon: { shadowTint: [0.74, 0.86, 1.08], hiTint: [1.06, 1.04, 0.98], rimColor: "#a8c4ff" },
    grade: { exposure: 1.0, contrast: 1.28, saturation: 1.06, shadowTint: "#10283a", highlightTint: "#f2f4ff", gain: "#f6fbff" }, bloomTint: "#d8e4ff", ink: "#060608",
    camFill: ["#90a0c0", 0.08], cast: { rim: ["#a8c4ff", 1.5], fill: ["#ffe0b0", 0.4] },
  }),
  0.66,
);
