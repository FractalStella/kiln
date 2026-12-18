# Board (the Artboards name belongs to Paint's artboards feature)

- Tab ids: `board`
- Source: src/modules/desk/board.rs
- Reference apps: Linear, Jira, Trello
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Board tabs, columns, card detail on the right.

## Code map
- `src/modules/desk/board.rs`: `Board` (`fresh()`), `Tab::ui` -> `tab_strip()` (board tabs), the top bar, then `card_panel()` / `bulk_panel()` (right), and `board_view` / `list_view` / `calendar_view` / `archive_view` per pane (Split shows two). `apply()` runs `Act`s, `run()` commands, `settings_window()`.
- Layout (Linear/Jira): board tabs row; top bar = segmented Board/List/Calendar/Archive, Search (/), Filter popover (quick filters, owner, types, count on the button), Clear | Split, Display popover (swimlanes + card fields), ⋯ (board settings, new/duplicate board, CSV, save/open board files), New card (primary). Card detail on the right when one card is picked.

## Status
- 2026-11-27: live board files. Board menu: Keep this board in a live file / Open a live board file / Stop. `Bd.link` is the .kboard path; `live_sync` (every 0.7 s, also from `Tab::background` while the tab is hidden) reloads the board when the file's mtime changes (file wins) and writes the file when the board changes. Lets an outside tool (Claude) read and move cards. Both changing within 0.7 s loses the local edit. Untested in the GUI.
- 2026-11-17: top bar rebuilt: it wrapped and overlapped at 1280 (Split over the quick filters). Quick filters, owner and types moved into one Filter popover; swimlanes into Display.

- 2026-11-28: Roadmap view; waits-for shown in all views; owners come from Team.

## Changes from the 2026-11-29 sweeps

- F3 (partly): undo for lists; Audio Studio still has none.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- Settings window: columns (add, remove, reorder, colour, state, WIP limit; also in the column menu), per-board names for types and priorities (`Bd.kinds`/`Bd.prios`, empty = default).
