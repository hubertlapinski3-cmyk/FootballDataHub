import React from "react";
import { Composition } from "remotion";
import type { CalculateMetadataFunction } from "remotion";
import { CastSheet } from "./recap/CastSheet";
import { Created, createdFrames } from "./creator/Created";
import created from "../examples/created-input.json";
import { DEMO } from "./recap/demo/match";
import { Lineup, lineupPages } from "./recap/Lineup";
import { FPS } from "./recap/plan.mjs";
import { Recap, recapFrames } from "./recap/Recap";
import { stylePages, Styles, tileCount } from "./recap/Styles";
import type { RecapInput } from "./recap/types";

// Recap: the 9:16 short. RecapWide: the same timeline at 16:9. Both take { input: RecapInput } as props, so a real
// match renders with --props=work/<match>/input.json; the demo data is the default. Duration comes from the timeline.
// Created, CreatedWide: a move drawn in the action creator, played whole in 3D (src/creator).
// Lineup: every player in 3D, six to a frame, to check hair, beards and faces.
// Styles: every haircut and beard of the character designer with its name; StyleTile: one to a frame.
// CastSheet / CastSheetAway: the older flat puppets of one team in kit (the recap itself uses the 3D players in src/stage).
type P = { input: RecapInput };
const meta: CalculateMetadataFunction<P> = ({ props }) => ({ durationInFrames: recapFrames(props.input) });
const MOVE = created as unknown as P;
const moveMeta: CalculateMetadataFunction<P> = ({ props }) => ({ durationInFrames: createdFrames(props.input) });
export const Root: React.FC = () => (
  <>
    <Composition id="Recap" component={Recap} durationInFrames={1800} fps={FPS} width={1080} height={1920} defaultProps={{ input: DEMO }} calculateMetadata={meta} />
    <Composition id="RecapWide" component={Recap} durationInFrames={1800} fps={FPS} width={1920} height={1080} defaultProps={{ input: DEMO }} calculateMetadata={meta} />
    <Composition id="Created" component={Created} durationInFrames={1200} fps={FPS} width={1080} height={1920} defaultProps={MOVE} calculateMetadata={moveMeta} />
    <Composition id="CreatedWide" component={Created} durationInFrames={1200} fps={FPS} width={1920} height={1080} defaultProps={MOVE} calculateMetadata={moveMeta} />
    <Composition id="Lineup" component={Lineup} durationInFrames={1} fps={FPS} width={1920} height={1080} defaultProps={{ input: DEMO }} calculateMetadata={({ props }) => ({ durationInFrames: lineupPages(props.input) })} />
    <Composition id="Styles" component={Styles} durationInFrames={stylePages} fps={FPS} width={1440} height={1080} defaultProps={{ single: false }} />
    <Composition id="StyleTile" component={Styles} durationInFrames={tileCount} fps={FPS} width={320} height={320} defaultProps={{ single: true }} />
    <Composition id="CastSheet" component={CastSheet} durationInFrames={1} fps={FPS} width={1920} height={1080} defaultProps={{ input: DEMO, side: "home" as const }} />
    <Composition id="CastSheetAway" component={CastSheet} durationInFrames={1} fps={FPS} width={1920} height={1080} defaultProps={{ input: DEMO, side: "away" as const }} />
  </>
);
