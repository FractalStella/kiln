# Board (the Artboards name belongs to Paint's artboards feature)

- Tab ids: `board`
- Source: src/modules/board/tabs/board.rs and board/
- Reference apps: Linear, Jira, Trello
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Layout
Picture: board.png of the accepted pictures. From the top: the open boards as tabs (`ui::open_items::Strip::show_own`, with Board's own menu rows), joined to one bar; the columns; the status bar. The first card starts under 125 px of the window, Kiln's top bar included (a test checks it).
- Bar: the five views, My cards, Filter; at the right Search (/), Show (swimlanes, two boards side by side, what cards say), New card (N), Board's one filled button. Export in the top bar is quiet.
- Labels: a card's panel shows each label as a chip with an x that takes it off (`kit::chip_removable`); the Label menu there and on a right click ticks the labels the cards have, and a click on a ticked one takes it off.
- A card: picture, title, owner and due date; then one quiet line (priority, labels, counts, key), where Show picks what is on it. Types and estimates are off at first. Counts that do not fit beside the rest get lines of their own.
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
- `board.rs`: the tab, `apply()` for `Act`s, `run()` for actions, `Tab::ui`.
- `board/model.rs` the data and what can be read off it; `cards.rs` what is done to cards and boards; `undo.rs`; `pictures.rs`; `files.rs` other files in and out; `table.rs` CSV; `live.rs` live files; `share.rs` public pages, `share_window.rs` their window; `settings.rs` Board settings; `sample.rs` the test content.
- `board/actions.rs` keys and gestures; `bars.rs` tabs, bar, ☰ and status bar; `columns.rs` the Board view; `list.rs` List and Archive (`places` gives headings and rows the same columns); `calendar.rs`; `roadmap.rs`; `card.rs` a card and its menu; `panel.rs` the card's panel; `bulk.rs` several cards; `fields.rs` the drop-downs both and the filter share; `filter.rs` the filter, and what a view shows; `docks.rs`; `marks.rs` icons, types, priorities, owners.

## Status
- 2026-12-23: bars and menus (UI plan 7.3), then cards, card panel and Filter (7.4). Written without a compiler and never seen on screen: docs/status/untested.md.
- Undo (`undo.rs`): own steps on `ui::history::Steps`, one for each rested edit. It leaves the picked card, filter, view and month alone. Pictures taken off a card stay in memory until the file is closed, so undo can bring them back; only used ones are saved. Every difference in the document counts as an edit, so drawing must not change it (no padding or clamping there: `model::repair` does that on opening). What is kept by a board's place (drafts, open tabs, roadmaps) moves with `move_boards`.
- Live board files: Board menu: Keep this board in a live file / Open a live board file / Stop. `Bd.link` is the .kboard path; `live_sync` (every 0.7 s, also from `Tab::while_hidden`) starts a look at each file in the background (`live::Job`, one at a time for a file): it reads the board when the file's mtime changed (file wins), or writes the file when the board changed, undo included, and what it found is taken in at a later frame. A look that was under way when the file was stopped or chosen again does not count. Files picked to open are read in the background too (`files::Opened`). A file that cannot be read is told once and not written to until it can. A path is only followed once it was chosen on this computer (`board_live.json` in Kiln's data folder); else a bar under the board offers it. The link itself is no step of undo: boards keep the one they have now. A file is kept for one board: opening it again shows that one. When both change before a look has ended (0.7 s, longer for a slow or large file), the file wins and the local edit is only in Undo.
- Public pages (`share.rs`, owner 2026-12-30): Board menu, Share publicly. `share::copy` makes everything that leaves this computer; `Bd.share` has the page's id and what shows, `Card.hidden` keeps a card off it. Never sent: linked files, the log, archived cards, labels no shown card wears. A change is sent 3 s after the board rests, only while the Board tab is open (also hidden). The key of a page is in `board_pages.json` in Kiln's data folder, with the file it was shared from (`Kept.file`), so only that file on that computer updates it: a copy (Save as, a copied folder) is paused and asked first, a rename in Kiln takes the page along (`Shares::set_file`). That file also has what visitors last saw: an older version of the file never shows them more (`hold_back`). What shows and which cards are hidden are not steps of undo, and a live file can hide a card but not show one. Deleting a board takes its page along, but not the page of another file; undo does not go past the making of a public board. A page is written down before it is made, as one to stop until its board takes it, so none is left that nobody can take down.
- Drafts (comment, step, sub-task) belong to their card (`panel::Draft`), and a file dialog answers for the card that asked (`Asked`).
- Linked files inside the project are kept from its folder, others with their whole path.
- The roadmap has a state for each side of the view and each board; dates are written when a bar is let go.
- CSV: comma, semicolon or tab, UTF-8, UTF-16 or Latin-1; a due date that can be read in two ways stays in the text of the card.
- 2026-11-17: top bar rebuilt: it wrapped and overlapped at 1280 (Split over the quick filters). Quick filters, owner and types moved into one Filter popover; swimlanes into Display.

- 2026-11-28: Roadmap view; waits-for shown in all views; owners come from Team.

## Changes from the 2026-11-29 sweeps

- F3 (partly): undo for lists; Audio Studio still has none.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- Settings window: columns (add, remove, reorder, colour, state, WIP limit; also in the column menu), per-board names for types and priorities (`Bd.kinds`/`Bd.prios`, empty = default).
