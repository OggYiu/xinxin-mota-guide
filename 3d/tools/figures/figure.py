"""Turns a sculpture into a figure that the page can engrave and move.

  python figure.py hero sculpture.glb ../../models/hero.glb          (or 3d/tools/build.sh hero)

1. simplify.mjs picks a few thousand of its 1.5 million triangles.
2. The fine sculpture says where its ridges and creases are: ridges stay bare paper, creases stay ink.
3. The surface is divided into patches, one per plate, fold or muscle. Each gets lines in a direction of its own, as Doré cuts them.
4. Every point follows the joint it is nearest to. No joint is turned at rest, so the page can turn them in plain directions.
"""
import hashlib
import math
import os
import subprocess
import sys

import numpy as np
from scipy import sparse
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "kit")]
from kitlib import Glb, Part, fbm, vertex_normals  # noqa: E402
from sculpture import stand  # noqa: E402

CACHE = os.path.join(HERE, "..", ".cache")


def pair(name, *left, mid=0.0):
    """A joint on his left side, and the same one on his right."""
    x, y, z = left
    return {name + "L": (x, y, z), name + "R": (2 * mid - x, y, z)}


def body(mid, hips, spine, chest, neck, head, arm, fore, hand, leg, shin, foot, toe, tips, **more):
    """The joints of anybody with two arms and two legs: name -> (place, parent, where the bone ends)."""
    j = dict(hips=hips, spine=spine, chest=chest, neck=neck, head=head)
    for n, p in (("arm", arm), ("fore", fore), ("hand", hand), ("leg", leg), ("shin", shin), ("foot", foot), ("toe_", toe), ("tips_", tips)):
        j.update(pair(n, *p, mid=mid))
    parent = dict(hips=None, spine="hips", chest="spine", neck="chest", head="neck")
    end = dict(hips=spine, spine=chest, chest=neck, neck=head, head=(head[0], head[1] + 0.10, head[2] + 0.02))
    for s in "LR":
        parent.update({"arm" + s: "chest", "fore" + s: "arm" + s, "hand" + s: "fore" + s, "leg" + s: "hips", "shin" + s: "leg" + s, "foot" + s: "shin" + s})
        end.update({"arm" + s: j["fore" + s], "fore" + s: j["hand" + s], "hand" + s: j["tips_" + s], "leg" + s: j["shin" + s], "shin" + s: j["foot" + s], "foot" + s: j["toe_" + s]})
    out = {n: (j[n], parent[n], end[n]) for n in parent}
    out.update(more)
    return out


# ---------------------------------------------------------------- the figures
# reach: how thick each bone is, so that wide parts claim what is theirs. soft: how gently one joint passes into the next.
# look(tone, bone, p): how light the material is, how fine its lines, how much it shines, how much colour it takes, how much its
#   lines break, and which way they run: "round" the limb, "along" the strands or "over" the folds.


def hero_look(tone, bone, p):
    skin, dark = tone > 0.80, tone < 0.47
    head = np.isin(bone, ["head", "neck"])
    hair, metal = head & ~skin & (p[:, 1] > 1.17), ~skin & ~dark
    a = np.where(hair, 0.20, np.where(head, 0.92, np.where(dark, 0.25, 0.60)))
    fine = np.where(head, 1.0, np.where(dark, 0.95, 0.50))
    return a, fine, np.where(metal & ~head, 0.85, np.where(hair, 0.25, 0.05)), np.where(dark & ~head, 0.0, 0.0), np.where(metal, 0.25, 0.45), np.where(hair, "along", np.where(dark, "over", "round"))


def bone_look(tone, bone, p):
    cloth = tone < 0.45
    return np.where(cloth, 0.24, 0.86), np.where(cloth, 1.0, 0.75), np.zeros(len(tone)), np.zeros(len(tone)), np.where(cloth, 0.6, 0.35), np.where(cloth, "over", "round")


def zombie_look(tone, bone, p):
    dark = tone < 0.42
    hair = dark & np.isin(bone, ["head", "neck", "chest"])
    return np.where(dark, 0.20, 0.30 + 0.42 * tone), np.where(dark, 0.95, 0.85), np.where(hair, 0.15, 0.0), np.where(dark, 0.0, 0.35), np.where(dark, 0.6, 0.45), np.where(hair, "along", np.where(dark, "over", "round"))


