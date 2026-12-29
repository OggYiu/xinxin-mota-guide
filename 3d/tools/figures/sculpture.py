"""Reads what simplify.mjs wrote, and stands the sculpture up: facing south (+z), its soles on the ground, as high as it is in the game."""
import io
import json

import numpy as np

TYPES = dict(Float32Array=np.float32, Uint32Array=np.uint32, Uint8Array=np.uint8)


def read(path):
    raw = open(path, "rb").read()
    n = int.from_bytes(raw[:4], "little")
    at, out = 4 + n, {}
    for name, kind, count in json.loads(raw[4:at]):
        t = np.dtype(TYPES[kind])
        out[name] = np.frombuffer(raw, t, count, at)
        at += count * t.itemsize
    return out


def stand(path, high, middle="feet"):
    """Points, normals, tone (0..1), all triangles, and the kept ones. The sculptor lets everybody look along +x."""
    from PIL import Image
    a = read(path)
    turn = np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)
    pos, nor = a["pos"].reshape(-1, 3) @ turn.T, a["nor"].reshape(-1, 3) @ turn.T
    lo, hi = pos.min(0), pos.max(0)
    pos = (pos - [(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2]) * high / (hi[1] - lo[1])
    if middle == "feet":
        low = pos[pos[:, 1] < 0.04 * high]
        pos[:, 2] -= (low[:, 2].min() + low[:, 2].max()) / 2
    im = np.asarray(Image.open(io.BytesIO(a["picture"].tobytes())).convert("L"), float) / 255
    uv = a["uv"].reshape(-1, 2) % 1.0
    h, w = im.shape
    tone = im[np.clip((uv[:, 1] * h).astype(int), 0, h - 1), np.clip((uv[:, 0] * w).astype(int), 0, w - 1)]
    # points in the same place have several colours along the seams of the picture: take the mean
    acc, cnt = np.zeros(len(pos)), np.zeros(len(pos))
    np.add.at(acc, a["weld"], tone)
    np.add.at(cnt, a["weld"], 1)
    return pos, nor, acc / np.maximum(cnt, 1), a["all"].reshape(-1, 3).astype(np.int64), a["keep"].reshape(-1, 3).astype(np.int64)
