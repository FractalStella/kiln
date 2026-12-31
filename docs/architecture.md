# Architecture: target layout and merge list (review 2026-12-05)

"Today" describes the code as it is; the target tree and the merge list are the plan. When a step is done, update "Today" and delete the step.

Goal: merge all code that does the same thing (example: Code module vs code editing in Forge) and split the source by what it does (generic UI, code, art, 3D...). Tasks for this live in docs/status/tasks.md; this note is the map. Numbers are line counts at 71e34cd (325k lines, 265k of them in `src/modules`).

Why Rust: Kiln's tools are native Rust (eframe/egui + wgpu), not Godot; the web version of Kiln was removed. The browser was too slow for heavy canvases, and a proper language was wanted. Games still run on Godot.

## Rule
Two layers only.
- **Engines** (`src/ui`, `src/lang`, `src/gfx`, `src/audio`, `src/util`, `src/formats`): shared, know nothing about any module.
- **Modules** (`src/modules/<shelf>/<module>`): screens. A module may use any engine, never another module's internals. When two modules need the same thing, it moves down into an engine.
- Today's shared engines:
  - IDE: `src/lang/ide`, the one core for editing code (completion, hover, definition, references, rename, format, quick fixes, tokens, checks). Its one host is the Code module (`src/modules/code/tabs/code`); Forge edits no code (owner, 2026-12-21). The editor widget is `src/ui/code/widget.rs`.
  - 2D art: `src/ui/canvas2d` (pan, zoom, fit, grids, rulers, guides, marquee, tool and undo traits).
  - 3D: `src/gfx/gfx3d` (camera, gizmos, picking, the maths of moving things, the mesh, the renderer, offscreen target), the shared base; what Model and Level share on top is `src/gfx/scene3d`. Forge's scene view is Godot on purpose. New behaviour goes in the shared engine, never in a per-module copy. Copies still to move: docs/status/tasks.md (Unify).
