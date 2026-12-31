"""Drives the installed app on an emulator like a person: tap Fetch, answer the check, open a match.

usage: python3 scripts/android_e2e/run.py <apk> <out folder> [--live | --update <older apk>]
  default  the test build that talks to scripts/android_e2e/site.py; every step is asserted
  --live   the real build against the real site: only photographs what happens (GitHub's machines are often refused)
  --update the older app fetches everything, then <apk> is installed over it: nothing may be lost or fetched again
"""

import json
import pathlib
import subprocess
import sys
import time

APK, OUT, LIVE = sys.argv[1], pathlib.Path(sys.argv[2]), "--live" in sys.argv
OUT.mkdir(parents=True, exist_ok=True)
APP = "com.datahub.app"
FILES = f"/data/data/{APP}/files"
PPP = 420 / 160
SITE_LOG = pathlib.Path("/tmp/site.log")


def adb(*args, check=True, raw=False):
    r = subprocess.run(["adb", *args], capture_output=True)
    if check and r.returncode:
        raise SystemExit(f"adb {' '.join(args)}: {r.stderr.decode()} {r.stdout.decode()}")
    return r.stdout if raw else r.stdout.decode(errors="replace")


def shot(name):
    (OUT / f"{name}.png").write_bytes(adb("exec-out", "screencap", "-p", raw=True))
    print("shot", name, flush=True)


def tap(x, y):
    # as long as a finger: "input tap" lets go within the same frame of a slow emulator
    at = [str(int(x * PPP)), str(int(y * PPP))]
    adb("shell", "input", "swipe", *at, *at, "150")


def start():
    adb("shell", "am", "start", "-W", "-n", f"{APP}/android.app.NativeActivity")
    time.sleep(8)
    assert adb("shell", "pidof", APP, check=False).strip(), "the app is not running:\n" + adb("logcat", "-d", "-t", "200")


def asked(what):
    return [l for l in SITE_LOG.read_text().splitlines() if what in l] if SITE_LOG.exists() else []


def until(what, test, secs):
    end = time.time() + secs
    while time.time() < end:
        got = test()
        if got:
            print("ok:", what, flush=True)
            return got
        time.sleep(2)
    shot("failed")
    log = adb("logcat", "-d")
    (OUT / "logcat.txt").write_text(log)
    print("in front:", *[l.strip() for l in adb("shell", "dumpsys", "window").splitlines() if "mCurrentFocus" in l])
    print("the site was asked:", *asked("")[-30:], sep="\n  ")
    print("the app runs as:", adb("shell", "pidof", APP, check=False).strip() or "nothing")
    said = [l for l in log.splitlines() if " datahub " in l or " datahub:" in l or "AndroidRuntime" in l or "lowmemorykiller" in l]
    print("the app wrote:", *[l[:240] for l in said][-60:], sep="\n  ")
    kinds = ("wm_", "am_kill", "am_proc_died", "am_proc_start", "am_anr", "am_crash", "am_low_memory", "am_wtf")
    events = [l for l in adb("logcat", "-b", "events", "-d", check=False).splitlines() if any(k in l for k in kinds) and (APP in l or "launcher" in l or "am_low" in l)]
    print("what the system did:", *[l[:240] for l in events][-80:], sep="\n  ")
    print("why it ended before:", adb("shell", "dumpsys", "activity", "exit-info", APP, check=False)[:3000])
    print("crashes:", *[l[:240] for l in adb("logcat", "-b", "crash", "-d", check=False).splitlines()][-90:], sep="\n  ", flush=True)
    raise SystemExit(f"not reached: {what}")


def catalog():
    try:
        c = json.loads(adb("shell", "cat", f"{FILES}/ingest/data/catalog.json", check=False))
        return sum(len(l["matches"]) for l in c["leagues"])
    except ValueError:
        return 0


adb("root", check=False)
adb("wait-for-device")
adb("shell", "wm", "size", "1080x2400")
adb("shell", "wm", "density", "420")
# the emulator's own "Pixel Launcher isn't responding" box would lie over the app and take the taps
adb("shell", "settings", "put", "global", "hide_error_dialogs", "1")
adb("shell", "am", "broadcast", "-a", "android.intent.action.CLOSE_SYSTEM_DIALOGS", check=False)
adb("uninstall", APP, check=False)
OLD = sys.argv[sys.argv.index("--update") + 1] if "--update" in sys.argv else None
if OLD:
    SITE_LOG.write_text("")
adb("install", OLD or APK)
adb("logcat", "-G", "16M", check=False)
adb("logcat", "-c", check=False)
start()
shot("1_first_start")
adb("shell", "am", "force-stop", APP)
# past the welcome page, portraits and crests off the network, one league
prefs = {"onboarded": True, "personal_fetch": True, "portraits": False, "phone_leagues": ["bundesliga"], "phone_recent": LIVE}
pathlib.Path("/tmp/prefs.json").write_text(json.dumps(prefs))
adb("push", "/tmp/prefs.json", f"{FILES}/prefs.json")
owner = adb("shell", "stat", "-c", "%U:%G", FILES).strip()
adb("shell", "chown", owner, f"{FILES}/prefs.json")
adb("shell", "restorecon", f"{FILES}/prefs.json", check=False)
start()
shot("2_home")


