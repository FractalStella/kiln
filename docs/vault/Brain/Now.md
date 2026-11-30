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

## Decided by the owner
- Blender: **hybrid** (optional separate program, with a download button). Not built. [[BlenderBackend]].
- Merges approved: Sound FX into Audio, World into Level, Pose, Rooms. **Story stays separate**; leave Scenes. Photo into Paint not asked.
- 2026-11-30 merges **all four built** (compiles, no tests, not tried by hand): Sound FX into Audio, World into Level, Pose and Rooms as tabs of Model (owner chose tabs; the deep merge in [[ModuleMerge]] 7, 8 is not planned).
- No agents. Do not install yet (owner said "not yet").

## Next
1. Hand-test the merges and Model > Object > "Bake normal map (Blender)…" (owner). 2. [[Housekeeping]] §6 is finished (parts of 21, 27, 28 left on purpose; 17 and 30 done: old start page and split build removed). Owner said "not yet" to running the tests. 3. Open gaps ([[GapTriage]] class B).
- Blender: `src/blender.rs` (find, choose, run), `build/normalbake.rs`, `tools/blender/kiln_bake_normal.py`. Real headless bake passed here (5.3.0). "Get Blender" opens the web page: no in-app download (blender.org refused fetches, no pinned hash).
- Fixed: Kiln edition (no engine) did not compile (`svgprev.rs` moved to `src/`).
- Pre-cleanup source copy: `~/.cache/kiln-snapshots/pre-cleanup-2026-11-30.tgz`.

## Waiting for the owner
- Delete old worktree build folders (check unsaved work first) · move bpy scripts (build/formats.rs, pose.rs) to separate GPL .py files · add libgit2 notice (check OpenSSL, libssh2, SQLite) · open or closed source before helpers join (EULA.md is a closed draft) · libmypaint test for Paint (advised; Krita as back end: no, [[Backends]]).

## Behaviour changes to mention at release (old tests may fail on them)
Sound FX tile gone (Audio tab; edits change the sound at once, rolling copies a sound an instrument uses) · World tab gone (Level > Scene > Environment, Game look button, env-only export in Export) · Pose and Rooms tiles are Model tabs (New in Model clears all three) ·
Sculpt: Shift smooths, Ctrl reverses · `,` orientation pie · X in edge mode deletes edges and their faces · multi-face Inset is a region · M in Model moves to collection (M in Animate adds a marker) · Ctrl+Tab mode pie · I in Animate opens the insert-key menu · Sound FX export is one menu.

## Standing rules
- Never launch the GUI. Low-CPU builds. Short answers, key point first. Keep Kiln's warm look; no text overlap. Never call the 3D module "Blender".
- **Commit often** (owner, 2026-11-30): a local commit after each finished piece that compiles. No push or release unless asked. Publishing: tests first, bump `Cargo.toml` + site VERSION + CHANGES, `./install.sh`, deploy kiln-site.
- Owner mentions a change or bug while not asking for a fix -> add a board card, reply "done".
- engine-patch changes: see top of [[Gotchas]].
