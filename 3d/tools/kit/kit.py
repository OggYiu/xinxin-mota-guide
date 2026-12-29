"""The pieces that every floor of the tower is put together from: flagstones, masonry, gothic bays, doors, stairs, lights and things to pick up.

Run:  blender -b --factory-startup --python 3d/tools/kit/kit.py          (or 3d/tools/build.sh kit)
Out:  3d/models/kit.glb

A piece stands on the middle of its tile. Faces of walls look south (+z); the page turns them to look east as well.
Blender only bakes how open each spot is to the light around it. The light itself is live.
"""
import hashlib
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from bake import openness  # noqa: E402
from kitlib import (EAST, SOUTH, UP, WEST, Glb, Part, block, box, course, fbm, flat, grid_tris, lathe, mat4, merge, noise, smooth, soup, tube)  # noqa: E402

OUT = os.path.join(HERE, "..", "..", "models", "kit.glb")
rng = np.random.default_rng(1870)
PIECES = {}

LOW = 0.58       # how high a wall is that has floor behind it
SLANT = -math.pi / 4  # on the floor, lines that run across the tile are level in the picture


# ---------------------------------------------------------------- floors

FLOOR = dict(angle=-SLANT, albedo=0.50, cross=0.62, rough=0.007, groove=0.020, bevel=0.014, spacing=0.055, skew=0.20, lift=0.005)


def slabs(*cuts, **kw):
    """A tile of flagstones: (x0, x1, z0, z1, options) for each, in shares of the tile."""
    out = []
    for x0, x1, z0, z1, *more in cuts:
        k = dict(FLOOR, **kw)
        k["albedo"] = k["albedo"] * rng.uniform(0.88, 1.08)
        k.update(more[0] if more else {})
        out.append(block(UP(), x0 - 0.5, x1 - 0.5, z0 - 0.5, z1 - 0.5, rng, **k))
    return merge(out)


def rosette(a, b):
    """A worn cross in a ring, as on a grave."""
    r, t = np.hypot(a, b), np.arctan2(b, a)
    ring = np.exp(-(((r - 0.33) / 0.013) ** 2)) + np.exp(-(((r - 0.38) / 0.009) ** 2))
    x, y = np.abs(a), np.abs(b)
    cross = np.where((np.minimum(x, y) < 0.022 + 0.18 * np.maximum(x, y) ** 2) & (r < 0.29), 1.0, 0)
    leaf = np.exp(-(((r - 0.20 - 0.05 * np.cos(4 * t + math.pi)) / 0.010) ** 2)) * (np.abs(np.cos(2 * t)) < 0.75)
    return np.clip(ring + 0.9 * cross + leaf, 0, 1) * smooth(noise(np.stack([a * 5, 0 * a, b * 5], -1), 4), 0.12, 0.35)


def grave(a, b):
    """A name nobody can read any more."""
    inside = (np.abs(a) < 0.30) & (np.abs(b) < 0.40)
    edge = np.exp(-(((np.maximum(np.abs(a) / 0.36, np.abs(b) / 0.44) - 1) / 0.03) ** 2))
    row = np.abs((b * 9.0) % 1 - 0.5)
    text = (row < 0.17) & (noise(np.stack([a * 30, np.floor(b * 9.0) * 7.3, 0 * a], -1), 8) > 0.5) & inside & (b > -0.12)
    cross = inside & (b < -0.14) & (((np.abs(a) < 0.022) & (b > -0.37)) | ((np.abs(b + 0.29) < 0.020) & (np.abs(a) < 0.085)))
    return np.clip(edge + 0.8 * text + cross, 0, 1) * smooth(noise(np.stack([a * 4, 0 * a, b * 4], -1), 5), 0.10, 0.35)


def floors():
    fine = dict(spacing=0.020)
    f = PIECES
    f["floor0"] = slabs((0, 1, 0, 1, dict(crack=1.0, spacing=0.03)))
    f["floor1"] = slabs((0, 0.54, 0, 1), (0.54, 1, 0, 1))
    f["floor2"] = slabs((0, 1, 0, 0.42), (0, 1, 0.42, 1, dict(crack=0.8, spacing=0.035)))
    f["floor3"] = slabs((0, 0.45, 0, 0.6), (0, 0.45, 0.6, 1), (0.45, 1, 0, 1))
    f["floor4"] = slabs((0, 1, 0, 0.36), (0, 0.58, 0.36, 1), (0.58, 1, 0.36, 1))
    f["floor5"] = slabs((0, 0.64, 0, 0.36), (0.64, 1, 0, 0.64), (0.36, 1, 0.64, 1), (0, 0.36, 0.36, 1), (0.36, 0.64, 0.36, 0.64, dict(albedo=0.36)))
    f["floor6"] = slabs((0, 0.5, 0, 0.34), (0.5, 1, 0, 0.34), (0, 0.32, 0.34, 0.68), (0.32, 1, 0.34, 0.68), (0, 0.6, 0.68, 1), (0.6, 1, 0.68, 1))
    f["floor7"] = slabs((0, 0.38, 0, 0.5), (0.38, 1, 0, 0.5), (0, 0.66, 0.5, 1, dict(crack=1.0, spacing=0.035)), (0.66, 1, 0.5, 1))
    f["floor8"] = slabs((0, 1, 0, 1, dict(carve=rosette, albedo=0.56, skew=0.04, **fine)))
    f["floor9"] = slabs((0.08, 0.92, 0.0, 1, dict(carve=grave, albedo=0.55, skew=0.04, **fine)), (0, 0.08, 0, 1, dict(albedo=0.35)), (0.92, 1, 0, 1, dict(albedo=0.35)))


# ---------------------------------------------------------------- low walls

WALL = dict(albedo=0.44, cross=0.8, rough=0.008, groove=0.026, bevel=0.016, spacing=0.06, skew=0.14)


def lump(r, seed, flat_=0.7, n=2):
    """A stone: a rough ball."""
    t = (1 + 5**0.5) / 2
    v = np.array([[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]], float)
    f = np.array([[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]])
    for _ in range(n - 1):
        e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
        u, inv = np.unique(np.sort(e, 1), axis=0, return_inverse=True)
        inv = inv.reshape(-1)
        mid = len(v) + inv.reshape(3, -1)
        v = np.concatenate([v / np.linalg.norm(v, axis=1, keepdims=True), 0.5 * (v[u[:, 0]] / np.linalg.norm(v[u[:, 0]], axis=1, keepdims=True) + v[u[:, 1]] / np.linalg.norm(v[u[:, 1]], axis=1, keepdims=True))])
        f = np.concatenate([np.stack([f[:, 0], mid[0], mid[2]], 1), np.stack([f[:, 1], mid[1], mid[0]], 1), np.stack([f[:, 2], mid[2], mid[1]], 1), np.stack([mid[0], mid[1], mid[2]], 1)])
    v = v / np.linalg.norm(v, axis=1, keepdims=True)
    v = v * (0.72 + 0.56 * noise(v * 1.7 + seed, seed))[:, None]
    return v * r * [1, flat_, 1], f


