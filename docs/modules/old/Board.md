# Board (the Artboards name belongs to Paint's artboards feature)

- Tab ids: `board`
- Source: src/modules/board/tabs/board.rs and board/
- Reference apps: Linear, Jira, Trello
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Picture: board.png of the accepted pictures. From the top: the open boards as tabs and one bar, in one strip; the columns; the status bar. The first card starts at 108 px of the window, Kiln's top bar included (under 110 is the aim, a test checks it).
- Bar: the five views, My cards, Filter; at the right Search (/), Show (swimlanes, two boards side by side, what cards say), New card (N).
- Board menu in Kiln's ☰: settings, add a column, new and duplicate board, every board of the file (a closed tab is opened again here), files, CSV, live file. A right click on a tab is for that board only.
- A column's head: name (type to rename), count (its tooltip has the points, the limit and whether its cards count as finished), + for a card, ⋯ for sort, fold, move, delete. State, colour and limit: Board settings, Columns. With swimlanes + asks in which lane.
- New card (N) asks for the title in the column of the picked card; in the other views and with swimlanes it makes the card at once.
- Keys: `board/actions.rs`. Esc and Ctrl+V are read in `Tab::ui`, because they stay Kiln's.

## Code map
- `board.rs`: the data, `apply()` for `Act`s, `run()` for actions, `card_ui`, `card_panel()` / `bulk_panel()` (right), `settings_window()`, `Tab::ui`.
- `board/actions.rs` keys and gestures; `bars.rs` tabs, bar, ☰ and status bar; `columns.rs` the Board view; `list.rs` List and Archive (`places` gives headings and rows the same columns); `calendar.rs`; `roadmap.rs`.

## Status
- 2026-12-23: bars and menus (UI plan 7.3). The cards, the card panel and the Filter card follow in 7.4.
- 2026-11-27: live board files. Board menu: Keep this board in a live file / Open a live board file / Stop. `Bd.link` is the .kboard path; `live_sync` (every 0.7 s, also from `Tab::background` while the tab is hidden) reloads the board when the file's mtime changes (file wins) and writes the file when the board changes. Lets an outside tool (Claude) read and move cards. Both changing within 0.7 s loses the local edit. Untested in the GUI.
- 2026-11-17: top bar rebuilt: it wrapped and overlapped at 1280 (Split over the quick filters). Quick filters, owner and types moved into one Filter popover; swimlanes into Display.

- 2026-11-28: Roadmap view; waits-for shown in all views; owners come from Team.

## Changes from the 2026-11-29 sweeps

- F3 (partly): undo for lists; Audio Studio still has none.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- Settings window: columns (add, remove, reorder, colour, state, WIP limit; also in the column menu), per-board names for types and priorities (`Bd.kinds`/`Bd.prios`, empty = default).
