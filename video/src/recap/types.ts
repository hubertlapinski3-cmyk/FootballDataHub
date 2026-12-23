// The data contract the video reads. One object, passed as the composition's props (npx remotion render ... --props=input.json).
// It is assembled from the pipeline's own files: match meta + lineups (packet), actions.json (phase 1), recap.json
// (phase 2, analyse.py) and copy.json (phase 4, the writer). See SKILL.md "Data contract" and src/recap/demo/match.ts.
import type { Word } from "../inkbeat/core/captions";

export type Side = "home" | "away";
export type XY = [number, number];

/** one row of actions.json: one event, pitch metres 0..105 by 0..68 */
export type ActionRow = {
  id: string | number;
  period: number;
  /** seconds from the start of the period */
  t: number;
  minute: number;
  side: Side;
  player: string;
  kind: string;
  success?: boolean;
  x: number;
  y: number;
  end_x?: number | null;
  end_y?: number | null;
  possession?: number;
  sequence?: number;
  vaep_off?: number;
  vaep_def?: number;
  xt_added?: number;
  xg?: number;
  psxg?: number;
  /** true on the shot that scored (or kind "goal") */
  goal?: boolean;
  /** put into his own net; the row stays under his own team, in his team's frame */
  own_goal?: boolean;
  /** shots, as the provider recorded them; the 3D finish is staged from these */
  outcome?: "goal" | "saved" | "off_target" | "woodwork" | "blocked";
  body?: "right" | "left" | "head" | "other";
  /** -1 right post .. +1 left post, seen by the shooter */
  goal_u?: number | null;
  /** 0 ground .. 1 crossbar */
  goal_z?: number | null;
  penalty?: boolean;
  first_time?: boolean;
  /** a headed pass */
  head?: boolean;
  restart?: string;
};

export type Kit = {
  shirt: string;
  /** collar, cuffs, sock band, number colour */
  trim: string;
  shorts: string;
  socks: string;
  pattern?: "plain" | "stripes" | "hoops" | "sash";
  /** second colour for stripes, hoops or sash */
  second?: string;
};
export type Team = { name: string; short: string; kit: Kit; keeper: Kit };

/** What a player looks like. The older flat puppets only read hair, hairColor, facial, glasses and hat. */
export type Look = {
  /** a haircut from stage/head.ts: none, buzz, fade, short, side, quiff, taper, curltop, curly, afro, long, longcurly, bun, locs, cornrows, mohawk, sides */
  hair?: string;
  hairColor?: string;
  /** dyed ends */
  hairTips?: string;
  facial?: string;
  /** 0 to 1, how full the beard is; used when beardStyle is not given */
  beard?: number;
  /** none, stubble, short, goatee, moustache or full */
  beardStyle?: string;
  /** eyebrow thickness, 1 is normal */
  brows?: number;
  /** eye colour, brown when not given */
  eyes?: string;
  /** round, square, slim or long */
  face?: string;
  /** what sets his face apart from the average of the squad, in standard deviations (tools/measure_faces.py) */
  build?: { tall?: number; jaw?: number; eyes?: number; eyeSize?: number; brow?: number; nose?: number; noseLen?: number; mouth?: number; lips?: number };
  /** colour of a headband */
  headband?: string;
  glasses?: boolean;
  hat?: string;
  /** skin tone; without it every player gets the same toy tone */
  skin?: string;
};

export type Player = {
  id: string;
  name: string;
  /** name on screen; defaults to the last word of name */
  short?: string;
  number: number;
  side: Side;
  pos: "GK" | "DF" | "MF" | "FW";
  /** formation slot in the team's own attacking frame (own goal at x = 0), metres */
  slot?: XY;
  /** minutes on the pitch [from, to); default [0, 999] for anyone with a slot */
  on?: [number, number];
  look?: Look;
  /** the player's photo as a data URI, shown as it is on the name strips and never on the 3D figure */
  portrait?: string;
  /** author and licence, printed under the photo */
  portraitCredit?: string;
};

export type KeyAction = {
  id: string;
  kind: "goal" | "chance" | "save" | "tackle" | "interception" | "other";
  minute: number;
  side: Side;
  /** a goal by a player of the other team; side is the team it counts for */
  own_goal?: boolean;
  /** the player the action is about (scorer, shooter, keeper, tackler) */
  player: string;
  assist?: string;
  /** action ids from actions.json, in order: the goal chain or the single event */
  chain: Array<string | number>;
  vaep: number;
  xg?: number;
  score_after?: [number, number];
  /** false: no puppet reaction after this clip */
  react?: boolean;
};

export type Outlier = { metric: string; value: string; pct: number; baseline: string };
export type Rated = { player: string; vaep: number };

export type Recap = {
  player_of_match: Rated & { outlier?: Outlier; stats?: Array<[string, string]> };
  best: Rated[];
  /** kept in the data, never shown until the selection is validated (phase 2 rule) */
  quiet?: Rated[];
  key_actions: KeyAction[];
  score_before?: [number, number];
};

export type Copy = {
  headline: string;
  hook_vo?: string;
  actions: Array<{ id: string; caption: string; voiceover?: string }>;
  potm_line?: string;
  summary?: string;
};

export type RecapInput = {
  match: {
    id: string;
    competition: string;
    season: string;
    matchday: number;
    date: string;
    home: Team;
    away: Team;
    score: [number, number];
    coords?: "attacking" | "home";
  };
  players: Player[];
  actions: ActionRow[];
  /** where a player is known to be although he did not touch the ball; same frame and clock as `actions` */
  positions?: Array<{ player: string; period: number; t: number; x: number; y: number; side?: Side }>;
  recap: Recap;
  copy: Copy;
  /** voiceover in public/ (tools/tts.py writes it) and its word timings; without words, captions are estimated */
  voice?: { src: string; words?: Word[] };
  /** optional music bed in public/, mixed under the voice */
  music?: { src: string; volume?: number };
  /** credit line on the end card */
  credit?: string;
  /** a move drawn in the action creator, second by second; only the Created composition reads it */
  created?: Created;
};

/** Written by crates/hub-core/src/creator.rs. Everything in the attacking frame: the attack runs to x = 105. */
export type Created = {
  name: string;
  att: Side;
  /** positions a second in `ball` and `players` */
  fps: number;
  dur: number;
  /** show the move on the tactics board first */
  board: boolean;
  touches: Array<{ kind: "pass" | "dribble" | "shot"; player: string; to?: string; t0: number; t1: number; lofted: boolean }>;
  /** the user's own words for a step */
  notes: Array<{ t0: number; t1: number; text: string; player: string }>;
  ball: Array<[number, number, number]>;
  players: Record<string, XY[]>;
};
