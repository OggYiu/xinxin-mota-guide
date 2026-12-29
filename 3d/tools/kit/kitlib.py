"""What every engraved surface needs, and how to build it. Grown out of tools/blender/engrave_lib.py in the make-me-sick project.

A point carries, besides its place and the way it faces:
  _LINE   (u, v) in tiles. u runs ACROSS the cut lines, v runs ALONG them.
  _GRAD   which way u grows over the surface, divided by GRAD_MAX. The fourth number is bare paper: a white strip along an edge.
  _MAT    (how light the material is, how much its lines break, a number of its own, how fine its lines are), each 0..1
  _MORE   (how open it is to the light around it, how much of the wash of colour it takes, how much it shines, how much it glows)

One unit is one tile of the map. x is right, y up, z towards the bottom of the map. The eye looks from the south-east and from
above, so only faces that point south (+z), east (+x) or up are ever seen.
"""
import json
import math
import struct

import numpy as np

GRAD_MAX = 1.6  # the same number is in js/glsl.js


# ---------------------------------------------------------------- noise


def _hash(ix, iy, iz, seed):
    h = (ix * 374761393 + iy * 668265263 + iz * 1440662683 + seed * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFFFFFF) / 4294967295.0


def noise(p, seed=0):
    """Smooth value noise in 0..1 for an array of 3D points."""
    p = np.asarray(p, float)
    i = np.floor(p).astype(np.int64)
    f = p - i
    f = f * f * (3 - 2 * f)
    out = np.zeros(p.shape[:-1])
    for dx in (0, 1):
        wx = f[..., 0] if dx else 1 - f[..., 0]
        for dy in (0, 1):
            wy = f[..., 1] if dy else 1 - f[..., 1]
            for dz in (0, 1):
                wz = f[..., 2] if dz else 1 - f[..., 2]
                out += wx * wy * wz * _hash(i[..., 0] + dx, i[..., 1] + dy, i[..., 2] + dz, seed)
    return out


def fbm(p, octaves=4, seed=0):
    p = np.asarray(p, float)
    amp, total, out = 0.5, 0.0, 0.0
    for o in range(octaves):
        out = out + amp * noise(p * 2**o + 17.3 * o, seed + o)
        total += amp
        amp *= 0.5
    return out / total


def smooth(x, a=0.0, b=1.0):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- parts


class Part:
    """A mesh with what the shader needs. Every array has one row per point."""

    def __init__(self, pos, tri, line, mat, paper=None, more=None):
        self.pos, self.tri = np.asarray(pos, float).reshape(-1, 3), np.asarray(tri, np.int64).reshape(-1, 3)
        n = len(self.pos)
        self.line, self.mat = np.asarray(line, float).reshape(n, 2), np.asarray(mat, float).reshape(n, 4)
        self.paper = np.zeros(n) if paper is None else np.asarray(paper, float).reshape(n)
        self.more = np.tile([1.0, 0, 0, 0], (n, 1)) if more is None else np.asarray(more, float).reshape(n, 4)

    def moved(self, by=(0, 0, 0), turn=0.0, scale=1.0, tip=0.0, roll=0.0):
        """Turned about the upright axis (degrees), tipped forward (about x) and rolled (about z), then moved."""
        c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        ry = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
        c, s = math.cos(math.radians(tip)), math.sin(math.radians(tip))
        rx = np.array([[1, 0, 0], [0, c, -s], [0, s, c]])
        c, s = math.cos(math.radians(roll)), math.sin(math.radians(roll))
        rz = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
        sc = np.broadcast_to(np.asarray(scale, float), 3)
        out = Part((self.pos * sc) @ (ry @ rx @ rz).T + np.asarray(by, float), self.tri, self.line * float(np.mean(sc)), self.mat.copy(), self.paper.copy(), self.more.copy())
        if np.prod(sc) < 0:
            out.tri = out.tri[:, ::-1]
        return out

    def set(self, albedo=None, tint=None, shine=None, glow=None, fine=None, times=None):
        if albedo is not None:
            self.mat[:, 0] = albedo
        if times is not None:
            self.mat[:, 0] *= times
        if fine is not None:
            self.mat[:, 3] = fine
        for k, v in ((1, tint), (2, shine), (3, glow)):
            if v is not None:
                self.more[:, k] = v
        return self


