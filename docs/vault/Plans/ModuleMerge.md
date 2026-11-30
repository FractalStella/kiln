---
tags: [plan]
---
# Fewer modules, nothing lost (2026-11-30)

A proposal. Nothing is built. Based on reading the code. Nothing was run, compiled or tested.
Related: [[Plan3D]] · [[DuplicateAudit]] · [[ModelParity]]

## Ranked

S = small, M = medium, L = large. "Removed" is a rough guess at net lines.

| # | Change | Tiles | Effort | Risk | Lines involved | Removed |
|---|---|---|---|---|---|---|
| 1 | **Animate into Model** | -1 | S-M | Medium | 1,712 | 250-400 |
| 2 | **Sound FX into Audio** | -1 | S | Low | about 200 UI + shared engine | 70-120 |
| 3 | **World tab into Level** (one Environment panel) | 0 (1 tab less) | S | Low | 304 + one panel | 80-150 |
| 4 | **Scenes into Story** (a tab, not Forge) | -1 | S | Low | 637 | about 0 now, 50-120 later |
| 5 | **One undo history** (shared backend) | 0 | M, in steps | Low each | about 25 histories | 200-400 |
| 6 | **One pixel drawing core** (shared backend) | 0 | S-M | Low | 4 copies | 80-150 |
| 7 | **Pose into Model** | -1 | L | High | 1,229 | 200-400 |
| 8 | **Rooms split into Level and Model** | -1 | L | High | 1,048 | 150-350 |
| 9 | Anim nodes onto the 3D node editor | 0 | M | Medium | about 360 | 80-120 |
| 10 | One waveform widget | 0 | S | Low | 6+ drawings | 60-120 |
| 11 | One keyframe timeline kit (Rig + Animate) | 0 | M-L | Medium | about 900 | 150-300 |
| 12 | Photo into Paint (optional) | -1 | M-L | Medium | 555 + 1,751 | 150-250 |

## Recommendation
- **Do 1, 2, 3, 4.** 35 modules become 32. All are S or S-M.
- **Before 1:** check the possible lost-work bug below.
- **Then 5 and 6.** Do them a module at a time.
- **7 and 8 later,** only after Model has had hand testing. 35 would become 30.
- **Keep Level and Model as two tiles.** They are already one program inside.
- **Do not expect a much smaller codebase.** All 12 together remove about 1,500-2,900 of about 118,000 lines (1-2.5%). Moved features need new code, which can eat part of that. The real gain: fewer places to fix each bug.

## Check this first: possible lost work
Found by reading `src/shell.rs`. **Not reproduced.**
- Model and Animate are two modules, but both use **the same Model tab and the same scene** (`suite.rs`; `shell.rs` `tabs_of`; `build.rs` `scene_handle`).
- Each module remembers **its own file path** (`shell.rs` `switch_to`, `ModDoc`).
- Opening a `.kanim` replaces the scene that the open `.kmodel` was showing. Save in Model might then write the wrong scene into that file.
- Model's workspace box > **Animation** calls `request_tab("animate")` (`build/model_keys.rs`). That switches **module**. On first visit, `switch_to` reopens the last `.kanim`, which loads into the shared scene.
- Also: Animate has its own undo. It restarts when the scene changed elsewhere (`animate.rs` `sync_posed`).
- Merge 1 removes the cause. If merge 1 waits, this needs its own fix.

---

# Details

## Rules for every merge
Foley into Audio is the pattern that already works.
- Keep the old tab ids and save entries. Old files then still load.
- Add the old extension as an alias (`suite.rs` `module_for`, like `.kfoley`).
- Add the old module id to `renamed()`. Move pins, recent files and last file in prefs.
- Update tile art, icons (`hearth.rs`), examples (`examples.rs`), search words, help.
- One module has one main extension. After a merge, saving an old file also stores the new module's other tabs in it.
- Check the `m-*` features in `Cargo.toml`, and Kiln against Kiln Studio.

## 1. Animate into Model (S-M)

### Already shared
- The same scene object, and clips are stored in it (`build/model.rs` `anims`, `drivers`).
- Renderer, camera, picker, gizmo, multi-select (`animate.rs` imports from `build`).
- IK (`animate/ik.rs` is used by `build/rig.rs` and `build/constraints.rs`).
- Constraints, physics baking, still and animation render, glTF import and export all use Animate's clip code.
- The Animate module already lists the Model tab (`suite.rs`).

