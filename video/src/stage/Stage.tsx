// The 3D picture as one canvas. The scene is drawn synchronously for the asked frame, so a render never catches it half
// done, and the show is built once per browser tab.
import React from "react";
import { continueRender, delayRender, useVideoConfig } from "remotion";
import { playerOf, shortName } from "../recap/cast";
import type { RecapInput } from "../recap/types";
import { project, Show } from "./show";

export type Info = { frame: number; tag: { x: number; y: number; text: string; color: string; op: number } | null };
export const Stage: React.FC<{ input: RecapInput; T: number; frame: number; onInfo: (i: Info) => void; /** another show than the recap's */ make?: (canvas: HTMLCanvasElement, w: number, h: number, input: RecapInput) => Show }> = ({ input, T, frame, onInfo, make }) => {
  const ref = React.useRef<HTMLCanvasElement>(null);
  const show = React.useRef<Show | null>(null);
  const { width, height } = useVideoConfig();
  React.useLayoutEffect(() => {
    // the sound of a video is rendered on its own, without drawing (tools/render.mjs)
    if (process.env.REMOTION_SOUND_ONLY) return;
    const h = delayRender(`stage frame ${frame}`);
    if (!show.current) show.current = make ? make(ref.current!, width, height, input) : new Show(ref.current!, width, height, input);
    const s = show.current.draw(T, frame);
    let tag: Info["tag"] = null;
    if (s.tag) {
      const [x, y, z] = project(s.cam, s.tag.at, width, height);
      const p = playerOf(input, s.tag.id);
      if (z < 1 && x > 0 && x < width && y > 0 && y < height) tag = { x, y, text: shortName(p), color: p.pos === "GK" ? input.match[p.side].keeper.shirt : input.match[p.side].kit.shirt, op: 1 };
    }
    onInfo({ frame, tag });
    // wait for the 3D to be finished before the browser paints the text over it: with the drawing still queued, a
    // screenshot can catch labels and wipes half painted
    const g = show.current.r.gl.getContext();
    g.readPixels(0, 0, 1, 1, g.RGBA, g.UNSIGNED_BYTE, new Uint8Array(4));
    let open = true, id = 0;
    const done = () => { if (open) continueRender(h); open = false; };
    id = requestAnimationFrame(() => { id = requestAnimationFrame(() => { id = requestAnimationFrame(done); }); });
    return () => { cancelAnimationFrame(id); done(); };
  }, [frame, input, width, height]);
  return <canvas ref={ref} width={width} height={height} style={{ position: "absolute", inset: 0, width, height }} />;
};
/** one picture of the show per frame, for sheets rather than the video */
export const useStill = (input: RecapInput, draw: (s: Show) => void, frame: number, ready: boolean) => {
  const ref = React.useRef<HTMLCanvasElement>(null);
  const show = React.useRef<Show | null>(null);
  const { width, height } = useVideoConfig();
  React.useLayoutEffect(() => {
    if (!ready) return;
    const h = delayRender(`still ${frame}`);
    if (!show.current) show.current = new Show(ref.current!, width, height, input);
    draw(show.current);
    const g = show.current.r.gl.getContext();
    g.readPixels(0, 0, 1, 1, g.RGBA, g.UNSIGNED_BYTE, new Uint8Array(4));
    continueRender(h);
  }, [frame, input, width, height, ready]);
  return ref;
};
