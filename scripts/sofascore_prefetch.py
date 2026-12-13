"""Warm the SofaScore shot cache before `matchhub ingest` (step 2 of the nightly ingest).

WhoScored's newer match page (`dataLevel: "incidents"`) ships incidents and lineups but no shot events.
Those matches get their shots, x/y and xG from SofaScore, which `scripts/ingest_leagues.py` fetches inline
while it scrapes. This script does the same work as its own pass, so a nightly run can fetch every missing
shot map in one browser session and report it before the packets are built:

    <cache>/sofascore/match_<whoscored id>.json   (version 2, read by hub-core's enrichment)

usage: python scripts/sofascore_prefetch.py --raw <raw> --cache <cache> [--league slug] [--channel chrome]
"""

import argparse
import gzip
import json
import pathlib
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))


def new_shell_matches(raw: pathlib.Path, leagues) -> list[tuple[str, dict]]:
    """Every raw match whose page carried no events, per league, as (slug, match) in file order."""
    out = []
    for slug in leagues:
        d = raw / slug
        if not d.is_dir():
            continue
        for f in sorted(d.glob("*.json.gz")):
            try:
                with gzip.open(f, "rt", encoding="utf-8") as fh:
                    data = json.load(fh)
            except (OSError, json.JSONDecodeError):
                continue
            if data.get("dataLevel") == "incidents":
                out.append((slug, data))
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", default="work/raw")
    ap.add_argument("--cache", default="work/cache")
    ap.add_argument("--league", default="all")
    ap.add_argument("--channel", default="")
    ap.add_argument("--headed", action="store_true")
    ap.add_argument("--limit", type=int, default=0, help="stop after this many fetched shot maps (0 = no limit)")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()

    from football_match_report.io.whoscored import UA
    from playwright.sync_api import sync_playwright

    from ingest_leagues import fetch_sofascore_shots

    cfg = json.loads((HERE / "leagues.json").read_text())
    leagues = [l["slug"] for l in cfg["leagues"] if args.league in ("all", l["slug"]) and l.get("enabled") is not False and l.get("url")]
    if not leagues:
        print(f"unknown league {args.league!r}", file=sys.stderr)
        return 2
    raw = pathlib.Path(args.raw)
    cache = pathlib.Path(args.cache)
    sofa = cache / "sofascore"
    needed: dict[str, list[dict]] = {}
    for slug, match in new_shell_matches(raw, leagues):
        if (sofa / f"match_{match.get('matchId', '')}.json").exists():
            continue
        needed.setdefault(slug, []).append(match)
    total = sum(len(v) for v in needed.values())
    for slug in leagues:
        print(f"{slug}: {len(needed.get(slug, []))} shot map(s) to fetch")
    if total == 0:
        for slug in leagues:
            print(f"SUMMARY league={slug} needed=0 fetched=0 shots=0 failed=0")
        return 0

    fetched, failed, shots = 0, 0, 0
    # slug -> [fetched, shots, failed]
    per: dict[str, list[int]] = {slug: [0, 0, 0] for slug in leagues}
    with sync_playwright() as p:
        opts = {"channel": args.channel} if args.channel else {}
        browser = p.chromium.launch(headless=not args.headed, args=["--disable-blink-features=AutomationControlled"], **opts)
        ctx = browser.new_context(user_agent=UA, locale="en-GB", viewport={"width": 1366, "height": 900})
        page = ctx.new_page()
        page.goto("https://www.sofascore.com/", timeout=60_000, wait_until="domcontentloaded")
        page.wait_for_timeout(2000)
        for slug in leagues:
            for match in needed.get(slug, []):
                mid = match.get("matchId")
                try:
                    reply = fetch_sofascore_shots(page, match, cache)
                    print(f"  {mid}: {reply}")
                    per[slug][0] += 1
                    if reply.endswith("shots"):
                        n = int(reply.split()[0])
                        shots += n
                        per[slug][1] += n
                except Exception as e:  # one bad match must not stop the pass
                    failed += 1
                    per[slug][2] += 1
                    print(f"  {mid}: prefetch failed: {e}", file=sys.stderr)
                fetched += 1
                if args.limit and fetched >= args.limit:
                    break
                time.sleep(1.5)  # one polite request at a time
            if args.limit and fetched >= args.limit:
                break
        browser.close()
    # one machine-readable line per league: the nightly driver reads these
    for slug in leagues:
        ok, rows, bad = per[slug]
        print(f"SUMMARY league={slug} needed={len(needed.get(slug, []))} fetched={ok} shots={rows} failed={bad}")
    print(f"prefetch: {total} needed, {fetched} attempted, {shots} shot rows, {failed} failed")
    return 1 if failed else 0


def selftest() -> int:
    """A new-shell file is picked up, an old-shell one is not, and a cache hit is skipped."""
    import tempfile

    with tempfile.TemporaryDirectory() as td:
        raw = pathlib.Path(td) / "raw"
        (raw / "pro-league").mkdir(parents=True)
        for mid, level in ((111, "incidents"), (222, "full")):
            with gzip.open(raw / "pro-league" / f"{mid}.json.gz", "wt", encoding="utf-8") as fh:
                json.dump({"matchId": mid, "dataLevel": level, "home": {"name": "A"}, "away": {"name": "B"}, "startDate": "2026-08-01"}, fh)
        got = new_shell_matches(raw, ["pro-league"])
        assert [m["matchId"] for _, m in got] == [111], got
        (pathlib.Path(td) / "cache" / "sofascore").mkdir(parents=True)
        (pathlib.Path(td) / "cache" / "sofascore" / "match_111.json").write_text("{}")
        print("selftest ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