def merge(parts):
    parts = [q for p in parts for q in (p if isinstance(p, list) else [p])]
    off, tri = 0, []
    for p in parts:
        tri.append(p.tri + off)
        off += len(p.pos)
    cat = lambda k: np.concatenate([getattr(p, k) for p in parts])
    return Part(cat("pos"), np.concatenate(tri), cat("line"), cat("mat"), cat("paper"), cat("more"))


def vertex_normals(pos, tri):
    a, b, c = pos[tri[:, 0]], pos[tri[:, 1]], pos[tri[:, 2]]
    fn = np.cross(b - a, c - a)
    n = np.zeros_like(pos)
    for k in range(3):
        np.add.at(n, tri[:, k], fn)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def grid_tris(nu, nv, flip=False):
    i = np.arange(nu * nv).reshape(nu, nv)
    a, b, c, d = i[:-1, :-1].ravel(), i[1:, :-1].ravel(), i[1:, 1:].ravel(), i[:-1, 1:].ravel()
    t = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
    return t[:, ::-1] if flip else t


def mat4(n, albedo=0.5, cross=0.5, seed=0.5, fine=0.0):
    m = np.zeros((n, 4))
    m[:] = (albedo, cross, seed, fine)
    return m


# ---------------------------------------------------------------- stones


def flat(origin, a, b, n):
    """A plane to put stones on: a and b are its directions, n the side people see."""
    o, a, b, n = (np.asarray(v, float) for v in (origin, a, b, n))
    return lambda A, B: (o + A[..., None] * a + B[..., None] * b, np.broadcast_to(n, A.shape + (3,)))


SOUTH = lambda z=0.0: flat((0, 0, z), (1, 0, 0), (0, 1, 0), (0, 0, 1))
EAST = lambda x=0.0: flat((x, 0, 0), (0, 0, -1), (0, 1, 0), (1, 0, 0))
WEST = lambda x=0.0: flat((x, 0, 0), (0, 0, 1), (0, 1, 0), (-1, 0, 0))
UP = lambda y=0.0: flat((0, y, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0))