### Only in Animate (all must move)
- **Clips:** pick, new, rename (F2), duplicate, delete.
- **Transport:** play/pause, one frame back or forward, previous or next key, jump to start or end, frame box, length, FPS, loop.
- **Keying:** auto-key, preview-only edits when off, Insert key button, I menu (everything, location, rotation, scale, location + rotation, shape keys), Alt+I remove, key diamonds per channel, Key selected, Clear this object's keys.
- **Dope sheet:** tracks per object and channel, select, box select, drag keys, copy, paste at playhead, delete, right-click menu, easing per key, easing for new keys, zoom, scroll, drag the clip end.
- **Graph editor** with curve handles (`animate/graph.rs`).
- **Sounds lane:** drop audio files, place and edit sounds, play with the clip (`sfx/ui.rs`).
- **Markers:** add (M), name, drag, jump (Ctrl+arrows).
- **Show:** motion paths, onion skin (before, after, spacing).
- **Auto IK** with chain length.
- **Clip layers** and **drivers** (`animate/layers.rs`, `extras.rs`).
- **Pose panel:** numbers and shape key sliders on the posed copy.
- **Outliner:** search box, animated objects in gold.
- **Other:** W/E/R gizmos, local axes, snap, game-look view, export window with clip list, example scene, saved state (clip, time, auto-key), "key this" requests from Model's Pose tool.

Only Model has: all modelling, sculpt, paint, UV, rig, material, physics and render tools. Those stay as they are.

### New shape
- One **Model** tile.
- Workspace box > **Animation** stays inside Model. It shows the timeline at the bottom and the pose panel on the right.
- One view, one selection, one undo. Model's undo already snapshots the whole scene (`build.rs` `Snap`).
- `.kanim` opens Model in the Animation workspace.
- The timeline code stays in `src/tabs/animate/`. Only the second tab shell goes.

### Removed
- Second viewport input and gizmo drag, outliner, undo stack, export window shell, parts of the key handling.

### Risks
- **Keys clash.** M is markers in Animate, but Model uses M for collections. I is insert key, but edit mode uses I for inset. Keys must depend on the workspace.
- W/E/R become G/R/S or stay as extras. Decide once.
- Posed copy against real mesh: modelling while posed must be clearly blocked or clearly rest-pose.
- Undo memory: whole-scene snapshots for every key edit. Check on a big scene.
- The new graph editor, layers, drivers, markers and onion skin are **compiled only** ([[../Brain/Log/2026-11]]). Test them before moving them. Another process is editing this checkout.

## 2. Sound FX into Audio (S)

### The duplication
- Audio already has a **Sound FX view** in Compose and Arrange (`music.rs` `sfx_view`).
- The **Sound FX module** (`soundfx.rs`, 122 long lines) is a second screen for the same thing.
- Both use one sound engine (`music/sfx.rs`: `SfxParams`, presets, mutate). Both send to the sound bank.

### Only in the Sound FX module
- Lock a slider while rolling. Back (history of changes). Double-click resets a slider.
- A "My sounds" list with keep a copy.
- Play volume that does not change the saved sound. Space plays. Click the wave plays.
- Export every sound into a folder. Auto-export into the game folder.
- Its own `.ksfx` file.

### Only in Audio's view
- Randomize.
- Save as new, update, rename, delete (sounds live in the song file).
- Use as instrument. `.ksfx.json` export.

