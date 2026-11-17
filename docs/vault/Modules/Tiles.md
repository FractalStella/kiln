# Tiles

- Tab ids: `tiles`
- Source: src/tabs/tiles.rs
- Reference apps: Tiled, LDtk
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Tileset palette left, map centre, layers right; primary Export.

## Code map
- `src/tabs/tiles.rs`: data `Tileset`, `Layer`, `Map` (cells = tileset << 16 | tile, -1 empty; `fill`, `godot_tileset`, `godot_scene`), `Stamp`, `Tool` + `TOOLS` (shortcut letters). Tab `Tiles` (`fresh()`), `run()` handles queued actions (sheet, undo, redo, layer, dellayer, up, down, resize, png, json, csv, godot), `render()` = PNG of the map, `json()`.
- `Tab::ui` layout (Tiled): top bar = tool segmented (Brush B, Eraser E, Fill G, Box R, Picker I), Undo / Redo, Grid | ⋯ (Add tileset, Add layer), **Export** (popup: Godot scene; PNG, JSON, CSV). Left = TILESET palette (+ add, tileset combo, tile size / gap, segmented Pick tiles / Mark solid, the sheet: click or drag for a stamp). Right = LAYERS (● visibility, double-click or right-click to rename / move / delete, + add, Up / Down / Delete, opacity) and Map size + Resize. Centre = map (scroll zooms at the cursor, middle-drag pans, right mouse erases), cursor cell / size / zoom readout bottom-left; empty state "Add a tileset…" when there is none.

## Status
- 2026-11-17: redesigned. Tileset palette moved from right to left and layers from left to right (Tiled/LDtk order); Export menu became the ember primary; map size moved from the top bar to the layers panel; layer names are renamed by double-click instead of always being a text field.
- Hand-test: Export popup (Godot folder, PNG, JSON, CSV), tool shortcuts + segmented, layer rename / reorder, Mark solid, empty-state button opens the file dialog.
