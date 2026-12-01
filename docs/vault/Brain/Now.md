# Now (2026-11-30) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

## 2026-12-01 gap session (read this first)
- OWNER ORDER (overnight): work until 0 open gaps. Only then test, deploy and publish for Linux AND Windows, no need to ask. Also hunt for more gaps and close them. Never fake a zero.
- All `- [ ]` lines are closed (0). `[~]` lines left: 52 (was 82). They count: not published, not installed.
- True 0 needs an owner decision: some `[~]` items cannot be built here (macOS engine and notarisation, code signing and installers, DRM, Steam Workshop, machine translation, email password reset, AI assistant, live share, extensions, legal review). Owner dropped iOS and Live2D/Spine; the rest of this list is still undecided.
- Largest buildable groups left: code editor (multi-cursor, folding, split, refactors), debugger extras, Ember types and completion, kit features plus Hub editors, tiles/bones/gizmos.
- Before publishing: REBUILD the Windows engine and both engine packs (kiln_host.cpp and display server changed after the last Windows build). Then tools/test.sh full, tools/kit_test.sh, tools/view_parity.py, tools/test_windows.sh, version bump + CHANGES, site, install, publish both.
- Only targeted tests ran since the last full suite.

## State
- Released: 0.29.2 = commit 274a0c0. Later work is now in local commits (checkpoint 00b8f8e onward), not pushed. Never git checkout/reset/stash/clean here without asking.
- Installed binary: current as of the "later session" below.
- Housekeeping pass 2 done and committed: dead code removed, tests now in `tests/unit/`, `src/` grouped in folders (see ARCHITECTURE.md).
- Code is now `rustfmt` formatted (step 16). Run `cargo fmt --all` before each commit (a second run if `--check` still differs). Old worktree branches will conflict if merged. Both editions compile.
- 2026-11-30 refactor (steps 18-29): `src/tabs` is now `src/modules`; undo for 10 modules goes through `ui/history.rs`. 
- **Full run 2026-11-30 passed:** 1201 unit + 151 window/engine tests (`tools/test.sh full`). It found and we fixed real bugs (sculpt detail, animated textures, gacha package script). `tools/test_windows.sh` also passed (1200, Wine, unit tests only).
- Built, compiled only: Model parity list ([[ModelParity]]); Animate is now part of Model (Model | Animate switch, .kanim opens in Model; [[ModuleMerge]]).
- Unreviewed: four stopped agent runs may have left half-done work in `src/lang/ember/`, `src/modules/pose*`, `src/formats/import/`, `src/modules/cut*`, `assets/kit/`, `src/modules/engine*`, `src/services/csharp/`. Review before ticking any of those gaps.
- Board: Review 4 (#282 #302 #307 #322), Doing #295 (needs real Windows), Backlog #225 (tentative, do not build). Overnight Model work has **no cards yet**.

## 2026-11-30, gap session ("finish all gaps")
- All committed. **All green on the rebuilt engine:** 1248 unit, every window and engine test, 336 kit checks, 4 view parity scenes at 0 pixels.
- Open gap lines: **27** ([[Gaps]]); what is left is mostly large work.
- Engine changed: `engine-patch/lightmap.patch` (bake crash fixed) and a guard in `scene_tree.patch` for 3D-off builds. `../godot-src` rebuilt; old binary `target/engine.before-lightmap`. `../godot-src-debug` is a debug copy (safe to delete). The Windows engine is not rebuilt.
- New C# packs with debug templates in `dist/kiln-csharp-*.tar.gz`, not published. `tools/slim_templates.sh` for small export templates.
- **Install not done:** the permission check denied `./install.sh` once (no backup had been taken first). Do not retry without the owner's yes. Installed Kiln lacks nearly all of this session.
- Owner 2026-11-30: builds may use full power. C# tests need `target/csdata/` (its templates now include linux_debug).

## Release note
- Blender scripts delivery is built (not run): attach `dist/kiln-blender-scripts.zip` to every kiln-releases release ([[Release]]).

## Decided by the owner
- Blender: **hybrid**, built 2026-11-30: GPL scripts in `tools/blender/`, setup window with in-app download (5.2.5 pinned, `src/blender/get.rs`), dimmed features. Compiles only. [[BlenderBackend]].
- **Closed source** (owner, 2026-11-30). EULA.md is final (owner removed the draft label; no lawyer has read it).
- Merges approved: Sound FX into Audio, World into Level, Pose, Rooms. **Story stays separate**; leave Scenes. Photo into Paint not asked.
- 2026-11-30 merges **all four built** (tests pass, not tried by hand): Sound FX into Audio, World into Level, Pose and Rooms as tabs of Model (owner chose tabs; the deep merge in [[ModuleMerge]] 7, 8 is not planned).
- No agents.

## Next
- **Owner orders 2026-11-30** ([[Decisions]]), one session each, in this order:
  1. DONE 2026-11-30 (tests pass, not tried by hand): Save to assets library in the export window (`fd/inbox.rs`); first save already needs no dialog. Hand test in [[Gaps]].
  2. DONE 2026-11-30 (tests pass): lossless C#-style conversion ([[Modules/Ember]]).
  3. STARTED: renders approved; GUI on DP-2 approved ([[Decisions]]). Done: centred button labels, one pop-up width, even wrapped tab rows, 2 cut-off labels. Open: [[Gaps]] "Redesign audit", then [[Redesign]], then [[Dogfood]].
- Owner 2026-11-30: "finish all the gaps". Next: [[GapTriage]] class B, checking the code first (several are already built). Done so far: second copies restored, Fire/Anvil wording, save window in popped-out modules, greyed-button reasons, Vector/Particles button grids, Story value, Rig drop hint. Left in class B: mostly medium and large.
- Render screens: test binary, `app::shell::shots::ui_shots` with `KILN_SHOTS=dir KILN_SHOT_SAMPLE=1 KILN_SHOT_TABS=a,b`, throwaway HOME, no WAYLAND_DISPLAY/DISPLAY.
- Never give `add_sized` a width smaller than the label: it wraps letter by letter or clips both sides.
- Card #225 (user-made modules by scripting) stays tentative: do not build. F7/F8 stay as they are (owner).
- Gap pass 1 done 2026-11-30 (4 commits). [[GapTriage]] is **stale**: check the code before building a class B item. Already there: embedded close warning, Output times, Rig and Cut export on save.
**Owner 2026-11-30: finish all the gaps before adding new features** ([[Gaps]], buildable ones: [[GapTriage]] class B). Also open: hand tests of the merges, the Blender bake and the cleanup (owner). [[Housekeeping]] §6 is done (parts of 21, 27, 28 left on purpose).
- Not verified: downloading, unpacking and running 5.2.5 inside Kiln (the permission check stopped a manual run; URL, size, checksum, archive layout checked). Scripts ran with system 5.3.0: USD, Alembic, .blend figure OK; Blender 5+ has no .dae.
- Fixed: Kiln edition (no engine) did not compile (`svgprev.rs` moved to `src/`).
- Pre-cleanup source copy: `~/.cache/kiln-snapshots/pre-cleanup-2026-11-30.tgz`.

## Waiting for the owner
- GPU brushes: **later** (owner, 2026-11-30: finish all open gaps before adding new things). Plan when its turn comes: own wgpu brush, one-brush test first, nothing imported ([[Backends]] "GPU brush engines"). Old worktree leftovers: `~/.cache/kiln-snapshots/worktrees-2026-11-30/`.

## Behaviour changes to mention at release (old tests may fail on them)
Brushes, rig assets, pose library and saved engine parts now live in each project (`kiln/library/`), starting as a copy of the old shared set ·
C#-style Ember: a script's own constants keep their exact names (`MaxHp` no longer compiles to `MAX_HP`; GDScript that used `MAX_HP` for such a file must be updated) · Model switches are now Build/Pose/Rooms and Shape/Animate ·
New background "Ember by SweaterWeather" · Sound FX tile gone (Audio tab; edits change the sound at once, rolling copies a sound an instrument uses) · World tab gone (Level > Scene > Environment, Game look button, env-only export in Export) · Pose and Rooms tiles are Model tabs (New in Model clears all three) ·
Sculpt: Shift smooths, Ctrl reverses · `,` orientation pie · X in edge mode deletes edges and their faces · multi-face Inset is a region · M in Model moves to collection (M in Animate adds a marker) · Ctrl+Tab mode pie · I in Animate opens the insert-key menu · Sound FX export is one menu.

## Standing rules
- Never launch the GUI. Low-CPU builds. Short answers, key point first. Keep Kiln's warm look; no text overlap. Never call the 3D module "Blender".
- **Commit often** (owner, 2026-11-30): a local commit after each finished piece that compiles. No push or release unless asked. Publishing: tests first, bump `Cargo.toml` + site VERSION + CHANGES, `./install.sh`, deploy kiln-site.
- Owner mentions a change or bug while not asking for a fix -> add a board card, reply "done".
- engine-patch changes: see top of [[Gotchas]].
