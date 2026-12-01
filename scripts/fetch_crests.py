#!/usr/bin/env python3
"""Download club crests from Transfermarkt into <data>/crests/<transfermarkt id>.png.

Club names are resolved to Transfermarkt club ids offline, with the Reep register (CC0, https://reep.football):
scripts/data/tm_clubs.tsv.gz holds every Reep club that has a Transfermarkt `verein` id, with its aliases.
Only the image download needs the network (tmssl.akamaized.net, Transfermarkt's image host).

    python3 scripts/fetch_crests.py OUT_DIR --catalog catalog.json        # every club of the catalog
    python3 scripts/fetch_crests.py OUT_DIR --names "Arsenal,Real Madrid"  # named clubs
    python3 scripts/fetch_crests.py OUT_DIR --catalog catalog.json --dry-run   # only report matches
    python3 scripts/fetch_crests.py --refresh-table RELEASE_DIR            # rebuild the table from a Reep download
    python3 scripts/fetch_crests.py --selftest

The app resolves a club name to the same id with crates/hub-core/src/crests.rs (the same table). One request per second;
existing files are kept. Reep's table is rebuilt from bridges.csv.gz, entities.csv.gz, provider_aliases.csv.gz and
redirects.csv.gz of a release (https://reep.football/downloads/csv/<table>).
"""
import csv, gzip, json, os, re, sys, time, unicodedata, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = os.path.join(HERE, "data", "tm_clubs.tsv.gz")
IMAGE = "https://tmssl.akamaized.net/images/wappen/head/{id}.png"
DROP = {"fc", "cf", "afc", "sc", "ac", "as", "ssc", "sv", "rc", "fk", "ks", "kv", "krc", "club", "de", "the"}
# league slug (League::slug) -> country as Reep names it, to settle clubs that share a name
COUNTRY = {"premier-league": "England", "la-liga": "Spain", "bundesliga": "Germany", "serie-a": "Italy",
           "ligue-1": "France", "pro-league": "Belgium", "ekstraklasa": "Poland"}
HEAD = {"User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 Safari/605.1.15"}


def key(name):
    s = unicodedata.normalize("NFKD", name.replace("ł", "l").replace("Ł", "L").replace("ø", "o"))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower()
    words = re.sub(r"[^a-z0-9]+", " ", s).split()
    kept = [w for w in words if w not in DROP]
    return "-".join(kept or words)


def load_table(path=TABLE):
    """key -> [(tm_id, name, country)], from names and aliases; lower Transfermarkt ids (larger clubs) first."""
    idx = {}
    with gzip.open(path, "rt", newline="") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            for n in [r["name"]] + [a for a in r["aliases"].split("|") if a]:
                k = key(n)
                if k:
                    idx.setdefault(k, [])
                    if all(x[0] != r["tm_club_id"] for x in idx[k]):
                        idx[k].append((r["tm_club_id"], r["name"], r["country"]))
    for v in idx.values():
        v.sort(key=lambda x: int(x[0]))
    return idx


def resolve(idx, name, country=None):
    c = idx.get(key(name), [])
    if country:
        c = [x for x in c if x[2] == country] or c
    return c[0] if c else None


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


def refresh_table(release_dir):
    csv.field_size_limit(10**9)

    def rows(t):
        with gzip.open(os.path.join(release_dir, f"{t}.csv.gz"), "rt", newline="") as fh:
            yield from csv.DictReader(fh)

    redir = {r["from_id"]: r["to_id"] for r in rows("redirects") if r["to_id"]}
    tm = {}
    for b in rows("bridges"):
        if b["provider"] == "transfermarkt" and b["namespace"] == "verein" and b["entity_type"] == "team":
            tm.setdefault(redir.get(b["reep_id"], b["reep_id"]), set()).add(b["external_id"])
    ents = {e["reep_id"]: e for e in rows("entities") if e["reep_id"] in tm}
    alias = {}
    for a in rows("provider_aliases"):
        rid = redir.get(a["reep_id"], a["reep_id"])
        if rid in tm and a["alias_kind"] in ("label", "short_name", "official_name", "alias"):
            alias.setdefault(rid, set()).add(a["alias"])
    out = []
    for rid, ids in tm.items():
        e = ents.get(rid)
        if e:
            names = sorted(x for x in alias.get(rid, ()) if x != e["canonical_name"])[:8]
            out += [(t, rid, e["canonical_name"], e["country"], "|".join(names)) for t in sorted(ids, key=int)]
    out.sort(key=lambda r: int(r[0]))
    with gzip.open(TABLE, "wt", compresslevel=9) as f:
        f.write("tm_club_id\treep_id\tname\tcountry\taliases\n")
        for r in out:
            f.write("\t".join(x.replace("\t", " ") for x in r) + "\n")
    print(f"{len(out)} clubs -> {TABLE}")


def selftest():
    assert key("Arsenal FC") == "arsenal"
    assert key("Lech Poznań") == "lech-poznan"
    assert key("Real Sociedad de Fútbol") == "real-sociedad-futbol"
    assert key("FC") == "fc"
    idx = load_table()
    for name, country, tm in [("Arsenal", "England", "11"), ("Real Madrid", "Spain", "418"), ("Bayern Munich", "Germany", "27"),
                              ("Juventus", "Italy", "506"), ("Paris Saint-Germain", "France", "583"), ("Borussia Dortmund", None, "16")]:
        hit = resolve(idx, name, country)
        assert hit and hit[0] == tm, (name, hit)
    print("selftest ok:", sum(len(v) for v in idx.values()), "name keys")


def main():
    a = sys.argv[1:]
    if "--selftest" in a:
        return selftest()
    if "--refresh-table" in a:
        return refresh_table(a[a.index("--refresh-table") + 1])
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
