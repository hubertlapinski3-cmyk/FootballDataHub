"""Warm the SofaScore shot cache before `matchhub ingest` (step 2 of the nightly ingest).

WhoScored's newer match page (`dataLevel: "incidents"`) ships incidents and lineups but no shot events.
Those matches get their shots, x/y and xG from SofaScore, which `scripts/ingest_leagues.py` fetches inline
while it scrapes. This script does the same work as its own pass, so a nightly run can settle every missing
shot map in one browser session and report it before the packets are built:

    <cache>/sofascore/match_<whoscored id>.json   (version 2, read by hub-core's enrichment)

SofaScore answers 403 when it takes the browser for a bot. One page on the homepage is warmed first and
reused for every same-origin call, the fixture is resolved from the cached team feeds before the search
endpoint is asked, and a 403 backs off (30 s, 2 m, 10 m) before the match is queued in `state.json`. Queued
matches are retried by the next run — nightly or manual — and only count as a failure once the match is
more than three days old.

usage: python scripts/sofascore_prefetch.py --raw <raw> --cache <cache> [--league slug] [--state <state.json>]
"""

import argparse
import datetime
import gzip
import json
import pathlib
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

DEFAULT_STATE = pathlib.Path.home() / "Library" / "Logs" / "DataHub" / "state.json"
DEFAULT_BACKOFF = (30, 120, 600)
STALE_DAYS = 3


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


def load_state(path: pathlib.Path) -> dict:
    try:
        v = json.loads(path.read_text())
    except (OSError, ValueError):
        return {}
    return v if isinstance(v, dict) else {}


def save_state(path: pathlib.Path, state: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(state, indent=2, sort_keys=True))


