# Pose

- Tab ids: `pose`
- Source: src/tabs/pose.rs
- Reference apps: Magic Poser, DesignDoll, Clip Studio 3D
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Viewport fills; scene/figure list left; pose presets; joint inspector; primary Render.

## Code map
- `Pose` (`fresh()`), `Tab::ui`. `Doc` = scenes (`Scene`: set, props, view, sun, style, guides); `Prop` is a figure (`is_mann`) or a prop/mesh. Skeleton: `J`, `fk`, `aim`, `reach`, `PRESETS`/`preset()`; human bodies `human()`/`skin()`; imported figures `import_figure` (thread) into `figures`. `render()` = the preview and the PNG. `run()` handles render/dup/delete/turn/mirror/frame/home/undo/redo/scene ops.
- UI in `ui()`: `theme::top_bar`: left = scene menu (switch, new by set, duplicate, delete), gizmo segmented (Move / Turn / No gizmo), Shaded / Line art, Guides; right = Render (primary, popover: 5 sizes, also save guides, Save PNG…), ⋯ (frame, reset camera, mirror, fly speed), redo, undo.
- `library()` = left panel: "In this scene" outliner (click picks), Add a figure (+ Import figure…), Add a prop, Your meshes (Import…, From Model). `props_panel()` = right inspector: a figure gets tabs Pose (preset grid, Mirror/Reset, joint combo + Bend/Twist/Side) / Body (figure, height, build, body type, proportions) / Place; a prop gets Place/Size/Look; nothing picked = Scene (name, set, colours, sun, lens). Tab kept in `Pose::insp`.
- Viewport: inline in `ui()` (gizmo, joint dots, fly, drag modes); the control hint sits under the picture.

## Status
- 2026-11-17: redesigned. Scenes moved from the left list to a top-bar menu; left is now the scene outliner + add catalogue; inspector split into Pose/Body/Place tabs and shows the scene only when nothing is picked; size picker moved into the Render popover; fly speed into ⋯. Hand-test: scene menu ops, preset grid, joint combo, render popover, guides file only enabled with Guides on.
- 2026-11-17: Woman/Man (fitted bodies) weights are smoothed over the mesh (10 Laplacian passes, side-locked) after the distance weights; stylised figures (Quaternius, own rig + weights) labelled '(rigged)'. Hand-test shoulders/hips/elbows in presets.