def block(surf, a0, a1, b0, b1, rng, angle=0.0, spacing=0.06, groove=0.024, bevel=0.016, rough=0.006, albedo=0.5, cross=0.6, fine=0.0,
          skew=0.12, joint=0.026, chips=1.0, crack=0.0, lift=0.006, edges=(1, 1, 1, 1), carve=None):
    """One dressed stone on a surface. surf(a, b) -> position, and the normal on the side people see. Lines run along b, turned by `angle`.

    edges: which of its four sides have a joint (a0, a1, b0, b1). carve(a, b) -> how deep something is cut into it, 0..1.
    """

    def axis(length):
        e = np.array([0, 0.45, 0.9, 1.5]) * bevel
        n = max(3, int(round((length - 4.4 * bevel) / spacing)) + 1)
        return np.concatenate([e, np.linspace(2.2 * bevel, length - 2.2 * bevel, n), (length - e)[::-1]])

    A, B = np.meshgrid(a0 + axis(a1 - a0), b0 + axis(b1 - b0), indexing="ij")
    P, N = surf(A, B)
    seed = int(rng.integers(1 << 20))
    far = 9.0
    da = np.minimum(A - a0 if edges[0] else far, a1 - A if edges[1] else far)
    db = np.minimum(B - b0 if edges[2] else far, b1 - B if edges[3] else far)
    d = np.minimum(da, db)
    chip = np.maximum(0, noise(P * 9.0, seed) - 0.62) * 0.09 * chips  # worn, broken edges
    edge = smooth(d - chip, 0, bevel)
    h = -groove * (1 - edge) + rng.uniform(-lift, lift)
    h = h + rough * 2.2 * (fbm(P * 4.1, 4, seed) - 0.5) + rough * 0.9 * (noise(P * 21.0, seed + 5) - 0.5)
    soot = np.minimum(smooth(da - chip, 0.08 * joint, 0.5 * joint), smooth(db - chip, 0.08 * joint, 0.5 * joint))
    if crack > 0:  # a dark, wandering line right across the stone
        t = (A - a0) / (a1 - a0)
        way = b0 + (b1 - b0) * (rng.uniform(0.25, 0.75) + rng.uniform(-0.35, 0.35) * (t - 0.5) + 0.34 * (noise(np.stack([t * 5, 0 * t, 0 * t], -1), seed + 2) - 0.5) + 0.10 * (noise(np.stack([t * 19, 0 * t, 0 * t], -1), seed + 3) - 0.5))
        split = np.exp(-(((B - way) / (0.010 * crack)) ** 2))
        h = h - 0.016 * split
        soot = soot * (1 - 0.92 * split)
    if carve is not None:
        c = carve(A, B)
        h = h - 0.020 * c
        soot = soot * (1 - 0.9 * c)
    P = P + N * h[..., None]
    k = angle + rng.uniform(-skew, skew)
    ca, cb = A - (a0 + a1) / 2, B - (b0 + b1) / 2
    u = ca * math.cos(k) + cb * math.sin(k) + rng.uniform(0, 1)
    v = cb * math.cos(k) - ca * math.sin(k) + rng.uniform(0, 1)
    m = mat4(A.size, albedo * rng.uniform(0.86, 1.14), cross, rng.uniform(), fine)
    m[:, 0] *= (0.05 + 0.95 * soot).ravel()
    paper = np.zeros(A.shape)
    worn = smooth(noise(P * 5.0, seed + 9), 0.28, 0.55)  # worn edges catch the light, here and there
    if edges[1]:
        paper[-3, :] = 0.55 * worn[-3, :]
    if edges[3]:
        paper[:, -3] = np.maximum(paper[:, -3], 0.85 * worn[:, -3])
    if edges[2]:
        paper[:, 2] = np.maximum(paper[:, 2], 0.4 * worn[:, 2])
    P, tri = P.reshape(-1, 3), grid_tris(*A.shape)
    if (vertex_normals(P, tri) * N.reshape(-1, 3)).sum() < 0:
        tri = tri[:, ::-1]
    return Part(P, tri, np.stack([u, v], -1), m, paper=paper.ravel())


def course(surf, a0, a1, b0, b1, long, rng, **kw):
    """A row of stones, about `long` each."""
    out, a = [], a0
    first = True
    while a1 - a > 1e-6:
        n = a + long * rng.uniform(0.75, 1.25) * (rng.uniform(0.45, 1.0) if first else 1)
        if a1 - n < 0.45 * long:
            n = a1
        out.append(block(surf, a, n, b0, b1, rng, **kw))
        a, first = n, False
    return out


def lathe(profile, seg=24, albedo=0.4, cross=0.5, rings=True, fine=0.0, arc=(0.0, 360.0), dent=0.0, seed=0, shine=0.0, tint=0.0):
    """Spins (radius, height) pairs, from the bottom to the top, round the upright axis. arc: from which angle to which (0 is east, 90 south)."""
    pr = np.asarray(profile, float)
    th = np.radians(np.linspace(arc[0], arc[1], seg + 1))
    R, T = np.meshgrid(pr[:, 0], th, indexing="ij")
    H = np.repeat(pr[:, 1][:, None], seg + 1, 1)
    P = np.stack([R * np.cos(T), H, R * np.sin(T)], -1)
    if dent:
        P = P + dent * (np.stack([noise(P * 9.0, seed + i) for i in range(3)], -1) - 0.5) * smooth(R, 0.0, 0.05)[..., None]
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(pr, axis=0), axis=1))])[:, None].repeat(seg + 1, 1)
    big = max(float(R.max()), 0.02)
    line = np.stack([s + 0.02 * T, T * big], -1) if rings else np.stack([T * big, s], -1)
    m = mat4(R.size, albedo, cross, 0.37 + 0.11 * (seed % 5), fine)
    p = Part(P.reshape(-1, 3), grid_tris(*R.shape), line.reshape(-1, 2), m)
    p.more[:, 1], p.more[:, 2] = tint, shine
    n = vertex_normals(p.pos, p.tri)
    out = np.stack([np.cos(T), 0 * T, np.sin(T)], -1).reshape(-1, 3) * np.maximum(R.reshape(-1, 1), 1e-3)
    if (n * out).sum() < 0:
        p.tri = p.tri[:, ::-1]
    return p