def old_look(tone, bone, p):
    white, wood = tone > 0.62, (tone < 0.30) & (p[:, 2] > 0.2)
    beard = white & (p[:, 1] > 0.6)
    face = beard & (np.abs(p[:, 0] - 0.02) < 0.075) & (p[:, 1] > 1.06) & (p[:, 2] > -0.02)
    return np.where(beard, 0.92, np.where(wood, 0.22, 0.16 + 0.55 * tone)), np.where(beard, 1.0, 0.95), np.zeros(len(tone)), np.zeros(len(tone)), np.where(beard, 0.25, 0.5), np.where(beard & ~face, "along", np.where(face, "round", "over"))


def merchant_look(tone, bone, p):
    light = tone > 0.60
    return np.where(light, 0.85, 0.12 + 0.62 * tone), np.ones(len(tone)), np.zeros(len(tone)), np.zeros(len(tone)), np.where(light, 0.3, 0.55), np.where(np.isin(bone, ["hands", "head"]) & (p[:, 1] < 1.0), "round", "over")


def bat_look(tone, bone, p):
    wing = np.char.startswith(bone.astype(str), "wing")
    fur = ~wing & (tone < 0.5)
    return np.where(wing, 0.16 + 0.42 * tone, np.where(fur, 0.17, 0.62)), np.where(wing, 0.7, 1.0), np.zeros(len(tone)), np.where(wing | fur, 0.0, 0.4), np.where(fur, 0.55, 0.4), np.where(fur, "along", "round")


def slime_look(tone, bone, p):
    eye = (tone > 0.70) & (p[:, 1] > 0.24)
    near = np.minimum(np.linalg.norm(p - [-0.205, 0.09, 0.20], axis=1) / 0.115, np.linalg.norm(p - [0.255, 0.145, 0.15], axis=1) / 0.115)
    bone_ = (near < 1) & (tone > 0.60)  # the skull and the bone it has not quite swallowed
    return np.where(eye, 0.97, np.where(bone_, 0.9, 0.55)), np.where(eye | bone_, 1.0, 0.45), np.where(eye | bone_, 0.2, 1.0), np.where(eye | bone_, 0.0, 1.0), np.full(len(tone), 0.30), np.full(len(tone), "round")


