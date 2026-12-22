#!/usr/bin/env python3
"""Download club crests from Transfermarkt into <data>/crests/<transfermarkt id>.png.

Club names are resolved to Transfermarkt club ids offline, with the Reep register (CC0, https://reep.football):
scripts/data/entity_clubs.tsv.gz (built by build_entity_map.py) maps every Reep club to its Transfermarkt id and aliases.
Only the image download needs the network (tmssl.akamaized.net, Transfermarkt's image host).

    python3 scripts/fetch_crests.py OUT_DIR --catalog catalog.json        # every club of the catalog
    python3 scripts/fetch_crests.py OUT_DIR --names "Arsenal,Real Madrid"  # named clubs
    python3 scripts/fetch_crests.py OUT_DIR --catalog catalog.json --dry-run   # only report matches
    python3 scripts/fetch_crests.py --selftest

The app resolves a club name to the same id with crates/hub-core/src/crests.rs (the same table). One request per second;
existing files are kept. Reep's table is rebuilt from bridges.csv.gz, entities.csv.gz, provider_aliases.csv.gz and
redirects.csv.gz of a release (https://reep.football/downloads/csv/<table>).
"""
import csv, gzip, json, os, re, sys, time, unicodedata, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = os.path.join(HERE, "data", "entity_clubs.tsv.gz")
ALIASES = os.path.join(HERE, "data", "club_aliases.tsv")
IMAGE = "https://tmssl.akamaized.net/images/wappen/head/{id}.png"
DROP = {"fc", "cf", "afc", "sc", "ac", "as", "ssc", "sv", "rc", "fk", "ks", "kv", "krc", "club", "de", "the"}
# league slug (League::slug) -> country as Reep names it, to settle clubs that share a name
COUNTRY = {"premier-league": "England", "la-liga": "Spain", "bundesliga": "Germany", "serie-a": "Italy",
           "ligue-1": "France", "pro-league": "Belgium", "ekstraklasa": "Poland"}
HEAD = {"User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 Safari/605.1.15"}


def words_of(name):
    s = unicodedata.normalize("NFKD", name.replace("ł", "l").replace("Ł", "L").replace("ø", "o"))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower()
    return re.sub(r"[^a-z0-9]+", " ", s).split()


def full_key(name):
    return "-".join(words_of(name))


def second_side(name):
    """Youth and reserve sides, which Reep lists under their club's own name as well."""
    w = words_of(name)
    return any(x in ("under", "youth", "reserves") or re.fullmatch(r"u\d\d", x) for x in w) or (len(w) > 1 and w[-1] in ("ii", "iii", "b", "c"))


def rank(club):
    return second_side(club[1]), int(club[0])


def key(name):
    words = words_of(name)
    kept = [w for w in words if w not in DROP]
    return "-".join(kept or words)


def load_table(path=TABLE):
    """key -> [(tm_id, name, country)], from names and aliases; lower Transfermarkt ids (larger clubs) first."""
    idx, full, curated = {}, {}, {}
    with gzip.open(path, "rt", newline="") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            ids = sorted((i for i in r["transfermarkt"].split("|") if i), key=int)
            if not ids:
                continue
            for n in [r["name"]] + [a for a in r["aliases"].split("|") if a]:
                for k, table in ((key(n), idx), (full_key(n), full)):
                    if k and all(x[0] != ids[0] for x in table.setdefault(k, [])):
                        table[k].append((ids[0], r["name"], r["country"]))
    # a feed's own spellings ("Man United"): curated aliases point at a club by name and country
    if os.path.exists(ALIASES):
        with open(ALIASES, newline="") as fh:
            for r in csv.DictReader(fh, delimiter="\t"):
                hit = [x for x in idx.get(key(r["club"]), []) if x[2] == r["country"]]
                if hit:
                    curated[full_key(r["alias"])] = min(hit, key=rank)
    for v in list(idx.values()) + list(full.values()):
        v.sort(key=rank)
    idx["curated"], idx["full"] = curated, full
    return idx


