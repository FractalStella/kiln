# Now (2026-11-30) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

## State
- Released: 0.29.2 = commit 274a0c0. Later work is now in local commits (checkpoint 00b8f8e onward), not pushed. Never git checkout/reset/stash/clean here without asking.
- Installed binary: built before the user's 2026-11-30 day requests. Not in it: key map, export/colour cards, lost-work fix, Animate merge, other later work.
- Housekeeping pass 2 done and committed: dead code removed, tests now in `tests/unit/`, `src/` grouped in folders (see ARCHITECTURE.md). **Run `tools/test.sh` before trusting it.**
- Code is now `rustfmt` formatted (step 16). Run `cargo fmt --all` before each commit (a second run if `--check` still differs). Old worktree branches will conflict if merged. Both editions compile.
- 2026-11-30 refactor (steps 18-29): `src/tabs` is now `src/modules`; undo for 10 modules goes through `ui/history.rs`. **Hand-test undo/redo and cursor zoom** ([[Gaps]]).
- Source compiles (`tools/check.sh`). **No tests run** for any 2026-11-30 work. Tests run only before a publish.
- Built, compiled only: Model parity list ([[ModelParity]]); Animate is now part of Model (Model | Animate switch, .kanim opens in Model; [[ModuleMerge]]).
- Unreviewed: four stopped agent runs may have left half-done work in `src/lang/ember/`, `src/modules/pose*`, `src/formats/import/`, `src/modules/cut*`, `assets/kit/`, `src/modules/engine*`, `src/services/csharp/`. Review before ticking any of those gaps.
- Board: Review 4 (#282 #302 #307 #322), Doing #295 (needs real Windows), Backlog #225 (tentative, do not build). Overnight Model work has **no cards yet**.

## Release note
- Blender scripts delivery is built (not run): attach `dist/kiln-blender-scripts.zip` to every kiln-releases release ([[Release]]).

## Decided by the owner
- Blender: **hybrid**, built 2026-11-30: GPL scripts in `tools/blender/`, setup window with in-app download (5.2.5 pinned, `src/blender/get.rs`), dimmed features. Compiles only. [[BlenderBackend]].
- **Closed source** (owner, 2026-11-30). EULA.md is final (owner removed the draft label; no lawyer has read it).
- Merges approved: Sound FX into Audio, World into Level, Pose, Rooms. **Story stays separate**; leave Scenes. Photo into Paint not asked.
- 2026-11-30 merges **all four built** (compiles, no tests, not tried by hand): Sound FX into Audio, World into Level, Pose and Rooms as tabs of Model (owner chose tabs; the deep merge in [[ModuleMerge]] 7, 8 is not planned).
- No agents. Do not install yet (owner said "not yet").

## Next
- **Owner orders 2026-11-30** ([[Decisions]]), one session each, in this order:
  1. Saving: new assets save into the project with as few file dialogs as possible; every export button also has "Save to assets library". Project first.
  2. C#-style conversion lossless: keep `:=`, `-> void`, lambda-header comments; no breaking const renames.
  3. Redesign everything, current panels included: audit positions/docks/small rounded boxes (misaligned, hard to read), then fix. Then finish [[Redesign]] and the [[Dogfood]] game (needs ydotool; GUI on DP-2 only).
- Card #225 = user-made custom modules through a scripting module (tentative; owner asked what it was). F7/F8 question open: `keymap.rs` gives Stop F8 and `settings.rs` gives Step F8; check which wins.
- Gap pass 1 done 2026-11-30 (4 commits). [[GapTriage]] is **stale**: check the code before building a class B item. Already there: embedded close warning, Output times, Rig and Cut export on save.
**Owner 2026-11-30: finish all the gaps before adding new features** ([[Gaps]], buildable ones: [[GapTriage]] class B). Also open: hand tests of the merges, the Blender bake and the cleanup (owner). Tests were not run (owner: "not yet"). [[Housekeeping]] §6 is done (parts of 21, 27, 28 left on purpose).
- Not verified: downloading, unpacking and running 5.2.5 inside Kiln (the permission check stopped a manual run; URL, size, checksum, archive layout checked). Scripts ran with system 5.3.0: USD, Alembic, .blend figure OK; Blender 5+ has no .dae.
- Fixed: Kiln edition (no engine) did not compile (`svgprev.rs` moved to `src/`).
- Pre-cleanup source copy: `~/.cache/kiln-snapshots/pre-cleanup-2026-11-30.tgz`.

## Waiting for the owner
- GPU brushes: **later** (owner, 2026-11-30: finish all open gaps before adding new things). Plan when its turn comes: own wgpu brush, one-brush test first, nothing imported ([[Backends]] "GPU brush engines"). Old worktree leftovers: `~/.cache/kiln-snapshots/worktrees-2026-11-30/`.

## Behaviour changes to mention at release (old tests may fail on them)
Sound FX tile gone (Audio tab; edits change the sound at once, rolling copies a sound an instrument uses) · World tab gone (Level > Scene > Environment, Game look button, env-only export in Export) · Pose and Rooms tiles are Model tabs (New in Model clears all three) ·
Sculpt: Shift smooths, Ctrl reverses · `,` orientation pie · X in edge mode deletes edges and their faces · multi-face Inset is a region · M in Model moves to collection (M in Animate adds a marker) · Ctrl+Tab mode pie · I in Animate opens the insert-key menu · Sound FX export is one menu.

## Standing rules
- Never launch the GUI. Low-CPU builds. Short answers, key point first. Keep Kiln's warm look; no text overlap. Never call the 3D module "Blender".
- **Commit often** (owner, 2026-11-30): a local commit after each finished piece that compiles. No push or release unless asked. Publishing: tests first, bump `Cargo.toml` + site VERSION + CHANGES, `./install.sh`, deploy kiln-site.
- Owner mentions a change or bug while not asking for a fix -> add a board card, reply "done".
- engine-patch changes: see top of [[Gotchas]].
