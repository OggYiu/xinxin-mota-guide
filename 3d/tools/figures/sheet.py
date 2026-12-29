"""A sheet with a grid, to read off where the joints of a figure are:  python sheet.py figure.bin 1.36 out.png [joints.json]"""
import json
import sys

import numpy as np
from PIL import Image, ImageDraw

from sculpture import stand

path, high, out = sys.argv[1], float(sys.argv[2]), sys.argv[3]
pos, nor, tone, tri, keep = stand(path, high)
S, PAD = int(1000 / high), 60
joints = json.load(open(sys.argv[4])) if len(sys.argv) > 4 else {}
sheets = []
for name, right, front in (("front", 0, 2), ("side", 2, 0)):  # the side view looks from his left: he faces right
    r = pos[:, right] * (1 if name == "front" else 1)
    wide = max(abs(r.min()), abs(r.max())) + 0.06
    W, H = int(2 * wide * S), int(high * S) + PAD
    px, py = ((r + wide) * S).astype(int), H - 30 - (pos[:, 1] * S).astype(int)
    z = pos[:, front] * (1 if name == "front" else 1)
    order = np.argsort(z)
    im = np.full((H, W), 25.0)
    light = np.clip(0.35 + 0.65 * (nor @ (np.array([-0.4, 0.5, 0.77]) if name == "front" else np.array([0.77, 0.5, 0.4]))), 0.12, 1)
    im[np.clip(py[order], 0, H - 1), np.clip(px[order], 0, W - 1)] = (255 * light * (0.35 + 0.65 * tone))[order]
    pic = Image.fromarray(im.astype(np.uint8)).convert("RGB")
    d = ImageDraw.Draw(pic)
    for k in range(-20, 41):
        v = 0.05 * k
        c = (190, 60, 40) if k % 2 == 0 else (95, 55, 45)
        if abs(v) < wide:
            x = (v + wide) * S
            d.line([(x, 0), (x, H)], fill=c)
            if k % 2 == 0:
                d.text((x + 2, 2), f"{v:.1f}", fill=(255, 210, 90))
        if 0 <= v <= high:
            y = H - 30 - v * S
            d.line([(0, y), (W, y)], fill=c)
            if k % 2 == 0:
                d.text((2, y + 1), f"{v:.1f}", fill=(255, 210, 90))
    for n, p in joints.items():
        x, y = (p[right] + wide) * S, H - 30 - p[1] * S
        d.ellipse([x - 5, y - 5, x + 5, y + 5], outline=(80, 255, 120), width=2)
        d.text((x + 6, y - 6), n, fill=(80, 255, 120))
    sheets.append(pic)
o = Image.new("RGB", (sum(p.width for p in sheets) + 10, max(p.height for p in sheets)), "white")
x = 0
for p in sheets:
    o.paste(p, (x, 0))
    x += p.width + 10
o.save(out)
print(out, o.size, "x", pos[:, 0].min().round(3), pos[:, 0].max().round(3), "z", pos[:, 2].min().round(3), pos[:, 2].max().round(3))
