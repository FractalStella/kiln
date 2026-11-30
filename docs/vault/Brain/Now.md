# Now (2026-11-30) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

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

## 2026-11-30, gap session ("finish all the gaps"; owner: do not stop until the open ones are done)
- Owner order: **build first, compile only; test once at the very end.** Lines stay open until that run proves them.
- Gaps.md holds only things doable here (owner closed hand, login and hardware ones, marked not verified).
- **Built, compiled, NOT tested yet:** git history edit + side-by-side + submodules + SSH passphrase; event editor commands, all/any, names, try in game; text box look editor; area painter; patch builds its base; half-written inbox files wait; gacha ad hook; Vector boolean ops, gradients, text on path, text in PNG; Paint lasso, transform, text; Audio editor tracks + stereo; engine start page pictures + tour; new tests for exports loading in a game and simulated drags.
- Lines to close if the final run passes: `target/pending-close.txt` (also add `tools/kit_test.sh`).
- **Install is blocked:** the permission check denied `./install.sh` once this session (command was combined, no backup taken first). Do not retry without telling the owner. Installed binary lacks everything after the event-editor undo commit.
- Open BUG: lightmap bake crashes the engine ([[Gaps]]).
- Previous binary: `~/.cache/kiln-snapshots/before-install-2026-11-30b/kiln`. C# tests need `target/csdata/`.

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
C#-style Ember: a script's own constants keep their exact names (`MaxHp` no longer compiles to `MAX_HP`; GDScript that used `MAX_HP` for such a file must be updated) · Model switches are now Build/Pose/Rooms and Shape/Animate ·
New background "Ember by SweaterWeather" · Sound FX tile gone (Audio tab; edits change the sound at once, rolling copies a sound an instrument uses) · World tab gone (Level > Scene > Environment, Game look button, env-only export in Export) · Pose and Rooms tiles are Model tabs (New in Model clears all three) ·
Sculpt: Shift smooths, Ctrl reverses · `,` orientation pie · X in edge mode deletes edges and their faces · multi-face Inset is a region · M in Model moves to collection (M in Animate adds a marker) · Ctrl+Tab mode pie · I in Animate opens the insert-key menu · Sound FX export is one menu.

## Standing rules
- Never launch the GUI. Low-CPU builds. Short answers, key point first. Keep Kiln's warm look; no text overlap. Never call the 3D module "Blender".
- **Commit often** (owner, 2026-11-30): a local commit after each finished piece that compiles. No push or release unless asked. Publishing: tests first, bump `Cargo.toml` + site VERSION + CHANGES, `./install.sh`, deploy kiln-site.
- Owner mentions a change or bug while not asking for a fix -> add a board card, reply "done".
- engine-patch changes: see top of [[Gotchas]].
