# Home
The screen Kiln opens on: reopen recent work, start a module, and see where the current project stands.
Modelled on: a launcher wall (one tile per tool) plus a project dashboard.

## Design
- The brick-shaped module tiles are Kiln's identity: keep them.
- Modules sit in groups (Art, Planning, 3D, Levels, Game, Sound, Writing, Kiln). A module names its group in suite.rs and takes the group's colour, so related tools look related; the user can reorder modules inside a group and move whole groups, never move a module into another group.
- Every wall change (add, take off, reorder, pins, group order) is one Ctrl+Z step on Home.
- The guide and "Add a module" are full pages in place of the wall, not windows over it; Esc returns. On "Add a module" a click adds the module and goes back to Home; Ctrl+Click adds it and stays to add more (QA-0030, QA-0031).
- Inside a project the overview is a fixed right column (under the wall on narrow windows), most urgent first (jam deadline, then your own work).
- With No project the same right column stays (owner, 2026-12-16): it says what No project means, lists the projects to switch into (colour bar, pinned first with a pin, all of them: the column scrolls) and offers New project and Open folder (`Overview::no_project`). A search hides it, as it hides the overview.
- With No project the same right column stays (owner, 2026-12-16): it says what No project means, lists the projects to switch into (colour bar, pinned first, up to 8) and offers New project and Open folder (`Overview::no_project`). A search hides it, as it hides the overview.
- Search: Enter opens the best module, else the first matching file; with no match the text stays and the page says so.
- Decoration (heat lines, sparks) is drawn after the page and never slows it (docs/design.md).
- Home has no sparks switch of its own: it reads `wallpaper::Config::sparks` (set in Settings > Look).
- Home's tiles do not show the red "not reworked" corner (owner, QA-0047); the Add-a-module list still does. The "New to making games?" button is a kit button: TEXT label with an orange help icon, so the label stays readable on the button (QA-0052).

## Architecture
- Home only returns actions (`Act`: open, add, pin, move...); the shell (src/app/shell/home_screen.rs) carries them out and keeps the wall's undo history, so Home never opens anything or writes settings itself.
- Pure wall logic (pins, group columns, search, the undo history) is in home/wall.rs, tested without a window.
- Default pins (PIN_START) are visible modules only: Engine, Paint, Board, Model, Level, Rig. A hidden module (suite::HIDDEN) is never pinned.
- Below 700 px wide the top bar's Search keeps only its icon (NARROW_BAR), so it does not cover the title.
- Project files are listed and thumbnails decoded on worker threads; Home shows the last result until the new one arrives. Still on the UI thread: finding the project's games (`games_here`, every 5 s) and one file-time check per thumbnail card each frame.
- Recent-file previews are screenshots of the module, taken by the shell after a save or an open, kept in the data folder's thumbs/ (`thumb_path`).

- Home's wall, Add a module and the guide keep a gap beside their scrollbar, with or without the project column (`theme::beside_scrollbar`, QA-0003, QA-0048); the Add module slot is exactly one wall column wide, in the first column (QA-0049); the find bar says just "Find a module or file" (QA-0051); the project menu says New project, Clone from Git, Open folder, Change default folder; empty-state buttons are centred on their width measured the frame before (`empty_state` in ui/theme.rs).
