#!/usr/bin/env python3
"""Builds assets/fonts/KilnIcons.ttf: one font that draws every icon / symbol in Kiln, so they all share one design (Noto).
Covers U+2190..U+2BFF (arrows, maths, technical, box drawing, blocks, shapes, misc symbols, dingbats, more arrows) and
U+1F000..U+1FAFF (emoji and pictographs). Text (letters, digits, punctuation) is left to Inter.
Sources, first one with a glyph wins: Noto Emoji (monochrome, weight 400), Noto Sans Symbols 2, Noto Sans Symbols, Noto Sans Math.
Usage: python3 tools/build_icon_font.py NotoEmoji[wght].ttf NotoSansSymbols2-Regular.ttf NotoSansSymbols-Regular.ttf NotoSansMath-Regular.ttf
All four are SIL OFL 1.1."""
import sys, os
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen

RANGES = [(0x2190, 0x2BFF), (0x1F000, 0x1FAFF)]
UPEM, ASC, DESC = 2048, 1900, -500
def wanted(cp): return any(a <= cp <= b for a, b in RANGES)
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "fonts", "KilnIcons.ttf")
order = [".notdef"]; glyphs = {}; metrics = {}; cmap = {}
pen = TTGlyphPen(None); glyphs[".notdef"] = pen.glyph(); metrics[".notdef"] = (UPEM // 2, 0)
seen_src = {}
for src in sys.argv[1:]:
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
fb.setupOS2(sTypoAscender=ASC, sTypoDescender=DESC, usWinAscent=ASC, usWinDescent=-DESC); fb.setupPost(); fb.save(out)
print("KilnIcons.ttf:", len(cmap), "symbols,", os.path.getsize(out) // 1024, "KB")
