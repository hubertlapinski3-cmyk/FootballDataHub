"""Builds src/recap/movement.mjs: how 22 footballers really move, for the tactics board.

Input: a folder with SkillCorner Open Data (MIT licence, credit SkillCorner), per match id
  <id>.zip         the tracking file, one JSON object per line, 25 frames a second
  <id>_match.json  the match sheet
Usage: python3 tools/build_movement.py <folder> [out.mjs]
Needs numpy, scipy, pandas and scikit-learn.

The result holds 16 second attacks (and corners and free kicks) at 5 Hz in the frame of the team that attacks, and a small network that says where a man
stands given his usual place and the ball. crew.mjs combines the two.
"""
import base64
import json
import re
import sys
import zipfile
from pathlib import Path

import numpy as np
import pandas as pd
from scipy.ndimage import gaussian_filter1d
from sklearn.neural_network import MLPRegressor

MATCHES = {"1925299": "Brisbane v Perth 2024-12-21", "1996435": "Sydney v Adelaide 2025-02-01"}
STEPS = 81  # 16 s at 5 Hz
PER_TEAM = 26
SCALE = 20
KICK = 10  # a set piece is struck this many steps into its clip
PLAYER = re.compile(rb'"player_id": ?(\d+), ?"x": ?(-?[\d.]+), ?"y": ?(-?[\d.]+)')


def read(folder, match):
    """Every fifth frame of one match, both teams turned so they attack to the right on a 105 x 68 pitch."""
    sheet = json.loads((folder / f"{match}_match.json").read_text())
    men = sheet["players"]
    index = {p["id"]: i for i, p in enumerate(men)}
    period, ball, has, places, frame = [], [], [], [], []
    with zipfile.ZipFile(folder / f"{match}.zip") as z, z.open(z.namelist()[0]) as lines:
        for i, line in enumerate(lines):
            if i % 5:
                continue
            cut = line.find(b'"player_data"')
            head = json.loads(line[:cut].rstrip().rstrip(b",") + b"}")
            if head.get("period") is None:
                continue
            spots = np.full((len(men), 2), np.nan)
            for who, x, y in PLAYER.findall(line, cut):
                spots[index[int(who)]] = float(x), float(y)
            b = head["ball_data"]
            period.append(head["period"])
            ball.append([np.nan if b.get(c) is None else b[c] for c in "xy"])
            has.append({"home team": 1.0, "away team": 0.0}.get(head["possession"]["group"], np.nan))
            places.append(spots)
            frame.append(head["frame"])
    period, ball, frame = np.array(period), np.array(ball, float), np.array(frame)
    # single precision, as the tracking is only good to a few centimetres
    places = np.array(places, np.float32).astype(float)
    has = pd.Series(has).ffill(limit=10).to_numpy()
    live = np.isfinite(has)
    for i, p in enumerate(men):
        on = np.zeros(len(frame), bool)
        for part in (p.get("playing_time") or {}).get("by_period") or []:
            on |= (frame / 25 * 10 >= part["start_frame"]) & (frame / 25 * 10 <= part["end_frame"])
        places[~on, i] = np.nan
    for half in (1, 2):
        k = period == half
        ball[k] = gaussian_filter1d(ball[k], 1.0, axis=0)
        for i in range(len(men)):
            f = k & np.isfinite(places[:, i, 0])
            if f.sum() > 50:
                places[f, i] = gaussian_filter1d(places[f, i], 1.5, axis=0)
    at_home = np.array([p["team_id"] == sheet["home_team"]["id"] for p in men])
    turn = np.array([1 if s == "left_to_right" else -1 for s in sheet["home_team_side"]])
    teams = []
    for home in (True, False):
        way = turn if home else -turn
        s = np.where(period == 1, way[0], way[1])[:, None]
        mine = np.where(at_home == home)[0]
        teams.append(dict(
            places=places[:, mine] * s[:, None] + [52.5, 34],
            ball=ball * s + [52.5, 34],
            own=np.where(live, has == home, 0.5).astype(float),
            role=[men[i]["player_role"]["acronym"] for i in mine],
        ))
    return dict(period=period, live=live, teams=teams)


def usual(match, place):
    """A man's usual place: his mean over 20 minutes of play."""
    seen = pd.DataFrame(np.where(match["live"][:, None], place, np.nan))
    return seen.rolling(6000, center=True, min_periods=400).mean().to_numpy()


def features(slot, keeper, ball, own, at):
    then = lambda k: ball[np.clip(at + k, 0, len(ball) - 1)]
    path = np.concatenate([then(0), then(-6), then(-15), then(5)], 1)
    return np.concatenate([(slot[at] - [50, 34]) / [25, 20], np.full((len(at), 1), float(keeper)), (path - np.array([52.5, 34] * 4)) / np.array([26, 17] * 4), own[at][:, None] * 2 - 1], 1)


def train(matches):
    X, Y = [], []
    for match in matches:
        for team in match["teams"]:
            own = gaussian_filter1d(team["own"], 5)
            for i, role in enumerate(team["role"]):
                place = team["places"][:, i]
                if np.isfinite(place[:, 0]).sum() < 1500:
                    continue
                slot = usual(match, place)
                at = np.arange(20, len(place) - 10, 5)
                at = at[match["live"][at] & np.isfinite(place[at, 0])]
                x = features(slot, role == "GK", team["ball"], own, at)
                y = (place[at] - slot[at]) / 10
                good = np.isfinite(x).all(1) & np.isfinite(y).all(1)
                X.append(x[good])
                Y.append(y[good])
    X, Y = np.concatenate(X), np.concatenate(Y)
    # left and right are the same game
    mx, my = X.copy(), Y.copy()
    mx[:, [1, 4, 6, 8, 10]] *= -1
    my[:, 1] *= -1
    net = MLPRegressor(hidden_layer_sizes=(24, 16), activation="tanh", alpha=0.1, max_iter=40, batch_size=512, learning_rate_init=3e-3, random_state=1, early_stopping=True)
    net.fit(np.r_[X, mx], np.r_[Y, my])
    return dict(w=[c.T.round(4).tolist() for c in net.coefs_], b=[c.round(4).tolist() for c in net.intercepts_])


