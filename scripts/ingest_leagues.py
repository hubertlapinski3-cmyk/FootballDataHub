"""Fetch raw WhoScored match data for the Top 5 covered leagues (step 1 of the nightly ingest).

Run on the Mac (nightly, via scripts/daily_pipeline.py) or a self-hosted runner, where a real Chromium
on a normal connection gets past the bot wall that blocks GitHub's own runners. A league whose fixtures
discovery returns no match ids at all fails the run (exit 4): that is the bot wall, not a quiet day. For every league in scripts/leagues.json it

  1. opens the stage's Fixtures page, collects the ids it lists and, with --backfill, calls the site's own
     month feed (same origin, the page's own headers) from July of the season's first year; a blocked
     month is logged and, if the feed stays blocked, the Fixtures page is walked month by month instead,
  2. fetches each id not yet in <out>/<league>/ with the pinned scraper, keeps only finished matches,
  3. saves matchCentreData as <out>/<league>/<match_id>.json.gz (the format `matchhub ingest` reads).

Step 2 of the ingest (`matchhub ingest`) turns those files into packets, the catalog and the scouting index.

usage: python scripts/ingest_leagues.py --out work/raw [--league slug] [--max-matches N] [--backfill]
       python scripts/ingest_leagues.py --selftest
"""

import argparse
import datetime
import gzip
import json
import pathlib
import re
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
FINISHED = ("FT", "AET", "PEN", "AP")
BLOCK_MARKERS = (
    "cloudflare",
    "attention required",
    "sorry, you have been blocked",
    "incapsula",
    "captcha",
    "access denied",
    "request unsuccessful",
)

# The month call the page itself makes: same origin, XHR, plain text, Fixtures page as referer.
FEED_JS = """async ([u, headers]) => {
  const r = await fetch(u, { headers, credentials: 'same-origin' });
  return r.status + '|' + await r.text();
}"""
PREV_MONTH_JS = """() => {
  const b = document.querySelector('#dayChangeBtn-prev');
  if (!b) return false;
  b.click();
  return true;
}"""
MONTH_LABEL_JS = """() => document.querySelector('#toggleCalendar span')?.textContent?.trim() || ''"""



def match_ids_from_html(html: str) -> list[str]:
    """Match ids linked from a tournament page (/matches/<id>/live|show|matchreport/...)."""
    seen, out = set(), []
    for m in re.finditer(r"(?i)/matches/(\d{6,9})/(?:live|show|matchreport|preview)", html):
        if m.group(1) not in seen:
            seen.add(m.group(1))
            out.append(m.group(1))
    return out


def stage_id_from_html(html: str):
    m = re.search(r"""(?i)["']?stageId["']?\s*[:=]\s*["']?(\d{3,8})""", html)
    return m.group(1) if m else None


FOLD = str.maketrans({
    "á": "a", "à": "a", "â": "a", "ä": "a", "ã": "a", "å": "a", "ą": "a", "æ": "ae",
    "é": "e", "è": "e", "ê": "e", "ë": "e", "ę": "e", "ě": "e",
    "í": "i", "ì": "i", "î": "i", "ï": "i", "ı": "i",
    "ó": "o", "ò": "o", "ô": "o", "ö": "o", "õ": "o", "ø": "o", "ő": "o", "œ": "oe",
    "ú": "u", "ù": "u", "û": "u", "ü": "u", "ů": "u", "ű": "u",
    "ñ": "n", "ń": "n", "ň": "n", "ç": "c", "ć": "c", "č": "c",
    "ß": "ss", "ł": "l", "ż": "z", "ź": "z", "ś": "s", "š": "s", "ž": "z",
    "ř": "r", "ý": "y", "ğ": "g", "ș": "s", "ț": "t", "đ": "d",
})


def name_sim(a: str, b: str) -> float:
    """Team-name similarity used to match a fixture across sources (same idea as hub-core's enrich)."""
    def norm(x: str) -> str:
        # fold accents first: dropping "ó" would turn Górnik into Grnik and match nothing
        x = "".join(c for c in x.lower().translate(FOLD) if c.isalnum() or c == " ").replace("  ", " ")
        stop = {"fc", "cf", "afc", "sc", "ac", "bv", "club", "de", "the", "calcio", "ssc", "as", "rc", "cd", "ud"}
        return " ".join(w for w in x.split() if w not in stop)
    a, b = norm(a), norm(b)
    if a == b:
        return 1.0
    if a and b and (a in b or b in a):
        return 0.9
    ta, tb = a.split(), b.split()
    inter = sum(1 for w in ta if any(v == w or (len(v) > 4 and len(w) > 4 and (v.startswith(w) or w.startswith(v))) for v in tb))
    return inter / max(len(ta), len(tb), 1)


SOFA_FETCH = """async (u) => {
  const r = await fetch(u, { headers: { 'Accept': 'application/json' } });
  return r.status + '|' + await r.text();
}"""


# SofaScore answers 403 when it decides the browser is a bot. The nightly pass waits these out before it
# gives up on a match; a manual run passes --backoff= to skip the waits.
SOFA_BACKOFF = (30, 120, 600)


class SofaBlocked(RuntimeError):
    """SofaScore refused the request (403) even after the backoff: the match is queued, not lost."""


