// Synthetic demo data: two invented clubs, invented players and a hand-written actions.json excerpt. Nothing here is a
// real match. It exercises every path of the video: a goal chain with a cross, a long-ball goal, a big chance missed
// and a keeper save (a chain of the other team's attack). Coordinates follow WhoScored's convention ("attacking"):
// every row is in its own team's attacking direction, so the home keeper's save sits near x = 0.
import type { ActionRow, Player, RecapInput, XY } from "../types";

const P = (side: "home" | "away", number: number, name: string, pos: Player["pos"], slot: XY, look: Player["look"] = {}): Player => ({
  id: `${side[0]}${number}`,
  name,
  number,
  side,
  pos,
  slot,
  look,
});

const PLAYERS: Player[] = [
  // Rheinufer 04, 4-3-3
  P("home", 1, "Jonas Brenner", "GK", [5, 34], { hair: "short", hairColor: "#3a2a1c" }),
  P("home", 2, "Lukas Hart", "DF", [26, 10], { hair: "side", hairColor: "#8a5a2a" }),
  P("home", 4, "Milan Vogt", "DF", [19, 26], { hair: "short", hairColor: "#1e1612" }),
  P("home", 5, "Theo Kramer", "DF", [19, 42], { hair: "sides", hairColor: "#c9a46a" }),
  P("home", 3, "Emil Sander", "DF", [26, 58], { hair: "curly", hairColor: "#2a1a12" }),
  P("home", 6, "Finn Wolter", "MF", [38, 34], { hair: "short", hairColor: "#6a4a2a" }),
  P("home", 8, "Noah Reinholt", "MF", [45, 50], { hair: "bun", hairColor: "#4a3020" }),
  P("home", 10, "Ben Okafor", "MF", [45, 18], { hair: "curly", hairColor: "#140e0c" }),
  P("home", 7, "Leon Brandt", "FW", [62, 10], { hair: "side", hairColor: "#d8c08a" }),
  P("home", 9, "Mats Ahlgren", "FW", [66, 34], { hair: "long", hairColor: "#e0c890", facial: "moustache" }),
  P("home", 11, "Kai Lindqvist", "FW", [62, 58], { hair: "side", hairColor: "#b07040" }),
  // SV Nordhafen, 4-2-3-1
  P("away", 1, "Paul Ostermann", "GK", [5, 34], { hair: "none", hairColor: "#2a2018" }),
  P("away", 2, "Jan Petrov", "DF", [23, 12], { hair: "short", hairColor: "#2a2018" }),
  P("away", 4, "Ole Hansen", "DF", [17, 27], { hair: "sides", hairColor: "#e8d8b0" }),
  P("away", 5, "Tim Becker", "DF", [17, 41], { hair: "short", hairColor: "#5a3a24" }),
  P("away", 3, "Ivo Maric", "DF", [23, 56], { hair: "side", hairColor: "#1a1410", facial: "big" }),
  P("away", 6, "Rafael Duarte", "MF", [36, 26], { hair: "curly", hairColor: "#1a1410" }),
  P("away", 8, "Can Yilmaz", "MF", [36, 42], { hair: "short", hairColor: "#140e0c" }),
  P("away", 7, "Nico Falk", "MF", [50, 12], { hair: "side", hairColor: "#7a4a2a" }),
  P("away", 10, "Elias Moreau", "MF", [52, 34], { hair: "long", hairColor: "#3a2416" }),
  P("away", 11, "David Kern", "MF", [50, 56], { hair: "short", hairColor: "#c89a5a" }),
  P("away", 9, "Samu Ndiaye", "FW", [64, 34], { hair: "none", hairColor: "#140e0c" }),
];

const A = (id: string, period: number, t: number, minute: number, side: "home" | "away", player: string, kind: string, x: number, y: number, ex: number | null, ey: number | null, vaep: number, extra: Partial<ActionRow> = {}): ActionRow => ({
  id, period, t, minute, side, player, kind, success: true, x, y, end_x: ex, end_y: ey, vaep_off: vaep, vaep_def: 0, xt_added: Math.max(0, vaep * 0.6), ...extra,
});

