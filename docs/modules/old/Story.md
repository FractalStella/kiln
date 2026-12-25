# Story

- Tab ids: `dialogue`
- Source: src/modules/dialogue.rs + dialogue/
- Reference apps: Twine, Yarn Spinner, articy
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Node canvas, the picked node in the Properties panel, characters list; play-through preview; primary Export.

## Code map
- `src/modules/story/tabs/dialogue.rs`: `DialogueTab`: the bar (one button per kind of node, in the order of `ADD_ORDER` | Tidy, zoom, Fit), the play-through's state (`start_test`, `pump`, `advance`), import, saving, `prompt_window()`.
- `dialogue/undo.rs` the steps of undo (`ui::history::Steps`) and the count of changes that is the tab's revision (only what `mark_struct` marked becomes a step: drawing moves docked nodes); `import.rs` what comes in (ink, .inkjson and the older .kdlg, JSON, pictures), always added to the open story; `addon.rs` the files for a game: `ink.rs` `game_ink` writes the story as Ink with a tag for each node, `game_file` compiles it and puts what Ink has no place for (characters, conversations, functions) beside it under "story"; `formats::dialogue::story_in` reads that; `export.rs` the Export card; `images.rs` the portraits; `scenario.rs` the test run.
- `dialogue/ink_merge.rs` what an edit of the ink text changes: conversations it says nothing new of stay as they are, and in the others each node that still says the same keeps its id, place, bends and own names. `read_edit` reads the text against the story it was written from, `bring_over` puts only what that changed into the story as it is now, so canvas edits made while the text had mistakes stay. `ink.rs` leaves steps that are not filled in out of the text (`landing`), and an end or a jump has no stitch.
- `dialogue/docks.rs` the panels on the shared dock host, with the Conversations and Characters lists; `characters.rs` the chosen character's settings; `tables.rs` Variables and Functions; `playtest.rs` the play test as a scene; `ink_panel.rs` the ink text.
- `dialogue/canvas.rs` the conversation on the shared node canvas (`ui::nodekit`): `Script` implements `Nodes`, `Numbers` maps text ids to the canvas's numbers; `dialogue/properties.rs` the Properties panel, `properties()` draws the editor of the selected node and can be hosted anywhere; `src/formats/dialogue/model.rs` data + `ADD_ORDER`, `runner.rs` play-through, `expr.rs` conditions, `addon.rs` writes the Godot add-on, whose files live in `godot/addons/kiln_dialogue/`.
- Layout: bar / canvas / right column: Conversations and Characters over Properties / row under the canvas: Play test, Ink text, Variables, Functions, only its tabs until one is opened / status line. ☰ > Panels shows, hides and resets them.
- Export: primary button popup -> "Game files (story + addon)…" opens the Export card, "JSON file…", "Ink script (.ink)…" (`dialogue/ink.rs` `to_ink`: knot per conversation, stitch per branch target/merge, sticky `+` choices with a fallback, `{cond}`, VAR (undeclared vars added), `~` sets, EXTERNAL + fallback functions for Call, weighted RANDOM for Random, Wait = comment + `#wait:` tag, notes as comments; `Name: text` + `#expression`/`#side`/line tags; a speaker whose name does not read as one gets `#speaker:`). Import… in the ☰ takes .ink, .inkjson, .kdlg and Kiln's .json (`import::STORIES`); the sample story is offered while there is no conversation (and by the shell's Example).

- Reading ink (`formats/dialogue/ink_read.rs`): a `#speaker:` tag says who speaks, by name or id, before a `Name: ` in the text; tags on a row of their own go to the next line, and tags above the first divert are about the file and are left out; `- (name)` is a place to divert to; a knot that opens with a stitch begins there.
- New characters get their name colour from `Dialogue::next_colour` (the theme's groups, least used first), and `Character::set_portrait` keeps one picture per mood.

## Status
- 2026-11-17: redesigned. The 3-row wrapped toolbar is gone: one top bar with Export (primary) right-most, Play test beside it. Character editing moved from the left list into the right inspector (Character tab); play test is the inspector's third tab (top-bar Play test switches to it and starts). Picking a node switches the inspector back to Node. Conversations rename/delete moved to right-click (double-click renames).
- 2026-11-17 (later): ink export (unit-tested; inklecate not installed, so not compiled). Hand-test: Export → Ink script on the sample story, open it in Inky.

- 2026-11-28: script_lines() is what Scenes uses.

## Changes from the 2026-11-29 sweeps

- Card 242: Ligatures can be turned off.
- Card 243: The graph updates while typing.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-01: Ink text follows the graph by itself (no Re-read button).

- 2026-12-01: Story conflicts combine by themselves on pull/merge (src/project/repo/kiln_merge.rs): 3-way by graph/node/character id, functions/variables by name; clashing portrait pictures renumbered.

- 2026-12-23 (UI plan 7.1, replaces card 244): nodes stay closed and are edited in Properties at the right; nothing opens over the graph. Selecting a node puts Properties in front, but never over Play test in the same dock, and never opens it when it was shut. A double click gives the keyboard to its main field; on a note or an option it types on the card.
- Canvas habits: opens with every node in view, at full size when it fits (text 12, details 11). Wheel zooms, middle drag moves. Drag a wire to bend it, right-click a bend to remove it, double-click a wire to cut it, right-click a socket to unplug. A wire dropped on the canvas opens the Add card, connected; 1 to 9 pick there. Ctrl+Enter adds after the selected node. Right-click a node for its menu (Add after, Play from here, Detach, Duplicate, Unplug, Group, Delete); a group's title has its own.
- Lines are shown without their marks (`canvas::line_job`: cards and play test; `runner::plain` for the words alone).
- Groups and bends stay in the story's own form (`Group::members`, `Node::bends`); `Script::save_layout` writes them back.
- 2026-12-23 (UI plan 7.2): the play test's Follow keeps the played node in the middle. Ink text that does not read correctly is kept while its panel is away.

- 2026-12-24 (UI plan 9.2): a conversation opens at full size at its start (`nodekit::View::open_at`), Fit shows all of it. A wire goes round the cards in its way by itself (`nodekit::round`); a drag bends it from there. The map in the corner is `Habits::map`. The kind's colour is the tile behind its icon, or the card's left edge when only names show. Play test is only a panel: Start and "From the selected node" are in it; Tidy and Fit are at the right of the bar.
- 2026-12-24 (UI plan 9.2): The open conversations are tabs over the bar (`ui::open_items::Strip`); closing one only puts its tab away. Which are open is not saved.