def _sofa_json(page, url: str, backoff=()):
    """One same-origin API call from the page that is already on sofascore.com.

    403 is the bot wall rather than a missing fixture, so it backs off and retries before giving up.
    """
    for wait in (*backoff, None):
        status, _, body = page.evaluate(SOFA_FETCH, url).partition("|")
        if status == "200":
            return json.loads(body)
        if status == "403" and wait is not None:
            print(f"  sofa {status}: {url.split('api/v1/')[-1][:40]}, retrying in {wait}s")
            time.sleep(wait)
            continue
        if status == "403":
            raise SofaBlocked(f"sofa {url.split('api/v1/')[-1][:40]}: HTTP 403")
        raise RuntimeError(f"sofa {url.split('api/v1/')[-1][:40]}: HTTP {status}")


CACHE_VERSION = 2


def open_sofa_page(ctx):
    """The SofaScore page the ingest and the prefetch both work from: the homepage first (a cold
    request straight to the API is what earns a 403), then the same page for every same-origin call."""
    page = ctx.new_page()
    page.goto("https://www.sofascore.com/", timeout=60_000, wait_until="domcontentloaded")
    page.wait_for_timeout(1500)
    for label in ("Accept", "I accept", "Accept all"):
        try:
            if page.get_by_role("button", name=label).first.is_visible(timeout=500):
                page.get_by_role("button", name=label).first.click(timeout=2000)
                page.wait_for_timeout(800)
                break
        except Exception:
            continue
    return page


def sofa_cached_teams(out) -> dict:
    """SofaScore team ids and names seen in the cached team feeds: the fixture is usually resolvable
    without the search endpoint, which is the call that gets blocked."""
    idx: dict[int, str] = {}
    for f in pathlib.Path(out).glob("team_*_last_*.json"):
        try:
            v = json.loads(f.read_text())
        except (OSError, ValueError):
            continue
        for e in v.get("events", []):
            for side in ("homeTeam", "awayTeam"):
                team = e.get(side) or {}
                if team.get("id") and team.get("name"):
                    idx[int(team["id"])] = team["name"]
    return idx


def sofa_shot_row(s: dict):
    """One SofaScore shotmap entry as we cache it: coordinates, xG, and the fields the in-house xG model
    reads (body part, situation, goal mouth). Coordinates stay in SofaScore's own frame — hub-core
    mirrors them into the canonical frame, so one place owns the transform."""
    pos = s.get("playerCoordinates") or {}
    if "x" not in pos or "y" not in pos:
        return None
    gm = s.get("goalMouthCoordinates") or {}
    return {
        "side": 0 if s.get("isHome") else 1,
        "minute": int(s.get("time") or 0),
        "player": (s.get("player") or {}).get("name", ""),
        "x": round(float(pos["x"]), 2),
        "y": round(float(pos["y"]), 2),
        "xg": s.get("xg"),
        "xgot": s.get("xgot"),
        "outcome": s.get("shotType") or s.get("incidentType") or "",
        "body": s.get("bodyPart") or "",
        "situation": s.get("situation") or "",
        "goal_u": gm.get("y"),
        "goal_z": gm.get("z"),
    }


def sofa_fixture(events: list, home: str, away: str):
    """The one fixture of a feed page whose two names both match (same rule as hub-core's enrich)."""
    for e in events:
        names = (e.get("homeTeam", {}).get("name", ""), e.get("awayTeam", {}).get("name", ""))
        if name_sim(names[0], home) + name_sim(names[1], away) >= 1.2:
            return e
    return None


def _event_date(e: dict) -> str:
    """The UTC date of a SofaScore event, as the raw WhoScored file's startDate has it."""
    return datetime.datetime.fromtimestamp(e.get("startTimestamp", 0), datetime.timezone.utc).date().isoformat()


def sofa_team_events(page, out, tid, pages=2, backoff=()) -> list:
    """A team's recent fixtures, paged and cached: page 0 reaches back about half a season, page 1 the
    season before. SofaScore's date endpoint (scheduled-events) is gone, so this is the way in."""
    evs = []
    for p in range(pages):
        f = out / f"team_{tid}_last_{p}.json"
        if f.exists():
            evs += json.loads(f.read_text()).get("events", [])
            continue
        try:
            v = _sofa_json(page, f"https://www.sofascore.com/api/v1/team/{tid}/events/last/{p}", backoff)
        except SofaBlocked:
            raise
        except Exception:
            break
        f.write_text(json.dumps(v))
        got = v.get("events", [])
        evs += got
        if not got:
            break
    return evs


