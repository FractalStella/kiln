# Handoff (2026-11-23, written mid-R10..R17 pass; read this first on the other machine)

**Update 2026-11-23 (laptop audit):** read [[EngineAudit]] and [[Instructions]] before continuing. They replace section C below ("Still TO DO") with a full plan (W0 to W8). Section B's unverified Stage edit is also wrong on key bindings: tools go back to Q/W/E/R and WASD flies only while the right mouse button is held (decision D1). Sections A, the standing orders and the verify commands below still apply.

Branch: `engine` (never merged to master; release NOT done, needs the user's go). Start: docs/vault/Brain/Now.md, Plans/Engine.md ("Roadmap 2"), Plans/UX.md, Plans/Gaps.md (truth list: ~44 open, 35 partial), Plans/Handtest.md, Plans/Release.md.

## User's standing orders (emphatic, latest first)
1. 100% coverage of the ORIGINAL plan (Plans/Engine.md): stop leaving things aside, re-read the plan each step.
2. It must be its OWN engine with Kiln UX (Cast, Moments, Flow, Ledger, Fire, Anvil; heat = state), NOT a Godot re-skin. No "Godot" wording in UI, no "Start engine" button (engine auto-starts).
3. Latest Stage feedback (not done yet, see below): WASD to move in 3D, see the 2D layer of a 3D scene, the Files/Library panel is painful to scroll, UI looks ugly/like Godot, no fast "new scene" button.
Also: no multi-agent runs, whole tasks not slices, track gaps in Plans/Gaps.md, push engine after each step, windowless tests only (1920px monitor if a window is ever needed), run ./install.sh after edits.

## Done and pushed (R8 to R17 first pass)
See Brain/Log/2026-11.md. Highlights: Git tools, Hub tabs, kits (VN/i18n/gacha/online/achievements/touch/NPC/path), server (--serve), LSP (--lsp), Ember type checker, tiles/frames/audio panels, hot reload, gamepad, export presets, Studio edition (feature `studio`), project format 2, packaging.

## Uncommitted-before-this-commit, UNVERIFIED work (this push includes it; first thing to do: `cargo build --release` and fix any errors)
A. Kiln-native shell (Plans/UX.md): `src/tabs/engine/forge.rs` = stations rail (Forge, Cast, Moments, Flow, Ledger, Fire | Stage, Code, Systems, Anvil), heat (files changed since last Fire), gauge, Ledger Wall, Flow (story map) graph, Forge home, Anvil page. `engine.rs` routes stations; `hub.rs` `hub_ui(ctx, embed)` renders hub pages embedded. Cargo test `hub_tabs_draw_without_panicking` passed for this part (before part B).
B. Stage feedback work, edited but the build was stopped before it finished, so it may not compile:
   - host `assets/engine/kiln_host.gd`: `view_mode("2d"|"3d")` (2D layer of 3D scenes), `mode2d` flag in pick.
   - `view.rs`: tool toolbar removed from the tab strip; new `tool_glyph`, `Engine::fly` (WASD/QE fly in 3D, WASD pan in 2D, Shift fast) and `Engine::view_overlay` (vertical tool palette, 3D|2D pill, hints, grid step); tool hotkeys moved to digits 1-4 (Q/W/E/R freed for fly). `engine.rs` Xf got `mode2d, lib_tab, lib_q, new_menu`.
   - Hint: if `Color32`/`RichText` imports clash in view.rs, adjust the `use` line.
C. Still TO DO from the latest feedback: Library panel redesign (Parts | Library tabs with full height, search box, type chips, compact rows, no half-height split), a prominent "New scene" quick button/menu (2D, 3D, UI, empty; Ctrl+N) in Stage and Library, calmer Kiln-styled cards for Stage panels (not Godot docks), Traits (inspector) section cards. Then screenshot-check (see Modules/Engine.md for the `ui_shots` command; sample project in /tmp is gone, make a new one with a 2D and a 3D .tscn).

## Verify commands
`cargo build --release`; `cargo test --release --lib -- hub_tabs forge:: icons:: studio::`; engine tests need KILN_GODOT=$HOME/Projects/base/godot-src/bin/godot.linuxbsd.editor.x86_64: `tools/kit_test.sh`, `tools/xform_test.sh`, `tools/content_test.sh`. Known unrelated failures: shaders golden_plain, texgen GPU tests.
Note: another session also committed to this branch ("Level: solid Room shells..."); expect unrelated Level/Room changes.
