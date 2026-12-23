# Animate

- Not a workspace of its own: the animation mode of Model (the Shape | Animate switch in Model's top bar; `BuildTab.animating`, `BuildTab.anim: Option<Box<Animator>>`). The separate Animate tab was removed.
- Source: src/modules/animate.rs + src/modules/animate/
- Reference apps: Blender dope sheet, Maya timeline
- See [[Model]] · [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Model's viewport, timeline across the bottom with transport centred, keyframe tracks; Export clip from Model's Export menu.

## Code map
- `src/modules/animate.rs`: `Animator` (`new`, owned by `BuildTab`), `bar_left` (clip controls in Model's top bar), `viewport`, `outliner`, `inspector` (pose + keys), `transport` (timeline header), `timeline` (tracks, keys, sounds lane), `handle_keys`, `eval_pose`, `HELP`.
- `animate/clip.rs` clips and keys; `animate/graph.rs` graph editor; `animate/layers.rs` clip layers; `animate/ik.rs`; `animate/extras.rs`.
- Export sampling: `animate/export.rs` (`clips_out`, used by `scene3d/glb.rs`). Export itself is Model's Export menu (glTF with every clip, or the engine bundle).

## Layout (Blender animation workspace)
- Model's top bar in Animate mode (`bar_left`): Clip [combo] + ⋯ (rename, duplicate, delete), Move/Rotate/Scale; Export stays Model's.
- Right: outliner (animated objects in gold) over Pose properties (channels with key diamonds, shape keys, Key selected / Clear keys).
- Bottom (full width): transport row: Auto-key, Insert key, Keys menu (copy, paste, delete, easing) left; |◀ ◆◀ ◀ ▶ ▶ ◆▶ ▶| + frame field centred; Length, FPS, Loop right. Tracks + Sounds lane below. Empty state "New clip".

## Status
- 2026-11-17: redesigned. Object list moved from the left to the right outliner; gizmo/auto-key/view from the inspector to the top bar and transport; clip buttons into combo + ⋯; key buttons into the Keys menu; added an Export primary (Animate had none) and Shift+Left/Right jump to start/end.
- Hand-test: transport buttons, frame field, Keys menu easing, Export glTF + bundle, rename clip inline.
- 2026-12-23 (plan 2.23): the keys are on the shared `ui::timeline` (`animate/keys_view.rs`); markers have their own row on top. A drag beside the keys selects with a box, the ruler moves the playhead.