def fetch_sofascore_shots(page, match: dict, cache_dir, backoff=SOFA_BACKOFF) -> str:
    """SofaScore's shot map for a match the new shell ships no events for: x, y, xG and xGOT.

    Written to <cache>/sofascore/match_<id>.json, where hub-core's enrichment merges it into the packet.
    The page must be on the SofaScore origin (same-origin fetch). The fixture is resolved from the cached
    team feeds first; the search endpoint is the fallback, because that is the call that returns 403.
    Raises SofaBlocked when the site refuses even after the backoff, so the caller can queue the match.
    """
    out = pathlib.Path(cache_dir) / "sofascore"
    out.mkdir(parents=True, exist_ok=True)
    ws_id = str(match.get("matchId", ""))
    path = out / f"match_{ws_id}.json"
    if path.exists():
        return "cached"
    home, away = match["home"]["name"], match["away"]["name"]
    date = match.get("startDate", "")
    hit, blocked = None, None
    # 1. the cached team feeds: no request at all when both clubs are already there. Feeds already on disk
    #    go first (a reserve side with a similar name would otherwise cost a request), then the closest name.
    cached = sofa_cached_teams(out)
    for name in (home, away):
        ranked = sorted(cached.items(), key=lambda kv: ((out / f"team_{kv[0]}_last_0.json").exists(), name_sim(kv[1], name)), reverse=True)
        for tid, tname in ranked:
            if name_sim(tname, name) < 0.8:
                break
            try:
                evs = sofa_team_events(page, out, tid, backoff=backoff)
            except SofaBlocked as e:
                blocked = e
                continue
            hit = sofa_fixture([e for e in evs if _event_date(e) == date], home, away)
            if hit:
                break
        if hit:
            break
    # 2. nothing cached for these clubs: ask the site for the team id
    if not hit:
        for name in (home, away):
            found = _sofa_json(page, f"https://www.sofascore.com/api/v1/search/all?q={name.replace(' ', '%20')}", backoff)
            teams = [(r["entity"]["id"], r["entity"]["name"]) for r in found.get("results", []) if r.get("type") == "team"]
            if not teams:
                continue
            tid = max(teams, key=lambda t: name_sim(t[1], name))[0]
            evs = [e for e in sofa_team_events(page, out, tid, backoff=backoff) if _event_date(e) == date]
            hit = sofa_fixture(evs, home, away)
            if hit:
                break
    if not hit:
        if blocked is not None:
            raise blocked
        return "no SofaScore fixture"
    sm = _sofa_json(page, f"https://www.sofascore.com/api/v1/event/{hit['id']}/shotmap", backoff).get("shotmap", [])
    shots = [r for r in (sofa_shot_row(s) for s in sm) if r]
    if not shots:
        return "no SofaScore shots"
    path.write_text(json.dumps({"source": "sofascore", "version": CACHE_VERSION, "event": hit["id"], "shots": shots}))
    return f"{len(shots)} shots"


def parse_js_literal(text: str, i: int):
    """Parse one JS literal (array, string, number, bool, null) at text[i]; sparse slots become None."""
    while i < len(text) and text[i] in " \t\r\n":
        i += 1
    c = text[i]
    if c == "[":
        out, i = [], i + 1
        while True:
            while i < len(text) and text[i] in " \t\r\n":
                i += 1
            if text[i] == "]":
                return out, i + 1
            if text[i] == ",":  # a hole in a sparse array
                out.append(None)
                i += 1
                continue
            value, i = parse_js_literal(text, i)
            out.append(value)
            while i < len(text) and text[i] in " \t\r\n":
                i += 1
            if text[i] == ",":
                i += 1
            elif text[i] == "]":
                return out, i + 1
    if c in "'\"":
        quote, i, buf = c, i + 1, []
        while i < len(text):
            if text[i] == "\\":
                buf.append(text[i + 1])
                i += 2
                continue
            if text[i] == quote:
                return "".join(buf), i + 1
            buf.append(text[i])
            i += 1
        raise ValueError("unterminated string")
    m = re.match(r"-?\d+(?:\.\d+)?", text[i:])
    if m:
        return (float(m.group()) if "." in m.group() else int(m.group())), i + len(m.group())
    for literal, value in (("true", True), ("false", False), ("null", None), ("undefined", None)):
        if text.startswith(literal, i):
            return value, i + len(literal)
    raise ValueError(f"unexpected {text[i:i + 20]!r}")


def scrappers_payload(html: str):
    """The new shell's `initialMatchDataForScrappers`: [] when the page carries no such block."""
    if "initialMatchDataForScrappers" not in html:
        return None
    i = html.index("initialMatchDataForScrappers")
    i = html.index(":", i) + 1
    try:
        value, _ = parse_js_literal(html, i)
    except Exception:
        return None
    return value


def _roster(entries: list) -> list:
    """Players of one side: starters and substitutes, with the minutes they came on or went off."""
    out, seen = [], set()
    for e in entries or []:
        if not isinstance(e, list) or len(e) < 4:
            continue
        pid, name = e[3], str(e[0])
        if pid in seen:
            continue
        seen.add(pid)
        on_t = off_t = None
        for r in e[2] or []:
            if not isinstance(r, list) or len(r) < 6:
                continue
            if r[2] == "subst-in":
                on_t = r[5]
            elif r[2] == "subst-out":
                off_t = r[5]
        out.append({
            "playerId": pid,
            "name": name,
            "shirtNo": 0,
            "position": "Sub" if on_t is not None else "MC",
            "isFirstEleven": on_t is None,
            "subbedInExpandedMinute": on_t,
            "subbedOutExpandedMinute": off_t,
        })
    return out