def is_stale(date: str, today: datetime.date, days: int = STALE_DAYS) -> bool:
    """A queued match older than `days`: by then the shots are missing for good, so it is a failure."""
    try:
        d = datetime.date.fromisoformat(date[:10])
    except (TypeError, ValueError):
        return False
    return (today - d).days > days


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", default="work/raw")
    ap.add_argument("--cache", default="work/cache")
    ap.add_argument("--league", default="all")
    ap.add_argument("--channel", default="")
    ap.add_argument("--headed", action="store_true")
    ap.add_argument("--limit", type=int, default=0, help="stop after this many attempts (0 = no limit)")
    ap.add_argument("--state", default=str(DEFAULT_STATE), help="where queued matches are remembered")
    ap.add_argument("--backoff", default=",".join(str(s) for s in DEFAULT_BACKOFF), help="403 waits in seconds, comma separated (empty = do not wait)")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()

    from football_match_report.io.whoscored import UA
    from playwright.sync_api import sync_playwright

    from ingest_leagues import SofaBlocked, fetch_sofascore_shots, open_sofa_page

    backoff = tuple(int(x) for x in args.backoff.split(",") if x.strip())
    cfg = json.loads((HERE / "leagues.json").read_text())
    leagues = [l["slug"] for l in cfg["leagues"] if args.league in ("all", l["slug"]) and l.get("enabled") is not False and l.get("url")]
    if not leagues:
        print(f"unknown league {args.league!r}", file=sys.stderr)
        return 2
    raw = pathlib.Path(args.raw)
    cache = pathlib.Path(args.cache)
    sofa = cache / "sofascore"
    state_path = pathlib.Path(args.state).expanduser()
    state = load_state(state_path)
    queue: dict[str, dict] = state.setdefault("pending_shots", {})
    today = datetime.date.today()

    by_id: dict[str, tuple[str, dict]] = {str(m.get("matchId", "")): (slug, m) for slug, m in new_shell_matches(raw, leagues) if slug in leagues}
    # what is missing: the queue from earlier runs first, then every new-shell match without a cache file
    needed: dict[str, list[dict]] = {slug: [] for slug in leagues}
    # a queued match whose raw file is gone (or whose league left the config) is not pending any more
    for gone in [ws for ws, e in queue.items() if e.get("league") in leagues and ws not in by_id]:
        del queue[gone]
    queued_ids = [ws for ws, e in queue.items() if ws in by_id and e.get("league") in leagues]
    for ws in queued_ids:
        slug, match = by_id[ws]
        if not (sofa / f"match_{ws}.json").exists():
            needed[slug].append(match)
    for ws, (slug, match) in by_id.items():
        if ws in queued_ids or (sofa / f"match_{ws}.json").exists():
            continue
        needed[slug].append(match)

    total = sum(len(v) for v in needed.values())
    for slug in leagues:
        print(f"{slug}: {len(needed.get(slug, []))} shot map(s) to fetch")
    if queued_ids:
        print(f"retrying {len(queued_ids)} match(es) queued by an earlier run")
    if total == 0:
        if not queue:
            state.pop("pending_shots", None)
        save_state(state_path, state)
        for slug in leagues:
            print(f"SUMMARY league={slug} needed=0 fetched=0 shots=0 failed=0 queued=0 stale=0")
        return 0

    fetched, failed, shots, blocked = 0, 0, 0, 0
    per: dict[str, list[int]] = {slug: [0, 0, 0, 0] for slug in leagues}  # fetched, shots, failed, queued
    with sync_playwright() as p:
        opts = {"channel": args.channel} if args.channel else {}
        browser = p.chromium.launch(headless=not args.headed, args=["--disable-blink-features=AutomationControlled"], **opts)
        ctx = browser.new_context(user_agent=UA, locale="en-GB", viewport={"width": 1366, "height": 900})
        # one page, warmed on the homepage: the same session shape the ingest uses
        page = open_sofa_page(ctx)
        for slug in leagues:
            for match in needed.get(slug, []):
                ws = str(match.get("matchId", ""))
                date = str(match.get("startDate", ""))[:10]
                try:
                    reply = fetch_sofascore_shots(page, match, cache, backoff)
                    print(f"  {ws}: {reply}")
                    if reply.endswith("shots"):
                        n = int(reply.split()[0])
                        shots += n
                        per[slug][1] += n
                        per[slug][0] += 1
                    queue.pop(ws, None)
                    blocked = 0
                except SofaBlocked:
                    # the site refused even after the waits: queue it and stop hammering for this pass
                    blocked += 1
                    entry = queue.get(ws, {"league": slug, "date": date, "attempts": 0, "first_queued": datetime.datetime.now().isoformat(timespec="seconds")})
                    entry.update({"league": slug, "date": date, "attempts": int(entry.get("attempts", 0)) + 1, "last_try": datetime.datetime.now().isoformat(timespec="seconds"), "reason": "HTTP 403"})
                    queue[ws] = entry
                    per[slug][3] += 1
                    print(f"  {ws}: queued (403), attempt {entry['attempts']}")
                    if blocked >= 2:
                        print("  two matches blocked in a row: stopping this pass, the rest stays queued")
                        for rest_slug in leagues:
                            for rest in needed.get(rest_slug, []):
                                rws = str(rest.get("matchId", ""))
                                if rws in queue or rws == ws:
                                    continue
                                queue[rws] = {"league": rest_slug, "date": str(rest.get("startDate", ""))[:10], "attempts": 0, "first_queued": datetime.datetime.now().isoformat(timespec="seconds"), "reason": "deferred: the site was blocking"}
                                per[rest_slug][3] += 1
                        save_state(state_path, state)
                        break
                except Exception as e:  # one bad match must not stop the pass
                    failed += 1
                    per[slug][2] += 1
                    print(f"  {ws}: prefetch failed: {e}", file=sys.stderr)
                fetched += 1
                save_state(state_path, state)
                if args.limit and fetched >= args.limit:
                    break
                time.sleep(1.5)  # one polite request at a time
            if (args.limit and fetched >= args.limit) or blocked >= 2:
                break
        browser.close()
    if not queue:
        state.pop("pending_shots", None)
    save_state(state_path, state)

    stale = 0
    for ws, e in queue.items():
        if e.get("league") in leagues and is_stale(str(e.get("date", "")), today):
            stale += 1
    # one machine-readable line per league: the nightly driver reads these
    for slug in leagues:
        ok, rows, bad, queued = per[slug]
        q_stale = sum(1 for ws, e in queue.items() if e.get("league") == slug and is_stale(str(e.get("date", "")), today))
        print(f"SUMMARY league={slug} needed={len(needed.get(slug, []))} fetched={ok} shots={rows} failed={bad} queued={queued} stale={q_stale}")
    print(f"prefetch: {total} to fetch, {fetched} attempted, {shots} shot rows, {failed} failed, {len(queue)} queued ({stale} past {STALE_DAYS} days)")
    return 1 if failed or stale else 0


def selftest() -> int:
    """A new-shell file is picked up, an old-shell one is not, a cache hit is skipped, the queue ages out."""
    import tempfile

    from ingest_leagues import SofaBlocked, _sofa_json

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

        today = datetime.date(2026, 8, 14)
        assert not is_stale("2026-08-13", today), "a day old is pending"
        assert not is_stale("2026-08-11", today), "three days old is pending"
        assert is_stale("2026-08-10", today), "four days old is a failure"
        assert not is_stale("", today), "no date is not a failure"

        # 403 retries the given waits, then raises SofaBlocked; a 200 needs no retry
        class Page:
            def __init__(self, statuses):
                self.statuses = list(statuses)
                self.calls = 0

            def evaluate(self, _js, _url):
                self.calls += 1
                return f"{self.statuses.pop(0)}|{{}}"

        p = Page([403, 200])
        assert _sofa_json(p, "https://www.sofascore.com/api/v1/x", (0,)) == {}
        assert p.calls == 2
        p = Page([403, 403])
        try:
            _sofa_json(p, "https://www.sofascore.com/api/v1/x", (0,))
            raise AssertionError("expected SofaBlocked")
        except SofaBlocked:
            pass
        assert p.calls == 2
    print("selftest ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
