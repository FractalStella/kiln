# Board (the Artboards name belongs to Paint's artboards feature)

- Tab ids: `board`
- Source: src/modules/board/tabs/board.rs and board/
- Reference apps: Linear, Jira, Trello
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Picture: board.png of the accepted pictures. From the top: the open boards as tabs and one bar, in one strip; the columns; the status bar. The first card starts under 125 px of the window, Kiln's top bar included (a test checks it).
- Bar: the five views, My cards, Filter; at the right Search (/), Show (swimlanes, two boards side by side, what cards say), New card (N), Board's one filled button. Export in the top bar is quiet.
- A card: picture, title, owner and due date; then one quiet line (priority, labels, counts, key), where Show picks what is on it. Types and estimates are off at first.
- A picked card opens its panel on the shared dock host (`docks.rs`): it docks, floats, folds, or opens large from its header menu. It stands beside the columns (they scroll sideways, the picked card is brought into view); only where the host has folded its side to icons it lies over them. Closing it lets go of the card. Several picked cards have their own rows in the same place.
- The panel: key and what it is part of; ⋯ has icon, cover colour, duplicate, copy, archive, delete. Only properties that are set have a row (`Props`), Add property has the rest. Then folded sections; empty ones start shut, Comments is open.
- Filter: a card under its button, or a panel when it is pinned.
- Icons are kept in the file as emoji (old files still open) and drawn as Kiln's own (`marks::ICONS`); one that is not in the list is shown as it is.
- Board menu in Kiln's ☰: settings, add a column, new and duplicate board, every board of the file (a closed tab is opened again here), files, CSV, live file. A right click on a tab is for that board only.
- Open columns share the width of the view, 264 px at most and 220 at least; it scrolls sideways only below that.
- A column's head (17 px, with room above and below so it does not stand against the bar): name (type to rename), count (its tooltip has the points, the limit and whether its cards count as finished), + for a card, ⋯ for sort, fold, move, delete. State, colour and limit: Board settings, Columns. With swimlanes + asks in which lane.
- New card (N) asks for the title in the column of the picked card; in the other views and with swimlanes it makes the card at once.
- Keys: `board/actions.rs`. Esc and Ctrl+V are read in `Tab::ui`, because they stay Kiln's.

## Code map
- `board.rs`: the data, `apply()` for `Act`s, `run()` for actions, `settings_window()` and `picture_window()` (both `ui::dialog`), `Tab::ui`.
- `board/actions.rs` keys and gestures; `bars.rs` tabs, bar, ☰ and status bar; `columns.rs` the Board view; `list.rs` List and Archive (`places` gives headings and rows the same columns); `calendar.rs`; `roadmap.rs`; `card.rs` a card and its menu; `panel.rs` the card's panel; `bulk.rs` several cards; `fields.rs` the drop-downs both and the filter share; `filter.rs`; `docks.rs`; `marks.rs` icons, types, priorities, owners.

## Status
- 2026-12-23: bars and menus (UI plan 7.3), then cards, card panel and Filter (7.4). Written without a compiler and never seen on screen: docs/status/untested.md.
- 2026-11-27: live board files. Board menu: Keep this board in a live file / Open a live board file / Stop. `Bd.link` is the .kboard path; `live_sync` (every 0.7 s, also from `Tab::background` while the tab is hidden) reloads the board when the file's mtime changes (file wins) and writes the file when the board changes. Lets an outside tool (Claude) read and move cards. Both changing within 0.7 s loses the local edit. Untested in the GUI.
- 2026-11-17: top bar rebuilt: it wrapped and overlapped at 1280 (Split over the quick filters). Quick filters, owner and types moved into one Filter popover; swimlanes into Display.

- 2026-11-28: Roadmap view; waits-for shown in all views; owners come from Team.

## Changes from the 2026-11-29 sweeps

- F3 (partly): undo for lists; Audio Studio still has none.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- Settings window: columns (add, remove, reorder, colour, state, WIP limit; also in the column menu), per-board names for types and priorities (`Bd.kinds`/`Bd.prios`, empty = default).
