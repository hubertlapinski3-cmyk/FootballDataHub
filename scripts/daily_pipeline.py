#!/usr/bin/env python3
"""The nightly ingest, end to end, on this Mac (run by launchd at 06:00).

Three steps, in the same data folder the app reads:

  1. `scripts/ingest_leagues.py` per league: WhoScored raw match files. A league with no raw file yet
     gets the whole-season backfill walk; every other league only adds the matches it has not got.
  2. `scripts/sofascore_prefetch.py`: shot maps (x, y, xG, xGOT) for the matches whose page carries no
     events, so the packets can merge them.
  3. `matchhub ingest`: raw files -> match packets, player rows, catalog.json and the scouting indexes.
  4. Publish: those app-facing files are pushed to the orphan `data-catalog` branch of the GitHub
     repository, which is what the phone app downloads. This Mac is the publisher (WhoScored blocks
     GitHub's own runners, so the ingest cannot run there); `--no-publish` skips the step. Git uses
     this Mac's existing credentials; no token is embedded or printed.

Per league it reports what the run did: new raw files, scheduled (not played yet), failed fetches, the
shell the pages served (old `matchCentreData` or the new `incidents` page) and the shots merged from
SofaScore. A league that fails, is blocked, or switches shell makes the run exit non-zero and raises a
macOS notification; everything else is logged and left to the next run.

usage: python3 scripts/daily_pipeline.py [--root "<data folder>"] [--league all] [--max-matches N]
                                        [--skip-fetch|--skip-prefetch|--skip-ingest] [--dry-run] [--no-notify]
                                        [--no-publish] [--publish-remote <git remote>]
"""

import argparse
import datetime
import gzip
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
LOGS = pathlib.Path.home() / "Library" / "Logs" / "DataHub"
DEFAULT_ROOT = pathlib.Path.home() / "Library" / "Application Support" / "Data Hub"
# a queued shot map keeps being retried for this long before the run calls it missing
STALE_DAYS = 3
SUMMARY_RE = re.compile(r"^SUMMARY league=(\S+) needed=(\d+) fetched=(\d+) shots=(\d+) failed=(\d+) queued=(\d+) stale=(\d+)$")
DATA_BRANCH = "data-catalog"
DEFAULT_REMOTE = "https://github.com/hubertlapinski3-cmyk/FootballDataHub.git"
# what `matchhub ingest` writes for the app, and therefore what the data branch holds: the same
# set the ingest-leagues workflow publishes from its work/data checkout
PUBLISH_FILES = ("catalog.json", "scout_index.json", "team_matches.json", "player_seasons.json")
PUBLISH_GLOBS = ("scout_index_*.json",)
PUBLISH_DIRS = ("matches", "rows")


class Run:
    """One nightly run: the log, the per-league rows and whether anything went wrong."""

    def __init__(self, log_path: pathlib.Path):
        self.log_path = log_path
        self.fh = log_path.open("a", encoding="utf-8")
        self.rows: dict[str, dict] = {}
        self.problems: list[str] = []
        self.started = time.time()

    def say(self, line: str = "") -> None:
        print(line, flush=True)
        self.fh.write(line + "\n")
        self.fh.flush()

    def close(self) -> None:
        self.fh.close()

    def row(self, slug: str) -> dict:
        return self.rows.setdefault(slug, {"new": 0, "scheduled": 0, "failed": 0, "shell": "-", "shots": 0, "pending": 0, "stored": 0, "note": []})


def shell_of(raw_file: pathlib.Path) -> str:
    """`new` when the page shipped the incidents-only shell, `old` when it embedded matchCentreData."""
    try:
        with gzip.open(raw_file, "rt", encoding="utf-8") as fh:
            data = json.load(fh)
    except (OSError, ValueError):
        return "?"
    return "new" if data.get("dataLevel") == "incidents" else "old"