const ACTIONS: ActionRow[] = [
  // 23' Rheinufer: Vogt out to Reinholt, a carry, Lindqvist down the left, cut back, Ahlgren scores
  A("a1", 1, 1380.0, 23, "home", "h4", "pass", 30, 40, 47, 51, 0.02),
  A("a2", 1, 1381.4, 23, "home", "h8", "carry", 47, 51, 59, 55, 0.04),
  A("a3", 1, 1383.2, 23, "home", "h8", "pass", 59, 55, 83, 60, 0.09),
  A("a4", 1, 1384.6, 23, "home", "h11", "carry", 83, 60, 92, 51, 0.11),
  A("a5", 1, 1386.1, 23, "home", "h11", "cross", 92, 51, 97, 36, 0.21),
  A("a6", 1, 1386.7, 23, "home", "h9", "shot", 97, 36, 105, 33, 0.48, { goal: true, xg: 0.41, psxg: 0.66 }),
  // 51' Nordhafen: Moreau slips Ndiaye in, one touch, wide of the far post
  A("b1", 2, 360.0, 51, "away", "a10", "pass", 58, 31, 81, 38, 0.08),
  A("b2", 2, 361.5, 51, "away", "a9", "carry", 81, 38, 87, 36, 0.06),
  A("b3", 2, 362.4, 51, "away", "a9", "shot", 87, 36, 104.6, 40.6, -0.02, { success: false, xg: 0.38 }),
  // 67' Nordhafen attack, Brenner saves: the save row is home's, in home's own frame (own goal at x = 0)
  A("c1", 2, 1210.0, 67, "away", "a7", "carry", 70, 12, 85, 22, 0.07),
  A("c2", 2, 1212.4, 67, "away", "a7", "shot", 85, 22, 104, 35, 0.05, { success: false, xg: 0.24, psxg: 0.52 }),
  A("c3", 2, 1212.9, 67, "home", "h1", "save", 1.6, 33.4, 6, 46, 0.0, { vaep_def: 0.34 }),
  // 78' Rheinufer: Kramer goes long, Ahlgren runs on to it and finishes
  A("d1", 2, 1980.0, 78, "home", "h5", "pass", 32, 22, 77, 29, 0.12),
  A("d2", 2, 1982.6, 78, "home", "h9", "carry", 77, 29, 88, 31, 0.15),
  A("d3", 2, 1984.0, 78, "home", "h9", "shot", 88, 31, 105, 36.2, 0.44, { goal: true, xg: 0.29, psxg: 0.71 }),
];

export const DEMO: RecapInput = {
  match: {
    id: "demo-001",
    competition: "Bundesliga",
    season: "2026-27",
    matchday: 15,
    date: "2026-12-19",
    home: {
      name: "Rheinufer 04",
      short: "RHE",
      kit: { shirt: "#c8202c", trim: "#f6f1e6", shorts: "#f6f1e6", socks: "#c8202c", pattern: "stripes", second: "#f6f1e6" },
      keeper: { shirt: "#2f8a4a", trim: "#101418", shorts: "#101418", socks: "#2f8a4a" },
    },
    away: {
      name: "SV Nordhafen",
      short: "NOR",
      kit: { shirt: "#1d2f5e", trim: "#7cc4ff", shorts: "#1d2f5e", socks: "#7cc4ff", pattern: "plain" },
      keeper: { shirt: "#f29a1e", trim: "#1a1410", shorts: "#1a1410", socks: "#f29a1e" },
    },
    score: [2, 0],
    coords: "attacking",
  },
  players: PLAYERS,
  actions: ACTIONS,
  recap: {
    player_of_match: {
      player: "h9",
      vaep: 1.12,
      outlier: { metric: "xG", value: "0.70", pct: 97, baseline: "Bundesliga strikers" },
      stats: [["Goals", "2"], ["xG", "0.70"], ["VAEP", "+1.12"]],
    },
    best: [{ player: "h9", vaep: 1.12 }, { player: "h11", vaep: 0.58 }, { player: "h1", vaep: 0.41 }],
    quiet: [{ player: "a4", vaep: -0.31 }],
    key_actions: [
      { id: "k1", kind: "goal", minute: 23, side: "home", player: "h9", assist: "h11", chain: ["a1", "a2", "a3", "a4", "a5", "a6"], vaep: 0.48, xg: 0.41, score_after: [1, 0] },
      { id: "k2", kind: "chance", minute: 51, side: "away", player: "a9", assist: "a10", chain: ["b1", "b2", "b3"], vaep: -0.02, xg: 0.38 },
      { id: "k3", kind: "save", minute: 67, side: "home", player: "h1", chain: ["c1", "c2", "c3"], vaep: 0.34 },
      { id: "k4", kind: "goal", minute: 78, side: "home", player: "h9", assist: "h5", chain: ["d1", "d2", "d3"], vaep: 0.44, xg: 0.29, score_after: [2, 0] },
    ],
  },
  copy: {
    headline: "Ahlgren double sinks Nordhafen",
    hook_vo: "Two goals. One striker.",
    actions: [
      { id: "k1", caption: "Lindqvist cuts it back, Ahlgren finishes", voiceover: "Lindqvist burns down the left, cuts it back, and Ahlgren sweeps it in." },
      { id: "k2", caption: "Ndiaye drags it wide", voiceover: "Nordhafen's best chance. Ndiaye is clean through and drags it wide." },
      { id: "k3", caption: "Brenner keeps it at one", voiceover: "Falk cuts inside and Brenner gets down fast to keep it at one-nil." },
      { id: "k4", caption: "One long ball, two-nil", voiceover: "Then one long ball from Kramer, and Ahlgren makes it two." },
    ],
    potm_line: "Player of the match: Ahlgren. A ninety-seventh percentile night.",
  },
  credit: "Synthetic demo data. Positions reconstructed from event data.",
};
