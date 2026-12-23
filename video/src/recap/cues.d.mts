import type { Timeline } from "./plan.mjs";
import type { RecapInput } from "./types";
export type Cue = { src: string; at: number; dur: number; vol: number; fadeIn?: number; fadeOut?: number };
export const cuesOf: (input: RecapInput, tl: Timeline) => Cue[];
