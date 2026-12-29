#!/usr/bin/env python3
"""Builds crates/look/fonts/KilnIcons.ttf: one font that draws every icon / symbol in Kiln, so they all share one design (Noto).
Covers U+2190..U+2BFF (arrows, maths, technical, box drawing, blocks, shapes, misc symbols, dingbats, more arrows) and
U+1F000..U+1FAFF (emoji and pictographs). Text (letters, digits, punctuation) is left to Inter.
Sources, first one with a glyph wins: Noto Emoji (monochrome, weight 400), Noto Sans Symbols 2, Noto Sans Symbols, Noto Sans Math,
downloaded from pinned commits (google/fonts for Noto Emoji, notofonts.github.io unhinted for the rest) into target/noto
and checked against SOURCES. STAMP fixes the font date so the output is byte-for-byte the same on every run. All four are SIL OFL 1.1.
Usage: python3 tools/build_icon_font.py [--out PATH]   (needs fontTools: pip install fonttools)"""
import sys, os, hashlib, urllib.request
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen

GF = "https://raw.githubusercontent.com/google/fonts/4662aa00aa3cbe69de11428b65ead922c2ab9683"
NOTO = "https://raw.githubusercontent.com/notofonts/notofonts.github.io/1849072fd17c2f59a818adde39331cddbbf77bec/fonts"
SOURCES = [
    ("NotoEmoji[wght].ttf", GF + "/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf", "de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551"),
    ("NotoSansSymbols2-Regular.ttf", NOTO + "/NotoSansSymbols2/unhinted/ttf/NotoSansSymbols2-Regular.ttf", "c4a0a80f0041ce4be81e2478faad22776d23edb98ae3f0d19bd37044820ecf9d"),
    ("NotoSansSymbols-Regular.ttf", NOTO + "/NotoSansSymbols/unhinted/ttf/NotoSansSymbols-Regular.ttf", "6eea9cb4cd39269ea9f95ba5c2735f80ae74049dfc9e1a7c932a5cfc8f0c3030"),
    ("NotoSansMath-Regular.ttf", NOTO + "/NotoSansMath/unhinted/ttf/NotoSansMath-Regular.ttf", "b127e84699212b6b2ef50aff58e0ebebeec04ffe6db1b9eb9e209c8c3d97b4aa"),
]
STAMP = 3878026976
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")

def fetch(name, url, sha):
    cache = os.path.join(ROOT, "target", "noto"); os.makedirs(cache, exist_ok=True)
    local = os.path.join(cache, name)
    if not (os.path.isfile(local) and hashlib.sha256(open(local, "rb").read()).hexdigest() == sha):
        data = urllib.request.urlopen(url).read()
        got = hashlib.sha256(data).hexdigest()
        if got != sha: sys.exit(f"{name}: checksum {got} does not match {sha}")
        open(local, "wb").write(data)
    return local

RANGES = [(0x2190, 0x2BFF), (0x1F000, 0x1FAFF)]
UPEM, ASC, DESC = 2048, 1900, -500
def wanted(cp): return any(a <= cp <= b for a, b in RANGES)
out = sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else os.path.join(ROOT, "crates", "look", "fonts", "KilnIcons.ttf")
order = [".notdef"]; glyphs = {}; metrics = {}; cmap = {}
pen = TTGlyphPen(None); glyphs[".notdef"] = pen.glyph(); metrics[".notdef"] = (UPEM // 2, 0)
seen_src = {}
for src in [fetch(*x) for x in SOURCES]:
    f = TTFont(src)
    if "fvar" in f: f = instantiateVariableFont(f, {"wght": 400})
    gs = f.getGlyphSet(); k = UPEM / f["head"].unitsPerEm; n = 0
    for cp, gname in sorted(f.getBestCmap().items()):
        if not wanted(cp) or cp in cmap: continue
        key = (src, gname)
        if key not in seen_src:
            rec = DecomposingRecordingPen(gs); gs[gname].draw(rec)
            tp = TTGlyphPen(None); rec.replay(TransformPen(tp, (k, 0, 0, k, 0, 0)))
            name = f"g{len(order)}"; order.append(name); glyphs[name] = tp.glyph(); metrics[name] = (round(gs[gname].width * k), 0); seen_src[key] = name
        cmap[cp] = seen_src[key]; n += 1
    print(os.path.basename(src), n, "symbols")
fb = FontBuilder(UPEM, isTTF=True); fb.setupGlyphOrder(order); fb.setupCharacterMap(cmap); fb.setupGlyf(glyphs)
for g in order: glyphs[g].recalcBounds(fb.font["glyf"])
fb.setupHorizontalMetrics({g: (metrics[g][0], getattr(glyphs[g], "xMin", 0)) for g in order})
fb.setupHorizontalHeader(ascent=ASC, descent=DESC); fb.setupNameTable({"familyName": "Kiln Icons", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=ASC, sTypoDescender=DESC, usWinAscent=ASC, usWinDescent=-DESC); fb.setupPost()
fb.font["head"].created = fb.font["head"].modified = STAMP; fb.font.recalcTimestamp = False; fb.save(out)
print("KilnIcons.ttf:", len(cmap), "symbols,", os.path.getsize(out) // 1024, "KB")