def matchcentre_from_scrappers(val, match_id: str, competition: str = "", season: str = ""):
    """Map the new shell onto the packet schema: score, lineups and incidents (it has no event stream).

    The shell ships `[[meta, incidents, lineups], 0]`: no passes, shots or coordinates, so only goals,
    cards and substitutions become events. Boards that need an event stream stay empty, honestly."""
    try:
        core = val[0]
        meta, rows_block, lineups = core[0], core[1], core[2]
    except Exception:
        return None
    if not isinstance(meta, list) or len(meta) < 10 or not isinstance(lineups, list) or len(lineups) < 12:
        return None
    home_id, away_id, home, away = meta[0], meta[1], meta[2], meta[3]
    home, away = str(home), str(away)
    m = re.match(r"(\d{2})/(\d{2})/(\d{4})", str(meta[4] or ""))
    iso = f"{m.group(3)}-{m.group(2)}-{m.group(1)}" if m else ""
    score = str(meta[9] or "0 : 0")
    try:
        hg, ag = [int(x.strip()) for x in score.split(":")]
    except Exception:
        hg = ag = 0
    rows = rows_block
    if rows and isinstance(rows[0], list) and rows[0] and isinstance(rows[0][0], list):
        rows = rows[0]
    events = []
    for row in rows or []:
        if not isinstance(row, list) or len(row) < 3:
            continue
        minute = row[0] if isinstance(row[0], (int, float)) else 0
        for side_id, items in ((home_id, row[1] or []), (away_id, row[2] or [])):
            for it in items:
                if not isinstance(it, list) or len(it) < 7:
                    continue
                kind, pid = it[2], it[6]
                base = {
                    "minute": int(minute),
                    "second": 0,
                    "period": {"value": 1 if minute <= 45 else 2},
                    "teamId": side_id,
                    "playerId": pid,
                }
                if kind == "goal":
                    events.append({**base, "type": {"value": 16, "displayName": "Goal"}, "outcomeType": {"value": 1}})
                elif kind in ("yellow", "red"):
                    events.append({**base, "type": {"value": 17, "displayName": "Card"},
                                   "qualifiers": [{"type": {"value": 0, "displayName": "Yellow Card" if kind == "yellow" else "Red Card"}}]})
                elif kind == "subst" and len(it) >= 8:
                    events.append({**base, "type": {"value": 18, "displayName": "PlayerOff"}})
                    events.append({**base, "playerId": it[7], "type": {"value": 19, "displayName": "PlayerOn"}})
    status = str(meta[7] or "").strip()
    return {
        "matchId": int(match_id),
        "startDate": iso,
        "elapsed": status or "Sched",
        "dataLevel": "incidents",
        "competitionName": competition,
        "seasonName": season,
        # the shell lists each side's XI and bench in its own block: [9] home XI, [10] away XI,
        # [11] home bench, [12] away bench — pairing 9+10 would put both XIs on one side
        "home": {"teamId": home_id, "name": home, "scores": {"fulltime": hg},
                 "players": _roster(lineups[9]) + _roster(lineups[11])},
        "away": {"teamId": away_id, "name": away, "scores": {"fulltime": ag},
                 "players": _roster(lineups[10]) + _roster(lineups[12])},
        "events": events,
    }


def extract_match(html: str, match_id: str, legacy, competition: str = "", season: str = ""):
    """Pick the extractor per page: the old matchCentreData first, then the new shell's scrappers payload."""
    data = legacy(html) if legacy else None
    if data:
        return data
    payload = scrappers_payload(html)
    return matchcentre_from_scrappers(payload, match_id, competition, season) if payload else None


def backfill_start(start_year: int) -> datetime.date:
    """Earliest month a season can open in: July of the season's first year (\"2026-27\" opens July 2026)."""
    return datetime.date(start_year, 7, 1)


def parse_feed_reply(reply: str) -> tuple:
    """Split the page's fetch answer into (status, body); a bare body carries no status."""
    status, _, body = (reply or "").partition("|")
    return (int(status), body) if status.isdigit() and body else (None, reply or "")


def blocked_reason(status, body: str):
    """Why a feed answer is unusable, or None when it is the month JSON."""
    text = (body or "").lower()
    hit = next((m for m in BLOCK_MARKERS if m in text), None)
    if status is not None and status != 200:
        return f"HTTP {status}" + (f" ({hit})" if hit else "")
    if hit:
        return f"block page ({hit})"
    return None


def stage_ids(league: dict) -> list:
    """Every stage of the season the league file names: the regular season plus any split or play-offs."""
    stages = [str(s.get("stage_id")) for s in league.get("stages") or [] if s.get("stage_id")]
    if not stages and league.get("stage_id"):
        stages = [str(league["stage_id"])]
    return stages


def fixtures_url(league: dict, stage=None) -> str:
    """The Fixtures page of one stage: the page the site's own month call comes from."""
    stage = str(stage or (stage_ids(league) or [""])[0])
    if league.get("season_id") and stage:
        return (
            f"https://www.whoscored.com/regions/{league['region_id']}/tournaments/{league['tournament_id']}"
            f"/seasons/{league['season_id']}/stages/{stage}/Fixtures"
        )
    url = league["url"].split("/show/")[0].rstrip("/")
    return url if url.endswith("/Fixtures") else url + "/Fixtures"


