# Now (2026-12-01) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

**TESTING RULE (owner, repeated 4x, 2026-12-02): compile only while working. ONE unthrottled run (no CPUQuota/nice) only when ALL feature work is finished. Screenshots count as test runs.**

## Standing order: jam polish (Plans/Polish.md)
- Owner: no new features; stability, UX, colour, Forge usability, team ownership visible everywhere. "dont stop until I tell you" = keep going, never end the turn.
- Findings and fixes are logged in Plans/Polish.md. Commit per piece; installed after the last full suite; no push/release.

## Session 3 (2026-12-02, owner): build the Code module first (Plans/CodeModule.md), then carry on with the bug hunt.
- Done (committed, untested): Code Phase 0 (Modules/Code.md), Phase 1 partial (src/ui/code: helpers, painting, line keys, CodeView widget), Phase 3 first cut (module "code": folder, tree, tabs, run, output, problems, C# hover/definition/references). Status + what is missing: Modules/Code.md, Gaps.md "Code module" line.
- Also done: C# completion/signature/format/fixes/rename in the Code tab (code/cs.rs); Advent of Code was built then deleted on owner order (no AoC-specific features). Phase 4 debugger done (dap_client.rs, debug.rs, csharp/debugger.rs, code/debug.rs). Phase 5 done (code/nav.rs). Owner 2026-12-02: "finish the code module 100%", then install, deploy, then bug hunt. Done since: Phase 7 (terminal, git bars/blame, tests), Phase 8 (servers.rs, Rust/C++/Python/TS/Go LSP, lldb-dap + debugpy), generic LSP. Next: editor completeness (file ops, find in folder + regex replace, settings, split, diff, local history, palette, unsaved prompt, minimap/breadcrumbs/guides), Forge "Open in Code"; then ONE full test run, install, deploy (ask what deploy means), bug hunt.
- Paused: inspector review renders of all nodes were made (166 PNG, 73 unique pages) but not looked at yet; install + Gaps review line still open. Redo with KILN_SHOTS in the final run.

## Next tasks (owner 2026-12-02): 1) continue the bug hunt: Plans/BugHunt.md. 2) build the Code module (IDE): Plans/CodeModule.md (one task per session).

## Current (2026-12-02 night, session 2 cont.): bug hunt in real game-dev scenarios (owner: "find as many as you can")
- Owner: compile only; ONE unthrottled full run when ALL work is done (then review renders incl. KILN_REVIEW_NODES all).
- Fixed so far (committed, untested, see Log 2026-12): node paths/anim tracks follow rename/move/group/make-root; clashing rename refused; file rename/move keeps open tabs + loaded resources + .kn's .gd + C# class; C# refs updated; delete warns users; Play and exports save/compile first; exports include *.json/*.txt; save-as/branch never overwrite; save branch puts an instance back; duplicate gets new UID/class_name; change type keeps connections/refs; background tabs reload when an instanced scene changed; saved scripts hot-reload in the editor (new exports show); renamed exports/functions keep values/connections; signal stubs reach .kn/open scripts; generated .gd opens its .kn; input map keeps modifiers, binds Shift/Ctrl/Alt; autoload checks; self-instancing refused; format can't change meaning; checker warns: unknown input action, missing $Node path, missing res:// file, missing _on_ method, preload loop.
- Also: class cache sync (class_cache.rs) so late class_names work in games; New offers custom Resources; project check skips generated .gd; self-instancing/PackedScene self-reference refused; preload-loop warning.
- tools/gdcheck.sh = parse check of assets/engine/*.gd (run after host edits; it caught 2 errors).
- Features: string hints, transform grids, tool buttons, node menu items, collision from mesh/sprite, particles fit box, drag node into code, whitespace tools, Copy/Paste Properties.
- New e2e tests to run: tool_button, collision, paths_follow, play_saves. Next ideas: more scenario hunting (autoload add/rename, export presets, TileSet edits, signals UI, scene inheritance edits).

## State
- **Released 0.30.0** (2026-12-01, Linux + Windows on kiln-releases, site deployed, installed locally). Open Gaps: KLN-345..392 lines + 'Panels and automatic merging' (Plans/Gaps.md).
- Source commits are local on master, not pushed. Never git checkout/reset/stash/clean without asking.
- Last full suite 2026-12-01: all passed (mouse-capture test passed only on retry). After it: template download added; unit tests, live download test and 22 layout/export tests passed.
- Not verified: Windows build not run on a real Windows PC (unit tests under Wine only; a Windows game exported with Kiln's templates was built, not run). No hand testing of the new window features.
- Export templates for downloads: kiln.genofrac.com/downloads/ (see [[Decisions]]).
- The permission to publish was for 0.30.0 only. No push or release unless asked.

## Handy
- One test with the engine: build with `cargo test --profile quick --lib --no-run`, run with `HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off`, unset WAYLAND_DISPLAY and DISPLAY, `--exact --include-ignored`.
- Live template download test: `net_kiln_templates_download_and_export_a_game_that_runs` with KILN_NET_DIR, KILN_DATA_DIR and XDG_DATA_HOME in a temp folder.
- Render screens: `app::shell::dogfood::screenshot_every_module` with `KILN_SHOTS=dir`.
- Never give `add_sized` a width smaller than the label.

## Standing rules
- Never launch the GUI. Check the code before building ([[Decisions]]). Short answers, key point first. Keep Kiln's warm look; no text overlap. Never call the 3D module "Blender".
- Commit often: a local commit after each finished piece that compiles. Publishing: tests first, bump `Cargo.toml` + site VERSION + CHANGES, `./install.sh`, deploy kiln-site ([[Release]], attach dist/kiln-blender-scripts.zip).
- Owner mentions a change or bug while not asking for a fix -> add a board card, reply "done".
- engine-patch changes: see top of [[Gotchas]].
- Owner dropped for good: iOS, macOS engine/installers, notarisation, code signing, DRM, Steam Workshop, legal review, machine translation, password reset email, AI assistant, live share, extensions, Live2D, Spine. Keep: Windows installer.
