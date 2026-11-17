# Story

- Tab ids: `dialogue`
- Source: src/tabs/dialogue.rs + dialogue/
- Reference apps: Twine, Yarn Spinner, articy
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Node canvas, node text editor on selection, characters list; play-through preview; primary Export.

## Code map
- `src/tabs/dialogue.rs`: `DialogueTab` (`new()`), `Tab::ui` builds the panels; `top_bar()` (Add node popup, Undo/Redo, Tidy, Fit | Play test, ⋯, Export), `left_ui()` (navigator), `inspector()` (node), `character_ui()` (character + portraits), `playtest()`, `export_window()` (Godot/Unity project or .zip), `prompt_window()`.
- `dialogue/canvas.rs` node canvas, `model.rs` data + `ADD_ORDER`, `runner.rs` play-through, `expr.rs` conditions, `addon.rs` + `addon/` the Godot addon files.
- Layout: top bar (full width) / left navigator: Conversations (+, right-click rename/delete), Characters (+), Variables, Custom functions / canvas + status line / right inspector with a segmented switch `side`: Node | Character | Play test.
- Export: primary button popup -> "Godot (Unity) project…" opens `export_window`, "JSON file…". Import JSON, sample story and panel toggles in ⋯.

## Status
- 2026-11-17: redesigned. The 3-row wrapped toolbar is gone: one top bar with Export (primary) right-most, Play test beside it. Character editing moved from the left list into the right inspector (Character tab); play test is the inspector's third tab (top-bar Play test switches to it and starts). Picking a node switches the inspector back to Node. Conversations rename/delete moved to right-click (double-click renames).