def pick_shell(files: list[pathlib.Path]) -> str:
    """The shell a league is serving: the newest files decide, mixed when both appear."""
    kinds = {shell_of(f) for f in files}
    if not kinds:
        return "-"
    if len(kinds) == 1:
        return kinds.pop().replace("new", "new shell").replace("old", "old shell").replace("?", "unreadable")
    return "mixed"


def raw_ids(d: pathlib.Path) -> set[str]:
    if not d.is_dir():
        return set()
    return {f.name.split(".")[0] for f in d.glob("*.json.gz")}


def catalog_counts(data_dir: pathlib.Path) -> dict[str, int]:
    """Matches per league in the catalog the app reads (missing catalog = empty)."""
    try:
        cat = json.loads((data_dir / "catalog.json").read_text())
    except (OSError, ValueError):
        return {}
    return {l.get("slug", ""): len(l.get("matches", [])) for l in cat.get("leagues", [])}


class PublishError(RuntimeError):
    """Publishing to the data branch failed; the local catalog is unaffected."""


def git(args: list[str], cwd: pathlib.Path | None = None) -> tuple[int, str]:
    """One git command, output captured. Credentials come from this Mac's git setup only."""
    try:
        proc = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    except OSError as e:
        return 127, f"could not start git: {e}"
    return proc.returncode, (proc.stdout + proc.stderr).strip()


def publish_remote(override: str = "") -> str:
    """Where the data branch is pushed: flag, then env, then this checkout's origin, then the repo."""
    if override:
        return override
    env = os.environ.get("DATA_CATALOG_REMOTE", "").strip()
    if env:
        return env
    code, out = git(["-C", str(HERE.parent), "remote", "get-url", "origin"])
    if code == 0 and out:
        return out.splitlines()[0].strip()
    return DEFAULT_REMOTE


def published_paths(data_dir: pathlib.Path) -> set[pathlib.Path]:
    """The app-facing files under the ingest output, relative to it."""
    out = set()
    for name in PUBLISH_FILES:
        if (data_dir / name).is_file():
            out.add(pathlib.Path(name))
    for pattern in PUBLISH_GLOBS:
        out.update(p.relative_to(data_dir) for p in data_dir.glob(pattern) if p.is_file())
    for name in PUBLISH_DIRS:
        base = data_dir / name
        if base.is_dir():
            out.update(p.relative_to(data_dir) for p in base.rglob("*") if p.is_file())
    return out


def _branch_worktree(work: pathlib.Path, remote: str) -> None:
    """A checkout of the data branch in `work`, created on first publish, refreshed after.

    The local catalog is the source of truth, so an existing checkout is reset to the remote
    branch before syncing: a half-finished earlier publish can never leak into the next one.
    """
    code, out = git(["ls-remote", "--heads", remote, DATA_BRANCH])
    if code != 0:
        raise PublishError(f"cannot reach {remote}: {out or 'git ls-remote failed'}")
    remote_has_branch = bool(out.strip())
    if (work / ".git").exists():
        git(["remote", "set-url", "origin", remote], cwd=work)
        if remote_has_branch:
            code, out = git(["fetch", "--quiet", "origin", DATA_BRANCH], cwd=work)
            if code != 0:
                raise PublishError(f"fetching {DATA_BRANCH} failed: {out}")
            for args in (["checkout", "--quiet", "-B", DATA_BRANCH, "FETCH_HEAD"], ["reset", "--quiet", "--hard", "FETCH_HEAD"]):
                code, out = git(args, cwd=work)
                if code != 0:
                    raise PublishError(f"git {' '.join(args)} failed: {out}")
        return
    work.parent.mkdir(parents=True, exist_ok=True)
    if remote_has_branch:
        code, out = git(["clone", "--quiet", "--depth", "1", "--branch", DATA_BRANCH, remote, str(work)])
        if code != 0:
            raise PublishError(f"cloning {DATA_BRANCH} failed: {out}")
    else:
        work.mkdir(parents=True, exist_ok=True)
        for args in (["init", "--quiet", "-b", DATA_BRANCH], ["remote", "add", "origin", remote]):
            code, out = git(args, cwd=work)
            if code != 0:
                raise PublishError(f"git {' '.join(args)} failed: {out}")


