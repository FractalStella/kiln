# Story

- Tab ids: `dialogue`
- Source: src/modules/dialogue.rs + dialogue/
- Reference apps: Twine, Yarn Spinner, articy
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Node canvas, the picked node in the Properties panel, characters list; play-through preview; primary Export.

## Code map
- `src/modules/dialogue.rs`: `DialogueTab` (`new()`), `Tab::ui` builds the panels; `top_bar()` (Add node, which opens the canvas's Add card, Undo/Redo, Tidy, Fit | Play test, ☰, Export), `left_ui()` (navigator), `character_ui()` (character + portraits), `playtest()`, `export_window()` (Godot project or .zip), `prompt_window()`.
- `dialogue/canvas.rs` the conversation on the shared node canvas (`ui::nodekit`): `Script` implements `Nodes`, `Numbers` maps text ids to the canvas's numbers; `dialogue/properties.rs` the Properties panel, `properties()` draws the editor of the selected node and can be hosted anywhere; `src/formats/dialogue/model.rs` data + `ADD_ORDER`, `runner.rs` play-through, `expr.rs` conditions, `addon.rs` writes the Godot add-on, whose files live in `godot/addons/kiln_dialogue/`.
- Layout: top bar (full width) / left navigator: Conversations (+, right-click rename/delete), Characters (+), Variables, Custom functions / canvas + status line / right panel with tabs, `side`: 0 Properties, 1 Character, 2 Play test.
- Export: primary button popup -> "Game files (story + addon)…" opens `export_window`, "JSON file…", "Ink script (.ink)…" (`dialogue/ink.rs` `to_ink`: knot per conversation, stitch per branch target/merge, sticky `+` choices with a fallback, `{cond}`, VAR (undeclared vars added), `~` sets, EXTERNAL + fallback functions for Call, weighted RANDOM for Random, Wait = comment + `#wait:` tag, notes as comments; `Name: text` + `#expression`/`#side`/line tags). Import JSON, sample story and panel toggles in ⋯.

## Status
- 2026-11-17: redesigned. The 3-row wrapped toolbar is gone: one top bar with Export (primary) right-most, Play test beside it. Character editing moved from the left list into the right inspector (Character tab); play test is the inspector's third tab (top-bar Play test switches to it and starts). Picking a node switches the inspector back to Node. Conversations rename/delete moved to right-click (double-click renames).
- 2026-11-17 (later): ink export (unit-tested; inklecate not installed, so not compiled). Hand-test: Export → Ink script on the sample story, open it in Inky.

- 2026-11-28: script_lines() is what Scenes uses.

## Changes from the 2026-11-29 sweeps

- Card 242: Ligatures can be turned off.
- Card 243: The graph updates while typing.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-01: Ink text follows the graph by itself (no Re-read button).

- 2026-12-01: Story conflicts combine by themselves on pull/merge (projects/kiln_merge.rs): 3-way by graph/node/character id, functions/variables by name; clashing portrait pictures renumbered.

- 2026-12-23 (UI plan 7.1, replaces card 244): nodes stay closed and are edited in Properties at the right; nothing opens over the graph. Selecting a node shows it there, except while Play test is open. A double click gives the keyboard to its main field; on a note or an option it types on the card.
- Canvas habits: opens at full size on Start (text 12, details 11). Wheel zooms, middle drag moves. Drag a wire to bend it, right-click a bend to remove it, double-click a wire to cut it, right-click a socket to unplug. A wire dropped on the canvas opens the Add card, connected; 1 to 9 pick there. Ctrl+Enter adds after the selected node. Right-click a node for its menu (Add after, Play from here, Detach, Duplicate, Unplug, Group, Delete); a group's title has its own.
- Groups and bends stay in the story's own form (`Group::members`, `Node::bends`); `Script::save_layout` writes them back.
