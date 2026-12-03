# Now (2026-12-01) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

**TESTING RULE (owner, repeated 4x, 2026-12-02): compile only while working. ONE unthrottled run (no CPUQuota/nice) only when ALL feature work is finished. Screenshots count as test runs.**

## Standing order: jam polish (Plans/Polish.md)
- Owner: no new features; stability, UX, colour, Forge usability, team ownership visible everywhere. "dont stop until I tell you" = keep going, never end the turn.
- Findings and fixes are logged in Plans/Polish.md. Commit per piece; installed after the last full suite; no push/release.

## Session 3 (2026-12-02): Code module built (Plans/CodeModule.md, Modules/Code.md). Owner: finish it 100%, then install, deploy, then bug hunt.
- All Code work committed (master, local). Left: Gaps.md "Code module leftovers". AoC was deleted on owner order.
- 2026-12-02: RELEASED 0.31.0 for QA (owner asked): master pushed, kiln-releases v0.31.0 (4 assets, sums matched; engine/C# packs stay on 0.30.0), site deployed with Code card, installed locally. Next: bug hunt (Plans/BugHunt.md) unless QA reports come in. Owner stopped ananicy-cpp during the build; tools/build_windows.sh runs under nice.
- **QA round 1 (owner, on 0.31.0): Plans/QA1.md, 41 items. HANDOFF 2026-12-02 (model switched to Sonnet 5.5 at the owner's request).**
  - Rules: work through QA1.md one by one, commit AND push each fix (`git push origin master`), tick the line in QA1.md (+ a log line `>>` in Brain/Log/2026-12.md), compile only (tools/check.sh, tools/gdcheck.sh after assets/engine/*.gd), NO tests until all items are done, then ONE full `tools/test.sh full` (unthrottled), re-run only fixes, then `./install.sh` and release 0.31.1 like 0.31.0 (see below). Owner overrides: inspector side tabs go (Q25, one long list) and Wiring/Main/Everyday get renamed (Q26); never skip an owner instruction.
  - DONE+pushed (ticked): everything in QA1.md marked [x] (Q1-Q19, Q21-Q26, Q29-Q32, Q36-Q39, Q41, Q3-Q5, Q14, Q15).
  - QA1 and QA2 (Plans/QA2.md, 28 items) all ticked, compile-only, NOT TESTED since the second full run. Biggest risk: Q20 (Forge now draws ui::code::widget::code_view through the Surround trait in ide_ui.rs; e2e tests that type into id ide_edit must be run). Owner said: no tests until they say so; then ONE `tools/test.sh full`, fix, `./install.sh`, release 0.31.2 only if asked. Later 2026-12-02: shared find bar (ui/code/find.rs), theme::btn replaced all ui.button("..") (icons by label; expect width/overlap fixes in the full run), tools/kitcheck.sh added (run it after editing assets/kit or the dialogue addon), Code output never erased.
  - Release recipe (done for 0.31.0): bump Cargo.toml + kiln-site/build.py VERSION + CHANGES entry; `./install.sh`; `cargo build --profile dist` then `cp target/dist/kiln-rs dist/kiln-linux-x86_64`; `tools/build_windows.sh`; `git push`; `gh release create vX --repo FractalStella/kiln-releases dist/kiln-linux-x86_64 dist/kiln-windows-x86_64.exe dist/kiln-setup-windows-x86_64.exe dist/kiln-blender-scripts.zip`; verify sums; `cd ../kiln-site && ./deploy.sh fractal`. The dist link step is single-core and slow (~16 min); ananicy-cpp (owner stopped it) and `nice` in build_windows.sh lower priority. Ask the owner before releasing (they asked for 0.31.0 explicitly).

## Next tasks (owner 2026-12-02): 1) continue the bug hunt: Plans/BugHunt.md. 2) build the Code module (IDE): Plans/CodeModule.md (one task per session).

## Current (2026-12-02 night, session 2 cont.): bug hunt in real game-dev scenarios (owner: "find as many as you can")
- Owner: compile only; ONE unthrottled full run when ALL work is done (then review renders incl. KILN_REVIEW_NODES all).
- Fixed so far (committed, untested, see Log 2026-12): node paths/anim tracks follow rename/move/group/make-root; clashing rename refused; file rename/move keeps open tabs + loaded resources + .kn's .gd + C# class; C# refs updated; delete warns users; Play and exports save/compile first; exports include *.json/*.txt; save-as/branch never overwrite; save branch puts an instance back; duplicate gets new UID/class_name; change type keeps connections/refs; background tabs reload when an instanced scene changed; saved scripts hot-reload in the editor (new exports show); renamed exports/functions keep values/connections; signal stubs reach .kn/open scripts; generated .gd opens its .kn; input map keeps modifiers, binds Shift/Ctrl/Alt; autoload checks; self-instancing refused; format can't change meaning; checker warns: unknown input action, missing $Node path, missing res:// file, missing _on_ method, preload loop.
- Also: class cache sync (class_cache.rs) so late class_names work in games; New offers custom Resources; project check skips generated .gd; self-instancing/PackedScene self-reference refused; preload-loop warning.
- tools/gdcheck.sh = parse check of assets/engine/*.gd (run after host edits; it caught 2 errors).
- Features: string hints, transform grids, tool buttons, node menu items, collision from mesh/sprite, particles fit box, drag node into code, whitespace tools, Copy/Paste Properties.
- New e2e tests to run: tool_button, collision, paths_follow, play_saves. Next ideas: more scenario hunting (autoload add/rename, export presets, TileSet edits, signals UI, scene inheritance edits).

## gfx3d (2026-12-03): Modules/Gfx3d.md. Camera, Pinhole, gizmo, target shared; next steps in Plans/Gfx3dHandoff.md.

## State
- **Released 0.31.0** (2026-12-02). Before: 0.30.0 (2026-12-01, Linux + Windows on kiln-releases, site deployed, installed locally). Open Gaps: KLN-345..392 lines + 'Panels and automatic merging' (Plans/Gaps.md).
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

## IDE core handoff (2026-12-03)
- Done: `lang::ide` (mod.rs core, popups.rs windows). Hosts: `Code` (modules/code/cs.rs), `Hosted` (engine/script/ide_host.rs, wraps Engine plus the file being edited, because Forge removes it from open_files while drawing). Tests: tests/unit/lang/ide/tests.rs (mock Host).
- Forge new: Alt+F12 peek, Ctrl+T / Ctrl+Shift+O symbols, Ctrl+F12 implementations, Ctrl+Shift+H callers, rename preview, "Format, then save" menu entry, shared quick-fix window.
- NOT done (see Gaps.md): GDScript/Ember/LSP-engine checks behind the same provider interface (stretch); Forge has no format-on-save setting (only the menu entry); completion popup and signature tooltip are still drawn by each host (Code cs.rs, Forge ide_ui.rs) over shared state; Forge's references/rename for GDScript/Ember still use ember::ide, not the core; no GUI hand test of Forge's new keys (Ctrl+T could clash with a Forge shortcut); full test run (tools/test.sh) not done by this session, only the lang::ide, code and csharp_ui unit tests.