def publish(data_dir: pathlib.Path, work: pathlib.Path, remote: str, today: str) -> str:
    """Push the app-facing ingest output to the orphan data branch; returns what happened.

    Refuses an empty catalog: publishing one would wipe the data the phone already has.
    Commits only when something changed, so a quiet night pushes nothing.
    """
    total = sum(catalog_counts(data_dir).values())
    if not total:
        raise PublishError(
            f"refusing to publish: {data_dir / 'catalog.json'} holds 0 matches; "
            "publishing it would wipe the phone's data"
        )
    for attempt in range(3):
        if attempt:
            time.sleep(5)
        result = _publish_once(data_dir, work, remote, today, total)
        if result is not None:
            return result
    raise PublishError(f"pushing {DATA_BRANCH} failed after 3 tries (remote kept moving?)")


def _publish_once(data_dir: pathlib.Path, work: pathlib.Path, remote: str, today: str, total: int) -> str | None:
    """One sync-commit-push attempt; None when the push lost a race and should be retried.

    A retry re-syncs onto the fresh remote head instead of rebasing: the checkout may be a
    shallow clone with no merge base, and the local catalog is the source of truth anyway.
    """
    _branch_worktree(work, remote)
    wanted = published_paths(data_dir)
    for rel in sorted(wanted):
        dest = work / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        if not dest.is_file() or dest.read_bytes() != (data_dir / rel).read_bytes():
            shutil.copy2(data_dir / rel, dest)
    # stale published files that vanished from the source go too; anything else on the
    # branch is left alone
    for rel in sorted(published_paths(work) - wanted):
        (work / rel).unlink()
    code, out = git(["add", "-A"], cwd=work)
    if code != 0:
        raise PublishError(f"git add failed: {out}")
    code, out = git(["status", "--porcelain"], cwd=work)
    if code != 0:
        raise PublishError(f"git status failed: {out}")
    if not out.strip():
        return f"nothing new to publish ({total} matches already on {DATA_BRANCH})"
    changed = len(out.strip().splitlines())
    # respect the Mac's git identity; only fill one in when none is configured
    if git(["config", "user.email"], cwd=work)[0] != 0:
        git(["config", "user.name", "Data Hub pipeline"], cwd=work)
        git(["config", "user.email", "41898282+github-actions[bot]@users.noreply.github.com"], cwd=work)
    code, out = git(["commit", "--quiet", "-m", f"data: league ingest {today}"], cwd=work)
    if code != 0:
        raise PublishError(f"git commit failed: {out}")
    code, out = git(["push", "--quiet", "origin", f"HEAD:{DATA_BRANCH}"], cwd=work)
    if code == 0:
        return f"published {changed} changed file(s), {total} matches, to {DATA_BRANCH}"
    if any(k in out for k in ("rejected", "non-fast-forward", "fetch first")):
        return None  # the remote moved under us; re-sync onto its new head and try again
    raise PublishError(f"pushing {DATA_BRANCH} failed: {out}")


def notify(title: str, message: str) -> None:
    """A macOS notification; silently skipped when there is no osascript (tests, Linux)."""
    if not shutil.which("osascript"):
        return
    safe = message.replace('"', "'").replace("\\", "/")
    subprocess.run(
        ["osascript", "-e", f'display notification "{safe}" with title "{title}" sound name "Basso"'],
        check=False,
        capture_output=True,
    )