def tube(points, radius, seg=8, albedo=0.4, cross=0.4, fine=0.0, shine=0.0, tint=0.0, closed=False, rings=True):
    """A bent bar. radius: one number, or one per point."""
    p = np.asarray(points, float)
    r = np.broadcast_to(np.asarray(radius, float), len(p))
    if closed:
        p, r = np.concatenate([p, p[:1]]), np.concatenate([r, r[:1]])
    d = np.gradient(p, axis=0)
    if closed:
        d[0] = d[-1] = p[1] - p[-2]
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    side = np.cross(d[0], [0.31, 0.92, 0.24])
    side /= np.linalg.norm(side)
    rows, s = [], np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    th = np.linspace(0, 2 * math.pi, seg + 1)
    for i in range(len(p)):
        side = side - d[i] * (side @ d[i])
        side /= max(np.linalg.norm(side), 1e-9)
        up = np.cross(d[i], side)
        rows.append(p[i] + r[i] * (np.cos(th)[:, None] * side + np.sin(th)[:, None] * up))
    P = np.stack(rows)
    S, T = np.meshgrid(s, th, indexing="ij")
    big = max(float(r.max()), 0.01)
    line = np.stack([S + 0.25 * big * T, T * big], -1) if rings else np.stack([T * big, S], -1)
    q = Part(P.reshape(-1, 3), grid_tris(len(p), seg + 1), line.reshape(-1, 2), mat4(P.shape[0] * P.shape[1], albedo, cross, 0.61, fine))
    q.more[:, 1], q.more[:, 2] = tint, shine
    n = vertex_normals(q.pos, q.tri)
    if (n * (q.pos - np.repeat(p, seg + 1, 0))).sum() < 0:
        q.tri = q.tri[:, ::-1]
    return q


def box(lo, hi, albedo=0.4, cross=0.5, angle=0.3, fine=0.0, tint=0.0, shine=0.0, bevel=0.012, seed=0.5):
    """A plain box with worn edges, for wood and iron. Lines run along its longest side."""
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    size = hi - lo
    long = int(np.argmax(size))
    out = []
    for ax in range(3):
        for sgn in (-1, 1):
            if ax == 1 and sgn < 0:
                continue  # nobody sees it from below
            i, j = [k for k in range(3) if k != ax]
            b = min(bevel, 0.3 * size[i], 0.3 * size[j])
            e = lambda n: np.concatenate([[0, b], np.linspace(b, n - b, max(2, int(n / 0.09) + 1))[1:-1], [n - b, n]])
            I, J = np.meshgrid(e(size[i]), e(size[j]), indexing="ij")
            P = np.zeros(I.shape + (3,))
            P[..., i], P[..., j] = lo[i] + I, lo[j] + J
            rim = np.minimum(np.minimum(I, size[i] - I), np.minimum(J, size[j] - J))
            P[..., ax] = (hi[ax] if sgn > 0 else lo[ax]) - sgn * 0.55 * b * (1 - smooth(rim, 0, b))
            along, across = (I, J) if i == long else (J, I)
            u, v = across * math.cos(angle) + along * math.sin(angle), along * math.cos(angle) - across * math.sin(angle)
            if long == ax:
                u, v = I * 0.8 + J * 0.6, J * 0.8 - I * 0.6
            tri = grid_tris(*I.shape)
            q = Part(P.reshape(-1, 3), tri, np.stack([u + 0.13 * ax, v], -1).reshape(-1, 2), mat4(I.size, albedo, cross, seed, fine), paper=(0.8 * (np.abs(rim - b) < 1e-6)).ravel())
            n = vertex_normals(q.pos, q.tri)
            if n[:, ax].sum() * sgn < 0:
                q.tri = q.tri[:, ::-1]
            q.more[:, 1], q.more[:, 2] = tint, shine
            out.append(q)
    return merge(out)


