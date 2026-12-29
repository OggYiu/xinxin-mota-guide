"""Cuts the fonts down to the characters that the page really uses.
    python fonts.py <folder with the original .ttf files> <3d folder>        (needs fonttools and brotli)
The originals come from Google Fonts: IM Fell English (roman, italic, SC), UnifrakturCook and Noto Serif SC, all under the SIL Open Font License."""
import glob, os, re, sys
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

src, page = sys.argv[1:]
words = open(os.path.join(page, "js/text.js"), encoding="utf-8").read() + open(os.path.join(page, "index.html"), encoding="utf-8").read()
latin = "".join(chr(c) for c in range(32, 127)) + "\u00a0·–—…’‘“”−×↑↓←→"
han = "".join(sorted({c for c in words if ord(c) > 0x2E7F})) + "“”‘’…—·"
title = re.search(r'title: "([\u4e00-\u9fff]+)"', words).group(1)


def cut(pattern, name, chars, weight=None):
    font = TTFont(glob.glob(os.path.join(src, pattern))[0])
    if weight:
        font = instantiateVariableFont(font, {"wght": weight})
    o = Options(flavor="woff2", layout_features=["*"], name_IDs=[0, 13, 14], hinting=False, notdef_outline=True)
    s = Subsetter(o)
    s.populate(text=chars)
    s.subset(font)
    font.flavor = "woff2"
    path = os.path.join(page, "fonts", name + ".woff2")
    font.save(path)
    print("%-12s %4d characters, %.0f KB" % (name, len(set(chars)), os.path.getsize(path) / 1024))


cut("*rm28P.ttf", "fell", latin)
cut("*it28P.ttf", "fell-italic", latin)
cut("*sc28P.ttf", "fell-sc", latin)
cut("*UnifrakturCook*.ttf", "fraktur", latin)
cut("*NotoSerifSC*.ttf", "song", han, 600)
cut("*NotoSerifSC*.ttf", "song-title", title, 900)
cut("*NotoSerifSC*.ttf", "figures", "0123456789+×−", 700)  # those of the Fell types are hard to read at a glance
