#!/usr/bin/env python3
"""Download club crests from Transfermarkt into <data>/crests/<key>.png.

Run on your own machine (Transfermarkt is not reachable from the cloud sandbox):
    python3 scripts/fetch_crests.py "$HOME/Library/Application Support/Data Hub/crests"
    python3 scripts/fetch_crests.py OUT_DIR --only GB1,ES1
    python3 scripts/fetch_crests.py --selftest

The key of a club (file name) must match crates/hub-core/src/crests.rs `key`. Competition pages
list every club with its Transfermarkt id; the crest is tmssl.akamaized.net/images/wappen/head/<id>.png.
Be polite: one request per second, existing files are kept.
"""
import json, os, re, sys, time, unicodedata, urllib.request

COMPETITIONS = {  # transfermarkt competition code -> label
    "GB1": "Premier League", "ES1": "La Liga", "L1": "Bundesliga", "IT1": "Serie A", "FR1": "Ligue 1",
    "BE1": "Pro League", "PL1": "Ekstraklasa", "CL": "Champions League", "EL": "Europa League", "UCOL": "Conference League",
}
SLUG = {"GB1": "premier-league", "ES1": "la-liga", "L1": "bundesliga", "IT1": "serie-a", "FR1": "ligue-1",
        "BE1": "jupiler-pro-league", "PL1": "ekstraklasa", "CL": "uefa-champions-league", "EL": "uefa-europa-league", "UCOL": "uefa-conference-league"}
DROP = {"fc", "cf", "afc", "sc", "ac", "as", "ssc", "sv", "rc", "fk", "ks", "kv", "krc", "club", "de", "the"}
HEAD = {"User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 Safari/605.1.15", "Accept-Language": "en"}


def key(name):
    s = unicodedata.normalize("NFKD", name.replace("ł", "l").replace("Ł", "L").replace("ø", "o"))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower()
    words = re.sub(r"[^a-z0-9]+", " ", s).split()
    kept = [w for w in words if w not in DROP]
    return "-".join(kept or words)


def get(url, binary=False):
    req = urllib.request.Request(url, headers=HEAD)
    with urllib.request.urlopen(req, timeout=30) as r:
        data = r.read()
    return data if binary else data.decode("utf-8", "replace")


def clubs(code):
    """[(club name, transfermarkt id)] from a competition start page."""
    html = get(f"https://www.transfermarkt.com/{SLUG[code]}/startseite/wettbewerb/{code}")
    out, seen = [], set()
    for m in re.finditer(r'<a[^>]+title="([^"]+)"[^>]+href="/[^"]+/startseite/verein/(\d+)[^"]*"', html):
        name, cid = m.group(1), m.group(2)
        if cid not in seen:
            seen.add(cid)
            out.append((name, cid))
    return out


def selftest():
    assert key("Arsenal FC") == "arsenal"
    assert key("Lech Poznań") == "lech-poznan"
    assert key("Real Sociedad de Fútbol") == "real-sociedad-futbol"
    assert key("FC") == "fc"
    page = '<a title="Arsenal FC" href="/fc-arsenal/startseite/verein/11/saison_id/2026">x</a><a title="Arsenal FC" href="/fc-arsenal/startseite/verein/11">y</a>'
    assert re.findall(r'startseite/verein/(\d+)', page) == ["11", "11"]
    print("selftest ok")


def main():
    a = sys.argv[1:]
    if "--selftest" in a:
        return selftest()
    if not a:
        sys.exit(__doc__)
    out = a[0]
    only = a[a.index("--only") + 1].split(",") if "--only" in a else list(COMPETITIONS)
    os.makedirs(out, exist_ok=True)
    index = {}
    for code in only:
        try:
            found = clubs(code)
        except Exception as e:
            print(f"{code}: {e}")
            continue
        print(f"{code} {COMPETITIONS[code]}: {len(found)} clubs")
        for name, cid in found:
            k = key(name)
            path = os.path.join(out, f"{k}.png")
            index[k] = {"name": name, "transfermarkt_id": cid}
            if os.path.exists(path):
                continue
            try:
                with open(path, "wb") as f:
                    f.write(get(f"https://tmssl.akamaized.net/images/wappen/head/{cid}.png", binary=True))
            except Exception as e:
                print(f"  {name}: {e}")
                if os.path.exists(path):
                    os.remove(path)
            time.sleep(1)
    with open(os.path.join(out, "index.json"), "w") as f:
        json.dump(index, f, indent=1, ensure_ascii=False)


if __name__ == "__main__":
    main()
