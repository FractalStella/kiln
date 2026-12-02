# Redesign: two shells, one engine that stands out (plan 2026-11-24; first implementation 2026-11-24 night, see Status)

Owner brief: the UI is still "very Godot-y and indie/newbie"; Kiln feels like "a software inside a software". Study other engines, find what makes Kiln stand out, redesign **Kiln Studio** (the edition WITH the engine) around the engine and **Kiln** (modules only) around the module vibe. Do it as one big bulk when the owner says go. Competitor notes below come from my knowledge of the products, not a fresh web study: re-check anything you plan to copy.

Naming (owner's words, supersedes [[Engine]] "Two editions"): **Kiln** = the module suite, no engine. **Kiln Studio** = modules + engine. The flags are renamed (2026-11-25): `./install.sh` = Kiln Studio, `./install.sh --kiln` = no engine, Cargo feature `kiln`.

## 1. Diagnosis: why it still reads indie/newbie
1. Anatomy is Godot's/Unity's: tree top-left, files bottom-left, viewport, inspector right, tabs bottom. Same anatomy = same impression, whatever the colours.
2. Everything has the same visual weight: panels all one surface, 1 px borders everywhere, small uniform text. Pro tools have 2-3 surface levels, a real type scale and one accent used sparingly.
3. Icon-only toolbars, tiny hit targets, default egui widgets (stock sliders, collapsing headers) read as "tool made by one person".
4. Nothing is contextual. Pro tools show what the selection needs (Unity overlays, Unreal Details search, Blender header per editor). Kiln shows everything, always.
5. The viewport is a picture with a thin overlay; engines that feel premium let you act on the canvas (floating tool palettes, in-viewport menus, hover previews, snap/measure feedback).
6. No polish layer: no 150 ms transitions, no hover thumbnails, no inertia on panels, no skeleton/empty states with purpose.
7. Kiln's warm forge identity exists in the shell (Home wall, heat lines) but the Engine tab is a different, grey-ish world. It is a station inside the suite, which is the "software inside a software" feeling.

## 2. What other engines do well (steal the idea, not the look)
| Product | Worth stealing | Avoid |
|---|---|---|
| Unreal 5 | Content Drawer (asset shelf that slides over the viewport, Ctrl+Space), Modes palette, Details panel with search + "differs from default" markers + reset, Quick Add menu | Density and intimidation; nested tabs everywhere |
| Unity 6 | Scene-view **Overlays** (floating, dockable on-canvas toolbars), centred play bar, prefab breadcrumb bar, inspector component toggles, Layout dropdown | Package Manager sprawl, grey-on-grey |
| Godot 4 | Fast start, small footprint, main-screen switch (2D/3D/Script) | Its anatomy and icon set (already our complaint) |
| Defold | Lightness: instant start, tiny RAM; calm text-first editor | Too bare for artists |
| GameMaker | **Built-in editors** (sprite, room, sound, object events) opened in place, beginner flow, event/action list | Dated chrome |
| Construct 3 | Instant preview, event sheets that non-coders read, friendly empty states | Browser-ish feel |
| Roblox Studio | **Ribbon per task** (Home/Model/Test/View/Plugins), multi-client test, Team Create live collaboration | Clutter in Explorer/Properties |
| Blender (not an engine, best precedent) | **Workspaces per job** (Layout, Sculpt, UV, Texture, Animation, Shading) and any area can be switched to any editor | Learning cliff, text-menu density |
| Dreams / UEFN | Editing the live game, tactile "make it now" feel | Closed ecosystem |
| Figma / Linear / Rive | Command palette first, strict 3-step type scale, keyboard-first, subtle motion, quiet chrome | Web-only limits |

## 3. What makes Kiln Studio stand out (the pitch nobody else can make)
Kiln has ~30 creative modules inside the same process as the engine. No other engine ships model, sculpt, rig, animate, paint, pixel, tiles, level, audio, fonts and story editors that share one project and one undo. Design everything to make that obvious and fast.
1. **Asset-bound editing.** Double-click any asset (texture, sprite, mesh, sound, font, dialogue) and its module opens IN a dock area of the Stage, bound to that file. Save, or just paint, and the running game updates. No export, no import, no Blender/Aseprite round trip. (Blender: "area = any editor".)
2. **Live everything.** The Game view keeps playing while you change art, audio, scripts and values; "Keep these changes" writes them to the scene. Hot reload for Ember and assets.
3. **Rewind.** Record input + state in a ring buffer: scrub back through the last minutes of play, fork from any point, edit, resume. Replays are files you can attach to a bug or share ("Moments" can carry them).
4. **Heat as a feature.** Recent edits glow in tree, library and viewport (Kiln's identity); plus a play heat layer: where the player died, stalled, never went (Playtest module data drawn in the Stage).
5. **Ledger budgets.** Live size, load time, memory and draw-call budget per scene and per platform, with the offender asset one click away. Shown before you export, not after.
6. **One-click share.** Web build + link/QR to play on a phone, telemetry back into the Stage as heat. Playtest module closes the loop.
7. **Laptop-fast.** Cold start under 2 s, idle near 0 % CPU, no multi-GB install. (Needs the P1 items in [[ClunkAudit]].)
8. **One timeline of undo** across scene, inspector, assets (inside their modules) and scripts, and text scene files with a visual diff for git.
9. **Ember** (readable C#-style language) with inline errors, live reload, and click-to-jump from runtime errors.
10. **Guided, blank-by-default.** The Forge "next step" hint stays; no genre templates (direction change).

## 4. Kiln Studio shell (engine-first)
- **Home** = project hub: recent projects, New (2D / 3D / Empty), open folder. No module wall.
- **Top bar**: project name + branch, **workspace tabs** (Home, Scene, Code, Game, Ship, Settings (+Story with the Content package); Art, Motion and Audio live in the bottom dock strip), centred Play / Pause / Step / Rewind, Ctrl+K palette, share.
- **Workspaces** are saved layouts (docking.rs exists). Art = viewport + Paint/Pixel/Texture editors + Library; Animate = viewport + dope sheet + Rig/Animate; Sound = mixer + Audio/Foley; Story = Story/Scribe + preview; Code = Ember IDE; Test = Game + Output + Profiler + Playtest; Ship = Ledger + export.
- **Any dock area can host a Part editor**: Scene, Inspector, Library, Game, Output, **and every module as an editor** ("Add editor" menu). Modules stop being a wall of apps and become editors of the project.
- **Content Drawer** (Ctrl+Space) over the viewport; drag asset into the scene or a slot.
- **Viewport overlays**: floating tool palette, snap/space/pivot chips, camera/ortho menu, selection breadcrumb, hover thumbnails.
- **Look**: three surfaces (INK0-2), type scale 11/13/16/22, EMBER only for primary action, active tool and selection; borders replaced by surface steps and shadow; 150 ms transitions; larger hit targets; one consistent stroke icon set (Kiln glyphs, not Godot's); light heat motif on empty states and the play bar only. Keep the identity rules in [[Design system]] (no grey restyle, no Godot re-skin).

## 5. Kiln shell (modules, the suite)
- Keep the fired-brick Home wall. Make each module feel like its own **persona** of one suite (Affinity-style): accent tint, its own reference-app layout, persistent document tabs.
- **Shared shelf** per project folder: assets from every module in one place, drag between modules, "Send to Pixel / Tiles / Audio..." chips, cross-module clipboard.
- **Collections**: a project bundles documents from many modules (today each module is a separate document app with its own file).
- Ctrl+P quick open across all documents; recents per module on the wall; consistent module header (name, doc, primary action, ⋯).
- No engine words, no Stage chrome. Studio-only features hide cleanly (cargo feature `engine` already exists).

## 6. Feasibility (read in code)
- Every module implements `Tab::ui(&mut self, ui, cx)` in egui ([[Kiln]] `tabs/mod.rs`), so drawing it inside a dock area is possible; the shell already supports popped windows and multiple instances (`inst_tabs`, `new_instance`, `pop_out`).
- Modules are document apps (`ModDoc`, `project_path`, `save_entries`/`load_entries`). Needed: an asset-bound mode, `open_asset(path)` plus "saved" notification to the engine (file watcher + `assets/import` pipeline exist), and project-folder documents.
- Risks: per-module wgpu resources and keyboard ownership (`is_keyboard_owner`) when several modules share one window; undo is per module; screen real estate at 1280x720.

## 7. Work order when the owner says go (one bulk)
A. Design tokens and chrome kit (surfaces, type scale, icons, buttons, overlays) used by both shells.
B. Studio shell: Home hub, top bar, workspaces, module-as-editor dock hosts, Content Drawer, viewport overlays.
C. Asset-bound editing + hot reload (the signature feature).
D. Kiln shell: shelf, collections, personas, quick open.
E. Signature features: Rewind, heat overlay, Ledger budgets, share.
F. Hand-test every workspace with a real mouse (see [[Dogfood]]), then polish.
Rough size: weeks, not days; A+B+C first because they change what the product is. [[ClunkAudit]] P0/P1 comes before or inside A, since a slow Stage undoes any new look.

## Status (implemented 2026-11-24 night)
Done and tested (see `src/tabs/engine/e2e.rs`, `src/shell/dogfood.rs`):
- **Workspaces** (section 4): a strip under the Engine top bar, Home / Scene / Code / Game / Ship / Settings (+Story only with Content); each sets station, bottom panel and Library filter (`docking.rs`: `WORKSPACES`, `apply_workspace`). Also fixed the top-bar overflow at 1280 px by moving the scene path next to it.
- **Content Drawer** (section 4): Ctrl+Space slides the Library over the viewport, hides while an asset is dragged, closes on drop or Esc (`drawer.rs`).
- **Asset-bound editing** (section 3, point 1): double-click a picture, dialogue or module document in the Library and its module (Pixel, Story, any module for its own documents; Foley read-only) opens as a tab inside the Engine and writes back to the file (`embed.rs`). Live reload of pictures in the running game works (file change -> reimport -> greload; test e2e_changing_a_picture_updates_the_running_game_without_restarting). Since 2026-12-01: WAV opens in Audio and writes back; GLB opens in Model and writes back (first original kept as `.orig`), OBJ/glTF/STL/PLY open read only; scenes are edited in the Stage itself.
- **Quick Open** (section 5): Ctrl+P and Ctrl+K find recent documents of every module (`shell.rs` `palette_window`).
- **Shelf / Collections** (section 5): Home has a Recent / Shelf switch; a collection is a folder (plus the open game) and the shelf lists every Kiln document inside it, from all modules (`shell.rs` `shelf_docs`).
- **Send to game** (section 5): Library button, all modules' assets into the open game with correct paths.
- **Budget** (section 3, point 5): Build station card with size by kind, biggest files and warnings (`budget.rs`).
- **Look**: crisp pixel rendering, nothing painted over the game, workspace strip and drawer in the existing warm forge identity; since 2026-12-01 all written text sizes sit on one scale 11/12/13/16/22/28 (test `written_text_sizes_stay_on_the_type_scale`) and the module and engine panels were audited on off-screen screenshots.
Deliberately not built (owner decision 2026-11-24): Rewind and one-click share link.
- **Home wall** (section 5): the brick wall is kept but made scannable: search up top, category chips with counts, Jump back in (recent files) row, group sections with headers, 80 px bricks in running bond that adapt to the window width; one brick, few bricks and an empty wall each have a proper state (`home.rs`, test `e2e_home_wall_is_usable_when_full_sparse_and_empty`). Arrow keys walk the bricks from the search box and dragging reorders them in Arrange mode (2026-12-01, covered by that test; a shell bug that dropped keyboard focus was fixed).
- **Library folders + draggable docks** (user feedback 2026-11-24): the Library is a file browser again (tree, breadcrumb, folder tiles with colours and icons, drag files onto folders to move them with references fixed) and Parts / Traits / Library can be dragged by their handle to the left, right, bottom or out into a window. Never-overlap rule: `theme::text_overlaps` is part of the E2E suite.
- Added 2026-12-01: **play heat** in the Stage (View > Play heat: path, stops, deaths from the running game, `stage/playheat.rs`), **+ Editor** tab menu (any module on a new file in the game), selection breadcrumb in the viewport.
- Not verified by hand: everything above was checked with tests and off-screen renders only; the owner reviews the look.