def feed_headers(referer: str, model_last_mode: str = "") -> dict:
    """The headers of the site's own month call, including the model-last-mode token it sends."""
    headers = {"X-Requested-With": "XMLHttpRequest", "Accept": "text/plain", "Referer": referer}
    if model_last_mode:
        headers["Model-Last-Mode"] = model_last_mode
    return headers


def watch_headers(page) -> dict:
    """Records the model-last-mode token the page's own requests carry (observed, never invented)."""
    seen: dict = {}

    def keep(request):
        value = request.headers.get("model-last-mode")
        if value and "model-last-mode" not in seen:
            seen["model-last-mode"] = value

    page.on("request", keep)
    return seen


def dismiss_consent(page) -> bool:
    """The consent sheet covers the calendar; accept it once so the month control can be clicked."""
    for name in ("Accept all", "Accept", "I agree", "Agree", "Got it"):
        try:
            loc = page.get_by_role("button", name=re.compile(name, re.I))
            if loc.count():
                loc.first.click(timeout=2500)
                page.wait_for_timeout(600)
                return True
        except Exception:
            continue
    return False


def discover_from_dom(page, url: str, have: list) -> list:
    """Fallback for a blocked feed: open the Fixtures page and walk its month control backwards, reading
    the Matches/<id> links the page renders (no feed request, so no bot wall to hit)."""
    page.goto(url, timeout=60_000, wait_until="domcontentloaded")
    page.wait_for_timeout(3000)
    dismiss_consent(page)
    out, last, turns = [], "", 0
    while turns < 24:
        turns += 1
        label = page.evaluate(MONTH_LABEL_JS)
        ids = [i for i in match_ids_from_html(page.content()) if i not in have and i not in out]
        out += ids
        print(f"  {label or 'fixtures page'}: {len(ids)} ids (dom)")
        if label and label == last:
            break
        last = label
        if not page.evaluate(PREV_MONTH_JS):
            break
        page.wait_for_timeout(2500)
    return out



def match_ids_from_feed(text: str) -> list[str]:
    """Candidate ids from a monthly fixtures feed: the first number of each inner array. The feed is
    not strict JSON; candidates are verified later by fetching, so over-matching only costs a skip."""
    seen, out = set(), []
    for m in re.finditer(r"\[\s*(\d{6,9})\s*,", text):
        if m.group(1) not in seen:
            seen.add(m.group(1))
            out.append(m.group(1))
    return out


def months_since(season_start: datetime.date, today: datetime.date) -> list[str]:
    y, m, out = season_start.year, season_start.month, []
    while (y, m) <= (today.year, today.month):
        out.append(f"{y}{m:02d}")
        y, m = (y + 1, 1) if m == 12 else (y, m + 1)
    return out


def empty_discovery(discovered: dict) -> list:
    """Leagues whose fixtures discovery returned no match ids at all.

    Zero ids is never a quiet day: the Fixtures page lists the whole month, played and
    scheduled alike, so an empty answer means the page that came back was not the fixtures
    page — WhoScored's bot wall (a GitHub-hosted test run fetched in 4 seconds and found
    nothing). Matches discovered but all already cached is the legitimate quiet case and
    stays a success; that is decided by the caller, which only records counts here.
    """
    return [slug for slug, n in discovered.items() if not n]


def is_finished(data: dict) -> bool:
    """A match that is still being played has partial events: only keep finished ones."""
    el = str(data.get("elapsed", "")).upper()
    return not el or any(el.startswith(f) for f in FINISHED)