def speeds(points):
    return np.hypot(*np.moveaxis(np.diff(points, axis=0), -1, 0)) * 5


def attacks(match):
    """The best attacks of both teams: 16 s that end far up the pitch, all 22 tracked, no jumps in the data."""
    period, live = match["period"], match["live"]
    slots = [np.stack([usual(match, t["places"][:, i]) for i in range(t["places"].shape[1])], 1) for t in match["teams"]]
    for a in (0, 1):
        us, them = match["teams"][a], match["teams"][1 - a]
        own, ball = gaussian_filter1d(us["own"], 4), us["ball"]
        found = []
        for end in range(STEPS, len(period) - 1):
            w = slice(end - STEPS + 1, end + 1)
            if period[end] != period[w.start] or (own[w][-50:] > 0.5).mean() < 0.97 or live[w].mean() < 0.9:
                continue
            if speeds(ball[w]).max() > 38:
                continue
            lost = own[min(end + 8, len(own) - 1)] < 0.5 or ball[end, 0] > 88
            found.append((ball[end, 0] + 0.35 * (ball[end, 0] - ball[w][:, 0].min()) + 8 * lost, end))
        picked = []
        for _, end in sorted(found, reverse=True):
            if all(abs(end - x) > 35 for x in picked):
                picked.append(end)
            if len(picked) >= PER_TEAM:
                break
        for end in picked:
            w = slice(end - STEPS + 1, end + 1)
            full = lambda t: sorted(np.where(np.isfinite(t["places"][w][:, :, 0]).all(0))[0], key=lambda i: t["role"][i] != "GK")
            i, j = full(us), full(them)
            if len(i) != 11 or len(j) != 11:
                continue
            stand = np.concatenate([slots[a][end][i], slots[1 - a][end][j]])
            # everything in the attackers' frame, the slots each in their own
            points = np.concatenate([ball[w][:, None], us["places"][w][:, i], [105, 68] - them["places"][w][:, j]], 1)
            if np.isfinite(stand).all() and speeds(points[:, 1:]).max() <= 9.5:
                yield np.concatenate([stand.ravel(), points.ravel()])


def set_pieces(match):
    """Corners and free kicks sent toward a full box, from 2 s before the kick to 14 s after it."""
    period, live = match["period"], match["live"]
    for a in (0, 1):
        us, them = match["teams"][a], match["teams"][1 - a]
        # a dead ball is often not tracked: it lies where it is next seen
        ball = pd.DataFrame(us["ball"]).interpolate(limit=10, limit_area="inside").bfill(limit=60).to_numpy()
        pace, last = np.append(speeds(ball), 0), -99
        for i in range(KICK, len(period) - STEPS):
            w = slice(i - KICK, i - KICK + STEPS)
            if i - last < 25 or period[w.start] != period[w.stop] or not pace[i] > 7 or not np.nanmax(pace[i - 5 : i - 1]) < 2.5:
                continue
            x, y = ball[i - 1]
            corner = x > 100 and min(y, 68 - y) < 13
            box = (us["places"][i][:, 0] > 84).sum()
            thrown = not corner and min(y, 68 - y) < 1.5
            ours = us["own"][i + 2 : i + 12].mean() > 0.5
            if x < 62 or thrown or live[i - 5 : i].mean() > 0.6 or box < 5 or not (ours or corner) or not np.isfinite(ball[w]).all():
                continue
            full = lambda t: sorted(np.where(np.isfinite(t["places"][w][:, :, 0]).all(0))[0], key=lambda k: t["role"][k] != "GK")
            m, n = full(us), full(them)
            if len(m) != 11 or len(n) != 11:
                continue
            last = i
            points = np.concatenate([ball[w][:, None], us["places"][w][:, m], [105, 68] - them["places"][w][:, n]], 1)
            stand = np.concatenate([np.stack([usual(match, t["places"][:, k])[i] for k in who]) for t, who in ((us, m), (them, n))])
            if np.isfinite(stand).all() and speeds(points[:, 1:]).max() <= 9.8:
                print("set piece from", ball[i - 1].round(), "men in the box", box)
                yield np.concatenate([stand.ravel(), points.ravel()])


def main():
    folder = Path(sys.argv[1])
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).parent.parent / "src/recap/movement.mjs"
    matches = [read(folder, m) for m in MATCHES]
    clips = [c for m in matches for c in attacks(m)]
    dead = [c for m in matches for c in set_pieces(m)]
    data = np.clip(np.round(np.concatenate(clips + dead) * SCALE), -32768, 32767).astype("<i2")
    moves = dict(n=len(clips), sets=len(dead), kick=KICK / 5, steps=STEPS, hz=5, scale=SCALE, net=train(matches), data=base64.b64encode(data.tobytes()).decode())
    out.write_text(
        "// Generated by tools/build_movement.py. Do not edit.\n"
        "// Movement of 22 players from real matches: 16 second attacks, then corners and free kicks, at 5 Hz, in the frame of the team that attacks, and a small network\n"
        "// for where a man stands given the ball. Source: SkillCorner Open Data (MIT licence, credit SkillCorner):\n"
        f"// {', '.join(MATCHES.values())}.\n"
        f"export const MOVES = {json.dumps(moves, separators=(',', ':'))};\n"
    )
    print(len(clips), "attacks,", len(dead), "set pieces,", out.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
