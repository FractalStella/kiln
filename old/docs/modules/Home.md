# Home
The screen Kiln opens on: reopen recent work, start a module, and see where the current project stands.
Modelled on: a launcher wall (one tile per tool) plus a project dashboard.

## Design
- Layout as the accepted Home picture: Projects column, Pinned row, More modules, To do, Recent files. No groups on the page; Arrange modules shows them.
- A pinned module shows only in the pinned row (owner, redesign 3.5). A tile says what the project holds for it (its files). Git Tracker, Team and Settings are not here: the top bar holds them (`suite::is_panel`; owner, 2026-12-27).
- Groups (Art, Planning, 3D, Levels, Game, Sound, Writing, Kiln) order the More modules tiles. A module names its group in suite.rs; in Arrange the user can reorder modules inside a group and move whole groups, never move a module into another group.
- Every wall change (add, take off, reorder, pins, group order) is one Ctrl+Z step on Home.
- Nothing visible leads to a hidden module: links, guide steps and sentences ask `suite::reachable` first; tests/unit/app/links.rs scans the source and fails when one does not.
- The guide and "Add a module" are full pages in place of the wall, not windows over it; Esc returns. On "Add a module" a click adds the module and goes back to Home; Ctrl+Click adds it and stays to add more (QA-0030, QA-0031).
- One search: the top bar's Ctrl+K (typing a letter or digit on Home opens it too, owner 2026-12-23; also Ctrl+P and F3), which finds modules (also by tagline), the project's commands, the key-list actions of every module, all commands and tools of Model and Level (the other modules' `Tab::commands` once their tab is open) and, inside a project, all its files. Code: `ui/search.rs` (ranking, list), `app/shell/search.rs` (what is in it).
- One project area: the left column (under the page on narrow windows). No project, New project, Open a folder, Get from GitHub; right-click a project to pin it or open its settings; "More" holds Godot games, settings and the default folder.
- To do: what is waiting, most urgent first (`Overview::todo`); "Show" switches kinds off.
- Decoration (heat lines, sparks) runs behind the whole page, right of the Projects column, with no backing under the headings and between the tiles (owner, 2026-12-26); it never slows the page (docs/design.md).
- Nothing on the page moves when facts arrive: a tile keeps the place of its second line while the project's files or git are still being read (`Home::counting`, only until the first reading), and To do keeps a row of cards' height when it is empty.
- Home has no sparks switch of its own: it reads `wallpaper::Config::sparks` (set in Settings > Look).
- Home follows the redesign's pictures (owner, 2026-12-25: never back to the older look): tiles that look like the buttons they are (`theme::look::press_tile`; owner, 2026-12-27), a module's mark bare in its group's colour (no tinted square), names in normal letters, no accent outline on hover, no templates and no module switcher.
- Home's tiles do not show the red "not reworked" corner (owner, QA-0047); the Add-a-module list still does.

## Architecture
- Home only returns actions (`Act`: open, add, pin, move...); the shell (src/app/shell/home_screen.rs) carries them out and keeps the wall's undo history, so Home never opens anything or writes settings itself.
- Pure wall logic (pins, group columns, search, the undo history) is in home/wall.rs, tested without a window. The projects column, To do cards and recent files are in home/column.rs.
- Default pins (PIN_START) are visible modules only: Engine, Paint, Board, Model, Level, Rig. A hidden module (suite::HIDDEN) is never pinned.
- Below 1440 px wide the top bar's Search keeps only its icon. On Home the file's place in the bar says Kiln's version and whether it is up to date.
- Project files are listed and thumbnails decoded on worker threads; Home shows the last result until the new one arrives. Still on the UI thread: finding the project's games (`games_here`, every 5 s) and one file-time check per thumbnail card each frame.
- Recent-file previews are screenshots of the module, taken by the shell after a save or an open, kept in the data folder's thumbs/ (`thumb_path`). A tab that says where its work is drawn (`Tab::picture_area`) is pictured without its panels, and no picture is taken while a dialog or menu is open.

- Home, Add a module and the guide keep a gap beside their scrollbar (`theme::beside_scrollbar`, QA-0003, QA-0048); the Add module slot is one tile wide (QA-0049).
- Six pinned tiles stand in a row only from `PIN_LEAST_W` each; narrower, three (names and counts were cut at 1024).
- The guide has one back button, and its step numbers stand in the card titles.
