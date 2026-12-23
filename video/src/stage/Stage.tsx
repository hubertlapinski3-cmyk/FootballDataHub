// The 3D picture as one canvas. The scene is drawn synchronously for the asked frame, so a render never catches it half
// done, and the show is built once per browser tab.
import React from "react";
import { continueRender, delayRender, useVideoConfig } from "remotion";
import { playerOf, shortName } from "../recap/cast";
import type { RecapInput } from "../recap/types";
import { project, Show } from "./show";

export type Info = { frame: number; tag: { x: number; y: number; text: string; color: string; op: number } | null };
export const Stage: React.FC<{ input: RecapInput; T: number; frame: number; onInfo: (i: Info) => void }> = ({ input, T, frame, onInfo }) => {
  const ref = React.useRef<HTMLCanvasElement>(null);
  const show = React.useRef<Show | null>(null);
  const { width, height } = useVideoConfig();
  React.useLayoutEffect(() => {
    const h = delayRender(`stage frame ${frame}`);
    if (!show.current) show.current = new Show(ref.current!, width, height, input);
    const s = show.current.draw(T, frame);
    let tag: Info["tag"] = null;
    if (s.tag) {
      const [x, y, z] = project(s.cam, s.tag.at, width, height);
      const p = playerOf(input, s.tag.id);
      if (z < 1 && x > 0 && x < width && y > 0 && y < height) tag = { x, y, text: shortName(p), color: p.pos === "GK" ? input.match[p.side].keeper.shirt : input.match[p.side].kit.shirt, op: 1 };
    }
    onInfo({ frame, tag });
    continueRender(h);
  }, [frame, input, width, height]);
  return <canvas ref={ref} width={width} height={height} style={{ position: "absolute", inset: 0, width, height }} />;
};
