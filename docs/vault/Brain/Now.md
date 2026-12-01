# Now (2026-12-01) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

## Current order (owner, 2026-12-01)
- Finish every open line in [[Gaps]] (13 left). Work list with what already exists: [[Audit51]] (old numbering). Check the code before building anything ([[Decisions]]).
- **NO TESTS until 0 gaps.** Write tests, compile them (`cargo test --profile quick --lib --no-run`), never run them. Owner was annoyed about this again 2026-12-01.
- Only at 0 gaps: rebuild the Windows engine and both engine packs, tools/build_templates.sh (bundled export templates), tools/test.sh full, tools/kit_test.sh, tools/view_parity.py, tools/test_windows.sh, version bump + CHANGES, site, install, publish Linux and Windows. Owner gave permission for this release.
- Dropped by the owner (never list again): iOS, macOS engine and installers, notarisation, code signing, DRM, Steam Workshop, legal review, machine translation, password reset email, AI assistant, live share, extensions, Live2D, Spine. Keep: Windows installer.
- VRM writers merged 2026-12-01: glbfig uses export::vrm::wrap_with.

## Done 2026-12-01 (session 2)
- DAP, unused-kit chip, Hub > Data tab (data_editors.rs: items, battle, quests, relations, time, music), battle/items/time/quest/relations/gallery/npc kit features, bundled templates. All compiled, kit checks added to tests/kit_fixture/tests/runner.gd, NOT run.

## Next (2026-12-01)
- Do the remaining 18 Gaps lines yourself, one at a time (owner asked for the most token-efficient way: no agents). Close helper: scratchpad/close.py pattern = delete the line from Gaps, append to GapsDone with 'NOT run yet'.

## In progress when handed over (2026-12-01)
- Gap line "`kiln-rs --lsp` stdio language server": Code tools window built (Project > Code tools: tasks, tests via the new `tests` kit `assets/kit/test.gd`, script stats, own snippets in kiln/snippets.json merged into completion). Committed? see git log. DAP server DONE 2026-12-01 (src/lang/dap.rs, `--dap`). Old plan was: new `src/lang/dap.rs`, `kiln-rs --dap` in main.rs (next to `--lsp`), reuse `crate::modules::engine::dbg::Dbg` (now `pub(crate)`), engine path from `lint_worker::engine_binary()`. Requests: initialize, launch(project), setBreakpoints, configurationDone, threads, stackTrace, scopes, variables, continue/next/stepIn/stepOut, evaluate, disconnect. Test `e2e_game_tests_run_in_the_engine_and_report_failures` is written, not run.
- Lines closed today without running their tests are marked "NOT run yet" in GapsDone (helper scratchpad/closew.py). Run them all at the end.
- Remaining big groups: kit features + Hub editors (battle, items, time/quests/relations, text, story map, lip sync, cutscene editor, gallery, VN, mods), 3D pose export, online server (anti-cheat, rate limits, saved rooms), translation extras, pictures, web export extras, saved assets, speed, help pages, performance tools, Windows installer, website Engine page, export template bundling, 2 old site pictures, plugin used-or-not check.

## State
- Released: 0.29.2. All later work is in local commits on master, not pushed, not installed. Never git checkout/reset/stash/clean without asking.
- Last full suite: 2026-11-30. Since then only targeted tests.
- Run `cargo fmt --all` before each commit. Builds may use full power (24 cores).
- Card #225 stays tentative; F7/F8 stay. GPU brushes: later.
- Blender hybrid: scripts in `tools/blender/`; attach `dist/kiln-blender-scripts.zip` to every release ([[Release]]).

## Handy
- One test with the engine: build tests with `cargo test --profile quick --lib --no-run`, run the binary with `HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off`, unset WAYLAND_DISPLAY and DISPLAY, `--exact --include-ignored`.
- Render screens: `app::shell::dogfood::screenshot_every_module` with `KILN_SHOTS=dir`.
- Never give `add_sized` a width smaller than the label.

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