def selftest() -> int:
    html = '<a href="/matches/1900123/live/england-premier-league-2026-2027-x-y">x</a><a href="/Matches/1900124/Show/z">y</a> {stageId: 24533, other: 1}'
    assert match_ids_from_html(html) == ["1900123", "1900124"], match_ids_from_html(html)
    assert stage_id_from_html(html) == "24533"
    assert stage_id_from_html('"stageId":"9001"') == "9001"
    assert match_ids_from_feed("[[1900123,1,'a'],[1900124,3,'b'],[12,1]]") == ["1900123", "1900124"]
    assert months_since(datetime.date(2026, 8, 1), datetime.date(2026, 11, 26)) == ["202608", "202609", "202610", "202611"]
    assert months_since(datetime.date(2026, 11, 1), datetime.date(2027, 2, 3)) == ["202611", "202612", "202701", "202702"]
    assert is_finished({"elapsed": "FT"}) and is_finished({}) and not is_finished({"elapsed": "67"})
    # zero discovered ids is the bot wall, not a quiet day; ids found but all cached is fine
    assert empty_discovery({"bundesliga": 0}) == ["bundesliga"]
    assert empty_discovery({"bundesliga": 27, "serie-a": 0, "ligue-1": 9}) == ["serie-a"]
    assert empty_discovery({"bundesliga": 27}) == []
    assert empty_discovery({}) == []
    # backfill opens in July, so a season that starts before August is still covered
    assert backfill_start(2026) == datetime.date(2026, 7, 1)
    assert months_since(backfill_start(2026), datetime.date(2026, 12, 13))[0] == "202607"
    assert "202607" in months_since(backfill_start(2026), datetime.date(2026, 12, 13))
    # a feed answer carries its status, and a block page is never read as data
    assert parse_feed_reply("200|[[1985677,1,'Friday, Aug 7 2026']]")[0] == 200
    assert parse_feed_reply("200|[[1,2]]")[1] == "[[1,2]]"
    assert parse_feed_reply("no pipe") == (None, "no pipe")
    assert blocked_reason(403, "Sorry, you have been blocked") == "HTTP 403 (sorry, you have been blocked)"
    assert blocked_reason(200, "<title>Attention Required! | Cloudflare</title>").startswith("block page")
    assert blocked_reason(200, "[[1985677,1,'Friday, Aug 7 2026']]") is None
    assert blocked_reason(200, "[]") is None
    h = feed_headers("https://www.whoscored.com/x/Fixtures", "token=")
    assert h["Accept"] == "text/plain" and h["Referer"].endswith("/Fixtures")
    assert h["X-Requested-With"] == "XMLHttpRequest" and h["Model-Last-Mode"] == "token="
    assert "Model-Last-Mode" not in feed_headers("https://www.whoscored.com/x/Fixtures")
    # the Fixtures page of the same stage, whether or not the league file carries the stage ids
    pro = {"region_id": 22, "tournament_id": 18, "season_id": 11160, "stage_id": 25564, "url": "x/show/y"}
    assert fixtures_url(pro) == "https://www.whoscored.com/regions/22/tournaments/18/seasons/11160/stages/25564/Fixtures"
    assert fixtures_url({"url": "https://www.whoscored.com/regions/252/tournaments/2/england-premier-league"}).endswith("/england-premier-league/Fixtures")
    # a season can be played over several stages: every one of them is discovered
    assert stage_ids(pro) == ["25564"]
    split = {**pro, "stages": [{"stage_id": 25564, "name": "Regular season"}, {"stage_id": 25565, "name": "Play-offs"}]}
    assert stage_ids(split) == ["25564", "25565"]
    assert stage_ids({}) == []
    assert fixtures_url(split, 25565).endswith("/stages/25565/Fixtures")
    # the new shell: score, incidents and lineups map onto the packet schema (no event stream, no coordinates)
    fixture = (HERE / "fixtures" / "ekstraklasa_scrappers.html").read_text()
    payload = scrappers_payload(fixture)
    assert payload is not None, "fixture must carry initialMatchDataForScrappers"
    mc = matchcentre_from_scrappers(payload, "1985052", "Ekstraklasa", "2026-27")
    assert mc["home"]["name"] == "Radomiak Radom" and mc["away"]["name"] == "Wieczysta Krakow"
    assert (mc["home"]["scores"]["fulltime"], mc["away"]["scores"]["fulltime"]) == (2, 1)
    assert mc["startDate"] == "2026-07-24" and mc["elapsed"] == "FT"
    names = [e["type"]["displayName"] for e in mc["events"]]
    assert names.count("Goal") == 3 and names.count("Card") >= 8, names
    assert all("x" not in e for e in mc["events"]), "no invented coordinates"
    assert len(mc["home"]["players"]) >= 11 and len(mc["away"]["players"]) >= 11
    # each side gets its own XI and its own bench: pairing the two XIs would leave a squad armless
    hp = [p["name"] for p in mc["home"]["players"]]
    ap = [p["name"] for p in mc["away"]["players"]]
    assert "Ché Nunnely" in hp and "Jan Grzesik" in hp, "home XI and bench"
    assert any("Mikulko" in x for x in ap) and any("Piaz" in x for x in ap), "away XI and bench"
    assert not set(hp) & set(ap), "no player on both sides"
    assert extract_match(fixture, "1985052", None)["matchId"] == 1985052
    assert extract_match("<html>no match data</html>", "1", None) is None
    # a SofaScore shot keeps the site's own frame and the fields the xG model reads: hub-core mirrors it
    shot = {"isHome": False, "time": 57, "player": {"name": "P. Pu\u0161i\u0107"}, "shotType": "goal",
            "bodyPart": "right-foot", "situation": "fast-break", "xg": 0.944, "xgot": 0.81,
            "playerCoordinates": {"x": 1.5, "y": 47.4}, "goalMouthCoordinates": {"x": 0, "y": 52.9, "z": 5.1}}
    row = sofa_shot_row(shot)
    assert row["x"] == 1.5 and row["y"] == 47.4, "raw coordinates: the mirror lives in hub-core"
    assert row["side"] == 1 and row["minute"] == 57 and row["body"] == "right-foot"
    assert row["situation"] == "fast-break" and row["outcome"] == "goal"
    assert (row["goal_u"], row["goal_z"]) == (52.9, 5.1) and row["xg"] == 0.944
    assert sofa_shot_row({"playerCoordinates": {"x": 1.0}}) is None, "a shot without y is dropped"
    # the day feed names the fixture once: home and away must both match, not either alone
    day = [{"id": 1, "homeTeam": {"name": "Legia Warszawa"}, "awayTeam": {"name": "Lech Poznan"}},
           {"id": 2, "homeTeam": {"name": "Radomiak Radom"}, "awayTeam": {"name": "Wieczysta Krakow"}}]
    assert sofa_fixture(day, "Radomiak Radom", "Wieczysta Krakow")["id"] == 2
    assert sofa_fixture(day, "Wisła Płock", "Gornik Zabrze") is None
    cfg = json.loads((HERE / "leagues.json").read_text())
    assert len(cfg["leagues"]) == 10 and len({l["slug"] for l in cfg["leagues"]}) == 10
    assert [l["slug"] for l in cfg["leagues"]][-3:] == ["champions-league", "europa-league", "conference-league"]
    for l in cfg["leagues"]:
        if l.get("enabled") is False:
            continue  # not configured yet (the Champions League until its page is filled in)
        assert "verify" not in l, f"{l['slug']} is still unverified"
        m = re.search(r"(?i)/regions/(\d+)/tournaments/(\d+)", l["url"])
        assert m and (int(m.group(1)), int(m.group(2))) == (l["region_id"], l["tournament_id"]), l["slug"]
        assert l["url"].startswith("https://www.whoscored.com/"), l["slug"]
        assert l.get("season_id") and l.get("stage_id"), f"{l['slug']} has no season/stage id"
        assert stage_ids(l)[0] == str(l["stage_id"]), f"{l['slug']} stages must start with stage_id"
        assert all(s.get("name") for s in l.get("stages") or []), f"{l['slug']} stage without a name"
        if f"/stages/{l['stage_id']}/" in l["url"]:
            assert f"/seasons/{l['season_id']}/" in l["url"], l["slug"]
    print("selftest ok")
    return 0


