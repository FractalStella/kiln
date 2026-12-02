# Now (2026-12-01) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

## Standing order: jam polish (Plans/Polish.md)
- Owner: no new features; stability, UX, colour, Forge usability, team ownership visible everywhere. "dont stop until I tell you" = keep going, never end the turn.
- Findings and fixes are logged in Plans/Polish.md. Commit per piece; installed after the last full suite; no push/release.

## Current task (2026-12-02): Forge inspector like Godot, less "AI-made" UI
**OWNER CORRECTION: KEEP the inspector side tabs (rail: Main/Sprite/Move/Draw/Node/Script). Restore the rail from git (inspector_pages.rs before commit e0ad64d) and keep the Godot look INSIDE each page (class band, groups, aligned rows, spin fields, pickers).**
**TESTING RULE (owner, repeated): no test runs or one-off tests while working. Compile only (tools/check.sh). ONE run at the very end; re-run only to check fixes from that run. I broke this today with many one-off runs and review renders.**
Owner (with a Godot inspector picture): aligned rows, class bands, collapsible groups, dropdowns/sliders, no rounded floating boxes, no hint subtitles ("right click pans…") anywhere, simpler. Rule saved in parent memory plain-ui-writing.
- DONE, compiles, NOT committed yet when handed over (commit first!): inspector is one list (no side rail): class_band + group_head (inspector_pages.rs), subgroups for theme overrides, group-prefix stripped names (traits_card::shown_name), one label column at 44% of panel, spin() number field with range line (panels.rs), vectors/Rect2 use spin, resource = resource_field + ▾, empty resource = list_edit::field_menu "<empty>", arrays/flags/layers use field_menu, flat card(), metadata "+ Add Metadata" button, Reference opens as a tab in the Code station (docs_page, ep.doc_front/doc_seen).
- Review tool: e2e_inspector_review_every_node (KILN_SHOTS=dir KILN_REVIEW_NODES=Button,... ; renders 1600x4000, crop x>=1228). Raise height to 6000 for Button/Control. Earlier sheets showed: StyleBox inline not yet checked; NodePath rows are empty text boxes (Godot: "Assign…"); multiline Text box too tall.
- Next: 1) commit; 2) render review for all ~28 nodes, fix what looks off (StyleBoxFlat inline, materials, Environment); 3) sweep hint/subtitle lines across Kiln (grep "drag pans", "wheel zooms", hint_text-like painted lines, forge_ui::callout); 4) Model module: remove TrenchBroom leftovers, orthographic views, scale while extruding, other expected basics; 5) ONE test run (tools/test.sh full), fix, ./install.sh. Tests to update: e2e_editor_prefs_class_reference_search (Reference is now a tab), any test clicking rail stops/"▾ here".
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