- General rule: merge whatever does the same job into one shared piece; the merge list is below.
- UI comes from one kit, `src/ui/`: find the piece for the job in "Shared pieces" below. `src/ui/forge_ui.rs` is being emptied into it (docs/refactor.md, "One UI kit"): add nothing there.
- Split the biggest source files while reworking each module, so a search or a read costs less.
- Git merging: every module works with git and merges properly, by Kiln, no extra steps. One engine: src/project/repo/kiln_merge.rs (3-way), also run as git's merge driver (`kiln --git-merge-driver`), so command-line merges use it. Zip project files merge entry by entry; JSON merges structurally (lists of items by id/uid/key/name, plain lists line-by-line, multi-line strings line-by-line, next* counters take the larger); PNG layers merge pixel by pixel; text line by line (util/textmerge.rs, shared with Forge); Godot scenes node by node (project/scene_merge.rs). Items both people added with the same number: theirs is renumbered with its links and files. Where both changed the very same value, yours is kept and both versions go to .git/kiln-rescue/<time>-merged. Pull and branch merge set uncommitted work aside and merge it back (net::shelve/put_back).
- Node editors: `ui::nodekit` is the one node canvas. A graph implements `nodekit::Nodes` and calls `nodekit::show`; cards, sockets, wires, pan and zoom, selection, groups and bend points (`Layout`, saved in each graph with serde default), the Add card and the right-click menu come from it. A graph differs through `Nodes::habits` (`flow` for graphs that say what comes next: one way out leads to one node, wires bend by dragging and are cut by a double click; number keys, wheel, zoom range, names only when zoomed out) and methods with a default (`width`, `ground`, `head`, `links`, `shift`, `add_from`, `menu`, `opened`, `playing`). A graph opens at full size, or whole with `View::fit` (Story), which holds while the canvas changes size until the user moves. `View::reveal` brings a node into view, `View::centre` keeps it in the middle (Story's play test). Used by Model nodes (scene3d/nodeui.rs), Texture Nodes (nodes.rs) and Story (dialogue/canvas.rs, whose nodes are edited in a panel); Forge's visual shader uses Godot frames and reroute nodes so files stay Godot files.

## Shared pieces: find yours here before building UI
One kit, one piece per job (owner, 2026-12-22). The kit is `src/ui/`: `ui/theme/` says how things look (roles, sizes, states, icons, bars) and holds the controls (`theme::kit`); the files beside it are the bigger pieces made from those. Nothing outside `src/ui/` draws its own version of a job in this table.

- **Missing something?** Improve the piece here, then use it. A module never gets its own copy, not even "for now".
- **Habits stay per module, code does not.** A module chooses its default keys, tools and layout; the piece that draws and runs them is shared.
- **No row fits?** Say so in the pull request, add the piece to `src/ui/` and its row here in the same change.
- **"Being built (2.x)"** names the task of the UI plan that makes or finishes the piece. Until it lands use what the "Use today" column names, never a stopgap of your own. Who moves what: docs/refactor.md, "One UI kit".

| Job | The one piece | Use today |
|---|---|---|
| **Look** | | |
| Colours, text sizes, gaps, sizes | `theme::colours`, `theme::text`, `SPACE_*`, `theme::size` | same |
| How rest, hover, pressed, selected, off, error and key focus look | `theme::look` (`row`, `tile`, `choice`, `control`, `main` in a `State`), `theme::focus_ring` | same |
| An icon | `theme::glyph` (by id), `icon_mark` in a row, `fold_mark` for a row that folds, `action_icon` for the icon of a label; which action has which icon: `ACTIONS` in theme/icons.rs | same (tests find ids that nothing draws, two icons that look the same, a label with another action's icon, and font symbols) |
| Colour of a kind of file, node, status or track | `theme::Thing`, `theme::Change`, `theme::Track` (docs/design.md, Kinds); a tool or action icon is `theme::TOOL` or `theme::icon_ink` | same; `suite::colour_of` for modules |
| **Controls** | | |
| Button: main, normal, quiet, danger, icon, tool | `theme::primary_button`, `btn`, `quiet_button`, `danger`, `icon_btn`, `tool_button`, `tool_tile` (with its name under it); `symbol_button` when no glyph fits | same |
| On or off | `kit::switch`; `theme::icon_toggle` in a bar | same |
| Pick one of a few | `theme::segmented`, `segmented_icons`, `segmented_str`; `kit::tiles` when each needs a line of explanation | same |
| Pick one of many | `kit::ComboBox` (its list is spaced by `ui::menu`); `ui::menu::find` in a menu for a long list, with search and with adding a name that is not in it; `kit::arrow` on anything else that opens a list | same |
| Chip or tag | `kit::chip`, `kit::chip_removable` with an x | same |
| Path of where one is, each part a click | `kit::crumbs` | same |
| Property row: label, value, unit | `kit::prop_row` in a panel, `kit::form_row` on a page or in a window, `kit::setting_row` on a settings page (a line about it under the name, the control in the right half; `kit::segmented_even` for its choices), `kit::PropRow` for an icon, a unit, a marked name or a dot on a changed setting; `kit::shown_value` for a value that is only shown | same |
| Position, rotation, scale row | `kit::VecRow` | same |
| Slider | `theme::slider` with `.text(name)`: a property row in a panel, its name inside the bar in a tool bar; `theme::slider_row` for a tooltip or a changed setting; `theme::BarSlider` where the name always stands inside | same |
| Date | `ui::date::field`: a month of days, quick picks, or typed; `short` and `long` for how a date reads, `span` for the days a start and due date cover | same; Jams still has its own |
| Text or number field | `kit::TextEdit`, `kit::DragValue`; `kit::focus_all` gives one the keyboard with its text selected (`focus_from` keeps the first letters) | same |
| Search or filter field inside a panel | `kit::TextEdit::search` | same |
| Section heading, folding group | `theme::section`, `kit::Fold` (`kit::fold` for only the heading, `unfold` for a button elsewhere that opens it, `head_with` for buttons at its right end, or `room_right` and `heading_end` where the body follows), `theme::disclosure` for an arrow in a row of your own | same |
| Card of a page, a few controls together | `kit::section_card`, `section_card_fold`, `item_card`, `group` | same |
| Colour button and picker, swatches, hex | `ui::colour`: `button` (any colour type), `choice` (a module's swatches, then the button), `Swatches` (can be edited and moved), `quick` (a row of the last picked), `change` (the picker on a double click; `change_at_once` on one), `swatch` (only drawn), `values` and `wheel` for a dock; hex text is read by `util::color::parse_hex` | same; Scribe's text colours are swatches without the wheel; Mind's named colours and the tab groups' colours still draw their own |
| Gradient editor, curve editor | `ui::gradient` (`editor`, `preset_row`, `strip`), `ui::curve::CurveView` | same; curves of keys over time still sit in Rig and 3D (2.23) |
| **Containers** | | |
| Menu, submenu, right-click menu, menu opened by a key | `ui::menu`: open with `of(&button)`, `more`, `icon`, `named`, `pick` (a bar's button that shows what is picked now), `field`, `drop_down` (a property row's value with a mark before it), `drop_down_in_bar` (the same in a bar, with a width of its own), `right_click_under` (a tab: the menu opens below it), `right_click_in` (a thing of a list that is in a menu itself; its rows close it with `done`), `right_click` (its own id, so the control may have a list of its own; `open_on` asks for both), `at_point`; fill with `item`, `check`, `choice`, `value`, `sub`. A row names its icon, or "" | same |
| Any window, and its size | `ui::window`: `Window`; `still` for a popup, `StillPanel::show_still` for a panel. They never resize themselves. `footer` keeps the main buttons in view | same |
| Dialog, confirm question | `ui::dialog`: `Dialog`, `confirm`, `ask_text`, which also keep every click from what is behind; rare choices go under its "More" (`Dialog::more`) | same; none of Forge's windows draws its own |
| Sign in to GitHub | `github_login`: `account` (sign in, or who is signed in with Sign out), `sign_in_note` where a page needs it, `ask_then` + `ready` to carry on afterwards, `Question` for a button that asks GitHub something in the background, `who` | Git Tracker, Settings, Team |
| Docked or floating panel | `ui::dock::host::Host` with a `Content` (say each panel's `least_body`, `tight_body` when it can give way more before a dock of a short column folds, and `work_share` when a side panel is itself a place of work) | same |
| A drop-down of every font, each in its own letters | `ui::font_picker::FontPicker` | Paint, Model |
| Lettering: styled words with outlines, shadows, glow, depth, bends, speech bubbles, and comic panels | `gfx/lettering`: `Lettering` (`Block`, `Bubble`, `Sheet`), `draw` to pixels, `fonts` (bundled, system and Fonts-module fonts, with samples), `styles` (ready-made looks) | Paint |
| A painted picture: layers with masks, effects, corrections, text, fills and undo, soft strokes, selection shapes, fills, gradients, warps, adjustments, the nodes that make pictures, and drawing the stack on the GPU | `gfx::picture`: `layers::Stack` with the live `buf::PixBuf`; what a screen keeps beside the layers but undoes with them implements `layers::Aside`; for a model, `maps::Painting` (rough, metal and bumps beside each layer, one history) and `coat::Coat` (a stroke over the 3D view laid on them, through `gfx3d::cast`); `bumps` turns heights into a normal map; `panel` has the rows a layer list and its mix settings share | Paint; the new Model's Texture area |
| Flat colours from line art and rough colour strokes | `gfx::flats`: `Lines::read` (the slow part, keep it while the lines stay the same), then `Lines::colour` after each stroke; no layers or interface in it | Paint's Scribble flats |
| Distance to the nearest marked pixel, and a soft blur of a field | `gfx::fields` | Paint's selections and layer effects, `gfx::flats` |
| Blur of a mask or a picture at any radius | `gfx::box_blur::blur`, with what lies beyond the edge | the brush engine, Paint's blur, feather, glow and shadow |
| Text drawn into pixels (exports, previews, brush tips) | `gfx::letters::Letters`: `screen` or `with` a font of one's own; letters it lacks come from the screen's other fonts, then the computer's; joined and right-to-left scripts are laid out as they are written | Fonts' template, Ref's and Present's exports, brush tips, Forge's previews, text layers in Paint and Rig |
| Undo steps of a tab | `ui::history`: `Steps`, or `Recorder` for a document small enough to copy whole; `settled` says when to make a step, `ui::keymap::undo_pressed` for Ctrl+Z | Brushes, Ref and Fonts; others move to it at their rework |
| The main colours of a picture | `util::color::main_colours` (median cut); `main_colours_by_share` for ones that look different, with how much of the picture each takes | Paint (palette from a picture, Snap to palette), Ref's Properties |
| Show menu of a module's panels | `ui::dock::host::Host`: `show_rows` and `reset_row` | Code, Git Tracker, Level, Model, Notes, Ref, Rig and Story; Paint's Docks menu lists its families |
| Small popup that can be pinned into a panel | `ui::dock::popout::Popout`: `button` where its button is drawn, `show` for the card, `scrolled` in the `Content::body` that draws it as a panel; `home_button` for a panel with a place in the module's layout, which is only brought to the front. Its panel is one of the module's `Host::panels` | same |
| A person as a disc with their initials | `ui::avatar`: `show`, `paint` | Board and Team |
| Export: the button, its place and its card | `ui::export_card`: `ExportCard` drawn from `Tab::bar_end`, `name_row`, `formats`, `End` for the place and the main button; `open` for a key or a command; `quiet` where another action is the screen's filled one (Board) | same; the hidden modules' lists of buttons hang under their own bar with `buttons_under` (phase 8) |
| Panel that is there only while something is open (a filter) | `ui::dock::host::Host`: `bring` shows it where it was last, `adopt` gives a panel added in a later version its place in saved layouts, `put_away` keeps its place, `flip` does one or the other for a key, `on_screen` says whether its body is drawn (to free what only its picture needs), `keep_in_sight` draws it while the docks are hidden or shut to icons | Paint's `adjust_panel.rs` |
| Module bar, tool bar, status bar, tool column | `theme::bars`: `module_bar` (the one bar at the top of a module), `footer` (a list's row of buttons), `tool_strip` and `tool_row` (tools and their options), `folding_bar` (a row that folds labels into icons and menus and never wraps), `status_bar` with `fact` and `hint`, `edge_bar` (a footer or header), `inset_foot` (a form's foot, no edge), `tool_column` (a tool column of `rail` buttons at the left edge); the module's menu is `Tab::menus` | same |
| What is open side by side: whole files, or parts of one document | `ui::open_items`: `Strip` with `settle` for parts (conversations, notes, brushes, boards), its `show_own` for a module's own menu rows or a second open tab; `files` for whole files, where the shell keeps each file as a copy of the module (`suite::file_tabs`, `app/shell/file_tabs.rs`) | same |
| Panel tab, document tab | `ui::tabs`: `panel_tabs` and `document` in a `strip` (a view inside one panel is `segmented`) | same; a docked panel gets its tabs from the dock host |
| The one search (Ctrl+K, Ctrl+P, F3): ranking, list, favourites stars | `ui::search` (`Entry`, `rank`, `show`); a tab whose commands must be found while it is closed lists them as a `Source` in `modules::key_lists::commands_of` and runs them in `Tab::run_command` | what goes in it is `app/shell/search.rs`; a command with no keys of its own shows those of the tab's action with the same id |
| Tooltip | `ui::tip`: `steady`, `steady_at`, `card`, `titled`, `code`, `with_pointer` (why a drag can't land), `left_at` (the same, left after a refused drop); text only is egui's `on_hover_text` | same |
| Scrolling list | `theme::scroll_list`; `theme::bars_beside(ui)` before an area that scrolls sideways | same |
| **Lists and work areas** | | |
| Library to pick from (tiles, names) | `ui::list_view`; `picture_cell` for a wide picture with a name and a line under it | same |
| The user's own things in order: layers, tree, outliner | `ui::tree_list::Row` (eye, fold, picture, name, lock, marks, `column` for a quiet word such as the type, `above` for a small line over the name, `inset`); `tree_list::picture` for a layer's small picture; `gfx::picture::panel::drag` for dragging layers in a list | same |
| An answer worked out on another thread | `auto_export`: `look_up` for what is only shown, `start` for work that must finish before Kiln closes (one at a time); `Pending` holds it, `done` takes it | Code, Model; others still have their own channels |
| Small pictures of files, made in the background | `ui::thumbs`, being built (2.22) | the module's own cache, no new one |
| Timeline: ruler, playhead, keys, play buttons | `ui::timeline`: `Timeline::show` for rows of keys; `View`, `Axis`, `ruler`, `playhead`, `key` for anything else drawn over time; `play_buttons`, `clip_fields`, `zoom_slider` for its bar (2.23). A row can carry an icon the module draws and an eye (`Row::mark`, `Row::eye`), and `free` lets keys stand between frames | same (Forge's animation and cutscenes too); Music and Studio still have their own until their tasks |
| Mixer row: name, volume, mute, solo, where it goes | `ui::mixer`: `row` with a `Strip`, answers with one `Change`; `mute_solo` for the two buttons alone | Forge's buses; Music uses `mute_solo`, its rows move with 8.9 |
| Node graph | `ui::nodekit` (2.24) | same |
| A wire between sockets that face any way | `ui::nodekit::path_between`, `distance` | Paint's artboards: its canvases lie on Paint's own view, so it can't use `nodekit::show` |
| A booklet: page order, sheets to fold, bending pages, its 3D picture | `gfx::booklet` (`pages`, `paper`, `render`) | Paint's booklet preview and export |
| Writing a PDF of pictures | `formats::pdf` | Present, Paint's booklets |
| 2D canvas: pan, zoom, grid, rulers, checkerboard, zoom buttons in a bar | `ui::canvas2d` (`zoom_buttons`, on Rig and Ref; `zoom_row` with a field to type in, on Paint; Fonts and Mind still have their own) | same |
| 3D view: camera, gizmo, picking (a scene implements `pick::Bodies`), typed values, falloff and axes (`transform`), following the mouse with axis locks and snapping (`grab`), drawing (a scene implements `render::Scene`) | `gfx::gfx3d` | same |
| 3D mesh: points, edges, faces, their neighbours and layers (UVs, colours, weights...); a new tool says what changes in a `mesh::draft::Draft` and the layers follow. Tools (extrude, inset, bevel, loop cut, bridge, knife...) in `mesh::edit`, ready shapes in `mesh::shapes`, what is chosen in `mesh::choice`, joining in `mesh::join`, modifiers in `mesh::modify` (mirror, array, Boolean, bevel, subdivision, decimate, displace...), the shortest way between two pieces in `mesh::path`, UV maps in `mesh::uv` (unwrapping with `gfx3d::flatten`, solved by `gfx3d::solve`, packing, projecting, straightening, stretch and overlaps), sculpting in `mesh::sculpt` (`Clay` with its brushes), detail levels and sculpt layers in `mesh::levels`, even faces in `mesh::remesh`, saving in `mesh::bytes` | `gfx::gfx3d::mesh`. Today's Model and Level still use `scene3d::emesh` until steps 8 and 9 of the new Model (docs/status/tasks.md) | the new Model |
| glTF files | `formats::glb`: `Bin` puts one together, `split` and `json_of` take one apart, `load_uri` finds what it names, `godot_import` is the file that tells Godot how to read it | Model, Rig, VRM |
| OBJ, STL and PLY files | `formats::mesh`: every reader gives `Part`s, every writer takes them, so a program's own mesh is turned into a `Part` and back in one place | Model |
| Baking the detail of a fine mesh as bumps for a simple one | `gfx::gfx3d::bake` | the new Model |
| The convex hull around points (collision shapes) | `gfx::gfx3d::hull` | the new Model |
| Smooth noise in space | `gfx::gfx3d::noise` | Displace, geometry nodes |
| Code editor | `ui::code`, `lang::ide`; a paused program (calls, Evaluate): `ui::code::debug` | same |
| Finished Markdown | `ui::markdown`: `show`, where links to the web open in the browser; `show_rich` adds pictures, task boxes and `[[name]]` links that can be clicked (`formats::md::wiki_links` reads them); what it returns says where each heading stands (`formats::md::headings` lists them) | same |
| **Messages and help** | | |
| Empty, loading, error, offline screens, progress | `theme::empty_state`, `empty_note` (a list or panel), `loading_state`, `error_state`; `util::text::network_advice` for a failed download | same |
| Message after an action, with Undo | `modules::notify` (`notify_brief` for a tool's passing hint, `notify_undo` for a message with an Undo button), shown by the shell one at a time | same |
| Note inside a panel | `theme::note`, `theme::git_missing` | same |
| What a module can do, its keys, rebinding | `ui::actions` in a `ui::key_list::KeyList`, listed in `modules::key_lists`; keys from `ui::keymap`; rows that change them in `ui::shortcuts_window` | same |
| Help window (F1) and help topics | `ui::help`, `ui::help::topics` (text in `assets/help/topics`) | same |
| Search for everything (Ctrl+K) | the shell's palette, fed by `Tab::key_lists` (2.20) | same |
| **Data behind it** | | |
| Undo steps | `ui::history::Steps` | same |
| Work beside the window (git, files, the network), its answer taken in a later frame | `ui::background`: `start`, then `done` once a frame; `write` saves a file, `write_json` a value; `aside` around heavy parallel work, so that rayon's usual threads stay free for the window; `saving` for what must end before Kiln closes; `project::auto_export::start` where it must take turns with the exports | Git Tracker, Forge's git panel, Board's live files; other modules still have threads of their own |
| History panel: the steps, Undo and Redo | `ui::history_list::show` | Paint, Model and Level |
| Open and save dialogs, where files go | `ui::files` | same |
| Time ago, file sizes, number text | `util::time::ago`, `util::text::size_text` (2.16), `util::text::short_number` for a number without zeros at its end, a file name from a title: `util::text::file_name` for files people read, `slug` for names code refers to; `util::text::or_untitled` for something without a name; the first free name or number: `util::text::free_name`, `numbered_name`, the one after a name that may end in a number: `next_name`, for a file `ui::files::place::free_file` | same |
| Messages to a language server or debugger (Content-Length and JSON) | `util::rpc` | same |
| `file://` addresses and percent-encoding | `util::uri` | same |
| A folder with a git history of its own, coming into a project | `ui::histories::Waiting` asks, `project::histories::settle` does it | Home, Forge |
| Saving a value as JSON | `util::files::save_json`, for a file of the game `project::save_game_json` | same |
| Pointer, pen, touchpad | `ui::pointer`, `ui::touchpad` | same |

`tests/unit/ui/pieces.rs` counts what these pieces replace (own windows, stock colour pickers, keys read by hand...) per file. A count may only go down, and a new file starts at zero. The jobs in its `NEVER` list (stock colour pickers, own tabs, menu rows...) are done: no file gets an allowance.

## Kiln's Godot
Kiln's Godot is a fork made for Kiln, not stock Godot: staying compatible with stock Godot is not a goal, and games are exported with Kiln's own templates (docs/refactor.md; confirmed by the owner, 2026-12-25). Where game-side code goes:
- In the engine (C++, godot/patches): what costs games nothing or what every game needs. Editor-only code (importers, the host, lint, KilnTools) is not in export templates, so it adds nothing to games; engine bug fixes and rendering improvements help every game.
- In packages (godot/addons/<dir>/, each with a kiln_plugin.json: id, name, description, requires, reworked, autoload): anything optional (doors and entities, VN, battle, effects, scenes, dialogue). Each installs into the game as addons/<dir>/. The build script turns the folders into one table (`project::packages::PACKAGES`), used by Forge's Kits & Hub (install, switch on, remove) and by the modules whose exports need a package. A game only gets the packages it installs, or that an export needs. A package that must be faster than GDScript becomes a GDExtension, still loaded only by the games that use it.
- Every package works on its own in Godot: someone who never opens the matching Kiln module can install it and set it up in the inspector (nodes with exported settings, data as Godot resources, a README). A Kiln module only fills it faster. No compatibility with games set up by older Kiln versions is kept.
- Packages keep their own state and never write into another package's (the user, 2026-12-09): each one holds its state itself, exposes `get_state()` / `set_state(data)` (`set_state({})` for a new game), and registers with KilnSave (`KilnSave.register(key, get_state, set_state)`) only when KilnSave is in the game; a game with its own save system calls those two functions instead. Anything that reaches into another system goes through a replaceable handler: a small Resource class with the method to override, the default using the other package when it is there and doing nothing otherwise, chosen in Project Settings (`kiln/<package>/<handler>`) or by assigning it in code (quests' `KilnQuestRewards` is the model). Reading another package through its public functions is fine; writing its data is not.

## Editions
- **Kiln Studio**: every module plus the game engine (Forge, a patched Godot 4.8; patches in godot/patches/, rebuilt with tools/build_engine.sh). The default build.
- **Kiln**: the modules without the engine (`--no-default-features --features kiln`). Engine-only code sits behind the `m-engine` feature, so both editions must compile (tools/check.sh checks both).

## Folders
- `src/`: Kiln's code (layout below).
- `godot/`: everything that runs inside Godot (Forge's engine): GDScript and the engine patches. Not Rust, so not in `src/`.
  - `patches/`: Kiln's changes to Godot (version in patches/VERSION) and the C++ host, applied by tools/build_engine.sh.
  - `host/`: the GDScript half of Forge's host, answering Forge's commands in the engine process.
  - `tools/`: one-shot headless scripts (model conversion, WebP, mod signing, the GDScript checker).
  - `export/`: scripts Kiln writes into exported Godot projects; `export/web/` holds the web export pages.
- `assets/`: art and data built into Kiln: wallpapers, fonts (KilnIcons holds every icon, rebuilt with tools/build_icon_font.py), help text, the Kiln logo (the only source of every app icon), licence texts, home card pictures, the GitHub app id.
- `server/boards/`: the server that shows public boards (Python's standard library; its README has the setup). Not part of the program: Kiln talks to it in `platform::shared_boards`.
- `tests/unit/`: tests, mirroring `src/`; `tests/server/`: the boards server's.
- `tools/`: scripts (docs/tools.md).
- `.github/`: CI; check.yml compiles both editions on every push, tests.yml runs the tests when a PR is marked ready, beta.yml (on request) and stable.yml (on a merge into main) build releases with kiln_builds.yml and test them with engine_tests.yml (docs/releasing.md).
- Generated at build time, never in git (the build script in build/, OUT_DIR): Godot's API lists and class reference, the Godot settings table, Forge's node icon atlas, the credits, the app PNG and ICO.

## Today
- One crate: the library `src/lib.rs` and the program `src/main.rs`.
- `src/app/shell.rs` owns the window, the open project, the tab strip, undo and saving.
- Every tab implements `Tab` (`src/modules/mod.rs`): `id` and `ui` are required (its name is in `app/shell/tab_table.rs`); the rest have defaults (save and load, undo, opening files, commands, examples).
- `src/app/suite.rs` lists the modules on the home wall and which tabs each one opens.
- Tabs get a `TabCtx` (`cx.shared` is the shared library); how they talk to each other: Rule above. A document file: `project::pack` (formats in docs/file-formats.md).
- What a project holds (owner, 2026-12-25): its files, its team and its exports. Modules keep their own settings.
- Some state is global: `start_clean` (`src/app/shell/projects_ui.rs`) clears it for a new project. Anything global must be cleared there, or it leaks into the next project.
- Undo: a tab records each change as a step (`ui::history::Step`) in its own `Steps` stack, with the ready-made `Snapshot` step for small documents, and answers `undo_step`. Older tabs still use the shell's snapshots (`shell_undo`) or `History`; they move at their rework (docs/refactor.md, "One undo").
- Game add-ons: a module names the Godot add-ons its exports rely on in the catalogue (`suite::Module::kit`); the shell installs them with an export, and one that used to be an editor plugin is taken off that list (`project::godot::retire_plugin`).
- Actions: a tab lists what it can do once (`ui::actions::Action`: id, label, keys, mouse) in a `ui::key_list::KeyList` in the registry `modules::key_lists`; the palette, F1 and tooltips come from that list. `Runs` says who answers the keys: the shell through `Tab::run` (Paint; the way to go for reworked code), the tab's own code that looks for the default keys (`InTab`: `key_list::swap_in` hands it those when the user presses their own), or the tab asking the list (`ByKeymap`: Forge).
- Saving: a tab's `save_entries` / `load_entries` are one JSON document plus binary files; build and read them with `project::entries` (`Entries`, `Loaded`). The shell saves the shared library itself (textures, and files where the Library is saved).
- Forge's engine (driven from `src/modules/forge/tabs/forge/host/`) runs as a separate process Kiln talks to; Kiln's Godot changes are in `godot/patches/`, rebuilt with tools/build_engine.sh.
- Each module has its folder `src/modules/<module>/` with `tabs/<tab>`. Adding one touches five places: `src/app/suite.rs`, `src/app/shell/tab_table.rs` (constructor, name and description), `src/modules/mod.rs`, `modules::origin_label`, `src/modules/assets/tabs/library/insight.rs`; plus its note in docs/modules/. (Too many: the redo should make a module register in one place.)
- `src/lib.rs` re-exports moved modules under their old names (`crate::theme` is `crate::ui::theme`). Brushes and Paint share one brush in `gfx/brush/` (Brushes edits, Paint paints) and one brush editor, `gfx/brush/editor`: `panel::panel` draws every setting in groups that fold, `panel::State` is what it remembers, and `panel::Host` says what is a place's own (Paint: which settings the eraser has, the locks, the paper). Rig 2D's document and runtime live in `gfx/rig2d/` (doc, model, rig, ext, liquids, masks, bends, text).

| `src/` folder | Holds |
|---|---|
| `app/` | the shell, home wall, module list, wallpaper and loading screens |
| `modules/` | the module screens |
| `ui/` | the one UI kit (Shared pieces, above): look and controls in `theme/`, the bigger pieces beside it |
| `project/` | the project file, workspace, team, automatic export; `repo/`: a project's git work (state, commits, pull and push, merging, history); `release`: its uploads; `scene_text`, `scene_merge`: Godot's scene files |
| `formats/` | export, import, brush files (`brushes`), PSD writing, rig assets, Godot property tables (`godot_props`) |
| `gfx/` | GPU passes, screen effects, generated textures, old hardware palettes (`retro`), animation frames as sprite sheets and GIFs (`sprite_sheet`) |
| `audio/` | sound synthesis |
| `lang/` | GDScript's checks and completion, the link to the Ember compiler, language servers |
| `services/` | optional C# |
| `platform/` | operating system and network: commands, git (`git`, `git_address`), GitHub (`github`, `github_login`), the accounts games are published with (`accounts`), the server of public boards (`shared_boards`), `steamcmd`, outside editors (`open_target`), how much memory the computer has (`memory`), secrets, updates, ffmpeg, tablet pens on Wayland (`tablet`), drag-and-drop that winit misses on Wayland and Windows (`drops`), the Wayland reader both share (`wayland`), pictures onto the system clipboard (`clipboard`), Kiln's engine (`engine`: where it is, whether it fits, running engine scripts) |
| `util/` | small helpers with no interface: geometry, image formats, text, files |

## Target tree

Approved by the owner on 2026-12-25, in small steps.
```
src/
  util/        math (lerp, hsv, hex, colour lerp), typed_value expression parser, geom
  ui/          theme, widgets, history (undo)
    canvas2d/  the 2D engine
    code/      the editor widget
    timeline/  ruler, playhead, zoom/scroll, key diamonds, move/scale keys, snap
    (the rest of the kit: Shared pieces, above)
    files/     NEW: file tree with git badges, fuzzy file finder
  lang/
    ide/       the IDE core: + C# glue, find in files, test runner, problems list, debugger UI
  gfx/
    blob_tiles  the 47 tiles ground needs for any mix of neighbours: their list, and drawing them from a middle, an edge and a corner (Tiles, Paint's Tileset node)
    brush/     the one brush: .kbrush model, settings, tips, stroke engine (previews and Paint's live strokes), built-in brushes (`packs`), the shared brush library; `samples` makes the pictures of a brush (the sample stroke of Paint's list and Brushes' set, with its cache `Previews`, and the editor's tip stamp)
    colour_blend  the blend modes that need all three channels, for layers and brushes
    colour_map  colour corrections (levels, curves, hue, balance...) as maps from a colour to a colour, for Paint's adjustments and correction layers; the same formulas are in gpu/layer.wgsl
    flats/     flat colours from messy line art and rough strokes: reading the lines, areas and how they touch, the best split (a minimum cut), clean edges
    gfx3d/     the 3D engine: camera, gizmo, target + renderer, shaders, picking, BVH, grid, view cube, mesh upload
    gpu/       2D GPU layer compositor (layer.wgsl), shared by Rig 2D and Paint's canvas (Paint's layer colour as `tint_as_colour`, Paint's Dissolve hash)
    picture/   a painted picture without a screen: layers, undo, strokes, fills, selections' shapes, adjustments, nodes (Paint is its screen)
    packing    rectangles side by side on square pages (the Forge's atlas, Paint's Sprite sheet node)
  audio/  formats/  platform/  project/  services/
  modules/
    mod.rs       the module interface (Tab, TabCtx, notify...): shared folders may use it
    <module>/    one folder per module in app/suite.rs: mod.rs (what its tabs share) + tabs/<tab>/ (always, even for one tab)
                 folder names: forge (id engine), settings (id customize), refboard (id ref), team, git (id projects)
Moving out of modules, because several modules use them (decided 2026-12-07): fd (file dialogs) to ui/files; office csv and md to formats (drawing markdown to ui/markdown); the spell dictionary to util/proof; ShaderDef and published shaders to gfx/shaderdef; audio decoding to audio/decode; Story's file format (model, expressions, Ink import) to formats/dialogue; Rig 2D's document, import types, runtime and liquid to gfx/rig2d (replacing the lib.rs aliases doc, model, rig); the library API to project/assets (its png and slug wrappers replaced, material_tres into scene3d's glb export); the humanoid bones and clips to gfx/gfx3d/humanoid; scene3d, animate and world (the Model/Level editor, also used by Assets and formats) to gfx/scene3d as one block, Model and Level keeping thin tabs. The git and Godot-project code Forge and the Git Tracker share: project/repo, project/release and project/scene_merge. The crate::tabs alias goes.

## Assets and docs
- `godot/host/`: Forge's host script, split by job into 18 files chained by `extends` (core at the bottom, kiln_host.gd on top with `api()` and `_process`); a file only calls what is in itself or below it. build/host.rs bundles them as HOST_FILES.

## Module interface `Tab`
`src/modules/mod.rs` `Tab`: reviewed method by method with the user; decisions and what is left are in docs/refactor.md ("Review the Tab trait", "One undo", "One export on save"). Examples are built at runtime from that code (no files in git). Later: each module names its own card picture in its code (`assets/modules/<id>.png`) instead of the folder scan in `build.rs`.
- Modules never call each other directly: they go through the shell (`modules::request_tab` to switch module, `modules::mailbox` to pass data, `Shared` events to follow the shared library).
- Messages are typed: `mailbox::send(value)` and `mailbox::receive::<T>()`; the type is the address, and one module receives each type. Two modules that talk share a small file next to them with the message types only.
- Model and Paint (`src/modules/sheet_link.rs`): a sheet opens in Paint with its layers (`Stack::copied`), and each published change of that canvas comes back as one step (`Stack::take_over`). Only what changed on one side goes to the other, layer by layer, so work done in both stays; the tie lasts while the model is open (`Lent`).
- Decals and words as layers (`gfx/picture/layers/decal.rs`): `Layer.decal` keeps what is shown and where; the layer's pixels are made from it (`Coat::lay_alone`, through `Look::flat` on a model). Paint shows them and can rasterize them; Paint's crop, resize, flip and turn move the ones on the flat picture along (`Decal::follow`); Model's Decal and Text tools change them (`model/screen/texture/decals.rs`).
- Forge and Code (`src/modules/scripting.rs`): Code owns the text and Forge owns the running Godot. `ToCode` opens a file at a line, writes a file, says where the game stopped and brings the engine's answers; `ToForge` asks the engine (completion, hover, checks, tests, shader picture), sends breakpoints and debugger steps, and says which scripts were saved or renamed. Forge answers while it is hidden too (`script/code_link.rs`); a message to Forge names its game, because Forge can be open twice; Code works with less detail when no engine runs (`code/godot.rs`).

## Web export pages, next task
In `godot/export/web/`. Build `kiln-loader.js`: `createKilnInstance(canvas, {url, name}, onProgress) -> Promise<instance>` wrapping Godot's `Engine` (like Unity's `createUnityInstance`), so anyone can load a Kiln web build from their own page; instance has `fullscreen()`, `quit()` and `engine`. No messages between the game and its page in v1 (owner, 2026-12-25; the names below are approved); later `send(event, data)` / `on(event, fn)`, backed by a Kit script using Godot's `JavaScriptBridge`. Pages on top of it: `fullscreen.html` (keep look), new `framed.html` (Unity-like: name, game in a box, fullscreen button), new `embed.html` (canvas + thin progress line, for other sites), `landing.html` (keep). Rewrite all of them readable (one rule/statement per line, clear names). Prototypes of framed/embed were previewed on 2026-12-06.

## Merge list (found 2026-12-05)
### Code vs Forge
Done 2026-12-21: Forge has no editor. Left: Forge keeps a Problems panel for the whole game (`forge/script/problems.rs`) next to Code's, and the debugger panels for a paused game (`forge/debug/*`, Godot's own protocol) next to Code's (`code/debug.rs`, DAP): share the UI behind a trait, keep both back ends.

### Languages: one `Language` trait
Today, GDScript is checked in two layers: Kiln's own Rust checker (src/lang/gdscript/lint.rs, warnings.rs) answers instantly while typing and when no engine runs (it copies 9 of Godot's 48 warnings, with Godot's default levels, project settings and @warning_ignore); when the engine runs, Godot's own analyzer answers (KilnLint in the engine, or the headless lint worker), exactly like Godot's editor, matching 496 of 496 of Godot's GDScript tests (tools/engine_lint_conformance.py).

Today a language is spread over six places, each matching on the extension: `lang/servers.rs Spec` (LSP), `ui/code/syntax.rs syntax_for` (colours), `code/run.rs plan_for` (run), `code/debug.rs debug_start` (cargo/python only), `code/search.rs template_for` + `engine/script/scripts.rs gd_template` (new file), `lang/gdscript` + `lint_worker` (checks). Adding a language means touching all of them.
Target: `lang/language/` with one trait and a registry; each language is one file (`lang/language/csharp.rs`...). Everything optional except id/name/matches.
```
trait Language: Sync {
  id, name, matches(path)                       // exts + file names (Dockerfile, Cargo.toml)
  syntax() -> Option<&Syntax>                   // colours
  server() -> Option<&Spec>                     // LSP, install/download
  checker() -> Option<Box<dyn Checker>>         // in-process checks (GDScript, also via the lint worker)
  template(root, file) -> String                // new file text
  build(project) -> Build                       // see below
  debugger() -> Option<&dyn DebugBackend>       // DAP (lldb, debugpy, netcoredbg) or Godot remote
}
enum Build {
  Source { run }                                // runs as written: py, js, sh
  Compiled { project, command, output }         // cs (csproj/sln), rust (Cargo.toml), c/c++
  Hosted { engine }                             // runs inside Godot: GDScript, Ember, Forge C#; Run = play
}
```
- `build` takes the project because the target can depend on it (Forge C# is Hosted, a plain csproj is Compiled).
- Code and Forge both ask the registry; their per-language `match ext` code goes away. Code vs Forge rows above become "implement for the trait once".
- **One folder per language:** to change a language you look in one place only. `lang/language/<name>/` holds its parser, colours, checks, completion, template and docs. Nothing outside it names the language; the rest of Kiln only calls the trait.
- GDScript today (`src/lang/gdscript`): the core is grouped, but its logic leaks into Code `code/godot.rs`, Forge `script/scripts.rs`, `lang/lsp_engine.rs`, and the generic editor widget (`ui/code/outline.rs`, `spelling.rs`). These become trait methods (`outline`, `comment_prefix`...) implemented in its folder. Wallpaper "Ember" names are art credits, not the language.
- Order: trait + registry with id/matches/syntax/server (moves only) -> template -> build/run (`plan_for`) -> checker -> debugger.

### Ember (`.ember`)
It lives in its own repository (FractalStella/ember-lang) and is a library in Kiln. An older language of the same name (`.kn` files) is gone; the `.gd` files it wrote are ordinary scripts.
- `src/lang/dot_ember.rs` is the only file that knows the library: compile, check before an export, breakpoint lines, the names in a paused game, outline, help pages, new-file text.
- While typing: `kiln --ember-server` is its language server, started like every other one (`lang/servers.rs`), so Code shows its mistakes, suggestions and renames through `services/csharp/server.rs`. It is the one with `Spec::whole_project`: files that are not open (`marks_elsewhere`), unused code and hints show too.
- In Forge: `forge/script/ember_build.rs` compiles in the background when a script, scene or setting changes, and before Play. The last good build stays checked in memory (`dot_ember::Game`) and answers breakpoint lines and paused names, so they fit the game that runs, not the text typed since. The engine runs the compiled files in `.godot/ember` (`godot/patches/ember.patch`); its line numbers are those of the `.ember` file, so nothing is mapped back.
- Every export asks `project::release::check_export`, which compiles and stops on a mistake.

### Features per language (survey 2026-12-05)
Ember is not in the table: its own language server and compiler do everything (above).

K = Kiln's own code that understands the language; L = Kiln, simple (keyword colours, fixed template text, launching the language's build/run/test tool); S = outside helper Kiln talks to (language server, debugger, Godot); - = missing.

| Feature | GD | C# | Rust | Py | C++ | JS/TS | Sh |
|---|---|---|---|---|---|---|---|
| Colours | K | L | L | L | L | L | L |
| Builds to | Godot | .NET (L) | Native (L) | Script | Native (-) | Script | Script |
| Checks | K+S | S | S | S | S | S | - |
| Completion | K | S | S | S | S | S | - |
| Hover | K | S | S | S | S | S | - |
| Signature | K | S | S | S | S | S | - |
| Definition | K | S | S | S | S | S | - |
| References | K | S | S | S | S | S | - |
| Rename | - | S | S | S | S | S | - |
| Quick fixes | - | S | S | S | S | S | - |
| Format | K | S | S | S | S | S | - |
| Outline | K | S | S | S | S | S | - |
| API docs | K | S | S | S | S | S | - |
| Template | L | L | - | - | - | - | - |
| Tests | L | L (Code) | - | - | - | - | - |

tree-sitter: use tree-sitter for colours and simple outlines of every language (replaces the keyword tables in `ui/code/syntax.rs`).

Rule: do not rebuild what others spent years on; use a library or keep our own code small. GDScript: Godot's language server. Colours: tree-sitter.

GDScript as an S language: GDScript only runs inside Godot, and Godot ships a GDScript language server (completion, hover, signature, definition, references, rename, symbols) plus a debug adapter. A headless editor serves both: `godot --path <project> --editor --headless --lsp-port N --dap-port M`. Plan: one headless Godot per project replaces the separate lint process (`lint_worker`); GDScript goes through the shared server client like C#/Rust; Godot debugging can move from the Godot remote protocol (`engine/debug/dbg.rs`) to the same DAP client as Rust/Python. Keep in Kiln: the scene-aware checks in `lsp_engine.rs` (missing node paths, missing connections, cyclic preload) as extra checks on top. Check first: our Godot build answers with these flags; startup time.

Run and debug belong to what the build produces, not to the language:

| Runner | Run | Debug | Fed by |
|---|---|---|---|
| Native | L (exe) | S (lldb-dap) | Rust; C++ missing |
| .NET | L (dotnet) | S (netcoredbg), Code only today | C# |
| Script | L (python, node, sh) | S (Python only) | Python, JS/TS, shell |
| Godot | L (play) | S (Godot remote) | GDScript, Ember |

Design: `Language::build(file) -> Output`, `enum Output { Native, DotNet, Script, Godot }` (closed set), `trait Runner { run, debug }`, `runner_for(&Output)` picks it. New language = build step only; new output kind = one Runner.
GDScript's Godot parts: checks via the engine binary (`lint_worker`), debugging via Godot remote (`engine/debug/dbg.rs`); Ember needs no line map (above). Kiln's own GDScript tools are also served to outside editors by `lsp_engine.rs`. S servers go through the shared client (`services/csharp/server.rs`, started per `lang/servers.rs`). GDScript tooling and server languages are both reached from Code.

### 3D (into `gfx3d`)
- Move / rotate / scale: `gfx3d::gizmo` exists but only scene3d and animate use it. Forge (`forge/stage/gizmo_live.rs`, own `project`) draws and drags its own handles. Split by job: `gfx3d::gizmo` (draw + hit test), `gfx3d::transform` (typed values, soft falloff and axes are there; drag maths and snap are still in `scene3d/xform.rs`), `gfx3d::nav` (orbit/pan/zoom input; Forge `stage/nav.rs` has its own `orbit` and `to_screen`).
- View cube: `gfx3d::viewcube`, in Forge and the new Model; grid only in Forge 2D (`stage/grid2d.rs`) and inline elsewhere.
- Then the leftovers already in docs/status/tasks.md (shader preview, texgen cube pipelines).

### 2D and UI (into `ui`)
- Timelines with their own time-to-x maths: `music/arrange.rs`. It moves onto `ui::timeline` (Rig, the 3D Animate mode, Cut, and Forge's animation and cutscenes are on it).
- Keyframe ops: `animate/clip.rs move_keys`, `rig2d/keyops.rs move_keys/scale_keys` (all of Rig's keys), `cut/model.rs`. One generic key track in `ui::timeline`.
- Inspectors: `rig2d/inspector.rs`, `scene3d/panels.rs`, `forge/inspect/*`, `cut`, `dialogue`: share the kit's property rows (Shared pieces, above).
- Rest of the 2D list stays as in docs/status/tasks.md (Paint, Refboard, desk/mind onto `View2D`).

### Small helpers (into `util`)
`lerp` x7 (`texmix`, `particles`, `gfx/rig2d/liquid2`, `forge/core/forge` colour, `meshtools` 2/3, `rig2d/meshui` colour), `hsv` x2 (`gfx/brush/engine.rs`, `patterns.rs`).

## Order
1. `util` helpers (small, proves the pattern).
2. `Language` trait and registry, then the Code vs Forge merges, one row at a time.
3. 3D: gizmo/transform/nav split, then Forge onto it.
4. The other modules onto `ui::timeline`, one at a time.
5. Folder move to `modules/<shelf>/` last, in one commit per shelf with `git mv` (paths only, no logic), so history and diffs stay readable.
Each step: compile, commit, update this note (delete finished lines).
