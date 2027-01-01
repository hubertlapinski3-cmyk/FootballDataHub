# Match clips

A full recording of a match goes in, short clips of its big moments come out. The recording is the user's own: Data Hub
does not look for, download or post footage.

Card "Match clips" on the match page (desktop), or:

```bash
matchhub clips --packet <match>/packet.json.gz --video match.mp4 --list      # the moments and their places
matchhub clips --packet <match>/packet.json.gz --video match.mp4 --out clips # cut the ticked ones
```

## How it works

1. **Moments** (`clips::moments`): every goal, then missed penalties, sendings-off, saves, big chances, ball wins and the
   best passes and dribbles by VAEP. One clip per move, a mark out of ten, up to eight ticked, and a note of what was left out.
2. **Match clock** (`clips::clock`): the digit that changes once per second is the clock. The digit beside it tells
   which picture of it is a zero, so the reader learns the ten digits in the broadcaster's own font. It then reads one
   picture every 20 seconds, which gives each half its own place in the file, with pre-match, half-time, added time and
   removed stretches allowed for. A moment in a removed stretch is reported as not in the file.
3. **No clock** (old footage, a clock whose digits move sideways): type when each half kicks off, `12:30, 1:14:05`.
4. **Cutting** (`clips::cut`): ffmpeg decodes and encodes; framing, title and sound edges are made in Rust, because the
   ffmpeg that npm installs with the recap video tools has no overlay, drawtext, fade, fps or raw video support.
   ffmpeg is looked for in `DATAHUB_FFMPEG`, beside the app, on PATH, then in `video/node_modules/@remotion/compositor-*`.
5. **On the picture** (`clips::overlay`): the score top left with both clubs written out, the Data Hub mark top right, the
   title and the minute under them. Names are measured, set smaller or broken onto a second line, never cut off; short feed
   names are written out through the club table (`entities::full_name`). In a goal clip the score turns when the crowd
   goes up (`cut::roar`), or two seconds after the shot when no rise is heard.
6. **Check**: the finished file is read again: size, length, black bars, black or frozen picture, loudness. A sheet with
   one picture every two seconds goes to `check/`.

Output: `<data>/videos/clips/<match>/` with one mp4 per moment, `reel.mp4` (at most 90 seconds), `captions.txt`,
`clips.json`. A second cut moves the first to `older/`.

## Rules taken from the manual "Contenu court" (Méthode BMS, December 2026)

| Rule | Where |
|---|---|
| Five to eight moments, an honest mark, say what was left out, the user picks before anything is cut | `PICKS`, `Moments`, the card |
| 8 to 15 seconds for a single moment | `LENGTH` |
| 1080 x 1920, 30 pictures a second, H.264 and AAC, -14 LUFS | `cut::one` |
| Everything to read between x 120 and 888, y 288 and 1248; score and logo at its top edge, title under them | `SAFE`, `clips::overlay` |
| Title complete on the first picture, a name and a figure. The manual's 32 characters a line give way to full names | `clips::overlay` |
| No black bars, one fixed frame, no wobbling reframing | `cut::plan`, `cut::fill` |
| Cut where the sound is quiet, 12 ms fade at each edge | `cut::edges` |
| Check the finished file, and say what was not checked | `cut::check` |
| A caption per network with its own number of hashtags | `clips::captions` |
| Nothing is posted without a yes, nothing is deleted | no posting; `older/` |

Left out: word-by-word subtitles (the manual is about people talking to a camera), the posting calendar and the
statistics sheet.

The manual puts a logo top left; here the score is there and the logo is top right, inside the same safe box.

## Taken from cinetic

Three ideas of [cinetic](https://github.com/Leonxlnx/cinetic) (MIT, © 2026 Leonxlnx) are written anew in Rust; no file
of it is included. A title is complete on its first picture and settles from 16 pixels away in a third of a second; the
changed figure rolls over while its row lights up; the change lands on a sound that was measured, not on a guess. Its
pixel cuts, moving bands, particles, blur and glow are left out: they cover the match, and the manual's own numbers
show heavily treated clips doing worse.

## Trying a new broadcaster

`cargo run --release -p hub-core --example clock -- recording.mp4` prints how many readings it got and the kick-off
times it found. The reader has only been tried on made-up recordings so far.
