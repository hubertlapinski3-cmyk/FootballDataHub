// CastSheet: one team's puppets in a row on the desk, in kit, for checking hair, faces and kit colours before a render.
import React from "react";
import { AbsoluteFill } from "remotion";
import { useFonts } from "../inkbeat/core/frame";
import { aim } from "../inkbeat/core/rig";
import { View } from "../inkbeat/core/View";
import { Cutout, useSprites } from "../toon/Cutout";
import { charSVG } from "../toon/rig2d.gen";
import { DESK, DeskWorld } from "./Board";
import { puppetOf } from "./cast";
import { DESK as DESK_MOOD } from "./look";
import type { RecapInput } from "./types";

export const CastSheet: React.FC<{ input: RecapInput; side: "home" | "away" }> = ({ input, side }) => {
  const fonts = useFonts();
  const ps = input.players.filter((p) => p.side === side);
  const sprites = React.useMemo(() => Object.fromEntries(ps.map((p) => [`cast-${p.id}`, charSVG(puppetOf(input, p.id), "happy", p.pos === "GK" ? "hips" : "idle")])), [input, side]);
  const ok = useSprites(sprites);
  if (!fonts || !ok) return <AbsoluteFill style={{ background: "#000" }} />;
  const cam = aim([0, 1.6, 13.5], [0, 1.0, 0], 34, 0.5);
  return (
    <AbsoluteFill style={{ background: "#000" }}>
      <View mood={DESK_MOOD} cam={cam} t={1} focus={[0, 1, 0]} blur={0.4} sky={false} width={1920} height={1080}>
        <DeskWorld />
        <pointLight position={[0, 4, 5]} color="#ffd8a8" intensity={40} distance={14} decay={2} />
        {ps.map((p, i) => (
          <Cutout key={p.id} sprite={`cast-${p.id}`} p={[(i - (ps.length - 1) / 2) * 1.55, DESK, 2.5]} h={2.0} cam={cam.pos} lit />
        ))}
      </View>
    </AbsoluteFill>
  );
};
