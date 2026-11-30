# Why (old code comments)

Grep-only archive. When Kiln went comment-free (2026-11-23), the code comments that explained a reason, trap or workaround were kept here, grouped by file. Read only the section for the file you are editing. Full old comments: `git show c5f90ed:<path>`.

**2026-11-30 folder move:** entries below may name old paths. Top-level files now sit in `src/{app,ui,project,formats,gfx,audio,lang,services,platform,util}/` under the same names; tests moved to `tests/unit/`.

## src/modules/rig2d/doc.rs
- Triangle list and uvs of the current mesh (cached; computed on the fly if the caches were never filled).

## src/export.rs
- painted layer masks and the clipping base: both are looked up in document px through the layer's original rect (layer.wgsl `mask_at` / clip), so they never move against the layer
- multiply: Godot's BLEND_MODE_MUL ignores alpha, so transparent texels must be white (no change) and the tint is baked in
- scale: a visibility switch holds the previous value until just before its frame, so the layer pops instead of shrinking over one frame
- `<name>.glb.import` hooking up `script` (a res:// path): new when there is none, otherwise only an empty import script entry is filled in.
- A small Rig 2D document exercising what the Godot export must carry over (checked by tests/godot_export/check.gd, folder rig2d/):

## src/gpu/group_test.rs
- the flat (non-isolated) result differs in the overlap: that is the bug being fixed

## src/gpu/liq2.rs
- Render liquid `lq` at time `t` into `color` (a render target of the liquid's size). Never panics and never raises a wgpu validation error into the app:
- drop layers that have not been drawn for a while, then the oldest ones while over the pixel budget (never the one just drawn)
- The pass keeps pipelines in process-wide statics, so the tests of this module must share one device.
- Every style x mode through the GPU pass; the glow target holds the chosen colour (custom vs follow) and is empty without glow; an extreme liquid never raises a GPU error.
- garbage parameters are sanitised, never a GPU / panic

## src/gpu/procs.rs
- Render the liquid field (`prims`, target px) into `t` (must be a render target).

## src/hearth.rs
- fall into shadow; shading is in discrete faces, never a gradient or gloss. (The baked brick chimney and cedar beam were retired on
- a bug

## src/home.rs
- Layout is design H3 (KLN-1, owner picked it 2026-11-28): pinned row, one row of recent files, then every module in packed columns.
- Searching fades the rest instead of hiding it, so nothing on the page moves while typing. Enter opens the lit one.
- `pins: None` means the owner never changed them (defaults shown); `Some` is their own list, even when empty.
- The pinned row only appears with more than six modules on the wall, or once pins were set by hand.
- Pin keys are Ctrl+1 to Ctrl+6 because plain digits belong to the search box.
- The saved preview of a file, loaded once and again whenever it is re-captured.

## src/import/clip.rs
- Colour tiles are 256x256 of [alpha plane | BGRX plane]; masks are 1 byte/pixel; tiles never stored take the offscreen's InitColor.
- every read is bounds-checked: a truncated / hostile file yields None / an error, never a panic

## src/import/gltf_rig.rs
- KILN_DOC=<file.kiln>: a saved project's rig (with its own effect layers) instead of the witch
- KILN_ONLY=<node id>: hide every other layer (debugging one layer)

## src/main.rs
- window geometry comes only from our prefs (eframe's own window persistence is off so the two never fight)
- end the process right here: worker threads (audio, file watchers, exports) or a slow GPU / audio driver teardown must never keep an

## src/plugins.rs
- A module file must say it was built for exactly this engine.
- Loaded libraries are never closed: their code may be running in the window at any time.
- Safety: module files are built from this repository against this exact engine (checked by `ABI` below and by the dynamic linker,
- which refuses a file whose engine symbols do not match). Loading runs no code besides the entry point.
- Load every module file in the data folder; files that do not fit this engine are left for `fetch` to replace.
- written beside its final name and renamed, so a half-written file is never loaded

## src/project.rs
- Read a piece of a project. A failure is recorded instead of silently dropping the data.

## src/modules/rig2d/runtime/mod.rs
- World <- layer-local matrix of every vertex of layer `id` at `pose` (the linear-blend skin matrix for a bound layer, the node world otherwise).

## src/modules/rig2d/runtime/phys.rs
- evaluating in another order must not change anything

## src/modules/rig2d/runtime/scene.rs
- a node cannot ride a bone that is driven by... itself: bones never depend on nodes, so no cycle is possible

## src/rigasset.rs
- one rectangle for every clip, so switching clips never makes the character jump

## src/screenfx/render.rs
- pipeline compilations so far (tests: slider changes must not bump it)
- Run the active items of `stack` over `input` into `dst` (never the same texture). `in_straight` = input has straight alpha (layer textures); `out_straight` likewise for dst.

## src/screenfx/timetests.rs
- Pixel-level GPU tests for time handling: every time-varying template must keep animating (and not degenerate) at t = 0.1, 100.1 and 10000.1.

## src/screenfx/timetests2.rs
- More pixel tests: audit of every time-varying template at large playhead times, and big particles never clipped to their cell.
- Biggest particles must not be clipped at their simulation cell: no hard edges (adjacent-pixel jumps).

## src/sfx/bank.rs
- Regions (start, end in seconds) of sound separated by silence: `thresh_db` below peak counts as silence, a gap must last `min_gap` s,

## src/sfx/fx.rs
- Look-ahead free brick-wall: per-sample required gain, smoothed backwards (attack) and forwards (release) so it never overshoots.

## src/shell.rs
- A workspace by id. The `built` checks are compile-time constants, so a module build never reaches the other constructors and the
- Something that replaces / ends the current project: runs right away, or after the Save / Don't save / Cancel prompt when there are unsaved changes.
- so a second Kiln never touches it and a crashed instance's file is recognisable (its lock is free) and offered for recovery.
- stale lock without an autosave: its instance exited cleanly or never saved
- a tab restored from last time that was never visited: give it its document (reopens its last file) first
- a workspace that fails while saving must not take the others (or the app) down with it
- Unsaved changes? Headless test runs (no data dir) never prompt.
- keep the recovered work on disk as this instance's autosave until it is saved (a crash now must not lose it again)
- tabs without entries in the file do not keep the previous project's data. Returns true on success.
- the sound bank and texture library are shared by every module: a file only fills them in, it never wipes what others use
- Shared textures from a file: all of them into an empty library (`replace`), otherwise only the ones it does not have yet.
- a clean close (saved, discarded or nothing changed) drops this instance's autosave; otherwise it stays for recovery
- ---- project shortcuts: consumed so tabs never see them as well
- Shown instead of a workspace that crashed. Returns 1 = try again, 2 = reset the workspace.
- shortcuts typed here act on this module (the main window never sees this window's keys)
- SAFETY: set before any audio thread starts; the audit runs alone with --test-threads=1
- Whatever is on disk must never take the app down: a damaged project, wrong files, empty files.
- Save, load, save again: every workspace must come back with what it had.

## src/modules/animate.rs
-   the animated objects of that clone (never the real scene), so Build always shows / edits the rest pose. Scrubbing and playing are
- export: clips must be in the GLB, named with -loop for the looping one

## src/modules/brushes/procreate.rs
- key set (`pc_defaults.rs`) because Procreate 5 crashes on brushes that miss keys or curve objects.

## src/modules/brushes/sut.rs
- blob layouts and the rule that `VariantShowParam` must be present come from the csp-format project's writer, which was

## src/modules/scene3d.rs
- Snap moves to the vertex under the pointer instead of the grid; menu opened by a key at the pointer (0 merge, 1 extrude).

## src/modules/scene3d/atlas.rs
- so every face owns unique texels (paint never bleeds between faces). Island building is parallel over meshes.

## src/modules/scene3d/bvh.rs
- Bounding-volume hierarchy for ray picking: O(log n) per ray instead of testing every triangle.
- leaf `a` must be offset into `prims`: build_rec leaves a=0, so patch afterwards by walking in order

## src/modules/scene3d/checker.rs
- Do two convex-ish polygons on the same plane overlap with some area? (separating axes in the plane, small margin so touching edges do not count)

## src/modules/scene3d/csg.rs
- it gets an opening, with no walls because it has no thickness.

## src/modules/scene3d/entities.rs
- Invisible volume entity (its mesh is never exported or collided with).

## src/modules/scene3d/gizmo.rs
- `snap`: grid step for translation (0 = off); rotation snaps to 15 degrees and scale to 0.25 whenever `snap != 0`.

## src/modules/scene3d/glb.rs
- because Godot drops the suffix on import ("Door-col" and "Door" would clash).
- Unique file stems for the exported materials and textures (two materials called "Glass" must not share one .tres).
- otherwise a StandardMaterial3D with the engine settings and links. `tex` = the texture's path (relative), `stem` = unique file stem.
- Godot import settings written beside a new bundle (never over the user's own): the post-import script, textures embedded
- materials on painted faces need a .tres too: Godot's glTF import never uses vertex colours as albedo

## src/modules/scene3d/helpers.rs
- Rebuilt only when the scene or selection changes, never per frame.
- the exported volume is the mesh's bounds, so that is what gets drawn

## src/modules/scene3d/model.rs
- * Meshes live in `Arc<EMesh>` so undo snapshots / clones of the whole scene are O(objects), never O(vertices).
-   Anything that mutates the public fields directly must call [`BuildScene::touch`] (structure) or [`BuildScene::touch_xf`].
- * Materials point at textures of the shared library (`Shared::textures`, by id) - Build never owns pixels.
- A shape key (morph target): absolute vertex positions, must match the mesh's vertex count.
- A mesh turned into a fog wall: exported to Godot as Area3D + FogVolume sized to the mesh's bounds, never as a model.
- Hole shape: drawn as a red cage and never exported; "Cut holes" subtracts it from the meshes it touches.
- A reference image to model over: drawn in the view, never exported.
- Geometry revision (not serialised): changes whenever `mesh`, materials of faces, colours or morphs change.
- (moved vertices keep their own weights, a plain move must not re-skin them)
- Never leaves a vertex unweighted while any old vertex is weighted (falls back to the nearest weighted old vertex, no search cap).

## src/modules/scene3d/modifiers.rs
- the *evaluated* mesh, computed once per (mesh revision, stack, shape-key weights) and cached here, never per frame.

## src/modules/scene3d/ops.rs
- Skinned copies (`ids`, `map` = original -> copy) must not share bones with their originals: the skin cancels the mesh transform, so a copy
- Selected faces in face mode; otherwise the whole mesh (every selected mesh in object mode). Smooth always works on the whole mesh.

## src/modules/scene3d/picker.rs
- culled with per-object world boxes (tested in parallel). Used on clicks / tool placement, never per mouse-move over big meshes.
- A helper hidden behind a mesh is only taken when it lies inside that mesh's bounds (a bone inside its character), never through a wall.

## src/modules/scene3d/play.rs
- Esc stops; so does any Ctrl / Alt shortcut, so switching modules never leaves the mouse captured
- fixed small steps so fast moves never tunnel through thin walls

## src/modules/scene3d/render.rs
- What each view slot last drew: an unchanged frame (idle repaints, hovering the UI) reuses the picture instead of re-rendering.
- the key only holds the skin *layout* (pose changes re-run the skin compute pass, never a CPU rebuild)
- same size, unskinned: rewrite the buffer in place (a vertex drag then never re-records the scene bundle)

## src/modules/scene3d/render/ext.rs
- Per-frame time / fog update of the custom materials (cost: O(custom materials), never O(scene)).
- Start painting texture `t` on the GPU: the viewport immediately shows the canvas instead of the uploaded texture.

## src/modules/scene3d/sel.rs
- Why a mode button is locked.

## src/modules/scene3d/shaders/helper.wgsl
- the fog colors are linear and the scene is tonemapped: the sky goes the same way, or fog never meets the horizon

## src/modules/scene3d/tools.rs
- Direct-manipulation modelling tools: drag on the mesh instead of pressing panel buttons. Drags edit a preview rebuilt from the object as it was

## src/modules/scene3d/viewport.rs
- a tool keeps the selection mode it works in, so a mode it cannot use is never current
- Where the knife would land: a corner of the face under the cursor if close on screen, otherwise the nearest point on its edges (local space).
- Alt-click = material eyedropper: meshes only (a bone in front must not swallow the click)
- Tab (focus navigation) would otherwise park focus on the first button and kill every shortcut: drop non-text focus
- RMB held = fly mode: W/A/S/D/Q/E move the camera, they must not switch tools / select all

## src/modules/cut/render.rs
- `atempo` steps for a speed (each step must stay within 0.5..2).

## src/modules/desk/mind/render.rs
- Shapes must have been laid out on an earlier frame so their glyphs and pictures are already on the GPU.

## src/modules/dialogue/expr.rs
- "" when fine, otherwise the problem (empty text, syntax error, unknown variable or function).

## src/modules/dialogue/ink.rs
- is a branch target or is reached from more than one place; straight runs of nodes stay inline. Choices are sticky (`+`) because

## src/modules/foley.rs
- Min / max peaks of a sound in `n` columns (cached: a sound's audio never changes).

## src/modules/generate.rs
- The shared texture lab / UI toolkit used by GENERATE, PATTERNS and NODES lives in `src/texgen/` (mounted here because `main.rs` is not ours to edit).

## src/modules/jams.rs
- A one-line rounded tag that never wraps its text: in a wrapped row it moves to the next line as a whole.
- Jams live in the data folder (see `store`), so they never go into project files and never count as unsaved.

## src/modules/library.rs
- never keep (and let Delete / Export act on) selected assets that the current filter hides
- the export thread panicked: clear the job instead of showing progress forever

## src/modules/library/thumbs.rs
- A cell reserved for GPU-drawn (animated) content. Returns the slot; `fresh` is true when the caller must draw it.

## src/modules/mod.rs
- files when the engine is built with the `plugins` feature (see `plugins.rs`). Fonts is loaded by path so that its sub-files resolve
- The change log lives outside `Shared` so that `Shared { textures, next_id }` literals elsewhere keep compiling; there is one live library per process.
- tests never open native dialogs
- The project was just written by an explicit save (never autosave).
- Forget the current project (New project, and before every project open so tabs the file has no entries for do not keep old data).
- Cheap project-content revision for the unsaved-changes / autosave check: any value that changes whenever `save_entries` would change
- dialogue whose Set node adds a number to a text variable: the runner must warn and skip, not stop with a script error
- expressions Kiln accepts must run in Godot's Expression, and the ones Kiln flags must fail there too

## src/modules/music.rs
- Starter instruments + sounds: only for a brand-new project (deleting the last sound must not bring the starters back).
- the worker panicked (dropped its sender without a result): clear the job instead of showing progress forever

## src/modules/music/arrange.rs
- Output and input delays come from the drivers' timestamps; the Studio's "extra latency" setting covers what they do not report.

## src/modules/music/engine.rs
- Hand a finished player to the UI thread for freeing. Only when both the queue and the reserve are full is it dropped here (never in practice).
- the chosen device when it still exists, otherwise the system default (graceful fallback)

## src/modules/music/export.rs
- rendering in 64 vs 4096 frame blocks (audio callback sizes) must match: sample-accurate scheduling

## src/modules/music/model.rs
- DAW audio track (plays `clips` instead of notes)

## src/modules/music/tracker.rs
- the widget must be registered under `id` (not the allocator's auto id) or egui drops keyboard focus at the end of the frame

## src/modules/office.rs
- engine because other modules use them too; the three workspaces are separate module files in the `plugins` build.

## src/modules/office/present.rs
- decks saved before the object slides have no "v": they hold Markdown and must be converted

## src/modules/office/rich/doc.rs
- Scribe's old Markdown text: converted into `blocks` on load, never written

## src/modules/paint/buf.rs
- GPU uploads scale with what was painted, never with the canvas size.
- Size changed since the last GPU upload (texture must be recreated).
- Write one pixel (must be inside the canvas); the tile is saved on first touch.

## src/modules/particles.rs
- Advance by `dt` seconds. Bursts fire whenever the effect loops round.

## src/modules/patterns.rs
- Pixels unchanged but the bake (layout / repeat) must be redone, which also refreshes the Animate source and the cube.
- the home tile is never changed (it is where the guides are).
- Anti-aliased round pencil / eraser: drawn as one smooth capsule from the last pointer position to the new one instead of separate dabs.
- Upload what changed in the cell (only the dirty rectangle) and re-bake the layout texture once the pixels settle (never mid-stroke).
- one lower zoom bound for fit and wheel: a tile never gets smaller than ~6 screen px (and never below 0.05x)
- picking mid-stroke ends the stroke (what was painted so far stays) instead of painting and picking at once

## src/modules/patterns_hd.rs
- Pattern brush / pattern fill designs: (label, needs an even repeat count per tile because rows are offset by half).

## src/modules/playtest.rs
- Playtest: tester feedback and bugs in one list. Each report has a kind, severity and status, the build and tester, steps to
- quick capture line, pictures pasted into it, focus request */ quick: String, quick_shots: Vec<(u32, u32, Vec<u8>)>, focus_quick: bool, flash: Option<(u32, f64)>, /** kanban board instead of the list */ board: bool }
- Quick capture: the line typed in "Report a bug…" becomes a report with the last report's kind, severity, build and tester,
- The "Report a bug…" line with its preview of what Enter adds.
- Parses a quick-capture line: `!high` severity (any prefix of Low/Normal/High/Blocker), `#bug #feedback #idea #crash` kind

## src/modules/pose.rs
- Turn joint `j` so that a direction of its part, `from` in the world, points along `to` instead.
- skin weights: nearest bones by distance to each bone's segment; a side's limbs never take the other side
- smooth the weights over the surface (a few Laplacian passes), so joints bend in soft bands instead of tearing where the nearest
- bone flips; each side's limbs still never take the other side's skin

## src/modules/rig2d.rs
- history is capped by steps and by memory: big rigs (tens of MB per snapshot) keep fewer steps instead of eating gigabytes
- Undo / redo during a canvas drag: drop the drag so its stale start state is never committed on release.
- existing mesh offsets / rest vertices stay in the same image position because only the origin moved
- only a text field counts as typing; a button that got focus through Tab must not swallow the shortcuts (or keep Space/Enter)
- contour mesh + bone physics: the baked glb must still build, and the clip must contain the physics bones' channels
- plain Alpha instead of Godot's depth pre-pass (deformed layers vanished with it): post-import script + the .glb.import entry that runs it
- glTF / GLB rigs (Moho exports) open here only while this tab is showing; otherwise the Build tab keeps claiming them as 3D models
- a rig is open: ask (add the picture as a layer, or replace the rig) instead of doing either silently

## src/modules/rig2d/bend.rs
- control points of the path (world, y up); `smooth` runs a Catmull-Rom spline through them, otherwise it is a polyline
- the tip is at `s0` instead of `s1`

## src/modules/rig2d/chrome.rs
- Export is the one ember button, pinned right-most outside the scrolling row so it never slides out of sight
- centred, but never above the top of the canvas when the window is short

## src/modules/rig2d/exportui.rs
- destination for the next export instead of asking (re-export after save) */ pub forced: Option<std::path::PathBuf>, /** what the last finished export wrote to: (kind, path) */ pub rec: Arc<std::sync::Mutex<Option<(u8, std::path::PathBuf)>>> }

## src/modules/rig2d/ext.rs
- paths in the source file that are not wanted in the rig (left out when it was linked): sync never adds them
- Editor-only: set while ghost (onion) lists are built so they do not overwrite the live liquid textures.

## src/modules/rig2d/fx_layers.rs
- Write one value: as a keyframe when the parameter is animated (in ANIMATE / play view), otherwise into the stack.

## src/modules/rig2d/fx_tracks.rs
- True when the curves view should show effect parameters instead of channels.

## src/modules/rig2d/liquid.rs
- Centre of the bounds in local coordinates; `recenter` moves the path so that this becomes the origin and returns the shift.

## src/modules/rig2d/liquid2.rs
- bursts instead of one continuous stream: bursts per second and the length of each (s)
- Every preset x mode x extreme parameters (zero viscosity, zero drops, zero length, extreme gravity ...) must neither panic nor produce NaN / inf.
- and run the solver + packing + sanitiser each time; nothing may panic and sizes must stay inside texture limits.

## src/modules/rig2d/meshui.rs
- weights may sum to less than 1 (the rest of the vertex stays in its rest position), so add / subtract trade weight with the other bones instead of renormalising (renormalising pinned a lone bone at 1)

## src/modules/rig2d/minipv.rs
- frozen: the preview's own time must not re-render the live liquid textures the canvas shows

## src/modules/rig2d/qa.rs
- Animate: dragging a bone bends its chain to follow the mouse (IK); `ik_full` = up to the root bone instead of bone + parent
- Switch Simple mode: tools and panels it hides are left (tool back to Select, dope sheet instead of curves) and the choice is saved.
- Opening a file while a rig is open: ask instead of silently adding layers or replacing the rig.

## src/modules/rig2d/selection.rs
- bumped whenever the undo history changes the document (cheap change token for the Library export closures)
- Delete key (canvas, trees, lists): keys win while the timeline is hovered (or the pointer is off the scene); otherwise the whole selection.
- over the timeline Del only ever deletes keys (effect keys are handled by fx_tracks in the same frame): never the selected layers

## src/modules/rig2d/text.rs
- Lettering coverage + outline, cached on the fields that shape them, so tail / bubble / colour edits do not lay out and dilate the text again.
- re-fitted to the new shape (re-skinned with `sharp`); otherwise (undo / load) the stored mesh is authoritative and only rebuilt.
- below the layer's screen bounds (the tail included), so the box never covers the bubble being edited; kept inside the canvas

## src/modules/rig2d/timeline.rs
- Setup: the timeline is read-only and teal-washed; any click explains why and offers Animate

## src/modules/rig2d/visib.rs
- visibility of the node itself (key at the playhead in ANIMATE mode / playback, base otherwise)

## src/modules/shaders/preview.rs
- Number of pipeline (re)builds so far (observable in tests: parameter edits must not bump it).

## src/modules/shaders/wgsl.rs
- One module per stack *structure*: parameter values are never baked into the text, they live in the uniform block

## src/modules/studio.rs
- extra recording latency (ms) the drivers do not report (USB converters ...); the DAW shifts recordings earlier by this much

## src/modules/studio/kit.rs
- between the two sides it gets its own row underneath instead of overlapping them.

## src/modules/studio/rec.rs
- frames that do not fit (drain thread stalled) are dropped whole, so the frame count stays true to what was kept

## src/modules/world.rs
- commit once the pointer is up: one undo step, one transform-counter bump (never per drag frame)
- round-trip the export text: the .tres must reflect the edited environment

## src/texgen/animenc.rs
- production-grade); H.264 uses NVENC on the GPU when ffmpeg has it, otherwise libx264.
- Centisecond delays whose running total tracks the exact timeline (12 fps -> 8,8,9,8,8,9 ... instead of drifting). Browsers clamp < 2 cs to 10 cs, so keep >= 2.
- One global palette for the whole clip (stable colours between frames): exact when the clip has <= 255/256 colours, otherwise NeuQuant trained on an

## src/texgen/ui.rs
- Thumbnail texture for `key`; `render` fills a 64x64 source on first use (a few per frame so the list never hitches).

## src/theme.rs
- 1/2 + Noto Sans Math merged, see tools/build_icon_font.py), placed FIRST in every family so icons never mix designs; it has no
- "⋯" overflow menu: rare or advanced actions live here instead of crowding the bar.
- play, delete... Use it instead of typing "^", "v", "x", "▲" or "✕" into a button, so every panel's small buttons look the same.
- The heat must stay cheap: one full-HD field (the biggest case, drawn ~25 times a second) well under a millisecond or two.

## src/unity/mod.rs
- glTF is right handed and glTFast mirrors X to bring it into Unity's left handed space. Position and rotation of things Kiln places itself must do the same.

## auto_export.rs
Kiln only overwrites a game file it wrote itself (hash kept in .kiln/export_state.json). It never touches .import or .uid files, which stay in git so import settings and IDs survive. The list of outputs (kiln/exports.json) is committed so a fresh clone knows what to rebuild.
keep_godot_ids: a sidecar whose uid changed was recreated by Godot, so the saved one is put back; same uid with other settings is a real edit, so the backup follows it. Scene and resource files keep their header uid the same way, and edit detection ignores that uid.
Tested 2026-11-29 with the real engine: headless --import left an orphan .import in place, and a restored one kept its uid.
