# UI

- Tab ids: `uidesign` · module `ui` (shelf GAME, ext .kui)
- Source: src/tabs/uidesign.rs
- Reference apps: Figma, Godot 2D editor
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Top bar: screen name, Design | Preview, Snap | **Export to Godot**. Left: Screens (+ Screen, + From template: title/pause/options, linked), Add palette, Layers tree (eye). Centre: screen at fixed design size, click/drag/corner-resize, 8 px snap (Alt off), arrows nudge. Right: inspector (parent, anchor "Stick to", pos/size or min size in containers, text/font/colours/corners/border, gap, value, picture, button action).

## Code map
`Doc { screens, w, h }`, `Node` (kind K: Panel, Color, Image, Label, Button, Check, Slider, Progress, VBox, HBox, Center). `layout()` mimics Godot containers. `godot_files(res)` → per screen `<slug>.tscn` + `<slug>.gd` (wires buttons: change_scene_to_file screen/scene, quit, `ui_action` signal) + img/*.png. Undo = doc snapshots on pointer release.

## Status
- 2026-11-18: new. Exports parse in headless Godot 4.7 (test dump via KILN_SCENES_DUMP in scenes test). Not hand tested. No custom fonts yet.
