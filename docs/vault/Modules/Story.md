# Story

- Tab ids: `dialogue`
- Source: src/modules/dialogue.rs + dialogue/
- Reference apps: Twine, Yarn Spinner, articy
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Node canvas, node text editor on selection, characters list; play-through preview; primary Export.

## Code map
- `src/modules/dialogue.rs`: `DialogueTab` (`new()`), `Tab::ui` builds the panels; `top_bar()` (Add node popup, Undo/Redo, Tidy, Fit | Play test, ⋯, Export), `left_ui()` (navigator), `inspector()` (node), `character_ui()` (character + portraits), `playtest()`, `export_window()` (Godot/Unity project or .zip), `prompt_window()`.
- `dialogue/canvas.rs` node canvas, `model.rs` data + `ADD_ORDER`, `runner.rs` play-through, `expr.rs` conditions, `addon.rs` + `addon/` the Godot addon files.
- Layout: top bar (full width) / left navigator: Conversations (+, right-click rename/delete), Characters (+), Variables, Custom functions / canvas + status line / right inspector with a segmented switch `side`: Node | Character | Play test.
- Export: primary button popup -> "Game files (story + addon)…" (Godot) or "Unity project (story + player scripts)…" opens `export_window`, "JSON file…", "Ink script (.ink)…" (`dialogue/ink.rs` `to_ink`: knot per conversation, stitch per branch target/merge, sticky `+` choices with a fallback, `{cond}`, VAR (undeclared vars added), `~` sets, EXTERNAL + fallback functions for Call, weighted RANDOM for Random, Wait = comment + `#wait:` tag, notes as comments; `Name: text` + `#expression`/`#side`/line tags). Import JSON, sample story and panel toggles in ⋯.

## Status
- 2026-11-17: redesigned. The 3-row wrapped toolbar is gone: one top bar with Export (primary) right-most, Play test beside it. Character editing moved from the left list into the right inspector (Character tab); play test is the inspector's third tab (top-bar Play test switches to it and starts). Picking a node switches the inspector back to Node. Conversations rename/delete moved to right-click (double-click renames).
- 2026-11-17 (later): ink export (unit-tested; inklecate not installed, so not compiled). Hand-test: Export → Ink script on the sample story, open it in Inky.

- 2026-11-28: script_lines() is what Scenes uses.

## Changes from the 2026-11-29 sweeps

- Card 242: Ligatures can be turned off.
- Card 243: The graph updates while typing.
- Card 244: Editing happens on the nodes, not a right panel.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-01: Ink text follows the graph by itself (no Re-read button).

- 2026-12-01: Story conflicts combine by themselves on pull/merge (projects/kiln_merge.rs): 3-way by graph/node/character id, functions/variables by name; clashing portrait pictures renumbered.