def discover(page, league: dict, months: list):
    """Match ids from every stage's Fixtures page and month feed.

    Returns (ids, {month: block reason}, months recovered by the DOM walk)."""
    ids, blocked, recovered = [], {}, []
    stages = stage_ids(league) or [None]
    for stage in stages:
        url = fixtures_url(league, stage)
        label = league["slug"] if len(stages) == 1 else f"{league['slug']} stage {stage}"
        tokens = watch_headers(page)
        page.goto(url, timeout=60_000, wait_until="domcontentloaded")
        page.wait_for_timeout(3000)
        html = page.content()
        page_ids = match_ids_from_html(html)
        ids += [i for i in page_ids if i not in ids]
        stage = stage or stage_id_from_html(html)
        print(
            f"  {label}: fixtures page {len(page_ids)} ids, "
            f"model-last-mode {'seen' if tokens.get('model-last-mode') else 'absent'}"
        )
        if not months:
            continue
        if not stage:
            print(f"  {label}: no stage id on the Fixtures page; backfill limited to this month", file=sys.stderr)
            continue
        headers = feed_headers(url, tokens.get("model-last-mode", ""))
        stage_blocked = {}
        for ym in months:
            u = f"/tournamentsfeed/{stage}/Fixtures/?d={ym}&isAggregate=false"
            try:
                status, body = parse_feed_reply(page.evaluate(FEED_JS, [u, headers]))
                why = blocked_reason(status, body)
                if why:
                    stage_blocked[ym] = why
                    print(f"  {label} {ym}: feed {why}", file=sys.stderr)
                    continue
                month_ids = match_ids_from_feed(body)
                new = [i for i in month_ids if i not in ids]
                ids += new
                print(f"  {label} {ym}: {len(month_ids)} ids (feed), {len(new)} new")
            except Exception as e:  # a missing month is not fatal, but it is reported
                stage_blocked[ym] = str(e)
                print(f"  {label} {ym}: feed error: {e}", file=sys.stderr)
            time.sleep(1.5)
        if stage_blocked:
            print(f"  {label}: {len(stage_blocked)} month(s) blocked; reading the Fixtures page instead", file=sys.stderr)
            extra = discover_from_dom(page, url, ids)
            ids += [i for i in extra if i not in ids]
            if extra:
                recovered += sorted(stage_blocked)
            else:
                blocked.update(stage_blocked)
    return ids, blocked, recovered