FIGURES = {
    "hero": dict(high=1.36, triangles=15000, look=hero_look, patch=0.020, soft=3, joints=body(
        -0.008, hips=(0, 0.74, -0.045), spine=(0, 0.86, -0.045), chest=(0, 0.98, -0.05), neck=(0, 1.15, -0.055), head=(0, 1.20, -0.050),
        arm=(0.165, 1.08, -0.07), fore=(0.285, 0.915, -0.065), hand=(0.375, 0.79, -0.025), leg=(0.088, 0.68, -0.05), shin=(0.133, 0.42, -0.035), foot=(0.180, 0.10, -0.060), toe=(0.215, 0.02, 0.06), tips=(0.405, 0.70, -0.005)),
        reach=dict(hips=0.10, spine=0.10, chest=0.12, head=0.09, arm=0.075, fore=0.045, hand=0.045, leg=0.07, shin=0.05, foot=0.04), skirt=(0.565, 0.80)),
    "zombie": dict(high=1.36, triangles=14000, look=zombie_look, patch=0.017, soft=5, joints=body(
        -0.020, hips=(-0.015, 0.75, -0.055), spine=(-0.015, 0.88, -0.05), chest=(-0.012, 1.02, -0.03), neck=(-0.010, 1.15, 0.0), head=(-0.008, 1.21, 0.055),
        arm=(0.150, 1.16, 0.015), fore=(0.268, 0.95, -0.015), hand=(0.378, 0.785, 0.080), leg=(0.075, 0.71, -0.035), shin=(0.133, 0.44, 0.015), foot=(0.178, 0.11, -0.050), toe=(0.21, 0.015, 0.09), tips=(0.415, 0.69, 0.13),
        jaw=((-0.008, 1.175, 0.085), "head", (-0.008, 1.14, 0.17)), clawL=((0.415, 0.69, 0.125), "handL", (0.44, 0.57, 0.15)), clawR=((-0.455, 0.69, 0.125), "handR", (-0.48, 0.57, 0.15))),
        reach=dict(hips=0.08, spine=0.07, chest=0.10, head=0.09, jaw=0.035, arm=0.035, fore=0.03, hand=0.035, claw=0.05, leg=0.05, shin=0.045, foot=0.03), skirt=(0.30, 0.72)),
    "oldman": dict(high=1.22, triangles=12000, look=old_look, patch=0.022, soft=8, joints=dict(
        base=((0.02, 0.10, -0.03), None, (0.02, 0.55, -0.05)), spine=((0.02, 0.62, -0.06), "base", (0.02, 0.80, -0.05)), chest=((0.02, 0.82, -0.05), "spine", (0.02, 0.96, -0.05)),
        head=((0.02, 1.02, -0.02), "chest", (0.02, 1.16, 0.0)), beard=((0.02, 1.02, 0.09), "head", (0.02, 0.80, 0.14)), staff=((0.02, 0.0, 0.28), None, (0.02, 0.92, 0.28))),
        reach=dict(base=0.22, spine=0.17, chest=0.17, head=0.10, beard=0.06, staff=0.05)),
    "merchant": dict(high=1.18, triangles=12000, look=merchant_look, patch=0.024, soft=8, joints=dict(
        base=((-0.03, 0.06, 0.0), None, (-0.03, 0.30, 0.0)), spine=((-0.03, 0.38, 0.0), "base", (-0.03, 0.55, 0.02)), chest=((-0.03, 0.64, -0.02), "spine", (-0.03, 0.76, -0.02)),
        head=((-0.03, 0.83, 0.0), "chest", (-0.03, 1.05, -0.02)), hands=((-0.03, 0.62, 0.10), "chest", (-0.03, 0.69, 0.27)), sack=((0.18, 0.84, -0.12), "chest", (0.27, 0.58, -0.20)), keys=((0.09, 0.46, 0.18), "spine", (0.10, 0.26, 0.20))),
        reach=dict(base=0.18, spine=0.20, chest=0.17, head=0.16, hands=0.07, sack=0.15, keys=0.045)),
    "bat": dict(high=0.62, triangles=9000, look=bat_look, patch=0.011, soft=3, joints=dict(
        body=((0, 0.25, -0.02), None, (0, 0.18, 0.0)), head=((0, 0.36, 0.01), "body", (0, 0.42, 0.07)), jaw=((0, 0.355, 0.05), "head", (0, 0.30, 0.12)),
        earL=((0.07, 0.42, -0.02), "head", (0.14, 0.57, -0.05)), earR=((-0.07, 0.42, -0.02), "head", (-0.14, 0.57, -0.05)),
        wingL=((0.115, 0.33, -0.078), "body", (0.255, 0.40, -0.078)), wingR=((-0.115, 0.33, -0.078), "body", (-0.255, 0.40, -0.078)),
        wing2L=((0.27, 0.43, -0.075), "wingL", (0.55, 0.28, -0.075)), wing2R=((-0.27, 0.43, -0.075), "wingR", (-0.55, 0.28, -0.075)),
        footL=((0.055, 0.10, -0.055), "body", (0.055, 0.02, -0.01)), footR=((-0.055, 0.10, -0.055), "body", (-0.055, 0.02, -0.01))),
        reach=dict(body=0.13, head=0.09, jaw=0.03, ear=0.05, wing=0.02, wing2=0.03, foot=0.025), sheets=("wing", "wing2")),
    "slime": dict(high=0.56, triangles=9000, look=slime_look, patch=0.030, soft=6, joints=dict(
        base=((0, 0.0, 0), None, (0, 0.10, 0)), top=((0, 0.16, 0), "base", (0, 0.42, 0))), reach=dict(base=0.30, top=0.24)),
    "skeleton": dict(high=1.34, triangles=14000, look=bone_look, patch=0.016, soft=0, rigid=True, joints=body(
        -0.005, hips=(0, 0.72, -0.09), spine=(0, 0.80, -0.11), chest=(0, 0.93, -0.09), neck=(0, 1.11, -0.11), head=(0, 1.19, -0.07),
        arm=(0.157, 1.045, -0.080), fore=(0.255, 0.89, -0.070), hand=(0.382, 0.75, -0.030), leg=(0.112, 0.65, -0.045), shin=(0.152, 0.43, -0.025), foot=(0.198, 0.13, -0.060), toe=(0.25, 0.02, 0.08), tips=(0.415, 0.67, 0.0),
        jaw=((0, 1.185, -0.045), "head", (0, 1.13, 0.02)), clawL=((0.415, 0.665, 0.0), "handL", (0.44, 0.57, 0.03)), clawR=((-0.425, 0.665, 0.0), "handR", (-0.45, 0.57, 0.03))),
        reach=dict(hips=0.08, spine=0.03, chest=0.14, neck=0.03, head=0.09, jaw=0.030, arm=0.03, fore=0.03, hand=0.035, claw=0.06, leg=0.035, shin=0.035, foot=0.04), rags="hips"),
}


