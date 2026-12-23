# Tiles

- Tab ids: `tiles`
- Source: src/modules/tiles.rs
- Reference apps: Tiled, LDtk
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Map mode (Tiled/LDtk): tileset palette left, map centre, layers right. Draw tiles mode (Pyxel Edit): tileset left (click the tile to
draw), zoomed tile with its 3×3 ring + the map live beside it (or draw straight on the map), colour bar below; primary Export.

## Code map
- `src/modules/tiles.rs`: data `Tileset` (`template` 0 none / 1 Terrain 16 corners / 2 Blob 47), `Layer`, `Map` (cells = tileset << 16 | tile, -1 empty; `palette`; `fill`, `godot_tileset` incl. terrain sets + peering bits for template sheets, `godot_scene`), `Stamp`, `Tool`/`TOOLS` (map), `Mode` Map/Draw, `Pen`/`PENS` (pixel tools), `View` Tile/OnMap, `blob_masks`, `template_inside`, `peering`, `Sheet` (png, rgba Arc, `stale` → re-upload in `tex`), `Snap` undo (layers and/or one sheet's pixels).
- Draw: `create_set` (blank / template, block-in with the colour), `grow` (+Column/+Row, remaps map cells), `v2s` (view pixel → sheet pixel; ring = same tile wraps, or sheet neighbours; on map = tile under the pointer), `pen_press/drag/release`, `flood` (inside one tile), `encode` (PNG after each stroke), `tile_editor` (3×3 + "MAP, LIVE" preview, click it = On the map), `draw_map` (shared map renderer), `draw_guides`.
- UI: top bar = Map | Draw tiles, tools of the mode, Undo / Redo, Grid … ☰ (New tileset, Import PNG, Save tileset PNG, Add layer), **Export** (Godot, PNG, JSON, CSV, tileset PNG). Left `sheet_panel` (+ menu, combo, tile size/gap; Map: Pick tiles / Mark solid; Draw: + Column, + Row, Guides layout + Show). Right `layers_panel` (Map only). Bottom `ink_bar` (Draw only): colour, hex, palette (+, presets, From this tileset) … Tile / On the map, Same tile / Neighbours. `new_set_dialog`. Empty state: New tileset… / Import a PNG sheet….

## Status
- 2026-11-17 (2): tileset painting. New blank tilesets (tile size, columns × rows) or terrain templates (16 corners 4×4, 47 blob 8×6) with guides and block-in; Draw tiles mode with pencil/eraser/fill/line/box/picker; seam check ring; draw on the map with live updates everywhere; one undo for map + pixels; save sheet as PNG; Godot export writes terrain sets. Pixel's "send to Tiles" not done (Tiles already accepts a mailbox "sheet" {path, tile, name}).
- Hand-test: New tileset dialog (all 3 layouts), Draw tiles Tile view (Same tile wrap, Neighbours), On the map drawing, + Column on a used sheet (map keeps tiles), undo across pixel/map edits, Godot export of a Blob 47 sheet in Godot 4 (terrain autotiling), Map mode unchanged.
