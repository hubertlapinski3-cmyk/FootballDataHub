// Players as puppets: the 2D rig's character object, dressed in the team kit (keepers in the keeper kit), with the
// player's own hair and face from `look`. Real players are caricatures in the house style, named in a lower third:
// never trace a photo, never draw a crest or a sponsor.
import type { Player, RecapInput } from "./types";

export const playerOf = (input: RecapInput, id: string): Player => {
  const p = input.players.find((x) => x.id === id);
  if (!p) throw new Error(`unknown player id ${id}`);
  return p;
};
export const shortName = (p: Player) => p.short ?? p.name.split(" ").slice(-1)[0];
export const teamOf = (input: RecapInput, p: Player) => input.match[p.side];

export const puppetOf = (input: RecapInput, id: string, prop?: string): Record<string, unknown> => {
  const p = playerOf(input, id);
  const team = teamOf(input, p);
  const kit = p.pos === "GK" ? team.keeper : team.kit;
  const pat = kit.pattern ?? "plain";
  const lk = p.look ?? {};
  return {
    hair: lk.hair ?? "short",
    hairColor: lk.hairColor ?? "#3a2a1c",
    facial: lk.facial,
    glasses: lk.glasses,
    hat: lk.hat,
    prop,
    outfit: {
      type: "kit",
      color: kit.shirt,
      accent: kit.second ?? kit.trim,
      trim: kit.trim,
      pants: kit.shorts,
      socks: kit.socks,
      stripes: pat === "stripes",
      hoops: pat === "hoops",
      sash: pat === "sash",
      number: p.number,
      sleeve: "short",
    },
  };
};
