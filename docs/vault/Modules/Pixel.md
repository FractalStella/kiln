# Pixel

- Tab ids: `pixel`
- Source: src/modules/pixel.rs
- Reference apps: Aseprite
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Tools left, palette left/bottom, frames timeline bottom, layers; primary Export (PNG/sheet/GIF).

## Code map
- `pixel.rs`: `Pixel` (state: `meta` = size/layers/frame times/palette, `cels[frame][layer]` RGBA, `filled` = timeline dot cache), UI in `Tab::ui`, actions in `run()`.
- Top bar: sprite size + zoom · undo/redo · Mirror · Onion skin · ⋯ (open a picture, new sprite W×H) · **Export** (ember): popup with size 1x/2x/4x/8x and This frame (PNG) / Sprite sheet (PNG + JSON) / Animation (GIF).
- Left: `pixel_tools` column (`tool_btn` + `tool_icon`, own icons for line/box/picker), `pixel_pal` = current colour + palette (click = use, right-click = remove, + adds) + load preset.
- Bottom: `timeline()` (Aseprite): header = play, frame N of M, frame time, + Frame / + Empty / Delete frame … + Layer / Up / Down / Delete layer; grid = layer rows (eye, name; selected layer's name is editable) × frame columns (dot = cel has pixels; click = go there).
- Centre: the canvas (scroll zoom, middle-drag pan), unchanged.

## Status
- 2026-11-17: redesigned to the Aseprite layout; layers moved from the right panel into the timeline. Hand-test: timeline with many frames (horizontal scroll), layer rename.