### New shape
- Audio gets one **Sound FX** tab. Use the newer module screen, and add the Audio-only buttons.
- Compose and Arrange lose their own copy and link to it.
- Hard part: two sound lists (`.ksfx` and the song's `sfx`) must become one without losing either. Instruments point at sounds by id.

## 3. World into Level (S)

### Already shared
- Same scene (`level_handle`), same renderer (`world/preview.rs`), same picker.
- Environment is edited **twice**: a short version in `build/panels.rs` `env_panel` (it says "The World tab has every setting") and the full one in `world.rs` `env_panel`.

### Only in World (all must move)
- Look presets. Look through a camera. Game-lit view.
- Full fog, volumetric fog, sky, ambient, sun, post effects, "all engine settings".
- Bundle export, environment-only `.tres`, include-environment switch, show `.tres` text.

### New shape
- One **Environment** panel, opened from Level, with the full settings. Model's render can use it too.
- A "Game look" view button in Level.
- Level's Export menu gets the environment-only items.
- World's separate undo goes. Today it refuses to undo after the scene changed (`world.rs` `step_env`).
- `preview.rs` stays. Animate also uses it.

## 4. Scenes into Story, not Forge (S)

### What the code says
- Scenes does **not** need the engine. It writes a Godot project as text (`scenes.rs` `godot_files`).
- It is always built in. Forge exists only with the `m-engine` feature (`suite.rs`, `Cargo.toml`).
- **So moving it into Forge would take it away from plain Kiln** (the no-engine edition).
- Forge's script editor is not what Scenes needs. Scenes is a step-card editor with a live stage.
- Forge does have visual novel parts already: `assets/kit/vn.gd`, `ui.gd`, `events.gd` ([[../Modules/Kit]]).
- Scenes already imports lines from Story (`dialogue.rs` `script_lines`).

### Step A: move (S)
Story gets two tabs: **Write** and **Stage**. Same code. `.kscenes` opens Stage.

### Step B: one dialogue runtime (M, optional)
Scenes' export uses the Story add-on (`tabs/dialogue/addon/`), so choices work. Already listed in [[DuplicateAudit]]. About 210 lines of GDScript live inside `scenes.rs`; only part can go.

### Must not get lost
- Main menu: title, window size, colour or picture, thumbnails, music, button labels, accent, text and box colours, font size, typewriter.
- Scenes: add, order, duplicate, delete. Rig character, place, size, mirror. Background, music. At end: menu or next scene.
- Steps: clip, loop, go on when it ends, speaker, line, background change, extra picture, timed sounds with volume. Duplicate, move, delete. From Story.
- Edit and Play modes, restart step, drag the character, drop pictures.
- Rig baked assets (`rigasset.rs`, also used by Level rig sprites).
- Export a whole Godot project, or `kiln_scenes/` into an existing one. Auto-export.
- Next, Back, Menu, keyboard control in the exported game.

### Forge plugin later?
Possible, but it is a rewrite (M-L): step cards would have to become Kiln event commands. Only worth it if you decide plain Kiln does not need Scenes.

## Level and Model: already one backend
You asked if they could share much more. **They already share most of it.**
- Both are `BuildTab`, with a `Kind` switch (`build.rs`).
- `src/tabs/build/` plus `build.rs` is about 21,000 lines.
- Clearly Level-only files (level, levelgen, play, checker, cliptool, entities, texlevel, terrain) are about 1,450 lines.
- About 100 lines in the code check which kind it is.

What differs is mostly **controls**:
- Blender-style keys, popups, pivot, orientation and snap-to are Model only. Level has its own letter keys (`build/viewport.rs`).
- Model hides Room, Opening, Path, Clip, Poly, Terrain, Scatter and more. Level hides bones, painting, sculpt brushes and curves (`Kind::allows`).

Worth doing inside the shared code (S-M each, few lines saved):
- Same select, move, rotate and scale habits in both. Brush tools keep their keys.
- Terrain brush could use the sculpt brush falloff and stroke code (`terrain.rs`, `sculptmesh.rs`). Terrain paint must stay.
- Two scatter features exist (Level's Scatter tool; Model's physics "Particles and scatter"). Look at sharing the placement maths. I did not compare them line by line.

**One tile for both: rejected.** Saves no code worth having, and crowds the screen.

## 7. Pose into Model (L)

### Today
- Own software renderer with shadows and line art (`pose.rs`, `render`, `Smap`; about 140 lines).
- Own camera, gizmo, undo and 17-joint skeleton.
- Borrows camera type, mesh loading and guides **from Rooms** (`use rooms::{Cam, Mesh}`).
- Shares only mesh conversion and import with Model.

### Model already has
Bones, weight paint, Auto IK, constraints, clips, lights with shadows, path-traced stills, compositing with an outline effect. Many are new and not tested by hand ([[ModelParity]]).

### Must move
- Mannequin and 12 pose presets. Mirror pose, reset, bend/twist/side sliders.
- Drag a hand or foot, twist, drop to floor.
- Body: height, build, 5 body types, many proportion sliders.
- 5 built-in figures. Two realistic and two rigged ones are shipped asset files.
- Import a character: bone-name matching, and auto-fit for a mesh with no bones. Runs in the background.
- Look: skin, 6 hair styles + none, eyes, tops, bottoms, skirt, shoes, random look, `.kchar` save and load.
- Export skinned GLB and VRM.
- Pose library, copy and paste pose, pose clips, animated GLB and VRM.
- Several scenes per file. 4 sets, 12 props (with furniture), your own meshes, From Model.
- Colours, sun, soft shadows, grid, shaded or line art, perspective guides, guides as a second PNG, 5 picture sizes, fly camera, lens.
- I found no perspective guides in Model.

### New shape
- Model > Add > **Character** (with Body and Look panels).
- Render gets a **Line art** style and guides.
- Model scenes need a "several scenes per file" answer, or old `.kpose` files open as one collection per scene.

### Risks
- Converting the 17-joint figures to Model bones can change how old poses look.
- Line art must look the same, or artists lose their reference style.
- A simple "pose a doll" screen could get buried. Keep a Pose workspace.
- Half-step (S): move the figure code out of `pose.rs` into a library. No tile change, easier later.

## 8. Rooms split (L)

Rooms is **two tools in one** (`mode` switch).

### Floor plan, goes to Level (`rooms/plan.rs`, 496 lines)
- Rectangle and shape rooms, doors, windows, blockout boxes, links (one-way, "needs").
- Purposes, locks and what rooms give, story beats, notes.
- Level check ("cannot be reached"), 3D blockout, SVG and OBJ export.
- New shape: a **Plan** layer in Level. Best part: build brushes straight from the plan (new work).
- Moving it removes almost no lines. It is its own code.

### Picture mode, goes to Model (`rooms.rs`)
- 19 furniture pieces with two colours and picture tiles, drag to plan or view, height stretch, raise, snap.
- Floor and wall patterns, ceiling, room size, wall items that stick to walls, lamps on and off.
- Day, evening, night. 6 cameras, lens, camera height. Shaded or line art, guides.
- Plan, split and 3D views. Your own meshes, From Model. 3 picture sizes. Auto-export to `backgrounds`.
- New shape: Model > a **Room** shelf, plus background presets in Render.

### Removed
Its software renderer (about 115 long lines) and camera. Only after Pose has moved too, because Pose uses them.

### Risk
The Model renderer will not give the same picture. This is the main thing to try first.

---

# Shared backends (no tile changes)

## 5. One undo history (M, in steps)
- About 25 hand-made histories: tiles, uidesign, scenes, world, cut, animate, patterns, wavedit, photo, music, pose, dialogue, vector, studio, build, rooms, texmix, pixel, paint, present, mind, database, rich text, rig2d, font, 3D paint.
- The shell **already has** generic undo (`shell.rs` `ShellUndo`). About 14 tabs use it (`shell_undo`).
- Do: a `History<T>` (or the shell one) for plain "snapshot the document" modules.
- Leave special ones: paint tiles, pixel cels, audio edit, text editor, 3D paint.
- Risk: one wrong commit point means lost work. Check each module by itself.

## 6. One pixel drawing core (S-M)
- Pencil, line, box and fill are written separately in `pixel.rs`, `tiles.rs`, `patterns.rs` and `paint/` (`ops.rs`, `tools.rs`).
- Pixel, Tiles "Draw tiles" and Texture "Draw" have nearly the same tool list.
- Do: one small library for line, rectangle, ellipse and flood. Keep each module's symmetry, wrap and undo.
- Pixel is also a split-build plugin (`modules/pixel`), so the library must be public in `kiln_rs`.

## 9. Node editors (M)
- `build/nodeui.rs` + `graph.rs` are already generic, and serve geometry and material nodes.
- Texture's Anim nodes draws its own (`nodes.rs` `editor`).
- Do: move Anim nodes onto the shared one. Need: live plots in nodes, old graph files, quick animations from Paint.
- Leave Story's canvas and Mind. They are different things.

## 10. Waveform widget (S)
Sound FX, Audio's Sound FX view, Sounds, Record, Edit, Arrange, the sound bank and Assets draw waves their own way. One widget over cached peaks. Edit and Record keep their selection handling on top.

## 11. Timeline kit (M-L)
- Real pair: Animate's dope sheet and Rig's (`rig2d/timeline.rs`, `fx_tracks.rs`, `keyops.rs`).
- Share: ruler, playhead, zoom, transport buttons, key diamonds, box select. The sound lane is already shared (`sfx/ui.rs`).
- Transport buttons also exist in `studio/kit.rs` and Forge's `menubar.rs`.
- Do **not** force in Cut, Arrange, Pixel frames or Forge's animation editor. Their data is too different.
- Do after merge 1.

## Already shared (nothing to do)
- File dialogs: `tabs/fd`.
- Auto-export to games: `auto_export.rs`.
- GIF and video encoding: `texgen/animenc.rs`, ffmpeg: `ffmpeg.rs`.
- Top bar, empty states, colour fields, list keys: `theme.rs`.
- Picture formats and 2D geometry: `imgfmt.rs`, `geom.rs`.

---

## 12. Photo into Paint (optional)
- Both are layered picture editors. Layer models differ: Photo layers have a position (`photo/ops.rs`); Paint layers have blend modes and clipping (`paint/layers.rs`).
- Photo-only, must move: paste screenshot, copy out, crop, resize, move layers, arrow, box, text, hide private parts, adjust and filters, PNG/JPG/WebP export, drop pictures.
- Paint edits shared **textures**. A screenshot is not a texture. That is the design problem.
- [[DuplicateAudit]] kept them apart. I would only do it if you want one tile fewer. The code gain is small.

## Rejected
| Idea | Why not |
|---|---|
| Level + Model as one tile | Code is already shared |
| Scenes into Forge now | Plain Kiln would lose it; needs a rewrite |
| UI into Forge | Same edition problem. It also exports to Unity, with no engine needed |
| Tiles into Level or Forge | 2D map files and exports. Forge's tile tool (`engine/tile_ed.rs`) edits live engine data |
| Forge animation editor + Animate | Edits the engine's animations, a different data model |
| Rig + Animate | 2D mesh deform against 3D clips. Only share the timeline kit |
| Particles into Model | 2D emitters against 3D mesh particles |
| Paint + Pixel + Vector | Different pictures and data. Share the pixel core only |
| Audio + Cut | Music timeline against video timeline |
| Scribe + Present + Notes | Pages, slides and a wiki behave differently |
| Mind + Story canvas | Free drawing against a dialogue language |
| Database elsewhere | Nothing close to it |
| Team into Settings, Playtest into Board | Only tidies tiles. Playtest (252 lines) already sends cards to Board; quick capture and report fields would all have to move. Ask again if tiles matter more than code |
| Ref, Brushes, Fonts, Jams, Git Tracker, Assets, Texture | No close partner. Texture is already merged |
| A Blender backend | Not needed. Model is Kiln's own Rust. Blender is only called to convert some files |

## Notes on older plans
- [[Plan3D]] has the same 3D direction. Its gap list is now partly out of date: IK, a graph editor, clip layers, loose edges, collections and more are built, **compiled only** ([[ModelParity]]).
- [[ModelQA]] "Different from Blender" also looks out of date for the same reason.

## Not checked
- Nothing was run. The lost-work path needs a real try.
- "Removed" numbers are judgement, not measured. Many Kiln lines are very long, so line counts understate the work.
- Feature lists come from code and module notes. Walk each old screen once before deleting it.
- Rejected modules were checked less deeply than the candidates.
- [[Gaps]] and the Brain log were not updated: this task allowed only this file.

## Done 2026-11-30
- Merge 1 (Animate into Model): built. Compiles; no tests run; not tried by hand.
- Merge 2 (Sound FX into Audio) and 3 (World into Level): built. Compiles; no tests run; not tried by hand.
- Pose and Rooms: moved into Model as tabs (owner chose this over 7 and 8). `.kpose` / `.kroom` open Model on that tab. Compiles; no tests run.
- Story stays its own module (owner).
