# Rooms

- Tab ids: `rooms` (a tab in the Model workspace)
- Source: src/modules/model/tabs/rooms.rs and rooms/ (plan, docks, labels)
- Reference apps: Sims build mode, Sweet Home 3D, Planner 5D
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Catalogue left (thumbnails by category), plan + 3D view, small selection inspector; primary Render. Items have height stretch + raise (0.14).

## Code map
- `Rooms` (`fresh()`), `Tab::ui`. Doc = room + `Item`s (kind or imported `mesh`, x/z/rot/scale, `lift` = Raise, `tall` = Height stretch). `run()` does render/dup/delete/turn/undo/redo/empty.
- Renderer: `scene()` + `render_sel()` (software raster, also the preview and picking ids); `guide_lines`/`guides_cam`/`lines_png` (shared with Pose).
- UI: the module bar holds the mode switch, the view (Plan / Plan and 3D / 3D), Snap, Camera, light and Show (Line art, Guides, panels); Export is in the top bar; the menu has Empty the room. `rooms/docks.rs` draws the tool column and the panels on `ui::dock::host` (the floor plan and the shot each keep their own layout): the scene or rooms list, Properties, Room (shot only) and the shelf (Furniture or Ready-made shapes). `rooms/labels.rs` places plan labels so none overlap. `plan()` = the shot's floor plan; the 3D view is inline in `ui()`.
- `move_to_free()` puts a piece added by a click or a duplicate where no other piece stands.

## Status
- 2026-11-17: redesigned. Top row of radio labels (overlapped Undo/Redo at 1280) became a kit top bar; Render is the one ember button with its options in a popover; furniture list became a picture catalogue; inspector shows the piece or the room, not both. Esc deselects. Hand-test: drag a tile onto plan and 3D view, Render popover sizes, Camera menu Free + orbit, Height/Raise on a piece.
- 2026-11-17: 3D view: tilt -60..89°, camera height (Doc.lift: Shift/middle/right drag, PageUp/PageDown, or Q/E with the right button held; E alone turns the picked piece); Plan + 3D split is draggable (Rooms.split), stacks top/bottom in tall windows.

- 2026-11-28: Floor plan mode (src/modules/rooms/plan.rs): shapes, doors, blockout boxes, level check, 3D blockout, SVG and OBJ.
