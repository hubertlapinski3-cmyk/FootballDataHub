"""Measure faces in reference portraits, so the 3D figures are built from numbers and not by eye.

    python -m venv venv && venv/bin/pip install mediapipe pillow numpy
    venv/bin/python measure_faces.py face_landmarker.task PORTRAIT_DIR > build.json

The model file: https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task
PORTRAIT_DIR holds index.json ({"players": {id: {"file", "name"}}}) and the pictures. The pictures never go into git.
Every length is divided by the width of the face, then given as standard deviations from the average of the set:
that is the `build` of a look in crates/hub-core/src/looks.json. An id above 10^12 is the same player's other id.
"""
import json
import sys
from pathlib import Path

import mediapipe as mp
import numpy as np
from mediapipe.tasks import python as tasks
from mediapipe.tasks.python import vision
from PIL import Image

model, folder = sys.argv[1], Path(sys.argv[2])
players = json.loads((folder / "index.json").read_text())["players"]
finder = vision.FaceLandmarker.create_from_options(
    vision.FaceLandmarkerOptions(base_options=tasks.BaseOptions(model_asset_path=model), num_faces=1)
)

faces = {}
for pid, entry in players.items():
    im = Image.open(folder / entry["file"]).convert("RGB")
    im = im.resize((im.width * 2, im.height * 2))
    found = finder.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=np.array(im))).face_landmarks
    if not found:
        print("no face found:", entry["name"], file=sys.stderr)
        continue
    q = np.array([(p.x * im.width, p.y * im.height) for p in found[0]])
    dist = lambda a, b: float(np.linalg.norm(q[a] - q[b]))
    width = dist(234, 454)
    size = lambda *pairs: sum(dist(a, b) for a, b in pairs) / len(pairs) / width
    faces[pid] = {
        "tall": size((10, 152)),
        "jaw": size((172, 397)),
        "eyes": size((468, 473)),
        "eyeWide": size((33, 133), (263, 362)),
        "eyeOpen": size((159, 145), (386, 374)),
        "brow": size((105, 159), (334, 386)),
        "nose": size((129, 358)),
        "noseLen": size((168, 2)),
        "mouth": size((61, 291)),
        "lips": size((0, 13), (14, 17)),
    }

keys = list(next(iter(faces.values())))
table = np.array([[f[k] for k in keys] for f in faces.values()])
scores = (table - table.mean(0)) / table.std(0)
out = {}
for pid, row in zip(faces, scores):
    z = dict(zip(keys, row))
    z["eyeSize"] = (z.pop("eyeWide") + z.pop("eyeOpen")) / 2
    n = int(pid)
    half = {k: round(float(np.clip(v, -2.5, 2.5)) * 2) / 2 for k, v in z.items()}
    out[str(n - 10**12 if n > 10**12 else n)] = {k: v for k, v in half.items() if v}
json.dump(out, sys.stdout, indent=1)