def soup(pos, tri, axis, albedo=0.5, cross=0.5, fine=0.0, seed=0.5, tint=0.0, shine=0.0, faceted=False, along=None):
    """Any mesh, cut by parallel planes across `axis`. faceted: every face gets lines of its own, as on a cut gem."""
    pos, tri = np.asarray(pos, float), np.asarray(tri, np.int64)
    if faceted:
        pos, tri = pos[tri].reshape(-1, 3), np.arange(tri.size).reshape(-1, 3)
    axis = np.asarray(axis, float) / np.linalg.norm(axis)
    if faceted:
        n = np.repeat(np.cross(pos[1::3] - pos[::3], pos[2::3] - pos[::3]), 3, 0)
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
        k = np.repeat(np.arange(len(tri)), 3)
        a = axis + 0.55 * np.stack([np.sin(k * 2.4), np.cos(k * 1.7), np.sin(k * 3.1 + 1)], 1)
        a = a - n * (a * n).sum(1, keepdims=True)
        a /= np.maximum(np.linalg.norm(a, axis=1, keepdims=True), 1e-9)
        line = np.stack([(pos * a).sum(1), (pos * np.cross(n, a)).sum(1)], 1)
    else:
        b = np.cross(axis, along if along is not None else [0.2, 0.3, 0.93])
        line = np.stack([pos @ axis, pos @ (b / np.linalg.norm(b))], 1)
    p = Part(pos, tri, line, mat4(len(pos), albedo, cross, seed, fine))
    p.more[:, 1], p.more[:, 2] = tint, shine
    return p


# ---------------------------------------------------------------- the file


def line_gradient(pos, tri, u):
    a = pos[tri[:, 0]]
    e1, e2 = pos[tri[:, 1]] - a, pos[tri[:, 2]] - a
    n = np.cross(e1, e2)
    d1, d2 = (u[tri[:, 1]] - u[tri[:, 0]])[:, None], (u[tri[:, 2]] - u[tri[:, 0]])[:, None]
    area2 = np.maximum((n * n).sum(1, keepdims=True), 1e-18)
    g = (d1 * np.cross(e2, n) + d2 * np.cross(n, e1)) / area2
    w = np.sqrt(area2)
    acc, tot = np.zeros_like(pos), np.zeros((len(pos), 1))
    for k in range(3):
        np.add.at(acc, tri[:, k], g * w)
        np.add.at(tot, tri[:, k], w)
    return acc / np.maximum(tot, 1e-12)


