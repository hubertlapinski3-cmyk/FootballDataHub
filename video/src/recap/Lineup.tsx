// Every player of a match in 3D, six to a frame, names below: the place to check and tune looks.
import React from "react";
import { AbsoluteFill, useCurrentFrame, useVideoConfig } from "remotion";
import { useFonts } from "../inkbeat/core/frame";
import { useStill } from "../stage/Stage";
import { shortName } from "./cast";
import type { RecapInput } from "./types";

export const lineupPages = (i: RecapInput) => Math.ceil(i.players.length / 6);
export const Lineup: React.FC<{ input: RecapInput }> = ({ input }) => {
  const f = useCurrentFrame(), { width, height } = useVideoConfig();
  const six = input.players.slice(f * 6, f * 6 + 6);
  const ready = useFonts();
  const ref = useStill(input, (s) => s.lineup(six.map((p) => p.id), f), f, ready);
  return (
    <AbsoluteFill style={{ background: "#0a0b0d" }}>
      <canvas ref={ref} width={width} height={height} />
      <div style={{ position: "absolute", left: 0, right: 0, top: 40, display: "flex", justifyContent: "center", fontFamily: "Poppins", fontWeight: 700, fontSize: 34, color: "#fff" }}>
        {six.map((p) => <div key={p.id} style={{ width: height * 0.294, textAlign: "center" }}>{shortName(p)}</div>)}
      </div>
    </AbsoluteFill>
  );
};
