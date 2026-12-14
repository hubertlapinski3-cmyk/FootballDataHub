#!/usr/bin/env python3
"""Build the offline entity map from a Reep release (CC0, https://reep.football/downloads/csv/<table>).

    python3 scripts/build_entity_map.py RELEASE_DIR        # RELEASE_DIR holds bridges.csv.gz, entities.csv.gz,
                                                           # provider_aliases.csv.gz and redirects.csv.gz
    python3 scripts/build_entity_map.py --selftest

Writes scripts/data/entity_clubs.tsv.gz and scripts/data/entity_players.tsv.gz:
  clubs   reep_id name country transfermarkt whoscored opta opta_num fotmob sofascore understat aliases
  players name country transfermarkt whoscored opta_num fotmob aliases   (keyed on the WhoScored id)
Several ids of one provider are joined with "|". Clubs are every Reep team with a Transfermarkt or WhoScored id;
players are every Reep player with a WhoScored id (the scouting index is keyed on it).

Reep has no bridge for ESPN or the Fantasy Premier League: those feeds are matched by the Opta ids they carry (an FPL
team code and a player code are Opta ids) or by name through the aliases, and the app remembers what it matched.
"""
import csv, gzip, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "data")
# (provider, namespace) -> column
CLUB = {("transfermarkt", "verein"): "transfermarkt", ("whoscored", "team"): "whoscored", ("opta", "team"): "opta",
        ("opta", "team_numeric"): "opta_num", ("fotmob", "team"): "fotmob", ("sofascore", "team"): "sofascore",
        ("understat", "team"): "understat"}
PLAYER = {("transfermarkt", "spieler"): "transfermarkt", ("whoscored", "player"): "whoscored",
          ("opta", "person_numeric"): "opta_num", ("fotmob", "person"): "fotmob"}
CLUB_COLS = ["transfermarkt", "whoscored", "opta", "opta_num", "fotmob", "sofascore", "understat"]
PLAYER_COLS = ["transfermarkt", "whoscored", "opta_num", "fotmob"]
ALIAS_KINDS = ("label", "short_name", "official_name", "alias", "initial_name")


def rows(path):
    csv.field_size_limit(10**9)
    with gzip.open(path, "rt", newline="") as fh:
        yield from csv.DictReader(fh)


def build(release):
    p = lambda t: os.path.join(release, f"{t}.csv.gz")
    redir = {r["from_id"]: r["to_id"] for r in rows(p("redirects")) if r["to_id"]}
    clubs, players = {}, {}
    for b in rows(p("bridges")):
        key = (b["provider"], b["namespace"])
        for table, cols, kind in ((clubs, CLUB, "team"), (players, PLAYER, "player")):
            if key in cols and b["entity_type"] == kind:
                rid = redir.get(b["reep_id"], b["reep_id"])
                table.setdefault(rid, {}).setdefault(cols[key], set()).add(b["external_id"])
    clubs = {k: v for k, v in clubs.items() if "transfermarkt" in v or "whoscored" in v}
    players = {k: v for k, v in players.items() if "whoscored" in v}
    ents = {}
    for e in rows(p("entities")):
        # men's football only: a women's side must never answer to its club's name
        if (e["reep_id"] in clubs or e["reep_id"] in players) and e["gender"] != "women":
            ents[e["reep_id"]] = e
    alias = {}
    for a in rows(p("provider_aliases")):
        rid = redir.get(a["reep_id"], a["reep_id"])
        if (rid in clubs or rid in players) and a["alias_kind"] in ALIAS_KINDS:
            alias.setdefault(rid, set()).add(a["alias"])
    for name, table, cols, limit in (("entity_clubs", clubs, CLUB_COLS, 8), ("entity_players", players, PLAYER_COLS, 2)):
        out = []
        for rid, ids in table.items():
            e = ents.get(rid)
            if not e:
                continue
            names = sorted(x for x in alias.get(rid, ()) if x != e["canonical_name"])[:limit]
            row = [rid, e["canonical_name"], e["country"]] + ["|".join(sorted(ids.get(c, ()), key=lambda s: (len(s), s))) for c in cols] + ["|".join(names)]
            out.append(row if name == "entity_clubs" else row[1:])
        out.sort(key=lambda r: r[1].lower())
        path = os.path.join(OUT, f"{name}.tsv.gz")
        os.makedirs(OUT, exist_ok=True)
        with gzip.open(path, "wt", compresslevel=9) as f:
            f.write("\t".join((["reep_id"] if name == "entity_clubs" else []) + ["name", "country"] + cols + ["aliases"]) + "\n")
            for r in out:
                f.write("\t".join(x.replace("\t", " ").replace("\n", " ") for x in r) + "\n")
        print(f"{len(out)} rows, {os.path.getsize(path) // 1024} KB -> {path}")


def selftest():
    import tempfile
    d = tempfile.mkdtemp()
    def w(name, header, data):
        with gzip.open(os.path.join(d, name + ".csv.gz"), "wt", newline="") as f:
            c = csv.writer(f)
            c.writerow(header)
            c.writerows(data)
    w("redirects", ["from_id", "to_id"], [["rt_old", "rt1"]])
    w("bridges", ["reep_id", "provider", "namespace", "external_id", "entity_type"], [
        ["rt1", "transfermarkt", "verein", "11", "team"], ["rt_old", "whoscored", "team", "167", "team"], ["rt1", "opta", "team_numeric", "3", "team"],
        ["rt2", "fotmob", "team", "9", "team"], ["rp1", "whoscored", "player", "100", "player"], ["rp1", "opta", "person_numeric", "50", "player"]])
    w("entities", ["reep_id", "entity_type", "canonical_name", "gender", "country"], [["rt1", "team", "Arsenal", "men", "England"], ["rt2", "team", "Nobody", "men", "X"], ["rp1", "player", "Some Player", "men", "England"]])
    w("provider_aliases", ["reep_id", "alias", "alias_kind"], [["rt_old", "Arsenal FC", "alias"]])
    global OUT
    OUT = os.path.join(d, "out")
    build(d)
    with gzip.open(os.path.join(OUT, "entity_clubs.tsv.gz"), "rt") as f:
        lines = f.read().splitlines()
    assert len(lines) == 2, lines  # rt2 has neither a Transfermarkt nor a WhoScored id
    cols = lines[1].split("\t")
    assert cols[1] == "Arsenal" and cols[3] == "11" and cols[4] == "167" and cols[6] == "3" and cols[-1] == "Arsenal FC", cols
    with gzip.open(os.path.join(OUT, "entity_players.tsv.gz"), "rt") as f:
        assert f.read().splitlines()[1].split("\t")[3] == "100"
    print("selftest ok")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["--selftest"]:
        selftest()
    elif a:
        build(a[0])
    else:
        sys.exit(__doc__)
