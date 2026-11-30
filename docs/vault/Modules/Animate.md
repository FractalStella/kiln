# Animate

- Tab ids: `animate, model`
- Source: src/modules/animate.rs
- Reference apps: Blender dope sheet, Maya timeline
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Viewport, timeline across the bottom with transport centred, keyframe tracks; Export clip as primary.

## Code map
- `src/modules/animate.rs`: `AnimateTab` (`new`), `Tab::ui` (layout), `top_bar` (clip picker, + new clip, ⋯ clip menu, W/E/R gizmo tools, View menu | Export), `export_menu` + free `write_bundle`, `transport` (timeline header), `transport_btn`, `key_dot`, `outliner`, `inspector` (pose + keys), `timeline` (tracks, keys, sounds lane), `handle_keys`, `viewport`.
- Clips: `animate/clip.rs`; export sampling: `animate/export.rs` (used by `build::glb`).
- Export: primary Export → glTF (.glb) with every clip, or the engine bundle (`glb::engine_bundle`), file dialog key `anim_bundle`.

## Layout (Blender animation workspace)
- Top bar: Clip [combo] + ⋯ (rename, duplicate, delete), Move/Rotate/Scale, View | **Export**.
- Right: outliner (animated objects in gold) over Pose properties (channels with key diamonds, shape keys, Key selected / Clear keys).
- Bottom (full width): transport row: Auto-key, Insert key, Keys menu (copy, paste, delete, easing) left; |◀ ◆◀ ◀ ▶ ▶ ◆▶ ▶| + frame field centred; Length, FPS, Loop right. Tracks + Sounds lane below. Empty state "New clip".

## Status
- 2026-11-17: redesigned. Object list moved from the left to the right outliner; gizmo/auto-key/view from the inspector to the top bar and transport; clip buttons into combo + ⋯; key buttons into the Keys menu; added an Export primary (Animate had none) and Shift+Left/Right jump to start/end.
- Hand-test: transport buttons, frame field, Keys menu easing, Export glTF + bundle, rename clip inline.