def resolve(idx, name, country=None):
    here = lambda x: not country or x[2] == country
    hit = idx["curated"].get(full_key(name))
    if hit and here(hit):
        return hit
    written = [x for x in idx["full"].get(full_key(name), []) if here(x) and not second_side(x[1])]
    c = idx.get(key(name), [])
    return (written or [x for x in c if here(x)] or c or [None])[0]


def catalog_clubs(path):
    """[(club name, country hint)] of a catalog.json."""
    out = []
    for lg in json.load(open(path))["leagues"]:
        country = COUNTRY.get(lg["slug"])
        names = set()
        for t in lg.get("teams", []):
            names.add(t if isinstance(t, str) else t.get("name", ""))
        for m in lg.get("matches", []):
            names.update([m["home"], m["away"]])
        out += [(n, country) for n in sorted(n for n in names if n)]
    return out


def download(url, dest):
    req = urllib.request.Request(url, headers=HEAD)
    with urllib.request.urlopen(req, timeout=30) as r, open(dest, "wb") as f:
        f.write(r.read())


def selftest():
    assert key("Arsenal FC") == "arsenal"
    assert key("Lech Poznań") == "lech-poznan"
    assert key("Real Sociedad de Fútbol") == "real-sociedad-futbol"
    assert key("FC") == "fc"
    idx = load_table()
    for name, country, tm in [("Arsenal", "England", "11"), ("Real Madrid", "Spain", "418"), ("Bayern Munich", "Germany", "27"),
                              ("Juventus", "Italy", "506"), ("Paris Saint-Germain", "France", "583"), ("Borussia Dortmund", None, "16"), ("Man United", "England", "985"),
                              ("Bayern", "Germany", "27"), ("RBL", "Germany", "23826"), ("RB Leipzig", "Germany", "23826"), ("PSG", "France", "583"),
                              ("Paris FC", "France", "10004"), ("Atletico", "Spain", "13")]:
        hit = resolve(idx, name, country)
        assert hit and hit[0] == tm, (name, hit)
    print("selftest ok:", sum(len(v) for k, v in idx.items() if k not in ("curated", "full")), "name keys")


def main():
    a = sys.argv[1:]
    if "--selftest" in a:
        return selftest()
    if not a or a[0].startswith("--"):
        sys.exit(__doc__)
    out = a[0]
    clubs = []
    if "--catalog" in a:
        clubs += catalog_clubs(a[a.index("--catalog") + 1])
    if "--names" in a:
        clubs += [(n.strip(), None) for n in a[a.index("--names") + 1].split(",") if n.strip()]
    idx = load_table()
    dry = "--dry-run" in a
    os.makedirs(out, exist_ok=True)
    missing, done = [], {}
    fetched = cached = failed = 0
    for name, country in clubs:
        hit = resolve(idx, name, country)
        if not hit:
            missing.append(name)
            continue
        k = hit[0]
        if k in done:
            continue
        done[k] = hit
        dest = os.path.join(out, f"{k}.png")
        print(f"{name} -> Transfermarkt {hit[0]} ({hit[1]}, {hit[2]})", flush=True)
        if dry:
            continue
        if os.path.exists(dest):
            cached += 1
            continue
        try:
            download(IMAGE.format(id=hit[0]), dest)
            fetched += 1
        except Exception as e:
            failed += 1
            print(f"  download failed: {e}", flush=True)
            if os.path.exists(dest):
                os.remove(dest)
        time.sleep(1)
    with open(os.path.join(out, "index.json"), "w") as f:
        json.dump({k: {"name": v[1], "country": v[2]} for k, v in done.items()}, f, indent=1, ensure_ascii=False)
    if missing:
        print(f"{len(missing)} clubs without a Reep match:", ", ".join(missing[:40]))
    print(f"DONE fetched={fetched} cached={cached} failed={failed} unmatched={len(missing)} clubs={len(done)}", flush=True)


if __name__ == "__main__":
    main()
