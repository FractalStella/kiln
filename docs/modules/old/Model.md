# Model

- Tab ids: `model` (the Model workspace also holds the `pose` and `rooms` tabs; Animate is a mode of `model`)
- Source: src/modules/scene3d.rs + src/modules/scene3d/*
- Reference apps: Blender 4
- See [[Design system]] · [[Workflow]] · [[Kiln]]

- Blender (owner 2026-11-30, to revisit): an optional separate program for heavy jobs (normal-map bake today), offered as a download inside Kiln and never linked into it; its scripts are the only GPL part (tools/blender, shipped as kiln-blender-scripts.zip).
## Target layout
Left tool column, top header with mode (Object/Edit) + select modes, outliner top-right, properties (N-panel) right, viewport fills.

## Code map
- `src/modules/scene3d.rs`: `BuildTab` (shared by Model and Level, `Kind`), `new_model` / `new_level`, undo, gizmo math. Scene data: `scene3d/model.rs`; ops: `scene3d/ops.rs`.
- `scene3d/panels.rs`: `Tab::ui` (layout), `top_bar` (header), `export_menu`, `view_menu_bar`, `select_menu`, `add_menu_bar`, `object_items`/`obj_op` (`ObjOp`), `mesh_items`/`mesh_op` (`MeshOp`), `tool_panel` (tool column), `shapes_shelf`, `texture_shelf`, `object_body`, `look_body`, `scene_body` (Object / Modifiers / Material / Scene tab bodies), `scene_list` (outliner rows), `env_panel`, `write_bundle`.
- `scene3d/docks.rs` (shared with Level, redesign step 12): the tool column and the panels on the shared dock host (`ui::dock::host`, a layout each for `model` and `level`): Outliner (Find on top; add, collection, duplicate and delete below) and the tabs Object, Modifiers, Material and Scene at the right, with Env and Game use (Model: triangles, textures, the readiness strip) or Checker (Level) under them; Shapes and Textures below the view, tiles in rows that wrap and scroll. Env and Game use start folded, the Checker hidden. `BuildTab::want_panel` brings a panel to the front; N hides the columns, not the shelf (`Content::hides`); ☰ > Panels lists them all. The tool bar row (`dock::tool_bar` badge per tool), the status bar (counts, a hint while a tool of several steps is on, grid, snap, triangles). The view is a `wallpaper::Solid::Viewport` area. `scene3d/world.rs` `env_rows`: the Environment rows (sky, ground, sun, ambient, fog) above More fog, Volumetric fog, Post and All Godot settings; Export .tres saves `_env.tres` in both modules.
- Rooms and Pose tabs (src/modules/model/tabs): their two side panels are on the shared frame too.
- `scene3d/modifiers.rs`: modifier stack (`Modifier`/`ModKind`: Mirror, Subdivision Surface, Solidify, Bevel, Array, Decimate, Triangulate, Weld, Smooth, Smooth by Angle), `eval`/`shown` (cached evaluated mesh, keyed by mesh rev + stack + shape keys; skin weights transferred), `BuildScene::with_modifiers` (exports), `apply`, `clip_axes`. UI: `scene3d/modpanel.rs` (side panel Modifiers tab). Renderer, picker (base face for tools), outlines and glTF/bundle exports use the evaluated mesh.
- `scene3d/tools.rs`: tool input + `tool_options` (tool settings strip under the header). `scene3d/viewport.rs`: view, `coach` (status bar text), right-click `view_menu`, Shift+A menu, keys (`handle_keys`). `scene3d/uv_editor.rs`: UV window. `scene3d/mpaint.rs`: Paint 3D panel.
- Export: primary Export button in `top_bar` opens `export_menu` (file name, glTF via `glb::export_glb_plain`, engine bundle via `write_bundle` / `glb::engine_bundle`, include environment, sync on save).

## Layout (Blender 4)
- Header: [Object | Edit] segmented, vertex / edge / face (edit mode), menus View · Select · Add · Object (object mode) or Mesh (edit mode) | Snap, grid; ☰ (history, UV editor, show tool column / side panel, Panels), Import…, **Export** (primary).
- Left: two-column icon tool column (select + transform, modelling tools, rig / light / camera, paint + UV). No labels; tooltips give name + key.
- Under the header: tool settings strip (only when the tool has options).
- Right: outliner (top, right-click = Object menu) + properties tabs Object (transform, light / camera / bone, engine settings, custom props, fog wall, mesh shading, shape keys) · Material (slots, the everyday rows, Preview ball, then folded groups: Maps, Light and see-through, Coat, Shader and nodes, Godot settings, Texture mapping, Paint 3D, vertex color) · Scene (environment, reference images).
- Under the view: asset shelf [Shapes | Textures] (drag in / click).

## Status
- 2026-11-17: redesigned. Moved: right-panel operation buttons (Duplicate/Delete/Join/Parent/Unparent/Children, Apply scale, Origin, Flat/Smooth, Combine, Fill/Bridge/Dissolve/Smooth/Triangulate/Tris to quads/Snap/Delete, normals, holes) into the header Object / Mesh menus (+ outliner right-click); select modes from the tool column into the header; Undo/Redo/History/4 views/camera views into ⋯ and View; Import/Export submenu into Import… + the Export primary; shapes shelf from the side panel to the bottom shelf; "View & PSX look" side section removed (same controls in View menu); New low-poly character + reference images into Add.
- Hand-test: menus with a selection in both modes, outliner right-click, Export menu (glTF save, bundle folder, sync), shelf drag-in, reference image add from Add menu.
- 2026-11-17 (modifiers + perf): Modifiers tab (Add Modifier menu, eye, ⋯: edit-mode/export use, Apply, Duplicate, Move up/down, Remove; Apply all; Object menu > Modifiers…/Apply modifiers). Mirror clipping on vertex moves. New low-poly character = half cube + Mirror. Mesh menu > Merge (At center, Collapse, By distance, tool). Perf: vertex/edge hover picking on the CPU (was a GPU readback that stalled every hover/frame), vertex drags only rewrite positions (no overlay/bundle rebuild, `touch_xf`), unchanged frames reuse the last picture (idle 25 fps repaints no longer re-render), inspector no longer clones skin/shape keys each frame.
- (2026-12-02 check: vertex/edge/face snapping, extrude along normals, edge slide (G G) all exist.)
- Hand-test: add each modifier on a cube/sphere (view + glTF export), Apply / Apply all, undo of modifier edits, Mirror clipping while moving middle vertices, New low-poly character, vertex/edge hover + loop cut/bevel/merge picking (x-ray on and off), smooth idle view, Level export unchanged.
- 2026-11-18 (Godot export audit): `glb::godot_paths` predicts Godot's imported node paths (Skeleton3D under the root bone's parent, skinned meshes moved under it, one BoneAttachment3D per bone named after it, collision suffixes dropped) for the .tscn overrides; collision meshes with children get a plain parent node (`wrapped`) so child tracks resolve. Materials: unique `mat_stems`/`tex_stems`, `material_godot` (shared with Library) writes every .tres; painted vertex colours force a .tres (`vertex_color_use_as_albedo`); KHR_materials_emissive_strength; animated-texture shaders honour cull/unshaded/cutout/blend/emission (`GodotLook`). Shape keys go through the modifier stack (`modifiers::with_morphs`; position-dependent stacks bake them and warn). New bundles get `<name>.glb.import` (post-import script, textures embedded uncompressed) and `textures/*.png.import` (lossless), written only when missing (`glb::write_files`). Harness: "extras" scene + `check_3d_extras`.
- 2026-11-23 (R6): **Sculpt mesh** tool (Shift+Q, Model only; src/modules/scene3d/sculptmesh.rs + brush.rs): Draw, Inflate, Smooth, Flatten, Pinch, Grab, size/strength, Shift reverses, Mirror X, `[ ]` size; strokes commit as one undo step. Mesh menu > **Extrude individually**. UV editor > **Cylinder** and **Sphere** projections. Import accepts `.vrm` (reports humanoid bones/expressions) and `.fbx` (converted to glTF by Kiln's engine: src/formats/import/convert.rs, godot/tools/convert_model.gd; needs the engine installed). Hand-test: sculpt on a subdivided mesh, undo, mirror, grab; FBX import of a rigged file.
- 2026-11-30: Object menu > **Bake normal map (Blender)…** (`scene3d/normalbake.rs`, `src/blender.rs`, script `tools/blender/kiln_bake_normal.py`). Select detailed, Shift+click simple. The simple one must be unwrapped (automatic texture placing is rejected: it bakes flat).

## Changes from the 2026-11-29 sweeps

- F10: clearer error messages.
- G7: side panel values no longer cut off.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-02: node editor: Shift+drag select, Ctrl+G groups, double-click a line to bend it (see Architecture.md, Node editors).
- 2026-12-02: while the selection follows the pointer (G, or after an extrude), W E R switch to move, rotate or scale (confirms the current one first), so Shift+E then R scales the extruded face. TrenchBroom wording removed.