def run_step(cmd: list[str], cwd: pathlib.Path, env: dict, run: Run, echo: bool = True) -> tuple[int, list[str]]:
    """Runs one child process, mirroring its output into the log; returns (exit code, output lines)."""
    if echo:
        run.say("$ " + " ".join(str(c) for c in cmd))
    try:
        proc = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1)
    except OSError as e:
        run.say(f"could not start {cmd[0]}: {e}")
        return 127, []
    lines = []
    for line in proc.stdout:
        line = line.rstrip("\n")
        lines.append(line)
        run.say("  " + line if line.strip() else "")
    return proc.wait(), lines


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(DEFAULT_ROOT), help="the app's data folder")
    ap.add_argument("--league", default="all", help="one slug, or all")
    ap.add_argument("--channel", default="chrome", help="installed browser for Playwright (chrome)")
    ap.add_argument("--max-matches", type=int, default=0, help="cap the new matches this run (0 = no cap)")
    ap.add_argument("--python", default="", help="Python with Playwright (default: <root>/ingest-venv/bin/python)")
    ap.add_argument("--matchhub", default="", help="the matchhub binary (default: target/release/matchhub, then PATH)")
    ap.add_argument("--log-dir", default=str(LOGS))
    ap.add_argument("--prefetch-backoff", default=None, help="403 waits for the prefetch, e.g. '' to skip them on a manual run")
    ap.add_argument("--skip-fetch", action="store_true")
    ap.add_argument("--skip-prefetch", action="store_true")
    ap.add_argument("--skip-ingest", action="store_true")
    ap.add_argument("--no-publish", action="store_true", help="do not push the catalog to the data-catalog branch")
    ap.add_argument("--publish-remote", default="", help="git remote for the data branch (default: $DATA_CATALOG_REMOTE, else this checkout's origin)")
    ap.add_argument("--no-notify", action="store_true")
    ap.add_argument("--dry-run", action="store_true", help="print the steps and the summary, change nothing")
    ap.add_argument("--selftest", action="store_true", help="check the summary parsing, then exit")
    args = ap.parse_args()
    if args.selftest:
        return selftest()

    root = pathlib.Path(args.root).expanduser()
    log_dir = pathlib.Path(args.log_dir).expanduser()
    log_dir.mkdir(parents=True, exist_ok=True)
    today = datetime.date.today().isoformat()
    run = Run(log_dir / f"daily-{today}.log")
    cfg = json.loads((HERE / "leagues.json").read_text())
    season = cfg["season"]
    leagues = [l for l in cfg["leagues"] if args.league in ("all", l["slug"]) and l.get("enabled") is not False and l.get("url")]
    if not leagues:
        run.say(f"unknown league {args.league!r}")
        run.close()
        return 2

    raw = root / "ingest" / "raw"
    data = root / "ingest" / "data"
    cache = root / "cache"
    python = pathlib.Path(args.python) if args.python else root / "ingest-venv" / "bin" / "python"
    matchhub = pathlib.Path(args.matchhub) if args.matchhub else HERE.parent / "target" / "release" / "matchhub"
    if not matchhub.exists():
        found = shutil.which("matchhub")
        matchhub = pathlib.Path(found) if found else matchhub
    env = dict(os.environ, PYTHONPATH=str(root / "fat" / "src"), PYTHONUNBUFFERED="1")

    run.say(f"=== Data Hub nightly ingest {datetime.datetime.now():%Y-%m-%d %H:%M} ===")
    run.say(f"root      {root}")
    run.say(f"season    {season}   leagues {', '.join(l['slug'] for l in leagues)}")
    run.say(f"python    {python}")
    run.say(f"matchhub  {matchhub}")
    if not python.exists() or not (root / "fat" / "src").is_dir():
        run.say("one-time setup is missing: open Settings in the app and run the setup step")
        run.close()
        if not args.no_notify:
            notify("Data Hub ingest did not run", "The Python environment in the data folder is missing.")
        return 2
    if args.dry_run:
        for l in leagues:
            need = not raw_ids(raw / l["slug"])
            run.say(f"[dry run] {l['slug']}: ingest_leagues.py{' --backfill' if need else ''} --league {l['slug']}")
        run.say("[dry run] sofascore_prefetch.py, then matchhub ingest")
        if not args.no_publish:
            run.say(f"[dry run] publish {data} to {DATA_BRANCH} on {publish_remote(args.publish_remote)}")
        run.close()
        return 0

    before_cat = catalog_counts(data)

    # ---- step 1: raw match files, one league at a time so a failure stays with its league and only a
    # league with nothing on disk pays for the whole-season backfill walk
    if not args.skip_fetch:
        run.say("--- step 1: WhoScored raw match files")
        for l in leagues:
            slug = l["slug"]
            d = raw / slug
            had = raw_ids(d)
            backfill = not had
            cmd = [str(python), str(HERE / "ingest_leagues.py"), "--out", str(raw), "--cache", str(cache), "--league", slug, "--channel", args.channel]
            if backfill:
                cmd.append("--backfill")
            if args.max_matches:
                cmd += ["--max-matches", str(args.max_matches)]
            run.say(f"{slug}: {'backfill of the whole season' if backfill else f'{len(had)} matches on disk, fetching the new ones'}")
            code, out = run_step(cmd, root / "ingest", env, run)
            after = raw_ids(d)
            row = run.row(slug)
            row["new"] = len(after - had)
            row["scheduled"], row["failed"] = match_counts(out)
            # the shell comes from the files this run wrote, else from the newest three on disk
            fresh = sorted(d.glob("*.json.gz"), key=lambda f: f.stat().st_mtime)[-3:] if d.is_dir() else []
            row["shell"] = pick_shell(fresh)
            # exit 1 means "nothing new and some attempts failed": only a problem when those attempts
            # were real failures, not fixtures that simply have not been played yet
            if code == 4:
                row["note"].append("discovery found no matches (bot wall?)")
                run.problems.append(f"{slug}: discovery returned no match ids — WhoScored's bot wall, not a quiet day")
            elif code == 3:
                row["note"].append("a month stayed blocked")
                run.problems.append(f"{slug}: a month of fixtures stayed blocked")
            elif code != 0 and (code != 1 or row["failed"] > 0):
                row["note"].append(f"fetch exited {code}")
                run.problems.append(f"{slug}: fetch failed (exit {code})")
            if backfill:
                row["note"].append("first run, backfilled")

    # ---- step 2: the shot maps the new shell needs, before the packets are built
    if not args.skip_prefetch:
        run.say("--- step 2: SofaScore shot maps")
        cmd = [str(python), str(HERE / "sofascore_prefetch.py"), "--raw", str(raw), "--cache", str(cache), "--league", args.league, "--channel", args.channel, "--state", str(log_dir / "state.json")]
        if args.prefetch_backoff is not None:
            cmd += ["--backoff", args.prefetch_backoff]
        code, out = run_step(cmd, root / "ingest", env, run)
        # one SUMMARY line per league says how many shot maps landed and how many shots they carry. A match
        # SofaScore blocked is pending, not failed, until it is more than three days old.
        named = False
        for line in out:
            parsed = shot_summary(line)
            if not parsed:
                continue
            slug, needed, fetched, shots, failed, queued, stale = parsed
            row = run.row(slug)
            row["shots"] = int(shots)
            row["pending"] = int(queued) - int(stale)
            if int(stale):
                row["note"].append(f"{stale} shot map(s) queued past {STALE_DAYS} days")
                run.problems.append(f"{slug}: {stale} SofaScore shot map(s) still missing after {STALE_DAYS} days")
                named = True
            elif int(queued):
                row["note"].append(f"{queued} shot map(s) pending, retried next run")
                named = True
            if int(failed):
                row["note"].append(f"{failed} shot map(s) failed")
                run.problems.append(f"{slug}: {failed} of {needed} SofaScore shot map(s) failed")
                named = True
            elif int(needed) and not int(fetched) and not int(queued):
                row["note"].append(f"{needed} shot map(s) not on SofaScore")
                named = True
        if code != 0 and not named:
            run.problems.append(f"sofascore prefetch exited {code}")

    # ---- step 3: packets, rows, catalog and indexes
    ingest_ok = True
    if not args.skip_ingest:
        run.say("--- step 3: matchhub ingest")
        cmd = [str(matchhub), "ingest", "--raw", str(raw), "--out", str(data), "--cache", str(cache), "--season", season]
        code, _out = run_step(cmd, root / "ingest", env, run)
        if code != 0:
            ingest_ok = False
            run.problems.append(f"matchhub ingest exited {code}")
        else:
            # the models scored on this season's matches, for the provenance sheet; the data is complete without it
            cmd = [str(matchhub), "evaluate", "--out", str(data), "--season", season]
            code, _out = run_step(cmd, root / "ingest", env, run)
            if code != 0:
                run.say(f"model evaluation exited {code}; the catalog and indexes are not affected")

    # ---- step 4: publish to the data branch the phone downloads. A failed publish fails the
    # run loudly, but the local catalog above is already built and stays valid either way.
    published = None
    if not args.no_publish:
        run.say(f"--- step 4: publish to {DATA_BRANCH}")
        if not ingest_ok:
            run.say("skipped: matchhub ingest failed, so the catalog may be inconsistent")
            run.problems.append("publish skipped: matchhub ingest failed")
        else:
            remote = publish_remote(args.publish_remote)
            run.say(f"remote    {remote}")
            try:
                published = publish(data, root / "ingest" / DATA_BRANCH, remote, today)
                run.say(published)
            except PublishError as e:
                run.say(f"PUBLISH FAILED: {e}")
                run.say("the local catalog is built and fine; only publishing to GitHub failed")
                run.problems.append(f"publish to {DATA_BRANCH} failed: {e}")
    after_cat = catalog_counts(data)
    for slug, n in after_cat.items():
        run.row(slug)["stored"] = n
        run.row(slug)["stored_delta"] = n - before_cat.get(slug, 0)

    # ---- shell switches against the last run, then the summary
    state_path = log_dir / "state.json"
    try:
        state = json.loads(state_path.read_text())
    except (OSError, ValueError):
        state = {}
    run.problems += shell_switches(run.rows, state)
    state_path.write_text(json.dumps(state, indent=2, sort_keys=True))

    run.say("")
    run.say(f"{'league':<16}{'new':>5}{'sched':>7}{'failed':>8}{'shots':>7}{'pending':>9}{'stored':>8}  shell")
    for l in leagues:
        row = run.row(l["slug"])
        run.say(f"{l['slug']:<16}{row['new']:>5}{row['scheduled']:>7}{row['failed']:>8}{row['shots']:>7}{row['pending']:>9}{row.get('stored', 0):>8}  {row['shell']}")
        if row["note"]:
            run.say(f"{'':<16}{'; '.join(row['note'])}")
    if run.problems:
        run.say("")
        for p in run.problems:
            run.say(f"PROBLEM {p}")
    summary = {
        "date": today,
        "finished_at": datetime.datetime.now().isoformat(timespec="seconds"),
        "seconds": round(time.time() - run.started, 1),
        "season": season,
        "leagues": run.rows,
        "published": published,
        "problems": run.problems,
    }
    (log_dir / f"summary-{today}.json").write_text(json.dumps(summary, indent=2, sort_keys=True))
    with (log_dir / "history.jsonl").open("a", encoding="utf-8") as fh:
        fh.write(json.dumps({k: summary[k] for k in ("date", "seconds", "problems")} | {"leagues": {s: {k: r[k] for k in ("new", "scheduled", "failed", "shell", "shots", "pending")} for s, r in run.rows.items()}}) + "\n")

    ok = not run.problems
    new = sum(r["new"] for r in run.rows.values())
    run.say("")
    run.say(f"{'done' if ok else 'FAILED'}: {new} new match(es), {len(run.problems)} problem(s), {summary['seconds']}s -> {run.log_path}")
    run.close()
    if not ok and not args.no_notify:
        notify("Data Hub ingest", "; ".join(run.problems)[:180])
    return 0 if ok else 1


