# Now (2026-12-01) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

## Standing order: jam polish (Plans/Polish.md)
- Owner: no new features; stability, UX, colour, Forge usability, team ownership visible everywhere. "dont stop until I tell you" = keep going, never end the turn.
- Findings and fixes are logged in Plans/Polish.md. Commit per piece; installed after the last full suite; no push/release.

## Current task (2026-12-02): Forge inspector like Godot, less "AI-made" UI
**DONE 2026-12-02 (session 2): side tabs restored (rail), Godot look inside each page. Owner asleep: order = keep improving Forge UI + parser so a full game works; no test runs until the end.**
**TESTING RULE (owner, repeated): no test runs or one-off tests while working. Compile only (tools/check.sh). ONE run at the very end; re-run only to check fixes from that run. I broke this today with many one-off runs and review renders.**
Owner (with a Godot inspector picture): aligned rows, class bands, collapsible groups, dropdowns/sliders, no rounded floating boxes, no hint subtitles ("right click pans…") anywhere, simpler. Rule saved in parent memory plain-ui-writing.
- Session 2 (owner asleep, "keep improving Forge UI + parser, full game possible"): committed: rail restored; Assign… node picker (NodePath + Node exports); multiline text capped; Model G/R/S switch mid-move; hint lines + filler callouts + slab subtitles removed (slab subtitle = hover). Stale notes fixed (Engine NOT-done list, Model). Parser: conformance has 0 known differences; block lambdas, typed dicts exist.
- Also: number drag fix, script templates (_delta, 3D gravity+jump), inline sub-resource groups, Copy/Paste Value, scene parser string-aware. FINAL RUN started (tools/test.sh full, throttled) -> target/test-logs/results.txt; then review renders (e2e_inspector_review_every_node, KILN_SHOTS), fix, re-run failures only, ./install.sh.
- Also done today (committed): automatic git merging for all modules, panels for Settings/Git/Team, site redesign deployed (installer default), node editor kit, lint false alarms fixed, gaps list clean (only KLN-362 density pass open).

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
