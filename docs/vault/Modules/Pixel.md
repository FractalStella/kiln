# Pixel
Draw pixel art and animate sprites frame by frame.
Files: .kpixel · Modelled on: Aseprite

## Design
- Top: sprite size and zoom, undo/redo, Mirror, Onion skin, a ⋯ menu (open a picture, new sprite), and Export as the one orange action: this frame (PNG), sprite sheet (PNG + JSON) or animation (GIF), at 1x to 8x.
- Left: the tools, then the current colour and the palette.
- Bottom: the timeline as in Aseprite: layers are rows, frames are columns, a dot marks a cel with pixels. Layers live here, not in a side panel (owner, 2026-11-17).
- Centre: the canvas (scroll to zoom, middle-drag to pan).
- Retro mode: colours can be limited to an old machine's palette and colour depth.

## Architecture
- Entry point: src/modules/pixel.rs; the retro machines are in pixel/retro.rs.
- Shared engines: ui::canvas2d (view, checkerboard, pixel grid); git merge (kiln_merge) for .kpixel files; animation export (gfx/texgen/animenc).
- File: a zip with pixel.json (size, layers, frame times, palette) and one PNG per cel (c/<frame>_<layer>.png), so git can merge cel by cel.