# ---------------------------------------------------------------- steps


def neighbours(n, tri):
    e = np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    m = sparse.coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)).tocsr()
    m = m + m.T
    m.data[:] = 1
    deg = np.maximum(np.asarray(m.sum(1)).ravel(), 1)
    return m, sparse.diags(1 / deg) @ m


def relief(pos, nor, tri, wide):
    """How far each point of the fine sculpture stands out from (+) or lies below (-) its surroundings, in multiples of the usual."""
    used = np.unique(tri)
    back = np.zeros(len(pos), np.int64)
    back[used] = np.arange(len(used))
    p, n, t = pos[used], nor[used], back[tri]
    _, mean = neighbours(len(p), t)
    edge = np.median(np.linalg.norm(p[t[:, 0]] - p[t[:, 1]], axis=1))
    out = np.zeros(len(pos))
    s = p.copy()
    for _ in range(int(min(max((wide / edge) ** 2, 4), 140))):
        s = 0.4 * s + 0.6 * (mean @ s)
    h = ((p - s) * n).sum(1)
    for _ in range(2):
        h = 0.5 * h + 0.5 * (mean @ h)
    out[used] = h / max(np.percentile(np.abs(h), 80), 1e-9)
    return out


def claims(p, joints, reach, sheets=()):
    """For every point, the joint it belongs to."""
    names, best = list(joints), []
    for n in names:
        a, b = np.array(joints[n][0], float), np.array(joints[n][2], float)
        r = next((reach[k] for k in sorted(reach, key=len, reverse=True) if n.startswith(k)), 0.05)
        t = np.clip(((p - a) @ (b - a)) / max((b - a) @ (b - a), 1e-9), 0, 1)
        q = p - a - t[:, None] * (b - a)
        best.append(np.linalg.norm(q, axis=1) - r)
    return np.array(names), np.argmin(np.stack(best, 1), 1)


def patches(cen, nor, area, group, size, high, seed=7):
    """Divides the faces into plates and folds: neighbours that point the same way and belong together."""
    rng, label, k0 = np.random.default_rng(seed), np.zeros(len(cen), np.int64), 0
    for g in np.unique(group):
        at = np.where(group == g)[0]
        k = max(1, int(round(area[at].sum() / size)))
        f = np.concatenate([nor[at] * 0.62, cen[at] / math.sqrt(size) * 0.50], 1)
        c = [f[rng.integers(len(at))]]
        for _ in range(k - 1):  # start far apart
            d = cKDTree(np.array(c)).query(f)[0]
            c.append(f[rng.choice(len(at), p=d * d * area[at] / max((d * d * area[at]).sum(), 1e-12))] if (d * d * area[at]).sum() > 0 else f[0])
        c = np.array(c)
        for _ in range(25):
            l = cKDTree(c).query(f)[1]
            w = np.bincount(l, area[at], len(c))
            for d in range(6):
                c[:, d] = np.where(w > 0, np.bincount(l, area[at] * f[:, d], len(c)) / np.maximum(w, 1e-12), c[:, d])
        label[at] = l + k0
        k0 += len(c)
    return label


def smooth_labels(tri, label, group, rounds=6):
    """Takes the fringe off the borders between patches: a face joins the patch that most of its neighbours are in."""
    e = np.sort(np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]]), 1)
    f = np.tile(np.arange(len(tri)), 3)
    o = np.lexsort((e[:, 1], e[:, 0]))
    e, f = e[o], f[o]
    same = (e[1:] == e[:-1]).all(1)
    a, b = f[:-1][same], f[1:][same]
    near = [[] for _ in tri]
    for i, j in zip(a, b):
        near[i].append(j)
        near[j].append(i)
    for _ in range(rounds):
        new = label.copy()
        for i, js in enumerate(near):
            ls = [label[j] for j in js if group[j] == group[i]]
            if len(ls) > 1:
                m = max(set(ls), key=ls.count)
                if m != label[i] and ls.count(m) >= 2:
                    new[i] = m
        label = new
    return label


