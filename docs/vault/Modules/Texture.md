# Texture

- Tab ids: `texmix, generate, patterns, shaders, nodes` (`texmix` is the Build tab)
- Source: src/modules/texmix.rs, src/modules/generate.rs, patterns.rs, patterns/hd.rs, shaders.rs + shaders/, nodes.rs
- Reference apps: Substance Designer, Material Maker
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Five tabs Build / Generate / Patterns / Shaders / Anim nodes; preview (2D + 3D) prominent; parameters right; primary Export.

## Code map
- The five tabs are switched by the shell's module bar (Build · Generate · Patterns · Shaders · Anim nodes; Build = `texmix.rs`, layered seamless textures). Every one has `theme::top_bar`: left = what you work on (name / mode), right = **Export** (primary, popup) + ⋯ where needed.
- Shared Texture kit at the bottom of `generate.rs` (`pub(super)`, used by patterns.rs and nodes.rs): `stage_frame`, `view_bar` (strip on top of a preview: view toggles left, readout right), `stage` (2D square + 3D cube column, Substance style), `toggle`, `name_field`, `linked_chip` ("In project as …"), `inspector_title`, `project_items` (Export > Project texture: add / update / keep updated), `anim_ui` + `anim_tick` (Animation section of the inspector; the main preview plays it), `anim_export` + `flip_settings` (Export > Animation: sprite sheet, add to project, GIF/APNG/MP4/WebM/MOV).
- `generate.rs` `GenerateTab::draw`: left = generator library (thumb rows by group), centre = view bar (Tiled 3×3, 3D cube) + stage, right = inspector (title, New seed / Randomize / Reset, Output size + seed, Parameters, Post effects, Animation). `export_menu`: PNG, project texture, Apply to a texture (Replace / Overlay submenus; the Paint mailbox pre-selects the target), animation.
- `patterns.rs` `Tab::ui`: top bar segmented **Draw | Generate** (`Mode`), name, Undo / Redo (Draw). `design_ui`: left = tool grid (Draw / Shapes / Texture / Color) + "<tool> options", centre = view bar (Recentre, Grid, Export area, 3D cube) + infinite canvas (`canvas`), right = Colors + Tile (size, Edit tile menu, symmetry, layout, neighbours) + Animation. `design_export`: output size chips / tiles across, PNG, project texture, animation. `generate_ui`: library left (Patterns, Motif scatter, Filters), view bar (Repeat, layout, Turn, 3D cube), inspector right (Source for filters, Output tile size, Parameters, Animation); `gen_export`.
- `shaders.rs` `Tab::ui`: top bar segmented **Material | Screen effects**, shader name; right = Export (popup `export_menu`: this shader, Copy code, all shaders into a folder), ⋯ (New from preset, Rename, Duplicate, Delete, Reset to generated code), **Code** toggle. Left `list_panel` (+ New preset menu, right-click rename / duplicate / delete), centre `preview_panel` (view bar: shape segmented, texture, Fog / Vertex colors / Spin), right `fx_panel` effect cards (`card`), bottom `code_panel` only while Code is on. Screen effects = `crate::screenfx::ui::FxLab` (not in this module's files; its export stays in its own panel).
- `nodes.rs` `Tab::ui`: top bar "Animate [texture ▾]", Presets menu, + Add node menu | ⋯ (Remove animation), Export (`export_menu`: frames, sprite sheet PNG / add to project, animated image or video, engine shader). Centre = graph (`editor`) with Fit view strip; right = live preview, play / speed, Output values. Empty states: no texture (go to Generate / Patterns / Paint), no graph (Scroll / Water / Empty).
- Status strings become toasts via `tabs::flush_status` (auto-update publishes stay silent).

## Status
- 2026-11-17: redesigned. Mode/export clutter out of the panels: every workspace has one Export popup (PNG, project texture, animation exports, engine files) and the panels only hold parameters. Animation moved from a separate mini preview into the inspector; the main preview plays it. Generate gained Save PNG and sprite sheet export. Shaders: code panel hidden behind a Code toggle, floating preview toolbar became a view bar. Nodes: left texture/preset panel became top-bar menus, graph is wider. Windowless shots leave the 3D cube off (`!cfg!(test)`): the test renderer cannot build the cube pipeline (pre-existing).
- Hand-test: Export popups in all four (save dialogs, Add / Update texture, Replace / Overlay submenus from a Paint "send to Generate"), Animation section + preview playback, Draw undo/redo in the top bar, shader Code toggle + edit as code, Screen effects mode, node Presets / + Add node / Del key.

- 2026-11-28: Build tab (src/modules/texmix.rs): layered seamless textures.

## Changes from the 2026-11-29 sweeps

- G20: sub-tab names no longer shrink to ellipses.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-02: node editor: Shift+drag select, Ctrl+G groups, double-click a line to bend it (see Decisions "Node editors share one kit").