def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="work/raw")
    ap.add_argument("--league", default="all")
    ap.add_argument("--max-matches", type=int, default=0, help="stop after this many newly fetched matches (0 = no limit)")
    ap.add_argument("--backfill", action="store_true")
    ap.add_argument("--cache", default="", help="cache folder for cross-source enrichment (default: <out>/../../cache)")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--channel", default="", help="use an installed browser instead of Playwright's own, e.g. chrome (a Mac with Chrome)")
    ap.add_argument("--headed", action="store_true", help="show the browser window (helps when the bot wall needs a human once)")
    args = ap.parse_args()
    if args.selftest:
        return selftest()

    # the pinned scraper is installed by the workflow (see ingest-leagues.yml)
    from football_match_report.io.whoscored import UA, _extract_match_centredata
    from playwright.sync_api import sync_playwright

    def fetch_match(page, url, match_id, competition, season):
        """Same extraction as scrape_whoscored.fetch_match, on the open page (one browser for the whole run)."""
        resp = page.goto(url, timeout=60_000, wait_until="domcontentloaded")
        try:
            # the old shell embeds matchCentreData; the new one embeds initialMatchDataForScrappers
            page.wait_for_function(
                "document.documentElement.innerHTML.includes('matchCentreData')"
                " || document.documentElement.innerHTML.includes('initialMatchDataForScrappers')",
                timeout=30_000,
            )
        except Exception:
            pass
        page.wait_for_timeout(1500)
        html = page.content()
        data = extract_match(html, match_id, _extract_match_centredata, competition, season)
        if data is None:
            low = html.lower()
            wall = any(k in low for k in ("incapsula", "captcha", "access denied", "request unsuccessful"))
            raise RuntimeError(f"HTTP {resp.status if resp else '?'}: " + ("bot wall" if wall else "no match data (not played yet or layout change)"))
        return data

    cfg = json.loads((HERE / "leagues.json").read_text())
    start_year = int(cfg["season"].split("-")[0])
    months = months_since(backfill_start(start_year), datetime.date.today())
    leagues = [l for l in cfg["leagues"] if args.league in ("all", l["slug"])]
    if not leagues:
        print(f"unknown league {args.league!r}", file=sys.stderr)
        return 2
    for l in leagues:
        if l.get("enabled") is False or not l.get("url"):
            print(f"{l['slug']}: not configured in scripts/leagues.json, skipped")
    leagues = [l for l in leagues if l.get("enabled") is not False and l.get("url")]
    if not leagues:
        print("nothing to fetch")
        return 0
    out = pathlib.Path(args.out)
    cache_dir = pathlib.Path(args.cache) if args.cache else (out.parent.parent / "cache" if out.name == "raw" else pathlib.Path("work") / "cache")
    sofa_page: list = [None]
    fetched, failed, scheduled, blocked_open = 0, 0, 0, 0
    discovered: dict[str, int] = {}
    with sync_playwright() as p:
        opts = {"channel": args.channel} if args.channel else {}
        browser = p.chromium.launch(headless=not args.headed, args=["--disable-blink-features=AutomationControlled"], **opts)
        ctx = browser.new_context(user_agent=UA, locale="en-GB", viewport={"width": 1366, "height": 900})
        page = ctx.new_page()
        for lg in leagues:
            d = out / lg["slug"]
            d.mkdir(parents=True, exist_ok=True)
            try:
                ids, blocked, recovered = discover(page, lg, months if args.backfill else [])
            except Exception as e:
                print(f"{lg['slug']}: discovery failed: {e}", file=sys.stderr)
                failed += 1
                continue
            if recovered:
                print(f"{lg['slug']}: {len(recovered)} blocked month(s) recovered from the DOM")
            if blocked:
                blocked_open += len(blocked)
                print(f"{lg['slug']}: still blocked: {', '.join(sorted(blocked))}", file=sys.stderr)
            discovered[lg["slug"]] = len(ids)
            if not ids:
                print(
                    f"{lg['slug']}: ERROR discovery returned no match ids — the fixtures page "
                    "came back empty, which is WhoScored's bot wall, not a quiet day",
                    file=sys.stderr,
                )
            new = [i for i in ids if not (d / f"{i}.json.gz").exists()]
            print(f"{lg['slug']}: {len(ids)} candidate ids, {len(new)} new")
            for i in new:
                if args.max_matches and fetched >= args.max_matches:
                    break
                try:
                    data = fetch_match(page, f"https://www.whoscored.com/Matches/{i}/Live", i, lg["name"], cfg["season"])
                    data["matchId"] = int(i)
                    if not data.get("events") or not is_finished(data):
                        scheduled += 1
                        print(f"  {i}: scheduled (not played yet), skipped")
                        continue
                    if data.get("dataLevel") == "incidents":
                        # the page has no events: bring shots (x, y, xG) from SofaScore through the browser
                        try:
                            if sofa_page[0] is None:
                                # the same warmed page the prefetch step uses: homepage first, then
                                # every same-origin call from that one page
                                sofa_page[0] = open_sofa_page(ctx)
                            print(f"  {i}: sofa {fetch_sofascore_shots(sofa_page[0], data, cache_dir)}")
                        except SofaBlocked as e:
                            print(f"  {i}: sofa blocked ({e}), the prefetch step will retry it", file=sys.stderr)
                        except Exception as e:
                            print(f"  {i}: sofa failed: {e}", file=sys.stderr)
                    with gzip.open(d / f"{i}.json.gz", "wt", encoding="utf-8") as fh:
                        json.dump(data, fh, separators=(",", ":"))
                    fetched += 1
                    print(f"  {i}: saved")
                except Exception as e:
                    failed += 1
                    print(f"  {i}: {e}", file=sys.stderr)
                time.sleep(2.0)  # one polite request at a time
            if args.max_matches and fetched >= args.max_matches:
                break
        browser.close()
    print(f"fetched {fetched} new matches, {scheduled} scheduled, {failed} failures")
    empty = empty_discovery(discovered)
    if empty:
        # fail loudly: a run that discovered nothing must never look like a quiet success
        print(
            f"ERROR no matches discovered for {', '.join(empty)}: WhoScored served no fixtures "
            "(likely its bot wall on this connection); nothing was fetched for those leagues",
            file=sys.stderr,
        )
        return 4
    if blocked_open:
        print(f"{blocked_open} month(s) blocked and not recovered", file=sys.stderr)
        return 3
    # nothing new and failures only: let the workflow show it
    return 1 if fetched == 0 and failed > 0 else 0


if __name__ == "__main__":
    sys.exit(main())