class Glb:
    """Writes meshes with the attributes above, and skeletons, into one file."""

    def __init__(self):
        self.bin, self.views, self.acc, self.meshes, self.nodes, self.skins, self.roots, self.count = bytearray(), [], [], [], [], [], [], [0, 0]

    def put(self, arr, ctype, atype, target=34962, normalized=False, minmax=False):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=arr.nbytes)
        if target:
            v["target"] = target
        if target == 34962:
            v["byteStride"] = arr.nbytes // len(arr)
        self.views.append(v)
        self.bin.extend(arr.tobytes())
        a = dict(bufferView=len(self.views) - 1, componentType=ctype, count=arr.size if atype == "SCALAR" else len(arr), type=atype)
        if normalized:
            a["normalized"] = True
        if minmax:
            a["min"], a["max"] = [float(x) for x in arr.min(0)], [float(x) for x in arr.max(0)]
        self.acc.append(a)
        return len(self.acc) - 1

    def mesh(self, name, p, extras=None, joints=None, weights=None, skin=None, normals=None):
        n = vertex_normals(p.pos, p.tri) if normals is None else normals
        n8, g8 = np.zeros((len(n), 4), np.int8), np.zeros((len(n), 4), np.int8)
        n8[:, :3] = np.round(n * 127)
        g8[:, :3] = np.round(np.clip(line_gradient(p.pos, p.tri, p.line[:, 0]) / GRAD_MAX, -1, 1) * 127)
        g8[:, 3] = np.round(np.clip(p.paper, 0, 1) * 127)
        u8 = lambda a: np.round(np.clip(a, 0, 1) * 255).astype(np.uint8)
        attrs = dict(POSITION=self.put(p.pos.astype(np.float32), 5126, "VEC3", minmax=True))
        attrs["NORMAL"] = self.put(n8, 5120, "VEC3", normalized=True)
        attrs["_LINE"] = self.put(p.line.astype(np.float32), 5126, "VEC2")
        attrs["_GRAD"] = self.put(g8, 5120, "VEC4", normalized=True)
        attrs["_MAT"] = self.put(u8(p.mat), 5121, "VEC4", normalized=True)
        attrs["_MORE"] = self.put(u8(p.more), 5121, "VEC4", normalized=True)
        if joints is not None:
            attrs["JOINTS_0"] = self.put(joints.astype(np.uint8), 5121, "VEC4")
            attrs["WEIGHTS_0"] = self.put(u8(weights), 5121, "VEC4", normalized=True)
        self.meshes.append(dict(name=name, primitives=[dict(attributes=attrs, indices=self.put(p.tri.astype(np.uint32).ravel(), 5125, "SCALAR", 34963))], extras=extras or {}))
        node = dict(name=name, mesh=len(self.meshes) - 1)
        if skin is not None:
            node["skin"] = skin
        self.nodes.append(node)
        self.roots.append(len(self.nodes) - 1)
        self.count[0] += len(p.pos)
        self.count[1] += len(p.tri)

    def skeleton(self, names, parents, places):
        """Joints that are not turned at all: only their places count. Returns the number of the skin."""
        first = len(self.nodes)
        for i, name in enumerate(names):
            at = places[i] - (places[parents[i]] if parents[i] >= 0 else 0)
            self.nodes.append(dict(name=name, translation=[float(x) for x in at]))
        for i, q in enumerate(parents):
            if q >= 0:
                self.nodes[first + q].setdefault("children", []).append(first + i)
            else:
                self.roots.append(first + i)
        inv = np.tile(np.eye(4), (len(names), 1, 1))
        inv[:, :3, 3] = -np.asarray(places)
        ibm = self.put(inv.transpose(0, 2, 1).reshape(-1, 16).astype(np.float32), 5126, "MAT4", target=None)
        self.skins.append(dict(joints=[first + i for i in range(len(names))], inverseBindMatrices=ibm, skeleton=first))
        return len(self.skins) - 1

    def write(self, path, extras=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        doc = dict(asset=dict(version="2.0", generator="3d/tools"), extensionsUsed=["KHR_mesh_quantization"], extensionsRequired=["KHR_mesh_quantization"], scene=0,
                   scenes=[dict(nodes=self.roots, extras=extras or {})], nodes=self.nodes, meshes=self.meshes, accessors=self.acc, bufferViews=self.views, buffers=[dict(byteLength=len(self.bin))])
        if self.skins:
            doc["skins"] = self.skins
        js = json.dumps(doc, separators=(",", ":")).encode()
        js += b" " * (-len(js) % 4)
        with open(path, "wb") as f:
            f.write(struct.pack("<III", 0x46546C67, 2, 28 + len(js) + len(self.bin)))
            f.write(struct.pack("<II", len(js), 0x4E4F534A) + js)
            f.write(struct.pack("<II", len(self.bin), 0x004E4942) + bytes(self.bin))
        print("wrote %s: %d meshes, %d points, %d triangles, %.1f MB" % (path, len(self.meshes), *self.count, (28 + len(js) + len(self.bin)) / 1e6))