def low_walls():
    rows = [0.0, 0.25, LOW - 0.055]
    for i in range(6):  # the face of a low wall, and what is left of it below the floor beside lava
        parts = [course(SOUTH(), -0.5, 0.5, rows[k], rows[k + 1], (0.5, 0.36)[(i + k) % 2], rng, **WALL) for k in range(2)]
        PIECES[f"face{i}"] = merge(parts)
    PIECES["foot0"] = merge([course(SOUTH(), -0.5, 0.5, -0.42, -0.02, 0.4, rng, **dict(WALL, albedo=0.30))])
    for i in range(3):  # the stones along the top edge, the side towards you, and the front of them
        long = (0.5, 1.0, 0.36)[i]
        top = course(flat((0, LOW, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.5, 0.5, -0.15, 0.035, long, rng, **dict(WALL, albedo=0.62, angle=0.35, rough=0.006, groove=0.014, spacing=0.05))
        front = course(SOUTH(0.035), -0.5, 0.5, LOW - 0.062, LOW, long, rng, **dict(WALL, albedo=0.52, groove=0.010, bevel=0.010, joint=0.014))
        under = Part([[-0.5, LOW - 0.06, 0.035], [0.5, LOW - 0.06, 0.035], [0.5, LOW - 0.06, 0], [-0.5, LOW - 0.06, 0]], [[0, 2, 1], [0, 3, 2]], np.zeros((4, 2)), mat4(4, 0.02))
        PIECES[f"cope{i}"] = merge([top, front, under])
    for i in range(3):  # the middle of a thick wall: rubble, as masons fill it in
        r, n = np.random.default_rng(300 + i), 5
        q = np.array([[-0.5, LOW - 0.08, -0.5], [0.5, LOW - 0.08, -0.5], [0.5, LOW - 0.08, 0.5], [-0.5, LOW - 0.08, 0.5]])
        parts = [Part(q, [[0, 2, 1], [0, 3, 2]], q[:, [0, 2]], mat4(4, 0.03))]
        for a in range(n):
            for b in range(n):
                x, z = (-0.5 + (c + 0.5 + r.uniform(-0.28, 0.28)) / n for c in (a, b))
                v, f = lump(r.uniform(0.10, 0.15), 400 + 100 * i + 10 * a + b, 0.6)
                t = r.uniform(0, 2 * math.pi)
                v = np.stack([v[:, 0] * math.cos(t) + v[:, 2] * math.sin(t), v[:, 1], v[:, 2] * math.cos(t) - v[:, 0] * math.sin(t)], 1)
                rim = max(abs(x), abs(z)) > 0.30  # beside the dressed stones it stays below them
                v += [x, LOW + (r.uniform(-0.035, -0.012) if rim else r.uniform(-0.01, 0.065)) - v[:, 1].max(), z]
                up = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
                f = f[up[:, 1] > -0.15 * np.linalg.norm(up, axis=1)]  # nobody sees its underside
                t = 0.25 * math.pi + r.uniform(-0.8, 0.8)  # the lines run over it, never round it
                parts.append(soup(v, f, axis=[math.cos(t), 0.2, math.sin(t)], albedo=r.uniform(0.26, 0.42), cross=0.7, seed=r.uniform()))
        PIECES[f"core{i}"] = merge(parts)
    # a square stone on every corner
    s = 0.105
    cap = [block(flat((0, LOW + 0.045, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -s, s, -s, s, rng, **dict(WALL, albedo=0.70, angle=0.5, groove=0.012, bevel=0.018, spacing=0.05))]
    cap += [block(f, -s, s, LOW - 0.09, LOW + 0.045, rng, **dict(WALL, albedo=0.50, groove=0.010, bevel=0.012)) for f in (SOUTH(s), EAST(s))]
    cap += [block(f, -s + 0.02, s - 0.02, 0, LOW - 0.09, rng, **dict(WALL, albedo=0.48, groove=0.010, bevel=0.012)) for f in (SOUTH(s - 0.02), EAST(s - 0.02))]
    PIECES["capstone"] = merge(cap)


# ---------------------------------------------------------------- the tall walls at the back

TALL, SPRING = 3.3, 1.42


def arch(w, spring, radius, n=9, sides=(-1, 1)):
    """Points of a pointed arch from the left springer over the tip to the right one: x, y and the angle outwards."""
    out = []
    end = math.acos((radius - w) / radius)
    for s in sides:
        t = np.linspace(0, end, n)
        t = t if s < 0 else t[::-1]
        out.append(np.stack([s * (w - radius + radius * np.cos(t)), spring + radius * np.sin(t), s * np.cos(t), np.sin(t)], 1))
    return out


def arch_ring(w, spring, radius, wide, z, deep, stones=5, albedo=0.62):
    """The ring of an arch, stone by stone, standing out from the wall: its front, and the edge of its opening."""
    end, out = math.acos((radius - w) / radius), []
    for s in (-1, 1):
        def front(a, b, s=s):
            r = radius + b
            return np.stack([s * (w - radius + r * np.cos(a / radius)), spring + r * np.sin(a / radius), np.full_like(a, z + deep)], -1), np.broadcast_to([0, 0, 1.0], a.shape + (3,))

        def reveal(a, b, s=s):
            return np.stack([s * (w - radius + radius * np.cos(a / radius)), spring + radius * np.sin(a / radius), z + deep - b], -1), np.stack([-s * np.cos(a / radius), -np.sin(a / radius), 0 * a], -1)

        def back(a, b, s=s):
            r = radius + wide
            return np.stack([s * (w - radius + r * np.cos(a / radius)), spring + r * np.sin(a / radius), z + deep - b], -1), np.stack([s * np.cos(a / radius), np.sin(a / radius), 0 * a], -1)

        for i in range(stones):
            a0, a1 = end * radius * i / stones, end * radius * (i + 1) / stones
            k = dict(WALL, spacing=0.045, bevel=0.012, groove=0.014, joint=0.016)
            out += [block(front, a0, a1, 0, wide, rng, **dict(k, albedo=albedo)), block(reveal, a0, a1, 0, deep + 0.16, rng, **dict(k, albedo=0.30)), block(back, a0, a1, 0, deep + 0.02, rng, **dict(k, albedo=0.55))]
    return out


def reach(w, spring, radius, y):
    """Half the width of a pointed arch at height y."""
    if y <= spring:
        return w
    q = radius * radius - (y - spring) ** 2
    return max(w - radius + math.sqrt(q), 0.0) if q > 0 else 0.0


def pier(top=TALL):
    """The half column between two bays."""
    shaft = 0.075
    prof = [(0.150, 0.0), (0.150, 0.16), (0.125, 0.19), (0.125, 0.28), (0.110, 0.30), (0.118, 0.33), (0.090, 0.37), (shaft, 0.40)]
    prof += [(shaft, y) for y in np.linspace(0.46, SPRING - 0.10, 9)]
    prof += [(shaft + 0.012, SPRING - 0.08), (shaft, SPRING - 0.05), (0.095, SPRING + 0.02), (0.135, SPRING + 0.07), (0.140, SPRING + 0.10), (0.140, SPRING + 0.15)]
    col = lathe(prof, 14, albedo=0.58, cross=0.7, arc=(-20, 200), dent=0.006, seed=3)
    up = [(0.062, y) for y in np.linspace(SPRING + 0.16, top - 0.5, 8)] + [(0.085, top - 0.44), (0.105, top - 0.40)]
    return merge([col, lathe(up, 10, albedo=0.44, cross=0.8, arc=(-20, 200), dent=0.008, seed=4)])


def bay(inside="stone", w=0.36, radius=0.86, sill=0.30, deep=0.20, open_to=None):
    """One tile of the tall wall: a plinth, a pointed niche, and masonry up into the dark."""
    k = dict(WALL)
    out = [course(SOUTH(0.06), -0.5, 0.5, 0.0, 0.24, 0.5, rng, **k), course(flat((0, 0.24, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.5, 0.5, -0.01, 0.06, 0.5, rng, **dict(k, albedo=0.6, groove=0.006, bevel=0.01, joint=0.012))]
    if open_to is not None:  # a way through: the plinth stops at both sides of it
        out = [block(SOUTH(0.06), a, b, 0.0, 0.24, rng, **k) for a, b in ((-0.5, -w), (w, 0.5))]
        sill = open_to
    ys = [sill if open_to is None else 0.24]
    while ys[-1] < TALL - 0.55:
        ys.append(ys[-1] + rng.uniform(0.19, 0.25))
    ys[-1] = TALL - 0.5
    for y0, y1 in zip(ys, ys[1:]):
        edge = reach(w + 0.045, SPRING, radius + 0.045, 0.5 * (y0 + y1))
        dim = 1 - 0.35 * smooth(y0, 1.9, TALL - 0.5)
        if edge > 0.03:
            out += [block(SOUTH(), -0.5, -edge, y0, y1, rng, **dict(k, albedo=0.46 * dim)), block(SOUTH(), edge, 0.5, y0, y1, rng, **dict(k, albedo=0.46 * dim))]
        else:
            out += course(SOUTH(), -0.5, 0.5, y0, y1, 0.42, rng, **dict(k, albedo=0.46 * dim))
    out += arch_ring(w, SPRING, radius, 0.10, 0.0, 0.05)
    # the jambs of the niche, and what is in it
    for s, face_ in ((-1, EAST(-w)), (1, WEST(w))):
        z = lambda f=face_: f
        for y0, y1 in zip(np.linspace(sill, SPRING, 5), np.linspace(sill, SPRING, 5)[1:]):
            surf = flat((s * w, 0, 0), (0, 0, 1), (0, 1, 0), (-s, 0, 0))
            out.append(block(surf, -deep - 0.02, 0.05, y0, y1, rng, **dict(k, albedo=0.34, spacing=0.05)))
            out.append(block(SOUTH(0.05), -w - 0.09 if s < 0 else w, -w if s < 0 else w + 0.09, y0, y1, rng, **dict(k, albedo=0.60, spacing=0.045, bevel=0.012, groove=0.014, joint=0.016)))
    if open_to is None:
        out.append(block(flat((0, sill, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -w, w, -deep, 0.065, rng, **dict(k, albedo=0.60, angle=0.3, groove=0.008)))
    tip = SPRING + math.sqrt(radius**2 - (radius - w) ** 2)
    if inside == "stone":
        y = sill
        while y < tip - 0.03:
            n = min(y + rng.uniform(0.2, 0.26), tip)
            half = min(reach(w, SPRING, radius, y) + 0.05, w + 0.01)
            out += course(SOUTH(-deep), -half, half, y, n, 0.4, rng, **dict(k, albedo=0.26))
            y = n
    if inside == "skulls":
        for y in (sill + 0.0, sill + 0.40, sill + 0.80):
            out.append(block(flat((0, y + 0.0, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -w, w, -deep, 0.0, rng, **dict(k, albedo=0.5, angle=0.3, groove=0.006)))
            if y > sill:
                out.append(block(SOUTH(0.0), -w, w, y - 0.055, y, rng, **dict(k, albedo=0.56, groove=0.008, bevel=0.01)))
        q = np.array([[-w, sill, -deep], [w, sill, -deep], [w, tip, -deep], [-w, tip, -deep]])
        out.append(Part(q, [[0, 1, 2], [0, 2, 3]], q[:, [1, 0]], mat4(4, 0.05, 1.0)))
    if inside == "window":  # night behind iron bars
        q = []
        for y in np.linspace(sill + 0.5, tip, 9):
            half = reach(w, SPRING, radius, y)
            q += [[-half, y, -deep], [half, y, -deep]]
        tri = [t for i in range(8) for t in ([2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2])]
        q = np.array(q)
        pane = Part(q, tri, q[:, [1, 0]], mat4(len(q), 0.9, 0.05, 0.4))
        pane.more[:, 3] = 1.0
        out.append(pane)
        out += course(SOUTH(-deep + 0.02), -w, w, sill, sill + 0.5, 0.4, rng, **dict(k, albedo=0.30))
        for x in (-0.18, 0, 0.18):
            out.append(tube([[x, sill + 0.46, -deep + 0.05], [x, SPRING + math.sqrt(max(radius**2 - (radius - w + abs(x)) ** 2, 0)), -deep + 0.05]], 0.012, 6, albedo=0.05))
        for y in (1.05, 1.32, 1.59):
            half = reach(w, SPRING, radius, y)
            out.append(tube([[-half, y, -deep + 0.05], [half, y, -deep + 0.05]], 0.012, 6, albedo=0.05))
    # the cornice, and a few rows above it that sink into the dark
    c = TALL - 0.5
    out += course(SOUTH(0.075), -0.5, 0.5, c, c + 0.10, 0.5, rng, **dict(k, albedo=0.34, groove=0.012, bevel=0.012))
    out += course(flat((0, c + 0.10, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.5, 0.5, -0.05, 0.075, 0.5, rng, **dict(k, albedo=0.40, groove=0.008, bevel=0.01))
    out += course(SOUTH(-0.03), -0.5, 0.5, c + 0.10, TALL, 0.45, rng, **dict(k, albedo=0.20))
    return merge(out)


def buttress(top=TALL + 0.1, wide=0.34):
    """The square tower where a tall wall ends."""
    out, y, w = [], 0.0, wide
    for h1, w1 in ((0.30, wide + 0.05), (1.75, wide), (1.90, wide + 0.05), (top - 0.35, wide - 0.05), (top - 0.22, wide + 0.02)):
        while y < h1 - 1e-6:
            n = h1 if h1 - y < 0.36 else y + rng.uniform(0.22, 0.27)
            dim = 0.50 * (1 - 0.45 * smooth(y, 1.6, top))
            for f in (SOUTH(w1), EAST(w1)):
                out += course(f, -w1, w1, y, n, 0.36, rng, **dict(WALL, albedo=dim))
            y = n
        out.append(block(flat((0, h1, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -w1, w1, -w1, w1, rng, **dict(WALL, albedo=0.42, angle=0.4, groove=0.008)))
    s = wide - 0.03  # a stone spire
    base, tip = top - 0.22, top + 0.42
    for a, b in (((-1, 1), (1, 1)), ((1, 1), (1, -1))):
        n = 8
        t = np.linspace(0, 1, n)[:, None]
        l, r = np.array([a[0] * s, base, a[1] * s]), np.array([b[0] * s, base, b[1] * s])
        apex = np.array([0, tip, 0])
        L, R = l + (apex - l) * t, r + (apex - r) * t
        P = np.stack([L, R], 1).reshape(-1, 3)
        out.append(Part(P, np.concatenate([[[2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2]] for i in range(n - 1)]), np.stack([P[:, 1], P[:, 0] + P[:, 2]], 1), mat4(len(P), 0.22, 0.8, 0.3)))
    return merge(out)


def tall_walls():
    PIECES["bay0"] = bay("stone")
    PIECES["bay1"] = bay("window")
    PIECES["bay2"] = bay("skulls")
    PIECES["bay3"] = bay("stone", deep=0.26)  # for a statue
    PIECES["bayway"] = bay(None, w=0.38, radius=0.80, open_to=0.0, deep=0.5)  # a way through, black behind
    PIECES["pier"] = pier()
    PIECES["buttress"] = buttress()


# ---------------------------------------------------------------- doors


def planks(x0, x1, y0, y1, z, n, tint, tilt=0.0, top=None):
    """Upright boards, cut off along `top`."""
    out = []
    xs = np.linspace(x0, x1, n + 1)
    for a, b in zip(xs, xs[1:]):
        y = y1 if top is None else top(0.5 * (a + b))
        q = block(SOUTH(z), a, b, y0, y, rng, **dict(WALL, albedo=0.50, angle=0.0, skew=0.03, cross=0.35, groove=0.012, bevel=0.010, joint=0.018, spacing=0.05, rough=0.004, lift=0.002))
        q.more[:, 1] = tint
        out.append(q)
    return out


def door(kind="wood"):
    """A stone frame with a pointed arch, and two leaves that open. The leaves turn about their outer edges."""
    w, spring, radius = 0.34, 0.60, 0.62
    tip = spring + math.sqrt(radius**2 - (radius - w) ** 2)
    k = dict(WALL, spacing=0.05)
    frame = []
    for s in (-1, 1):
        a, b = (-0.5, -w) if s < 0 else (w, 0.5)
        for y0, y1 in ((0, 0.22), (0.22, 0.42), (0.42, spring)):
            frame.append(block(SOUTH(0.17), a, b, y0, y1, rng, **dict(k, albedo=0.56)))
            frame.append(block(flat((s * w, 0, 0), (0, 0, 1), (0, 1, 0), (-s, 0, 0)), -0.17, 0.17, y0, y1, rng, **dict(k, albedo=0.32)))
    frame += arch_ring(w, spring, radius, 0.13, 0.12, 0.05, stones=5, albedo=0.66)
    # the stone above the arch, stepped like a gable
    for y0, y1, half in ((spring, 0.80, 0.5), (0.80, 1.0, 0.44), (1.0, 1.17, 0.32), (1.17, 1.30, 0.19)):
        edge = reach(w + 0.10, spring, radius + 0.10, 0.5 * (y0 + y1))
        for a, b in ((-half, -edge), (edge, half)) if edge > 0.02 else ((-half, half),):
            if b - a > 0.05:
                frame.append(block(SOUTH(0.12), a, b, y0, y1, rng, **dict(k, albedo=0.46)))
        over = reach(w, spring, radius, y1)  # the tops of the steps leave the opening free
        for a, b in ((-half, -over), (over, half)) if over > 0.02 else ((-half, half),):
            if b - a > 0.05:
                frame.append(block(flat((0, y1, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), a, b, -0.12, 0.12, rng, **dict(k, albedo=0.58, angle=0.4, groove=0.008, bevel=0.012)))
        frame.append(block(EAST(half), -0.12, 0.12, y0, y1, rng, **dict(k, albedo=0.40)))
    knob = lathe([(0.0, 0.14), (0.028, 0.115), (0.040, 0.08), (0.028, 0.045), (0.018, 0.03), (0.03, 0.0)][::-1], 10, albedo=0.7)
    frame.append(knob.moved((0, 1.30, 0)))
    PIECES["doorframe"] = merge(frame)

    top = lambda x: spring + math.sqrt(max(radius**2 - (radius - w + abs(x)) ** 2, 0)) - 0.005
    for s, name in ((-1, "leafL"), (1, "leafR")):
        hinge = s * w
        a, b = (-w, -0.006) if s < 0 else (0.006, w)
        leaf = planks(a, b, 0.012, None, 0.035, 3, 0.75, top=top)
        for y in (0.13, 0.36, 0.59):  # iron bands, with nails
            half = box((a, y, 0.035), (b, y + 0.055, 0.052), albedo=0.10, bevel=0.006)
            nails = [lathe([(0.016, 0.0), (0.012, 0.010), (0.0, 0.014)], 6, albedo=0.8, shine=0.6).moved((x, y + 0.028, 0.050), tip=90) for x in np.linspace(a + 0.04, b - 0.04, 4)]
            leaf += [half] + nails
        edge = 0.006 * s
        leaf.append(box((min(edge, 0) if s > 0 else -0.012, 0.012, -0.035), (0.012 if s > 0 else 0.0, 0.80, 0.03), albedo=0.25))
        leaf.append(box((min(a, b), 0.012, -0.035), (max(a, b), 0.62, 0.0), albedo=0.12))
        # half of the round lock plate, in the colour of the key
        th = np.linspace(-math.pi / 2, math.pi / 2, 13) if s > 0 else np.linspace(math.pi / 2, 1.5 * math.pi, 13)
        pts = np.concatenate([[[0, 0, 0]], np.stack([np.cos(th), np.sin(th), 0 * th], 1)]) * 0.105 + [0.004 * s, 0.475, 0.060]
        plate = Part(pts, [[0, i, i + 1] for i in range(1, 13)], pts[:, :2] @ [[0.8, -0.6], [0.6, 0.8]], mat4(14, 0.85, 0.2, 0.8))
        plate.more[:, 1], plate.more[:, 2] = 1.0, 0.8
        rim = tube(np.stack([0.105 * np.cos(th) + 0.004 * s, 0.105 * np.sin(th) + 0.475, 0 * th + 0.060], 1), 0.013, 6, albedo=0.9, tint=1.0, shine=0.8)
        ring = tube([[0.055 * s + 0.030 * math.cos(t), 0.455 + 0.036 * math.sin(t), 0.075] for t in np.linspace(0, 2 * math.pi, 14)[:-1]], 0.008, 6, albedo=0.12, closed=True)
        leaf += [plate, rim, ring]
        PIECES[name] = merge(leaf).moved((-hinge, 0, 0))


def portcullis():
    """The iron gate of the entrance: it goes up."""
    w, spring, radius = 0.40, 0.92, 0.66
    k = dict(WALL, spacing=0.05)
    frame = []
    for s in (-1, 1):
        a, b = (-0.62, -w) if s < 0 else (w, 0.62)
        ys = [0, 0.24, 0.47, 0.70, spring]
        for y0, y1 in zip(ys, ys[1:]):
            frame.append(block(SOUTH(0.30), a, b, y0, y1, rng, **dict(k, albedo=0.56)))
            frame.append(block(flat((s * w, 0, 0), (0, 0, 1), (0, 1, 0), (-s, 0, 0)), -0.30, 0.30, y0, y1, rng, **dict(k, albedo=0.30)))
            frame.append(block(EAST(b if s > 0 else a), -0.30, 0.30, y0, y1, rng, **dict(k, albedo=0.44))) if s > 0 else None
    frame += arch_ring(w, spring, radius, 0.13, 0.25, 0.05, stones=5, albedo=0.68)
    for y0, y1, half in ((spring, 1.12, 0.62), (1.12, 1.32, 0.62), (1.32, 1.50, 0.62)):
        edge = reach(w + 0.10, spring, radius + 0.10, 0.5 * (y0 + y1))
        for a, b in ((-half, -edge), (edge, half)) if edge > 0.02 else ((-half, half),):
            frame += course(SOUTH(0.25), a, b, y0, y1, 0.4, rng, **dict(k, albedo=0.48))
        frame.append(block(EAST(half), -0.25, 0.25, y0, y1, rng, **dict(k, albedo=0.42)))
    frame += course(flat((0, 1.56, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.66, 0.66, -0.29, 0.29, 0.44, rng, **dict(k, albedo=0.60, angle=0.4, groove=0.010))
    frame += course(SOUTH(0.29), -0.66, 0.66, 1.49, 1.56, 0.44, rng, **dict(k, albedo=0.55, groove=0.010, bevel=0.010))
    frame.append(block(EAST(0.66), -0.29, 0.29, 1.49, 1.56, rng, **dict(k, albedo=0.5, groove=0.010, bevel=0.010)))
    for x in (-0.55, -0.185, 0.185, 0.55):  # battlements
        frame.append(block(SOUTH(0.28), x - 0.10, x + 0.10, 1.56, 1.72, rng, **dict(k, albedo=0.50)))
        frame.append(block(EAST(x + 0.10), -0.28, 0.28, 1.56, 1.72, rng, **dict(k, albedo=0.36)))
        frame.append(block(flat((x, 1.72, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.10, 0.10, -0.28, 0.28, rng, **dict(k, albedo=0.62, angle=0.4, groove=0.010)))
    PIECES["gateframe"] = merge(frame)
    bars = []
    for x in np.linspace(-0.33, 0.33, 6):
        tip = spring + math.sqrt(max(radius**2 - (radius - w + abs(x)) ** 2, 0))
        bars.append(tube([[x, 0.10, 0], [x, 0.4, 0], [x, 0.8, 0], [x, tip, 0]], 0.021, 8, albedo=0.55, shine=0.5))
        bars.append(lathe([(0.021, 0.10), (0.030, 0.085), (0.0, 0.0)][::-1], 8, albedo=0.7, shine=0.5).moved((x, 0.0, 0)))
    for y in (0.24, 0.50, 0.76, 1.02):
        half = reach(w, spring, radius, y)
        bars.append(box((-half, y, -0.018), (half, y + 0.045, 0.030), albedo=0.42, shine=0.3))
        for x in np.linspace(-0.33, 0.33, 6):
            if abs(x) < half:
                bars.append(lathe([(0.017, 0.0), (0.012, 0.010), (0.0, 0.014)], 6, albedo=0.85, shine=0.6).moved((x, y + 0.022, 0.030), tip=90))
    PIECES["gatebars"] = merge(bars)
    # the dark behind an opening
    PIECES["dark"] = Part([[-0.5, 0, 0], [0.5, 0, 0], [0.5, 1.5, 0], [-0.5, 1.5, 0]], [[0, 1, 2], [0, 2, 3]], np.zeros((4, 2)), mat4(4, 0.0))


# ---------------------------------------------------------------- stairs


def stairs():
    k = dict(WALL, spacing=0.05)
    n = 6
    up = []  # they rise away from you, into the wall
    for i in range(n):
        y, z0, z1 = 0.155 * (i + 1), 0.5 - i / n, 0.5 - (i + 1) / n
        up.append(block(flat((0, y, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.42, 0.42, z1, z0 + 0.02, rng, **dict(k, albedo=0.68, angle=0.12, groove=0.010, bevel=0.014)))
        up.append(block(SOUTH(z0), -0.42, 0.42, y - 0.155, y, rng, **dict(k, albedo=0.36, angle=1.2, groove=0.010, bevel=0.012)))
        for s in (-1, 1):  # the walls beside them climb along
            h = y + 0.13
            up.append(block(flat((s * 0.46, h, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.055, 0.055, z1, z0, rng, **dict(k, albedo=0.6, groove=0.008, bevel=0.010)))
            up.append(block(EAST(0.515 if s > 0 else -0.405), -z0, -z1, 0, h, rng, **dict(k, albedo=0.38)))
            up.append(block(flat((s * 0.46, 0, z0), (1, 0, 0), (0, 1, 0), (0, 0, 1)), -0.055, 0.055, max(h - 0.155, 0), h, rng, **dict(k, albedo=0.5, groove=0.006, bevel=0.010)))
    PIECES["stairsup"] = merge(up)
    down = []  # they sink towards you, into the ground
    for i in range(n):
        y, z0, z1 = -0.13 * (i + 0.35), -0.40 + 0.8 * i / n, -0.40 + 0.8 * (i + 1) / n
        fade = 1 - 0.13 * i
        down.append(block(flat((0, y, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -0.40, 0.40, z0, z1, rng, **dict(k, albedo=0.62 * fade, angle=0.12, groove=0.010, bevel=0.014)))
        down.append(block(SOUTH(z1), -0.40, 0.40, y - 0.13, y, rng, **dict(k, albedo=0.28 * fade, angle=1.2, groove=0.008, bevel=0.010)))
    for y0, y1, a in ((-0.34, 0.0, 0.36), (-0.72, -0.34, 0.20)):
        down += course(EAST(-0.40), -0.40, 0.40, y0, y1, 0.4, rng, **dict(k, albedo=a))
        down += course(SOUTH(-0.40), -0.40, 0.40, y0, y1, 0.4, rng, **dict(k, albedo=a))
    q = np.array([[-0.4, -0.86, -0.4], [0.4, -0.86, -0.4], [0.4, -0.86, 0.4], [-0.4, -0.86, 0.4]])
    down.append(Part(q, [[0, 2, 1], [0, 3, 2]], q[:, [0, 2]], mat4(4, 0.02)))
    rim = [(-0.5, 0.5, -0.5, -0.40), (-0.5, 0.5, 0.40, 0.5), (-0.5, -0.40, -0.40, 0.40), (0.40, 0.5, -0.40, 0.40)]
    for a0, a1, b0, b1 in rim:  # a kerb round the hole
        down.append(block(UP(0.035), a0, a1, b0, b1, rng, **dict(k, albedo=0.66, angle=-SLANT, groove=0.022, bevel=0.012)))
    down.append(block(SOUTH(0.5), -0.5, 0.5, 0, 0.035, rng, **dict(k, albedo=0.4, groove=0.004, bevel=0.006)))
    down.append(block(EAST(0.5), -0.5, 0.5, 0, 0.035, rng, **dict(k, albedo=0.4, groove=0.004, bevel=0.006)))
    PIECES["stairsdown"] = merge(down)


# ---------------------------------------------------------------- lights


def lights():
    iron = dict(albedo=0.30, shine=0.4)
    arm = [[0, 0.94, 0.0], [0, 0.90, 0.07], [0, 0.93, 0.14], [0, 1.03, 0.165]]
    plate = lathe([(0.052, 0), (0.052, 0.012), (0.036, 0.020), (0.0, 0.022)], 10, **iron).moved((0, 0.94, 0.0), tip=90)
    ring = tube([[0.045 * math.cos(t), 1.12, 0.165 + 0.045 * math.sin(t)] for t in np.linspace(0, 2 * math.pi, 13)[:-1]], 0.009, 6, closed=True, **iron)
    stick = lathe([(0.020, 0.93), (0.024, 1.0), (0.034, 1.16), (0.042, 1.22), (0.030, 1.25), (0.0, 1.25)], 9, albedo=0.55, cross=0.5, dent=0.01, seed=5).moved((0, 0, 0.165))
    PIECES["torch"] = merge([tube(arm, 0.013, 7, **iron), plate, ring, stick])
    for i, set_ in enumerate((((0, 0, 0.16, 0.042), (0.085, 0.02, 0.10, 0.038), (-0.07, 0.05, 0.075, 0.040), (0.02, -0.085, 0.12, 0.034), (0.03, 0.095, 0.05, 0.036)),
                              ((0, 0, 0.11, 0.044), (-0.08, -0.03, 0.17, 0.036), (0.075, 0.05, 0.06, 0.040)))):
        wax = []
        for x, z, h, r in set_:
            wax.append(lathe([(r * 1.75, 0.0), (r * 1.55, 0.010), (r * 1.12, 0.022), (r, 0.04), (r * 0.97, 0.6 * h), (r, h - 0.012), (r * 0.82, h), (0.0, h - 0.012)], 11, albedo=0.92, cross=0.3, dent=0.010, seed=7 + i).moved((x, 0, z)))
            wax.append(tube([[x, h - 0.012, z], [x + 0.004, h + 0.018, z]], 0.0045, 5, albedo=0.02))
        PIECES[f"candles{i}"] = merge(wax)
    legs = []
    for t in (0.5, 2.6, 4.7):
        c, s = math.cos(t), math.sin(t)
        legs.append(tube([[0.17 * c, 0, 0.17 * s], [0.13 * c, 0.05, 0.13 * s], [0.045 * c, 0.24, 0.045 * s], [0.055 * c, 0.42, 0.055 * s], [0.12 * c, 0.52, 0.12 * s]], 0.014, 7, **iron))
    bowl = lathe([(0.0, 0.44), (0.06, 0.445), (0.12, 0.475), (0.165, 0.53), (0.185, 0.60), (0.200, 0.605), (0.200, 0.625), (0.175, 0.62), (0.15, 0.575), (0.0, 0.565)], 18, albedo=0.40, shine=0.5)
    ring = tube([[0.052 * math.cos(t), 0.24, 0.052 * math.sin(t)] for t in np.linspace(0, 2 * math.pi, 13)[:-1]], 0.010, 6, closed=True, **iron)
    coal = [soup(*lump(0.045, 11 + i), axis=(0.3, 1, 0.2), albedo=0.10, faceted=True).moved((0.09 * math.cos(2.4 * i) * (i > 0), 0.60, 0.09 * math.sin(2.4 * i) * (i > 0)), turn=40 * i) for i in range(6)]
    PIECES["brazier"] = merge(legs + [bowl, ring] + coal)


def rubble():
    for i in range(2):
        r = np.random.default_rng(90 + i)
        parts = []
        for j in range(9):
            a, d = r.uniform(0, 2 * math.pi), 0.20 * math.sqrt(r.uniform())
            s = r.uniform(0.022, 0.060) * (1.35 - 2.2 * d)
            parts.append(soup(*lump(s, 20 + 9 * i + j), axis=r.normal(size=3) + [0, 1, 0], albedo=r.uniform(0.35, 0.6), cross=0.7, seed=r.uniform(), faceted=True).moved((d * math.cos(a), 0.45 * s, d * math.sin(a)), turn=r.uniform(0, 360)))
        PIECES[f"rubble{i}"] = merge(parts)


# ---------------------------------------------------------------- things to pick up


def things():
    # a key, standing on its bit
    metal = dict(albedo=0.88, cross=0.25, shine=1.0, tint=1.0)
    bow = [[0.115 * math.cos(t), 0.50 + 0.105 * math.sin(t), 0] for t in np.linspace(0, 2 * math.pi, 25)[:-1]]
    parts = [tube(bow, 0.026, 9, closed=True, **metal)]
    for t in (90, 210, 330):  # three small rings inside it
        c, s = 0.052 * math.cos(math.radians(t)), 0.052 * math.sin(math.radians(t))
        parts.append(tube([[c + 0.034 * math.cos(a), 0.50 + s + 0.034 * math.sin(a), 0] for a in np.linspace(0, 2 * math.pi, 13)[:-1]], 0.012, 7, closed=True, **metal))
    parts.append(lathe([(0.022, 0.0), (0.022, 0.27), (0.040, 0.29), (0.040, 0.315), (0.026, 0.33), (0.044, 0.35), (0.036, 0.385), (0.0, 0.40)], 12, albedo=0.88, cross=0.25, shine=1.0, tint=1.0))
    b = dict(albedo=0.86, tint=1.0, shine=1.0, bevel=0.008)
    parts += [box((0.015, 0.02, -0.018), (0.125, 0.065, 0.018), **b), box((0.015, 0.105, -0.018), (0.105, 0.150, 0.018), **b), box((0.085, 0.065, -0.018), (0.125, 0.085, 0.018), **b)]
    PIECES["key"] = merge(parts)

    # a cut stone on its point: every face has lines of its own
    ring = lambda r, y, n=6: [[r * math.cos(2 * math.pi * (i + 0.5) / n), y, r * math.sin(2 * math.pi * (i + 0.5) / n)] for i in range(n)]
    girdle, table, parts, r = ring(0.185, 0.27), ring(0.115, 0.385), [], np.random.default_rng(12)
    for i in range(6):
        j = (i + 1) % 6
        for quad, light in (([[0, 0, 0], girdle[i], girdle[j]], r.uniform(0.40, 0.95)), ([girdle[i], table[i], table[j], girdle[j]], r.uniform(0.55, 1.0))):
            q = np.array(quad)
            n = np.cross(q[1] - q[0], q[2] - q[0])
            q = q if (n * (q.mean(0) - [0, 0.2, 0])).sum() > 0 else q[::-1]
            along = q[1] - q[0]
            parts.append(soup(q, [[0, 1, 2]] + ([[0, 2, 3]] if len(q) == 4 else []), axis=along + 0.35 * np.array([0.3, 1, 0.2]), albedo=light, cross=0.12, tint=1.0, shine=1.0, seed=r.uniform()))
    parts.append(soup(np.array(table)[::-1], [[0, i, i + 1] for i in range(1, 5)], axis=(1, 0, -0.4), albedo=1.0, cross=0.1, tint=0.8, shine=1.0, seed=0.3))
    PIECES["gem"] = merge(parts)

    # a round flask with a long neck, half full
    glass = dict(albedo=0.62, cross=0.25, shine=1.0)
    PIECES["potion"] = merge([
        lathe([(0.0, 0.0), (0.075, 0.004), (0.120, 0.045), (0.138, 0.095), (0.134, 0.135), (0.112, 0.190)], 20, albedo=0.72, cross=0.2, tint=1.0, shine=1.0),
        lathe([(0.112, 0.190), (0.070, 0.225), (0.044, 0.250), (0.040, 0.330), (0.040, 0.360), (0.058, 0.372), (0.058, 0.388), (0.040, 0.394)], 20, tint=0.12, **glass),
        lathe([(0.038, 0.380), (0.042, 0.425), (0.030, 0.440), (0.0, 0.442)], 12, albedo=0.30, cross=0.6, dent=0.01, seed=2),
        tube([[0.047 * math.cos(t), 0.262 + 0.004 * math.sin(2 * t), 0.047 * math.sin(t)] for t in np.linspace(0, 2 * math.pi, 15)[:-1]], 0.009, 6, albedo=0.12, closed=True)])


    PIECES["chip"] = soup(*lump(0.5, 5), axis=(0.3, 1, 0.2), albedo=0.75, cross=0.3, faceted=True, tint=1.0)  # flies about when something is hit


# ---------------------------------------------------------------- the panel at the bottom of the page


def panel():
    """Faces you. One unit is 100 pixels of the page; the middle of its lower edge is at 0, 0."""
    k = dict(WALL, spacing=0.10, albedo=0.40, bevel=0.022, groove=0.03, joint=0.036)
    out = []
    for i, (y0, y1) in enumerate(((-0.12, 0.42), (0.42, 0.88), (0.88, 1.26))):
        out += course(SOUTH(), -9.6, 9.6, y0, y1, 0.95, rng, **k)
    top = dict(k, albedo=0.62, groove=0.016, bevel=0.018, joint=0.02)
    out += course(SOUTH(0.10), -9.6, 9.6, 1.26, 1.40, 1.4, rng, **top)
    out += course(flat((0, 1.40, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0)), -9.6, 9.6, -0.25, 0.10, 1.4, rng, **dict(top, albedo=0.70, angle=0.3))
    # the board for the words, sunk into the stone, with a moulding round it
    w, lo, hi = 2.98, 0.15, 1.13
    out.append(Part([[-w, lo, 0.07], [w, lo, 0.07], [w, hi, 0.07], [-w, hi, 0.07]], [[0, 1, 2], [0, 2, 3]], np.zeros((4, 2)), mat4(4, 0.0)))
    m = dict(k, albedo=0.66, spacing=0.09, groove=0.012, bevel=0.024, joint=0.014)
    out += course(SOUTH(0.13), -w - 0.09, w + 0.09, hi, hi + 0.085, 1.5, rng, **m) + course(SOUTH(0.13), -w - 0.09, w + 0.09, lo - 0.085, lo, 1.5, rng, **m)
    out += [block(SOUTH(0.13), s * (w + 0.045) - 0.045, s * (w + 0.045) + 0.045, lo, hi, rng, **m) for s in (-1, 1)]
    PIECES["panel"] = merge(out)
    # the iron ring that holds a globe, with four claws
    ring = lathe([(0.735, 0.0), (0.735, 0.10), (0.70, 0.145), (0.665, 0.16), (0.635, 0.145), (0.62, 0.10)], 48, albedo=0.50, shine=0.7, cross=0.3).moved(tip=90)
    outer = lathe([(0.86, 0.0), (0.855, 0.05), (0.82, 0.075), (0.78, 0.07), (0.735, 0.045)], 48, albedo=0.58, cross=0.6).moved(tip=90)
    claws = []
    for t in (45, 135, 225, 315):
        c, s = math.cos(math.radians(t)), math.sin(math.radians(t))
        claws.append(tube([[0.80 * c, 0.80 * s, 0.06], [0.74 * c, 0.74 * s, 0.20], [0.64 * c, 0.64 * s, 0.26], [0.545 * c, 0.545 * s, 0.235]], [0.060, 0.055, 0.040, 0.012], 9, albedo=0.55, shine=0.7))
    PIECES["globe"] = merge([outer, ring] + claws)


# ---------------------------------------------------------------- his sword and shield


def arms():
    """The blade points up (+y) from the middle of the grip; the shield faces +z and is held at its middle."""
    n = 14
    y = np.linspace(0, 1, n)
    half = 0.034 * (1 - 0.25 * y) * np.where(y > 0.9, (1 - y) / 0.1, 1)
    pts, tri = [], []
    for k, (t, h) in enumerate(zip(y, half)):
        Y = 0.085 + 0.66 * t
        pts += [[-h, Y, 0], [0, Y, 0.010 * (1 - 0.4 * t)], [h, Y, 0], [0, Y, -0.010 * (1 - 0.4 * t)]]
        if k:
            for a in range(4):
                p, q, r, s = 4 * (k - 1) + a, 4 * (k - 1) + (a + 1) % 4, 4 * k + a, 4 * k + (a + 1) % 4
                tri += [[p, q, s], [p, s, r]]
    pts, tri = np.array(pts), np.array(tri)
    four = pts[tri].reshape(-1, 3)  # every side of the blade is flat
    blade = Part(four, np.arange(len(four)).reshape(-1, 3), np.stack([four[:, 0] + 0.35 * four[:, 1], four[:, 1]], 1), mat4(len(four), 0.95, 0.1, 0.3))
    blade.more[:, 2], blade.more[:, 3] = 1.0, 0.93  # it gleams whichever way it is held
    c = np.cross(four[1::3] - four[::3], four[2::3] - four[::3])
    out = four[::3] * [1, 0, 1]
    if (c * out).sum() < 0:
        blade.tri = blade.tri[:, ::-1]
    iron = dict(albedo=0.75, shine=0.8)
    PIECES["sword"] = merge([blade, tube([[-0.13, 0.066, 0], [-0.10, 0.078, 0], [0, 0.080, 0], [0.10, 0.078, 0], [0.13, 0.066, 0]], [0.020, 0.014, 0.016, 0.014, 0.020], 8, **iron),
                             tube([[0, 0.08, 0], [0, 0.0, 0], [0, -0.085, 0]], 0.017, 8, albedo=0.10, cross=0.8),
                             lathe([(0.0, -0.032), (0.024, -0.022), (0.032, 0.0), (0.024, 0.022), (0.0, 0.032)], 10, **iron).moved((0, -0.11, 0))])

    # a pointed shield, bent about its upright axis, with a rim and a cross
    nu, nv = 25, 29
    U, V = np.meshgrid(np.linspace(-1, 1, nu), np.linspace(0, 1, nv), indexing="ij")
    wide = 0.215 * np.where(V < 0.38, 1.0, np.sqrt(np.maximum(1 - ((V - 0.38) / 0.62) ** 2.1, 0)))
    X, Y = U * wide, 0.25 - 0.56 * V - 0.030 * np.cos(U * math.pi / 2) * (1 - V) * 0
    bulge = 0.075 * (1 - (X / 0.23) ** 2)
    rim = np.minimum(1 - np.abs(U), np.minimum(V, 1 - V) * 2.6)
    edge = smooth(rim, 0.13, 0.07)
    cross = np.maximum(smooth(np.abs(X), 0.036, 0.026), smooth(np.abs(Y - 0.085), 0.036, 0.026)) * (1 - edge)
    Z = bulge + 0.012 * edge + 0.009 * cross
    P = np.stack([X, Y, Z], -1).reshape(-1, 3)
    m = mat4(P.shape[0], 0.52, 0.4, 0.55)
    m[:, 0] = (0.17 + 0.75 * edge + 0.80 * cross).ravel()
    front = Part(P, grid_tris(nu, nv, flip=True), np.stack([X * 0.35 + Y, X - 0.35 * Y], -1), m)
    front.more[:, 1], front.more[:, 2] = (0.9 * (1 - edge) * (1 - cross)).ravel(), (0.3 + 0.6 * edge).ravel()
    back = Part(P * [1, 1, 1] - [0, 0, 0.014], grid_tris(nu, nv), np.stack([X, Y], -1), mat4(P.shape[0], 0.20, 0.6, 0.2))
    boss = lathe([(0.052, 0.0), (0.046, 0.020), (0.026, 0.036), (0.0, 0.042)], 12, **iron).moved((0, 0.085, 0.082), tip=90)
    PIECES["shield"] = merge([front, back, boss])


# ---------------------------------------------------------------- the light around each piece


CACHE = os.path.join(HERE, "..", ".cache")


def key(p):
    return hashlib.sha1(p.pos.astype(np.float32).tobytes() + p.tri.astype(np.int32).tobytes()).hexdigest()[:20]


def bake():
    """Bakes the pieces that have changed since last time."""
    os.makedirs(CACHE, exist_ok=True)
    todo = {}
    for name, p in PIECES.items():
        at = os.path.join(CACHE, key(p) + ".npy")
        if os.path.exists(at):
            p.more[:, 0] = np.load(at)
        else:
            todo[name] = p
    print("baking", len(todo), "of", len(PIECES), "pieces")
    if todo:
        openness({n: (p.pos, p.tri) for n, p in todo.items()}, ground=lambda n: not n.startswith(("floor", "stairsdown", "foot", "core", "sword", "shield", "panel", "globe", "chip", "dark")), done=lambda n, v: (PIECES[n].more.__setitem__((slice(None), 0), v), np.save(os.path.join(CACHE, key(PIECES[n]) + ".npy"), v)))


floors()
low_walls()
tall_walls()
door()
portcullis()
stairs()
lights()
rubble()
things()
panel()
arms()
if "--quick" not in sys.argv:
    bake()
out = Glb()
for name, p in PIECES.items():
    out.mesh(name, p)
os.makedirs(os.path.dirname(OUT), exist_ok=True)
out.write(OUT)
for name, p in PIECES.items():
    print("  %-11s %6d points  %6d triangles  open %.2f" % (name, len(p.pos), len(p.tri), p.more[:, 0].mean()))
