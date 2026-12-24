# Rig

- Tab ids: `rig2d`
- Source: src/modules/rig2d.rs + src/modules/rig2d/*
- Reference apps: Spine, Moho, Live2D
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Bar: Setup or Animate, then Show, the zoom and Export. Below it one options row for the tool in use, always there. Tools in the column at the left, layers and bones over the inspector at the right, timeline below. Simple (in Show) hides the tools and panels that emotes and quick animations do not need.

## Code map
- `Rig2d` in rig2d.rs; `ui` lays the screen out, the canvas goes in the middle.
- `chrome.rs`: `toolbar()` (the bar), `show_menu()` (what is drawn and previewed, the panels, Simple), `tool_rail()` with `BASIC_TOOLS` and `MORE_TOOLS`, `options_row()` (its controls: `tools.rs` `tool_options()`), `shell_menus()` (Import options in the ☰), `coach()` (what to do next, in the status bar), the empty state.
- `docks.rs`: the panels on `ui::dock::host`. Look, Wind and gravity, Cameras, Drive controls, Assets and Preview start hidden; Preview floats when it first opens. `panels.want` brings one to the front, `panels.flip` shows or hides one (P), `panels.put_scene_away` hides the first five.
- Messages: the status bar says what to do next (`coach()`, with `weights_step()`), or the last result. `nudge()` shows a notice when something is not possible or the mode changed by itself. Nothing writes hints on the canvas; names show there only while picking (`smart_overlay`) or with Bone names on.
- `minipv.rs`: the Preview panel (P). It frees its pictures while hidden.
- The Look panel's pictures: `screenfx::filter::Previews`, drawn once on the demo scene.
- Where things are: add effect layers, swap sets and groups, duplicate and delete in the Layers panel; cameras and the camera view in Cameras; what can be done with the selection in the inspector; onion skin in the timeline's ⋯; Tip follows the mouse (IK) in Select's options in Animate mode.
- Export window: `exportui.rs` (`open_export()`), formats and settings in one place.

## Status
- 2026-11-17: new bones are named after their parent's chain (arm -> arm_2 -> arm_3); root bones boneN (create_bone).
- 2026-11-17: bone list 'Groups' section (bonesui.rs): bones sharing a base name (penis, penis_2… / tail1, tail2) get a collapsible folder; click selects all, Skin binds the selected layers to the whole group.
- 2026-11-18: dope sheet has a pinned "All keys" summary row (timeline.rs, keyops::key_groups): one diamond per time for every key; click/shift/marquee/drag selects or moves the whole frame. With All targets, header rows get per-target summary diamonds. Keys menu: Select frame at playhead, Duplicate at playhead. Loop uses the selected keys' targets (else selection, else all). Timeline "Reset" menu: bones to Setup + key (Shift+R now always keys) and mesh deform to Setup + key (qol::reset_deform). Not hand tested. 2026-11-18 later: All keys row also covers visibility, switch, drive and effect-param keys via a frame selection (x.frames; keyops XRef extras: move/copy/paste/delete/loop carry them; x.xclip, clip_frames pastes onto the same targets).
- 2026-11-18: GLB export: opacity ~0 = hidden (hide morph / scale 0), fades = KHR_animation_pointer baseColorFactor (Godot 4.7 imports as mesh:surface_0/material:albedo_color); deform bake limit (480) now counts only clips with ffd keys for that layer. Found via friend's monsterpeniscg.krig (opacity-key swaps, Hard edges ticked).
- 2026-11-18: RIG_IMPORT_SCRIPT _fix_tracks repairs Godot's KHR_animation_pointer albedo_color track paths (name-only, broke for skinned layers under Skeleton2D/Skeleton3D). Released 0.16.3.
- 2026-11-18 Godot export audit (export.rs): camera zoom = ymag pointer only, import script doubles Camera3D size; clip_names() unique + "-once" for non-looping names Godot would loop (import script strips, LOOP_NONE; sfx/Unity/morph names share it); blend mul/add/sub via material-name suffix applied by import script (multiply pre-whitened, can't fade); tint = linear baseColorFactor, animated colour written sRGB (Godot doesn't convert tracks); flicker/tint fx -> colour track, not morphs; painted masks + clipping baked into texture alpha; import script re-inserts hold keys before scale-0 switches (Godot resamples at 30 fps); cutout exports partial/animated-opacity or blended layers as BLEND; notes for group blend, animated screen-fx params, shade, >256 layers, >16384 px. Regression: check_rig2d in tests/godot_export/check.gd + rig_fixture in dump_godot_exports. Left: non-30-multiple fps can shift switches by 1/30 s.
- 2026-11-18: Layered PSD export (src/formats/psd.rs writer, export::psd_layers): Export window 'Layered PSD' (kind 9) writes source layers/folders/opacity/blend at canvas positions; also Pixel 'This frame with layers (PSD)'. Not hand tested.
- 2026-11-18: Setup locks the playhead (scrub/drag/goto/frame keys nudge "Switch to Animate"; Play switches to Animate); dope sheet in Setup is teal-washed, read-only, curves hidden. Mode colour coding: every card edge (toolbar, layers, inspector, timeline) + canvas frame + badge = teal in Setup, red in Animate (`mode_col`, `playhead_locked` in rig2d.rs).
- 2026-11-18: Export window kind 10 "Kiln asset (Level, Scenes)": `rigasset::bake` renders every clip into same-size sheets (union bounds, ≤8192 px) to data_dir/rig_assets/<name>/ (asset.json + <clip>.png). Used by Level rig sprites and Scenes. `export::render_frames_in` = render with fixed bounds.
- 2026-11-22: clip order: drag clips up / down in the timeline clip dropdown (timeline.rs `clip_list` (returns pick + drop), `drop_clip`, `slot_index`; one undo step). `doc.anims` order = dropdown order = exported clip order (.glb animations, Godot, Unity). Windowless test: `cargo test --release clip_order_tests` (drags inside an open egui ComboBox). Note: Godot's AnimationPlayer lists clips alphabetically, so a game that sorts by name ignores this order.

## Godot export, screen effects and sounds (moved from Developer notes, to sort when this note is rewritten)
- Screen effects travel as shader passes in the glTF extras of a `Kiln_FX` marker node; `kiln_fx.gd` renders a hidden copy of the model in per-slice SubViewports (layers between two effect layers are one slice, so an effect only changes what is below it), runs each effect as a pass and shows the result on a canvas-sized plane. Every frame the copy mirrors the original's bone poses, node transforms, visibility and material overrides, so animate and edit the ORIGINAL model as usual (AnimationPlayer blends, AnimationTree and scripts all show).
- Clip sounds travel as an event table on a `Kiln_SFX` node; the same script plays them when the AnimationPlayer passes their time. 3D bundles from BUILD / WORLD attach the script to the scene root when clips have sounds.
- Effects match Kiln in Compatibility and Forward+ / Mobile (the display plane decodes the passes from display to linear light there); in Forward+ translucent layers of the model itself blend in linear light, so they look slightly stronger.

## Log
- 2026-12-10 (QA-0039): the selected layer rows in the Layers panel are drawn with a full-width selected fill and an accent bar on the left (theme/rows.rs, used in rig2d/lists.rs), so the active layer is visible at a glance.
- 2026-12-11 (QA-0059): in Setup the dope sheet note ("Setup · rest pose · timeline locked · Tab = Animate", with a lock icon) sits on an opaque plate (`theme::note_plate`, theme/plate.rs), so the second lines, row bands and playhead stop at its edge instead of running through the text.
- 2026-12-23 (plan 2.23): the timeline is the shared `ui::timeline`. `dope.rs` builds its rows and keys (`lanes`) and carries out its acts (`timeline_act`); `timeline.rs` holds the clip and key commands and the bar (`timeline_bar`). Rows fold per bone or layer, a click on a name selects it, the clip's end can be dragged. The bar is always one row: under `NARROW_BAR` the clip menu, Edit keys, Curves and the zoom are in its ☰ and Set key is an icon.
- 2026-12-23 (plan 6.11): the row of 22 to 25 buttons became a tool column and a short bar; the two bars that floated over the canvas are gone (their actions were all in the inspector and the Layers panel).
- 2026-12-23 (plan 6.12): Preview is a panel, the inspector lists no keys (F1 has them), one message per state, the mesh shows with the Mesh tool only (Show, Mesh of the selection turns it on elsewhere).
- 2026-12-24 (UI plan 9.2): Layers rows carry a small picture of the layer (`layer_thumb`, the layer's own texture, shared with the swap set card); the layer and bone buttons are at the foot of their panels; the fold column only stands while there is a folder; Animate has no red dot (its tooltip says it records keys).
