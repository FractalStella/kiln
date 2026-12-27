# Animate

- Not a workspace of its own: the animation mode of Model (the Shape | Animate switch in Model's top bar; `BuildTab.animating`, `BuildTab.anim: Option<Box<Animator>>`). The separate Animate tab was removed.
- Source: src/gfx/scene3d/animate.rs + animate/, and src/gfx/scene3d/animating.rs (how Model runs it)
- Reference apps: Blender dope sheet, Maya timeline
- See [[Model]] · [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Shape's own, drawn by the same code (`Tab::ui` in panels.rs): bar, options row, tool column, outliner, properties, four views. Switching moves nothing but the row below the view, where the timeline is.
- Timeline: the panel "Animation" (`docks::TIMELINE`), a tab of the shelf that only Animate has. It comes to the front on entering; on leaving the shelf shows the tab it covered (`put_timeline_away`). Its row has its own height (`TIMELINE_ROW`).
- Its bar: clip and ⋯ (new, rename, duplicate, delete, length), Keys | Curves, Auto-key; the play controls in the middle; Set key, Edit keys and the zoom. What does not fit goes in the ⋯.
- Options row: Auto IK, Motion paths, Onion skin.
- Object panel: the pose of what is selected (`pose_panel`), each row with its key button, then layers and drivers. Objects with keys are gold in the outliner.
- A shaping tool, or Edit, goes back to Shape with it.

## Code map
- `animating.rs`: `animate_start` / `animate_end` around the frame both modes share; `animator` lends the animator the tab's selection, camera, view and gizmo while it works, so there is one of each; `animate_keys` says which of Shape's keys work here.
- `animate.rs`: `Animator` (clips, playhead, undo of poses), `viewport` (gizmo and picking on the posed scene), `inspector`, `timeline`, `options`, `eval_pose`.
- `animate/clip.rs` clips and keys; `keys_view.rs` the keys; `graph.rs` curves; `layers.rs` clip layers; `ik.rs`; `extras.rs` onion skin and motion paths.
- Export sampling: `animate/export.rs` (`clips_out`, used by `scene3d/glb.rs`). Export itself is Model's Export.

## Status
- 2026-11-17: redesigned. Object list moved from the left to the right outliner; gizmo/auto-key/view from the inspector to the top bar and transport; clip buttons into combo + ⋯; key buttons into the Keys menu; added an Export primary (Animate had none) and Shift+Left/Right jump to start/end.
- Hand-test: transport buttons, frame field, Keys menu easing, Export glTF + bundle, rename clip inline.
- 2026-12-23 (plan 2.23): the keys are on the shared `ui::timeline` (`animate/keys_view.rs`); markers have their own row on top. A drag beside the keys selects with a box, the ruler moves the playhead.
- 2026-12-23 (plan 6.5): Animate has Shape's panels, tools and bar; the timeline is a panel. Its own outliner, view menu, gizmo buttons and renderer are gone.