def shot_summary(line: str):
    """(slug, needed, fetched, shots, failed, queued, stale) from a prefetch SUMMARY line, else None."""
    m = SUMMARY_RE.match(line.strip())
    if not m:
        return None
    return m.group(1), *(int(x) for x in m.groups()[1:])


def shell_switches(rows: dict[str, dict], state: dict) -> list[str]:
    """Leagues whose pages changed shell since the last run, and the state to remember afterwards.

    A league that starts serving the incidents-only page (no events, shots from SofaScore) is the one
    change that silently empties boards, so it is reported as a problem, not a footnote.
    """
    problems = []
    for slug, row in rows.items():
        if row["shell"] in ("-", "?", "mixed"):
            continue
        was = state.get(slug)
        if was and was != row["shell"]:
            problems.append(f"{slug}: pages switched from the {was} to the {row['shell']}")
            row["note"].append(f"switched from {was}")
        state[slug] = row["shell"]
    return problems


def match_counts(lines: list[str]) -> tuple[int, int]:
    """Scheduled and failed matches in one fetch step's output: `  1650630: saved` vs an error line."""
    scheduled, failed = 0, 0
    for line in lines:
        s = line.strip()
        if not re.match(r"^\d{6,9}: ", s):
            continue
        # the page says "not played yet" for a fixture it has no data for: that is scheduled, not a failure
        if "scheduled" in s or "not played yet" in s:
            scheduled += 1
        elif not s.endswith("saved") and "sofa" not in s:
            failed += 1
    return scheduled, failed


