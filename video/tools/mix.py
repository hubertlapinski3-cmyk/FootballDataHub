#!/usr/bin/env python3
"""Final sound and checks for a rendered short (the editor stage's ffmpeg half).

    python3 tools/mix.py out/recap.mp4 examples/demo-input.voiced.json --music public/music/bed.mp3 --out out/recap_final.mp4

The recap already carries its own crowd, effects and music (src/recap/cues.mjs). This tool is for a version with a
voiceover, or to bring a finished file to exact loudness and check it.

  * Extra effects come from the timeline, never typed by hand: a whoosh ending on every cut, a boom when a goal goes in,
    ticks while each lower third types on, a pop when the score bug changes. Files are the user's own, in public/sfx/:
    whoosh.wav boom.wav tick.wav pop.wav (any that are missing are skipped). Do not ship licensed sounds in a shared project.
  * Effects sit about 8 dB under the voice peak; an optional music bed is ducked under the voice (sidechain).
  * Loudness normalised to -14 LUFS (YouTube / TikTok), true peak -1 dB.
  * Checks with ffprobe and ebur128: duration within 0.5 s of the timeline, exactly one video and one audio stream,
    the ordered resolution, integrated loudness within 1 LU of the target. Exit code 1 if any check fails
    (the pipeline marks the video needs_review).
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = -14.0
GAIN = {"whoosh": -14, "boom": -9, "tick": -15, "pop": -10}
LEN = {"whoosh": 0.9, "boom": 1.8, "tick": 0.06, "pop": 0.6}


def run(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"failed: {' '.join(map(str, cmd))}\n{r.stderr[-2000:]}")
    return r


def events(tl, motion):
    ev = []
    segs = tl["segments"]
    for s in segs[1:]:
        ev.append(("whoosh", s["start"] - 0.3))
    for s in segs:
        if s["kind"] in ("action", "react", "potm"):
            at = s["start"] + (0.35 if s["kind"] == "action" else 0.25) + 0.45
            ev += [("tick", at + i * 0.08) for i in range(6)]
        if s["kind"] == "action":
            g = motion[s["action"]]["goalAt"]
            if g is not None:
                ev += [("boom", s["start"] + g), ("pop", s["start"] + g + 0.1)]
    return [(k, max(0.0, t)) for k, t in ev]


def probe(path):
    r = run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,width,height:format=duration", "-of", "json", str(path)])
    return json.loads(r.stdout)


def loudness(path):
    r = subprocess.run(["ffmpeg", "-nostats", "-i", str(path), "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True)
    m = re.findall(r"I:\s+(-?[\d.]+) LUFS", r.stderr)
    return float(m[-1]) if m else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("video")
    ap.add_argument("props")
    ap.add_argument("--music", default=None)
    ap.add_argument("--music-db", type=float, default=-20)
    ap.add_argument("--sfx", default=str(ROOT / "public" / "sfx"))
    ap.add_argument("--out", default=None)
    a = ap.parse_args()

    tl = json.loads(run(["node", str(ROOT / "tools" / "timeline.mjs"), a.props, "--motion"]).stdout)
    sfx = Path(a.sfx)
    have = {k: sfx / f"{k}.wav" for k in GAIN if (sfx / f"{k}.wav").exists()}
    ev = [(k, t) for k, t in events(tl, tl["motion"]) if k in have]
    out = Path(a.out) if a.out else Path(a.video).with_name(Path(a.video).stem + "_final.mp4")

    has_audio = any(s["codec_type"] == "audio" for s in probe(a.video)["streams"])
    cmd = ["ffmpeg", "-y", "-v", "error", "-i", a.video]
    fc = []
    base = "[0:a]" if has_audio else None
    if not has_audio:
        cmd += ["-f", "lavfi", "-t", f"{tl['total']:.3f}", "-i", "anullsrc=r=48000:cl=stereo"]
        base = "[1:a]"
    idx = 1 if has_audio else 2
    fc.append(f"{base}aformat=sample_rates=48000:channel_layouts=stereo,asplit=2[voice][key]")
    labels = []
    for k, t in ev:
        cmd += ["-i", str(have[k])]
        ms = int(t * 1000)
        fd = min(0.08, LEN[k] / 3)
        fc.append(f"[{idx}:a]aformat=sample_rates=48000:channel_layouts=stereo,atrim=0:{LEN[k]},afade=t=out:st={LEN[k]-fd}:d={fd},volume={GAIN[k]}dB,adelay={ms}|{ms}[s{idx}]")
        labels.append(f"[s{idx}]")
        idx += 1
    mixin = ["[voice]"] + labels
    if a.music:
        cmd += ["-stream_loop", "-1", "-i", a.music]
        fc.append(f"[{idx}:a]aformat=sample_rates=48000:channel_layouts=stereo,volume={a.music_db}dB,atrim=0:{tl['total']:.3f}[mus]")
        fc.append("[mus][key]sidechaincompress=threshold=0.03:ratio=8:attack=20:release=400[duck]")
        mixin.append("[duck]")
        idx += 1
    else:
        fc.append("[key]anullsink")
    fc.append("".join(mixin) + f"amix=inputs={len(mixin)}:normalize=0:duration=first,loudnorm=I={TARGET}:TP=-1:LRA=11[a]")
    cmd += ["-filter_complex", ";".join(fc), "-map", "0:v", "-map", "[a]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-t", f"{tl['total']:.3f}", str(out)]
    run(cmd)

    # ---- checks
    info = probe(out)
    v = [s for s in info["streams"] if s["codec_type"] == "video"]
    au = [s for s in info["streams"] if s["codec_type"] == "audio"]
    dur = float(info["format"]["duration"])
    lu = loudness(out)
    src = [s for s in probe(a.video)["streams"] if s["codec_type"] == "video"][0]
    checks = {
        "duration": abs(dur - tl["total"]) <= 0.5,
        "streams": len(v) == 1 and len(au) == 1,
        "resolution": bool(v) and (v[0]["width"], v[0]["height"]) == (src["width"], src["height"]),
        "loudness": lu is not None and abs(lu - TARGET) <= 1.0,
    }
    print(f"{out}\n  effects {len(ev)} (of {len(events(tl, tl['motion']))} planned; missing files skipped)\n  duration {dur:.2f}/{tl['total']:.2f}s  loudness {lu} LUFS")
    for k, ok in checks.items():
        print(f"  {'ok  ' if ok else 'FAIL'} {k}")
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