def build(name, src, dst):
    f = FIGURES[name]
    high, joints = f["high"], f["joints"]
    os.makedirs(CACHE, exist_ok=True)
    stamp = "%s-%d-%d-%d" % (name, os.path.getsize(src), int(os.path.getmtime(src)), f["triangles"])
    raw = os.path.join(CACHE, stamp + ".bin")
    if not os.path.exists(raw):
        subprocess.run(["node", os.path.join(HERE, "simplify.mjs"), src, raw, str(f["triangles"])], check=True)
    pos, nor, tone, full, keep = stand(raw, high, "middle" if name in ("bat", "slime") else "feet")
    h = relief(pos, nor, full, 0.013 * high)
    smooth = nor.copy()  # the way the fine surface points on average
    _, mean = neighbours(len(pos), full)
    for _ in range(3):
        smooth = mean @ smooth
    used, tri = np.unique(keep, return_inverse=True)
    tri = tri.reshape(-1, 3)
    p, n, t, h = pos[used], smooth[used], (mean @ (mean @ tone))[used], h[used]
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    big = np.linalg.norm(np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]]), axis=1)
    tri = tri[big > 1e-10]

    # joints and weights
    names, own = claims(p, joints, f["reach"])
    adj, mean = neighbours(len(p), tri)
    w = np.eye(len(names))[own]
    if f.get("skirt"):  # cloth round the hips goes with the thighs, but only partly
        lo, hi = f["skirt"]
        cloth = (t < 0.47) & (p[:, 1] > lo) & (p[:, 1] < hi) & (np.abs(p[:, 0]) < 0.24)
        hips, L, R = (list(names).index(k) for k in ("hips", "legL", "legR"))
        share = 0.62 * np.clip((hi - p[:, 1]) / (hi - lo) * 1.3, 0, 1)
        side = np.clip(0.5 + p[:, 0] / 0.10, 0, 1)
        soft = np.zeros_like(w)
        soft[:, hips], soft[:, L], soft[:, R] = 1 - share, share * side, share * (1 - side)
        w[cloth] = soft[cloth]
    if f.get("rags"):  # torn cloth hangs from one bone
        own = np.where(t < 0.45, list(names).index(f["rags"]), own)
        w = np.eye(len(names))[own]
    for _ in range(f["soft"]):
        w = 0.35 * w + 0.65 * (mean @ w)
    top4 = np.argsort(-w, 1)[:, :4]
    top4 = np.pad(top4, ((0, 0), (0, max(0, 4 - top4.shape[1]))))
    w4 = np.take_along_axis(w, top4, 1)
    if len(names) < 4:
        w4[:, len(names):] = 0
    w4 = np.where(w4 < 0.02, 0, w4)
    w4 /= np.maximum(w4.sum(1, keepdims=True), 1e-9)

    # patches, and the direction of their lines
    fa, fb, fc = p[tri[:, 0]], p[tri[:, 1]], p[tri[:, 2]]
    cross = np.cross(fb - fa, fc - fa)
    area = np.linalg.norm(cross, axis=1) / 2
    fn = n[tri].mean(1)
    fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-9)
    bone = names[own]
    albedo, fine, shine, tint, broken, way = f["look"](t, bone, p)
    kinds, kind = np.unique(way, return_inverse=True)
    fb_ = own[tri[:, 0]]
    if f.get("rigid"):  # every triangle belongs to one bone, so that they can come apart
        fb_ = np.array([max(set(x), key=list(x).count) for x in own[tri].tolist()])
    group = fb_ * 10 + kind[tri[:, 0]]
    cen = (fa + fb + fc) / 3
    label = smooth_labels(tri, patches(cen, fn, area, group, f["patch"], high), group)
    pair_, inv = np.unique(np.stack([tri.ravel(), np.repeat(label, 3)], 1), axis=0, return_inverse=True)
    vi, vl = pair_[:, 0], pair_[:, 1]
    tri2 = inv.reshape(-1, 3)
    line, seedof = np.zeros((len(vi), 2)), np.zeros(len(vi))
    rng = np.random.default_rng(3)
    for l in np.unique(vl):
        at, faces = vl == l, label == l
        m = (fn[faces] * area[faces, None]).sum(0)
        m /= max(np.linalg.norm(m), 1e-9)
        b = names[np.bincount(fb_[faces]).argmax()]
        axis = np.array(joints[b][2], float) - np.array(joints[b][0], float)
        k = kinds[np.bincount(group[faces] % 10).argmax()]
        T = np.eye(3) - np.outer(m, m)
        if k != "round":  # the direction in which the surface bends least is the way the strands or folds run
            d = (fn[faces] - m) @ T
            ev, vec = np.linalg.eigh((d * area[faces, None]).T @ d + 1e6 * np.outer(m, m) * 0 + 1e-9 * np.eye(3))
            cand = [vec[:, i] for i in np.argsort(ev) if abs(vec[:, i] @ m) < 0.8]
            axis = cand[0] if cand else axis
        axis = T @ axis
        if np.linalg.norm(axis) < 1e-3:
            axis = T @ np.array([0.3, 1, 0.2])
        axis /= np.linalg.norm(axis)
        side = np.cross(m, axis)
        if axis[1] < 0:
            axis, side = -axis, -side
        tilt = {"round": math.radians(28 + 16 * rng.uniform(-1, 1)), "over": math.radians(38 + 14 * rng.uniform(-1, 1)), "along": math.radians(90 + 10 * rng.uniform(-1, 1))}[k]
        if k == "over" and rng.uniform() < 0.35:
            tilt = -tilt
        across = axis * math.cos(tilt) + side * math.sin(tilt)  # u grows this way: the lines run at right angles to it
        q = p[vi[at]] - p[vi[at]].mean(0)
        line[at] = np.stack([q @ across + rng.uniform(0, 1), q @ np.cross(m, across) + rng.uniform(0, 1)], 1)
        seedof[at] = rng.uniform()

    if f.get("rigid"):
        of = np.zeros(vl.max() + 1, np.int64)
        of[label] = fb_
        top4, w4 = np.zeros((len(vi), 4), np.int64), np.tile([1.0, 0, 0, 0], (len(vi), 1))
        top4[:, 0] = of[vl]
    else:
        top4, w4 = top4[vi], w4[vi]
    if name == "skeleton":  # its skull also lies about in the niches
        at = np.isin(names[of], ["head", "jaw"])[vl]
        back = np.cumsum(at) - 1
        skull = (tri2[at[tri2].all(1)], at, back)

    # how open it is, from Blender
    k = hashlib.sha1(p.astype(np.float32).tobytes() + tri.astype(np.int32).tobytes()).hexdigest()[:20]
    baked = os.path.join(CACHE, k + ".npz")
    if not os.path.exists(baked):
        np.savez(baked + ".in.npz", pos_a=p, tri_a=tri)
        subprocess.run(["blender", "-b", "--factory-startup", "--python", os.path.join(HERE, "..", "kit", "bake.py"), "--", baked + ".in.npz", baked], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.remove(baked + ".in.npz")
    open_ = np.load(baked)["open_a"]
    crease, ridge = np.clip((-h - 0.55) / 1.9, 0, 1), np.clip((h - 0.75) / 1.8, 0, 1)
    a = albedo * (1 - 0.86 * crease)
    part = Part(p[vi], tri2, line, np.stack([a[vi], broken[vi], seedof, fine[vi]], 1), paper=(0.62 * ridge * np.clip(albedo * 1.6, 0, 1))[vi],
                more=np.stack([(np.clip(open_, 0, 1) ** 1.15 * (1 - 0.35 * crease))[vi], tint[vi], shine[vi], np.zeros(len(vi))], 1))
    g = Glb()
    places = np.array([joints[x][0] for x in names], float)
    parents = [list(names).index(joints[x][1]) if joints[x][1] else -1 for x in names]
    skin = g.skeleton([str(x) for x in names], parents, places)
    g.mesh(name, part, joints=top4, weights=w4, skin=skin, normals=n[vi], extras=dict(high=high, ends={str(x): [round(float(c), 4) for c in joints[x][2]] for x in names}))
    g.write(dst)
    if name == "skeleton":
        faces, at, back = skull
        s = Glb()
        q = part.pos[at] - [0, part.pos[at][:, 1].min(), -0.06]
        s.mesh("skull", Part(q, back[faces], line[at], part.mat[at], part.paper[at], part.more[at]), normals=n[vi][at])
        s.write(os.path.join(os.path.dirname(dst), "skull.glb"))
    print("  %s: %d patches, tone %.2f..%.2f" % (name, len(np.unique(vl)), *np.percentile(t, [2, 98])))


if __name__ == "__main__":
    build(*sys.argv[1:4])
