"""Drives the installed app on an emulator like a person: tap Fetch, answer the check, open a match.

usage: python3 scripts/android_e2e/run.py <apk> <out folder> [--live]
  default  the test build that talks to scripts/android_e2e/site.py; every step is asserted
  --live   the real build against the real site: only photographs what happens (GitHub's machines are often refused)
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
adb("install", APK)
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


# the button stands under the chips; from below upwards, starting above the match tickets, nothing else is hit
for y in range(640, 500, -16):
    tap(110, y)
    time.sleep(1.5)
    if running():
        break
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
opened = len(asked("/Matches/"))
# the same again finds nothing to open, also after the app was closed
adb("shell", "am", "force-stop", APP)
start()
for y in range(640, 500, -16):
    before = len(asked("/Fixtures"))
    tap(110, y)
    time.sleep(2)
    if len(asked("/Fixtures")) > before:
        break
time.sleep(25)
shot("6_second_run")
assert len(asked("/Matches/")) == opened, "a match was fetched twice"
# the reports: Matches in the bottom bar, the first card
adb("shell", "am", "force-stop", APP)
start()
tap(118, 838)
time.sleep(3)
shot("7_matches")
tap(206, 340)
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
