#!/usr/bin/env python3
"""Voiceover for one match short: synthesize every line of copy.json into its slot on the video timeline.

    python3 tools/tts.py examples/demo-input.json --engine piper --voice voices/en_GB-alan-medium.onnx
    python3 tools/tts.py work/md15/1234/input.json --engine say --voice Daniel        # macOS built-in, no install

What it does
  1. Asks tools/timeline.mjs (the same planner as the render) for the lines: id, text, start, max length.
  2. Synthesizes each line to WAV (Piper, local neural TTS; or macOS `say`).
  3. If a line is longer than its slot, speeds it up to at most 1.12x with ffmpeg atempo; if it still does not fit,
     stops with the line id so the writer can shorten it (never trims words).
  4. Places every line at its start in one 48 kHz track the length of the video: public/vo/<match id>.wav
  5. Word timings for the burned captions: faster-whisper if installed (--whisper), otherwise each line's real
     duration shared over its words by letter count.
  6. Writes <input>.voiced.json: the same props with voice = { src, words }. Render with --props=<that file>.

Needs ffmpeg and node on PATH. Piper: `pip install piper-tts` and a voice .onnx (+ .onnx.json); check the voice's
own licence before monetising. Nothing here calls a paid API.
"""
import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SR = 48000
MAX_TEMPO = 1.12


def run(cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode != 0:
        sys.exit(f"failed: {' '.join(map(str, cmd))}\n{r.stderr[-2000:]}")
    return r.stdout


def duration(path):
    out = run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)])
    return float(out.strip())


def synth(engine, voice, text, out_wav, tmp):
    if engine == "piper":
        exe = shutil.which("piper")
        if not exe:
            sys.exit("piper not found: pip install piper-tts (or use --engine say on macOS)")
        if not voice:
            sys.exit("--voice <model.onnx> is required for piper")
        raw = tmp / (out_wav.stem + ".raw.wav")
        r = subprocess.run([exe, "--model", voice, "--output_file", str(raw)], input=text, capture_output=True, text=True)
        if r.returncode != 0:
            sys.exit(f"piper failed: {r.stderr[-1500:]}")
    elif engine == "say":
        if not shutil.which("say"):
            sys.exit("`say` is macOS only")
        raw = tmp / (out_wav.stem + ".aiff")
        cmd = ["say", "-o", str(raw)] + (["-v", voice] if voice else []) + [text]
        run(cmd)
    else:
        sys.exit(f"unknown engine {engine}")
    # trim leading and trailing silence, resample, mono
    run(["ffmpeg", "-y", "-v", "error", "-i", str(raw), "-af",
         "silenceremove=start_periods=1:start_threshold=-45dB,areverse,silenceremove=start_periods=1:start_threshold=-45dB,areverse",
         "-ar", str(SR), "-ac", "1", str(out_wav)])


def fit(wav, room, tmp, lid):
    d = duration(wav)
    if d <= room:
        return wav, d
    tempo = d / room
    if tempo > MAX_TEMPO:
        sys.exit(f"line '{lid}' is {d:.2f} s for a {room:.2f} s slot (needs {tempo:.2f}x): shorten it in copy.json")
    out = tmp / (wav.stem + ".fit.wav")
    run(["ffmpeg", "-y", "-v", "error", "-i", str(wav), "-af", f"atempo={tempo:.4f}", str(out)])
    return out, duration(out)


def words_by_letters(text, start, dur):
    ws = text.split()
    n = [max(1, len(re.sub(r"[^A-Za-z0-9]", "", w))) + 1 for w in ws]
    tot = sum(n)
    out, t = [], start
    for w, k in zip(ws, n):
        d = dur * k / tot
        out.append([w, round(t, 3), round(t + d - 0.02, 3)])
        t += d
    return out


def words_by_whisper(track, model_name):
    from faster_whisper import WhisperModel  # optional
    import numpy as np
    pcm = subprocess.run(["ffmpeg", "-v", "error", "-i", str(track), "-f", "s16le", "-ac", "1", "-ar", "16000", "-"], capture_output=True).stdout
    audio = np.frombuffer(pcm, np.int16).astype(np.float32) / 32768.0  # a numpy array: a file path fails on some builds
    model = WhisperModel(model_name, compute_type="int8")
    segs, _ = model.transcribe(audio, word_timestamps=True, language="en")
    return [[w.word.strip(), round(w.start, 3), round(w.end, 3)] for s in segs for w in s.words]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("input")
    ap.add_argument("--engine", default="piper", choices=["piper", "say"])
    ap.add_argument("--voice", default=None, help="piper: path to .onnx; say: a voice name such as Daniel")
    ap.add_argument("--whisper", default=None, help="faster-whisper model (e.g. small.en) for word timings")
    ap.add_argument("--out", default=None, help="output props file (default <input>.voiced.json)")
    a = ap.parse_args()

    src = Path(a.input)
    props = json.loads(src.read_text(encoding="utf-8"))
    inp = props.get("input", props)
    tl = json.loads(run(["node", str(ROOT / "tools" / "timeline.mjs"), str(src)]))
    mid = re.sub(r"[^A-Za-z0-9_-]", "_", str(inp["match"]["id"]))
    vo_dir = ROOT / "public" / "vo"
    vo_dir.mkdir(parents=True, exist_ok=True)
    track = vo_dir / f"{mid}.wav"

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        placed, words = [], []
        for i, ln in enumerate(tl["lines"]):
            wav = tmp / f"l{i:02d}.wav"
            synth(a.engine, a.voice, ln["text"], wav, tmp)
            wav, d = fit(wav, ln["max"], tmp, ln["id"])
            placed.append((wav, ln["start"]))
            words += words_by_letters(ln["text"], ln["start"], d)
            print(f"{ln['id']:>6}  {ln['start']:6.2f}s  {d:5.2f}/{ln['max']:.2f}s  {ln['text']}")
        cmd = ["ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-t", f"{tl['total']:.3f}", "-i", f"anullsrc=r={SR}:cl=mono"]
        fc, labels = [], ["[0:a]"]
        for k, (wav, st) in enumerate(placed, start=1):
            cmd += ["-i", str(wav)]
            ms = int(round(st * 1000))
            fc.append(f"[{k}:a]adelay={ms}|{ms}[d{k}]")
            labels.append(f"[d{k}]")
        fc.append("".join(labels) + f"amix=inputs={len(labels)}:normalize=0:duration=first[a]")
        cmd += ["-filter_complex", ";".join(fc), "-map", "[a]", "-ar", str(SR), str(track)]
        run(cmd)

    if a.whisper:
        try:
            words = words_by_whisper(track, a.whisper)
        except ImportError:
            print("faster-whisper not installed: keeping letter-count timings")
    inp["voice"] = {"src": f"vo/{mid}.wav", "words": words}
    out = Path(a.out) if a.out else src.with_suffix(".voiced.json")
    out.write_text(json.dumps({"input": inp}, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"voice  {track}\nprops  {out}")


if __name__ == "__main__":
    main()
