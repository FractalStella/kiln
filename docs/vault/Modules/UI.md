# UI

- Tab ids: `uidesign` · module `ui` (shelf GAME, ext .kui)
- Source: src/modules/uidesign.rs, src/modules/uidesign/unity.rs (Unity export)
- Reference apps: Figma, Godot 2D editor
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Top bar: screen name, Design | Preview, Snap, **Sizes** (+ Which ▾) | **Export** (into a folder of your game project; the engine name comes from `unity::name()`, Forge unless the Unity target is set). Left: Screens (+ Screen, + From template: title/pause/options, linked), Add palette, Layers tree (eye). Centre: screen at fixed design size, click/drag/corner-resize, 8 px snap (Alt off), arrows nudge. Right: inspector (parent, anchor "Stick to" = 3x3 dot grid + Fill + 6 stretch bands, pos/size or min size in containers, text/font/colours/corners/border, gap, value, picture, button action).

## Code map
`Doc { screens, w, h }`, `Node` (kind K: Panel, Color, Image, Label, Button, Check, Slider, Progress, VBox, HBox, Center). `layout()` mimics Godot containers; `layout_at(s, design, w, h)` = same screen in another window size (anchors keep offsets, `place()`), used by the Sizes strip. Anchor u8: 0..8 points, 9 fill, 10..12 full width top/mid/bottom, 13..15 full height left/centre/right; `anchor_pairs()` → (begin,end) per axis, `godot_preset()` → Godot LayoutPreset (11→14 HCENTER_WIDE, 14→13 VCENTER_WIDE). `Doc.sizes` = shown window sizes (serde default). Unity: `unity_files()` → Resources/KilnUI/<slug>.uxml + KilnUI.uss + KilnTheme.tss (default runtime theme) + Images/, KilnUI.cs (runtime PanelSettings ScaleWithScreenSize, UIDocument, Show(screen), UiAction/ValueChanged events, SetValue/SetText), README.txt. `godot_files(res)` → per screen `<slug>.tscn` + `<slug>.gd` (wires buttons: change_scene_to_file screen/scene, quit, `ui_action` signal) + img/*.png. Undo = doc snapshots on pointer release.

## Status
- 2026-11-18: new. Exports parse in headless Godot 4.7 (test dump via KILN_SCENES_DUMP in scenes test). Not hand tested. No custom fonts yet.
- 2026-11-20: Sizes strip (live previews at other window sizes, click selects), anchor grid + stretch presets with canvas guides (parent outline, anchor dot, dashed line, offsets), Unity UI Toolkit export. Tests: stretch_anchors_export_and_layout, unity_export_files_and_wiring. Unity output never opened in Unity (no Unity/C# compiler here): UXML checked with xmllint, C# reviewed only. GUI not hand tested.
