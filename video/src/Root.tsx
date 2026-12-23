import React from "react";
import { Composition } from "remotion";
import type { CalculateMetadataFunction } from "remotion";
import { CastSheet } from "./recap/CastSheet";
import { DEMO } from "./recap/demo/match";
import { Recap, recapFrames } from "./recap/Recap";
import type { RecapInput } from "./recap/types";

// Recap: the 9:16 short. RecapWide: the same timeline at 16:9. Both take { input: RecapInput } as props, so a real
// match renders with --props=work/<match>/input.json; the demo data is the default. Duration comes from the timeline.
// CastSheet / CastSheetAway: the older flat puppets of one team in kit (the recap itself uses the 3D players in src/stage).
type P = { input: RecapInput };
const meta: CalculateMetadataFunction<P> = ({ props }) => ({ durationInFrames: recapFrames(props.input) });
export const Root: React.FC = () => (
  <>
    <Composition id="Recap" component={Recap} durationInFrames={900} fps={30} width={1080} height={1920} defaultProps={{ input: DEMO }} calculateMetadata={meta} />
    <Composition id="RecapWide" component={Recap} durationInFrames={900} fps={30} width={1920} height={1080} defaultProps={{ input: DEMO }} calculateMetadata={meta} />
    <Composition id="CastSheet" component={CastSheet} durationInFrames={1} fps={30} width={1920} height={1080} defaultProps={{ input: DEMO, side: "home" as const }} />
    <Composition id="CastSheetAway" component={CastSheet} durationInFrames={1} fps={30} width={1920} height={1080} defaultProps={{ input: DEMO, side: "away" as const }} />
  </>
);