def said():
    """What the app wrote to the system log."""
    return [l[:300] for l in adb("logcat", "-d", "-s", "datahub").splitlines() if " datahub" in l]


def running():
    return any("fetch: " in l for l in said()) if LIVE else asked("/Fixtures")


# the button of the empty Home stands under the chips; from below upwards nothing else is hit
FIRST, LATER = range(460, 370, -14), range(246, 190, -14)
for y in range(640, 500, -16) if OLD else FIRST:
    tap(110, y)
    time.sleep(1.5)
    if running():
        break


def fetch_again(ys):
    """A second fetch: it asks for the fixtures and must not open a match."""
    opened, before = len(asked("/Matches/")), len(asked("/Fixtures"))
    for y in ys:
        tap(110, y)
        time.sleep(2)
        if len(asked("/Fixtures")) > before:
            break
    until("the second fetch asked for the fixtures", lambda: len(asked("/Fixtures")) > before, 10)
    time.sleep(25)
    assert len(asked("/Matches/")) == opened, "a match was fetched twice"
    assert catalog() == 6, f"{catalog()} matches after the second fetch"


def stored():
    """Name and checksum of every downloaded file."""
    return sorted(adb("shell", f"cd {FILES}/ingest && find raw data/matches -type f -exec md5sum {{}} +").splitlines())


if LIVE:
    assert running(), "the button was not hit: nothing was asked of the real site"
    for i in range(12):
        time.sleep(15)
        shot(f"live_{i:02}")
    print("the app says:", *said()[-60:], sep="\n  ")
    print("matches fetched from the real site:", catalog())
    (OUT / "logcat_live.txt").write_text(adb("logcat", "-d"))
    raise SystemExit(0)
until("the fixtures were asked for", lambda: asked("/Fixtures"), 30)
shot("3_running")
until("the check that ends by itself was passed", lambda: [l for l in asked("/tournamentsfeed/") if '"status": 200' in l], 60)
until("the first matches are in the catalog", lambda: catalog() >= 1, 90)
until("the page that wants a person was opened", lambda: asked("/Matches/2900003/"), 60)
time.sleep(16)
shot("4_person_asked")
tap(206, 450)
until("all six played matches are in the catalog", lambda: catalog() == 6, 120)
assert not asked("/Matches/2900099/"), "a match of tomorrow was opened"
time.sleep(12)
shot("5_done")
if OLD:
    adb("shell", "am", "force-stop", APP)
    files = stored()
    assert len(files) >= 12, files
    adb("install", "-r", APK)
    versions = [l.strip() for l in adb("shell", "dumpsys", "package", APP).splitlines() if "versionName" in l or "versionCode" in l]
    print("updated to", *versions, flush=True)
    start()
    shot("u1_home_after_update")
    assert catalog() == 6, f"{catalog()} matches after the update"
    assert stored() == files, "the update changed the downloaded files"
    fetch_again(LATER)
    assert stored() == files, "the fetch after the update changed the downloaded files"
    shot("u2_second_fetch")
    tap(135, 838)
    time.sleep(3)
    shot("u3_matches")
    tap(206, 390)
    until("a match of the old app opens as a report", lambda: "2900001" in adb("shell", f"ls {FILES}/matches/*/summary.json", check=False), 120)
    time.sleep(5)
    shot("u4_report")
    # a larger system font while the app is open: it has to stay alive and redraw
    pid = adb("shell", "pidof", APP).strip()
    adb("shell", "settings", "put", "system", "font_scale", "1.3")
    time.sleep(6)
    shot("u5_larger_font")
    adb("shell", "settings", "put", "system", "font_scale", "1.0")
    assert adb("shell", "pidof", APP, check=False).strip() == pid, "the app ended when the font size changed"
    adb("shell", "input", "keyevent", "BACK")
    time.sleep(3)
    assert "NativeActivity" in adb("shell", "dumpsys", "window"), "the app is not in front any more"
    shot("u6_still_answers")
    print("the update keeps every match")
    raise SystemExit(0)
# the same again finds nothing to open, also after the app was closed
adb("shell", "am", "force-stop", APP)
start()
fetch_again(LATER)
shot("6_second_run")
# the reports: Matches in the bottom bar, the first card
adb("shell", "am", "force-stop", APP)
start()
tap(135, 838)
time.sleep(3)
shot("7_matches")
tap(206, 390)
time.sleep(3)
shot("8_opening")
# the newest match; the sample's report is there from the start and proves nothing
until("the report of the fetched match was built", lambda: "2900001" in adb("shell", f"ls {FILES}/matches/*/summary.json", check=False), 120)
time.sleep(5)
shot("8_report")
adb("shell", "input", "keyevent", "HOME")
adb("shell", "input", "swipe", "540", "2000", "540", "400")
time.sleep(3)
shot("9_launcher_icon")
(OUT / "logcat.txt").write_text(adb("logcat", "-d"))
print("the app says:", *said()[-12:], sep="\n  ")
print("all steps passed")