def selftest() -> int:
    """The three parsers, on the shapes the steps really print."""
    lines = [
        "pro-league: 120 candidate ids, 4 new",
        "  1985052: saved",
        "  1985053: scheduled (not played yet), skipped",
        "  1985054: sofascore 26 shots",
        "  1985055: HTTP 403: bot wall",
        "  1985056: HTTP 200: no match data (not played yet or layout change)",
        "pro-league: still blocked: 202607",
    ]
    # one scheduled, one fixture the page has no data for yet, one real failure
    assert match_counts(lines) == (2, 1), match_counts(lines)
    # a league that starts serving the new shell is a problem; the same shell twice is not
    rows = {"pro-league": {"shell": "new shell", "note": []}, "serie-a": {"shell": "old shell", "note": []}}
    state = {"pro-league": "old shell", "serie-a": "old shell"}
    problems = shell_switches(rows, state)
    assert problems == ["pro-league: pages switched from the old shell to the new shell"], problems
    assert rows["pro-league"]["note"] == ["switched from old shell"], rows["pro-league"]
    assert state["pro-league"] == "new shell"
    assert shell_switches(rows, state) == []
    # a shot map the site blocked is pending while the match is fresh, a failure once it is old
    assert shot_summary("  SUMMARY league=serie-a needed=3 fetched=1 shots=26 failed=0 queued=2 stale=0") == ("serie-a", 3, 1, 26, 0, 2, 0)
    assert shot_summary("  SUMMARY league=serie-a needed=3 fetched=1 shots=26 failed=0 queued=2 stale=2") == ("serie-a", 3, 1, 26, 0, 2, 2)
    assert shot_summary("not a summary line") is None
    import tempfile

    with tempfile.TemporaryDirectory() as td:
        raw = pathlib.Path(td) / "raw" / "pro-league"
        raw.mkdir(parents=True)
        for mid, level in ((1, "incidents"), (2, "full")):
            with gzip.open(raw / f"{mid}.json.gz", "wt", encoding="utf-8") as fh:
                json.dump({"matchId": mid, "dataLevel": level}, fh)
        assert shell_of(raw / "1.json.gz") == "new"
        assert shell_of(raw / "2.json.gz") == "old"
        assert pick_shell(sorted(raw.glob("*.json.gz"))) == "mixed"
        assert pick_shell([raw / "1.json.gz"]) == "new shell"
        data = pathlib.Path(td) / "data"
        data.mkdir()
        (data / "catalog.json").write_text(json.dumps({"leagues": [{"slug": "pro-league", "matches": [1, 2, 3]}, {"slug": "serie-a", "matches": []}]}))
        assert catalog_counts(data) == {"pro-league": 3, "serie-a": 0}
        assert catalog_counts(pathlib.Path(td) / "nowhere") == {}
        # publishing to a local bare remote: creates the branch, no-change makes no commit,
        # a changed file commits again, a vanished file is removed, an empty catalog is refused
        pub = pathlib.Path(td) / "pub"
        (pub / "matches" / "bundesliga").mkdir(parents=True)
        (pub / "rows" / "bundesliga").mkdir(parents=True)
        (pub / "catalog.json").write_text(json.dumps({"leagues": [{"slug": "bundesliga", "matches": [1, 2]}]}))
        (pub / "scout_index.json").write_text("{}")
        (pub / "scout_index_champions-league.json").write_text("{}")
        (pub / "team_matches.json").write_text("[]")
        (pub / "matches" / "bundesliga" / "1.json.gz").write_bytes(b"packet")
        (pub / "rows" / "bundesliga" / "1.json").write_text("{}")
        (pub / "private.txt").write_text("not app-facing, never published")
        bare = pathlib.Path(td) / "remote.git"
        assert git(["init", "--quiet", "--bare", str(bare)])[0] == 0
        work = pathlib.Path(td) / "work"
        assert "published" in publish(pub, work, str(bare), "2026-12-21")
        code, files = git(["--git-dir", str(bare), "ls-tree", "-r", "--name-only", DATA_BRANCH])
        assert code == 0 and set(files.splitlines()) == {
            "catalog.json", "scout_index.json", "scout_index_champions-league.json",
            "team_matches.json", "matches/bundesliga/1.json.gz", "rows/bundesliga/1.json",
        }, files
        head = git(["--git-dir", str(bare), "rev-parse", DATA_BRANCH])[1]
        assert "nothing new" in publish(pub, work, str(bare), "2026-12-22")
        assert git(["--git-dir", str(bare), "rev-parse", DATA_BRANCH])[1] == head, "no-change publish must not commit"
        (pub / "catalog.json").write_text(json.dumps({"leagues": [{"slug": "bundesliga", "matches": [1, 2, 3]}]}))
        (pub / "rows" / "bundesliga" / "1.json").unlink()
        assert "published" in publish(pub, work, str(bare), "2026-12-22")
        assert git(["--git-dir", str(bare), "rev-parse", DATA_BRANCH])[1] != head
        files = git(["--git-dir", str(bare), "ls-tree", "-r", "--name-only", DATA_BRANCH])[1]
        assert "rows/bundesliga/1.json" not in files.splitlines(), "vanished file must leave the branch"
        head = git(["--git-dir", str(bare), "rev-parse", DATA_BRANCH])[1]
        (pub / "catalog.json").write_text(json.dumps({"leagues": [{"slug": "bundesliga", "matches": []}]}))
        try:
            publish(pub, work, str(bare), "2026-12-23")
            raise AssertionError("empty catalog must be refused")
        except PublishError as e:
            assert "0 matches" in str(e), e
        assert git(["--git-dir", str(bare), "rev-parse", DATA_BRANCH])[1] == head, "refused publish must not move the branch"
        assert publish_remote("/tmp/elsewhere.git") == "/tmp/elsewhere.git"
    print("selftest ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
