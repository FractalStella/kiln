# Design

How Kiln looks. This guide grows with the rework: what is not here yet is in `old/docs/design.md`, and still applies.

## Colours
Every colour in Kiln is one of these roles; code uses the role's name, never a colour of its own.

Contrast: every text role passes AA (4.5:1) on every surface it is used on, the selected row included, and the label on ACCENT_FILL too. State and group colours pass 4.5:1 as text on DOCK and BAR, and 3:1 as icons on CONTROL and SELECTED (`crates/look/tests/contrast.rs`). Two states of one control differ by 3:1 somewhere: the light edge or outline carries it, not the fill. Exception (owner, 2026-12-25): code that is never used is faded in the code editor, so it keeps its colours and passes less.

Surfaces, darkest to lightest:

| Role | Colour | For |
|---|---|---|
| WINDOW_GAP | #0d0705 | the thin seam between panels; never an outline |
| PANEL_HEADER | #130a07 | the top bar, tab strips, panel headers, the status bar |
| DOCK | #1a0f0a | panels, cards, dialogs, menus. BACKGROUND, the area around a canvas, is this same colour |
| BAR | #332015 | tool bars, tool columns, section headings, the search field in the top bar, the ground of a graph, list or picture inside a panel (a tile's name strip is CONTROL) |
| HOVER | #3c2619 | a hovered row |
| CONTROL | #4a2e1e | a field, drop-down, slider or button at rest, and Home's tiles. FIELD is this same colour |
| SELECTED | #5a3925 | a chosen row, tile, choice or tool, and a pressed control |
| CONTROL_HOVER | #603d28 | a hovered control. SEPARATOR, the thin lines inside a panel, is this same colour |
| CONTROL_EDGE | #9a6644 | the 1 px edge of what can be pressed: buttons, drop-downs, Home's tiles. Never around a field, a number, a slider or a passive card, so it always means "press" (owner, 2026-12-27: buttons did not look like buttons) |
| SLIDER_FILL | #65412b | the filled part of a slider bar (the Forge picture draws it lighter; text reads worse there) |
| TEXT_SELECTION | #87573a | behind selected text in a field |
| SELECTED_EDGE | #f2c49f | the 2 px edge of a chosen row, the outline of a chosen tile |
| SHADOW | #080403 | only see-through: the shadow under what floats, the dimming behind words on a picture |

A control at rest has CONTROL and a CONTROL_EDGE; hovered CONTROL_HOVER and a TEXT_SECONDARY edge; pressed SELECTED; chosen SELECTED and a SELECTED_EDGE; off no edge. Tool icons, quiet buttons, segmented choices, rows, tabs and the breadcrumb over Forge's scene have no edge, so dense bars stay calm.
States are never coloured by hand: `look::states` draws a row, tile, choice, control or main button in its `State` (rest, hover, pressed, selected, off, error; a main or delete button that is off is a grey control with a muted label, so it does not look pressable), and `states::focus_ring` the 2 px ring of key focus. The main button keeps its colour under the pointer and gains a light outline, so its label stays readable.

Text:
- TEXT #fff4ea: main text
- TEXT_SECONDARY #efd9c8: secondary text
- TEXT_MUTED #dcbda6: hints, dim labels, units and keys (a touch lighter than the pictures, to stay readable on a hovered control)

Accents:
- ACCENT #ff7a2e: the ember orange, only what says "this one" (the open tab's line, the current tool, what is selected in the work area, the playhead, ticks, the main button), as lines and icons; as text only on DOCK and darker (it is 3.9:1 on SELECTED)
- ACCENT_FILL #c24a08: the one filled main action per screen. Its label is TEXT_ON_ACCENT #fff7f0 (TEXT is just 4.5:1 on it)
- DECORATION #e8b65e: small details only: outlines, ornaments (the old gold)

States:
- DANGER #ff7b76: errors
- DANGER_FILL #b3322e: only the button that deletes for good, with TEXT_ON_ACCENT on it
- WARNING #f0b840: warnings
- SUCCESS #88c868: done
- INFO #3fc4b2: information
- PLAY #4a803e: Play
- STOP #a63e30: Stop

Groups (same brightness, so none looks more important): GROUP_1 #ed8b8b, GROUP_2 #df9a53, GROUP_3 #afb151, GROUP_4 #6fc082, GROUP_5 #25c2c2, GROUP_6 #5cb4ef, GROUP_7 #a3a0f3, GROUP_8 #d58ecf. Used directly only for a series with no kind (chart lines, tags, branches).

Kinds: one colour per kind of thing, from the one table in `crates/look/src/kinds.rs`; files, nodes, layers, badges and the 3D view all ask it.
- Things (`Thing`): pictures GROUP_8, models GROUP_6, materials GROUP_2, lights GROUP_3, sounds GROUP_7, zones (colliders, areas, spawn points, paths) GROUP_4, effects (shaders, particles) GROUP_5, films (cameras, videos, animations) GROUP_1. Scenes, scripts, text, data and folders are neutral. Kiln's own documents take their module's colour.
- Changes in git (`Change`): added SUCCESS, changed DECORATION, renamed INFO, removed and conflict DANGER.
- Wires of a node graph (`Port`), by what they carry.
- Timeline rows (`Track`). The keys on them are light: their shape says how they move on.
- Tools and actions are not things: `TOOL`, ACCENT while current; `Icon::ink` makes only delete, stop and record red and play green.
- WARNING and DANGER only mean a warning, an error, or something that destroys or records; never decoration (a test checks it).

3D axes (red, green, blue, as in other 3D tools):
- AXIS_X #eb4e42, AXIS_Y #6ecd50, AXIS_Z #508cf5

A printed page (Scribe's paper, the vector page):
- PAPER #fdfbf7, PAPER_TEXT #1c1816, NOTE #d8c08c (a sticky note, with PAPER_TEXT)

Transparency: `faded(ROLE, alpha)`. An image drawn with its own colours uses the tint `NO_TINT`. Pictures (the loading flame, the hearth marks) and the user-chosen code themes Calm and High contrast keep their own colours, marked `// not a role: <picture|code theme>` on the line above their `const`, or at the end of the line; nothing else may write a colour (the `every_colour_is_a_role` test checks it).

## Text
- Small, 11: secondary details (units, shortcuts, hints).
- Body, 12: most text (buttons, labels, lists, values).
- Heading, 16: headings inside panels and cards, and the question on a start screen.
- Title, 22: titles of screens and of their sections.
- Display, 28: large headings, rare (Home).

In code `sizes::text::SMALL` and so on, never a written number (a test checks it). Text is Inter, titles are Chakra Petch, code is JetBrains Mono. Every symbol and emoji comes from one font, Kiln Icons, so it looks the same everywhere; an action never uses a symbol of a font, it has an icon.

## Icons
- Every icon is drawn by code and has a name: `Icon::Save`. An action has one icon everywhere, and no two icons look the same (a test checks it). The comment beside a name says which actions it stands for.
- The code says which icon a button has. It is never guessed from the words on the button.
- An icon is 16 wide, 12 in the corner of a picture (`Icon::draw_badge`).
- A tool or an action is neutral, the current tool is orange. What deletes, stops or records is red, Play is green (`Icon::ink`). A thing has the colour of its kind.

## Sizes and gaps
Every size and gap has a name in `crates/look/src/sizes.rs`; nothing in between.
- Gaps: XS 2 (an icon and its label), S 4 (things of one group), M 8 (rows, fields, and from a panel's edge to what is in it), L 12 (between groups), XL 16 (inside cards, and how far a fold sets its body in), XXL 24 (between the sections of a screen).
- Bars: top bar 32, header 28, bar 28, status bar 24, footer 30. The seam between two panels is 2.
- Rows: 24, 34 with a picture, 22 in a menu.
- Controls: 22 high in the usual density, 20 for a field in a property row. A button that is only an icon is 24 wide, a tool 30 by 28.
- The user picks one of three densities, apart from the size of the interface: Compact, Comfortable, Large (`Density`). A control takes its height from there, so a screen gives a button a width at most, never a height.
- One border width, 1. The ring around what has the keyboard is 2 wide.

## Key caps
A shortcut is drawn as small keys, one cap for each (`look::keys`): 16 high, with a corner of 3, 4 inside and 2 apart, outlined in the colour of its text. This is the one exception to one style of border: a key looks like a key.

## Controls
All of them are in `crates/controls`, and the gallery (`crates/gallery`) shows them all, the panels, bars and work areas too: `cargo run -p kiln_gallery --example gallery`. A new control goes in the gallery too; a test fails until it does. Nothing uses egui's own (a test checks it). What is drawn by hand gets its click and its name from `by_hand`; the points of a curve and the keys of a timeline share those of the area they are in, and cannot be reached with the keyboard yet.

- **A name.** Every control has one, also where only an icon shows: it is in the tip and in what a screen reader says.
- **Off.** What cannot be used now stays where it is, greyed, and its tip says why (`why_off`). It is hidden only when it never applies here.
- **Nothing moves.** Pointing at, pressing or choosing something moves nothing. A window, a dialog and a menu keep the size they opened with; what needs more room scrolls inside. A number and a drop-down keep the width of the longest they showed.
- **The main button** is at the right end, in a dialog and in the footer of a window.
- **Orange** marks what is on or current: a tick, a round choice, an icon that lights up, a closed lock, today in the calendar. What is chosen among others (a row, a tile, a choice in a row) is a lighter ground with a light edge.
- **Tips** come after half a second and go with a press. A tip has the name, the keys, and a line only when that says more than the name.

Which one:

| To | Use |
|---|---|
| do something | `Button::new`; `Button::main` for the one main action of a screen; `Button::quiet` for Cancel and what matters less; `.removes()` for what destroys |
| do something in a dense bar | `Button::icon`; `Button::tool` in a tool column |
| turn something on or off | `Tick`; in a bar an icon that lights up, `Button::icon(..).switches(..)` |
| pick one of two to five | `choice::row`; `Round` when the choices stand apart, each with something under it; `choice::tiles` when each needs a line about it |
| pick one of more | `DropDown`; `menu::find` inside it when the list is long |
| set a number | `Slider` when it has two ends, else `Number`; `Vector` for x, y and z |
| pick a colour or a date | `colour::button`, `colour::choice` when a few colours are enough, `colour::Swatches` for a list of them (`edits`: a click changes one, Ctrl+click or Alt+click picks it, and a corner shows what it was. `changes`, `gives` and `moves` are for a palette to paint with: there a click picks); `date::field` |
| type | `Field::line`, `Field::lines`, `Field::search` |
| name a value in a panel | `Property`: the name in a column at the left, the value beside it |
| group rows | `section::heading`; `Fold` when it can close; `section::card` on a page |
| show the user's own things | `list::row` in one column (layers, bones), `list::view` for pictures and brushes; `chip` for a state, `person` for a teammate |
| go to another panel, file or page | `tabs::panels`, `tabs::document`, `choice::page` at the side of a window; `button::link` in a text |
| offer more actions | `Button::menu`, `menu::right_click`. A menu is never the only way to something that is used all the time |
| ask before going on | `Dialog`, `dialog::confirm`, `dialog::ask_text`. Only when Kiln cannot go on without the answer |
| show something while the user works on | a panel, or `Window` |
| say something | `message::note` in place; `message::Card` for a place that is empty, broken, offline or loading, with the button that repairs it, `message::empty_note` in a small place; `message::progress` and `message::loading_list` while Kiln works; `message::terminal` for what a program such as git says meanwhile |

Keys:
- Tab goes from control to control (where there are panels and nothing has the keyboard it hides them, and Shift+Tab begins), Space and Enter press, the arrows move a slider (Shift: ten steps).
- In a dialog Enter is the main button and Esc is Cancel. Enter alone never presses a red button: that takes a click, or Tab to it first. Typing goes to the first field.
- Esc closes one thing at a time: first it leaves a field, then it closes a menu, then the window on top.
- While a field has the keys, no shortcut of the screen behind hears them (`keyboard::is_taken`).

Sliders: a drag sets the value under the pointer, with Shift it goes slowly; a double-click types a number. The bar is filled from zero when the range goes through it.

## Panels
They are in `crates/panels`. The work gets the room; what is around it takes little.

- **Every panel is a tab in a dock.** The user drags its tab: to an edge of the window for a new column or row, to the middle or the tabs of a dock to join it, to a side of a dock or the line between two to stand there, anywhere else to float. An outline shows where it lands, and it lands exactly there. Its menu does the same without dragging, and opens it in a window of its own.
- **No cracks.** Panels touch each other and the edges of the window; a thin line parts them, never a frame. Only what floats has an edge and a shadow. What is in a panel keeps 8 from its edges.
- **Small windows.** The room decides, not the size of the window. The work keeps 60% of the width and of the height (a module may ask for another share). To give it that, the docks at the sides get narrower, then the left side becomes a strip of icons, then the right one. In a column that is too short, the docks used longest ago fold. The rows at the top and bottom get lower, then fold. What the user made comes back as soon as there is room.
- A click on an icon of a strip opens its panel as a card over the work. It goes with a click elsewhere, or stays when it is pinned.
- Tab hides the panels and the tools of every module, and shows them again. Once a control has the keyboard, Tab goes on to the next one; Shift+Tab begins with the controls. A module that needs Tab for its work says so (`Panels::keeps_tab`). What a change that waits needs stays (`Panels::keep_in_sight`).
- The right side starts 344 wide in every module (`Room::RIGHT`). The other widths are in `crates/panels/src/room.rs`; a module takes one of those.
- A module says where its panels start (`Layout`), and may bring workspaces. The user saves their own, and gets back to the first layout with Reset.
- A panel that has nothing to show now (`Content::shows`) is left out of the tabs of its dock, and comes back to its place.

## Bars
From top to bottom: the tabs of open documents, the module's bar, the bar of the tool in use, the work, the line of facts. They go from edge to edge, stay where they are and never float over the work.

| To | Use |
|---|---|
| show the open documents of a file | `documents::Tabs` |
| change the module as a whole: its mode, its panels, Export | `bar::module`: left, middle, right. The main action is at the right end |
| set the tool in use | `bar::Tool`: its icon and name, its values, what is on or off, then the view. The same places for every tool, and the bar stays as high as the highest one |
| confirm a change that waits | `bar::Tool::pending`: Cancel and Apply at the end, Esc and Enter |
| pick a tool | `tools::Tools`: one column at the left, two when it is too short. Tools of a kind share a button |
| change what one view shows | `bar::folding` over that view: it stays on one line and leaves out names when there is no room |
| say facts | `bar::status`: each fact has its own place, which does not move when its number changes. A message shows there for some seconds, a hint only while a tool takes several steps |
| add to or delete from a list in a panel | `bar::Strip::bottom(..).bare()` |
| put anything else on a strip | `bar::Strip` |

The bars of the module and of the tool go on to a second line when they are too narrow; they never cut a control.

## Work areas
They are in `crates/work`: the canvas, the big canvas with its nodes, the timeline and its graph, curves and gradients.

- **The same hands everywhere.** The wheel zooms around the pointer, Shift and the wheel slide sideways, two fingers on a touchpad slide, a pinch zooms. The middle button, or Space with a drag, moves the view; a tool then leaves the pointer alone. Over a list, such as the names of a timeline, the wheel scrolls. A module never reads the wheel itself (`hand::read`).
- **Zoom.** Every canvas has `canvas::zoom_buttons`: smaller, the percentage (a click gives 100%), larger, show all. On the big canvas they stand at the lower left, with the buttons that flip and turn; elsewhere at the right end of the module's bar. A timeline has `time::zoom_slider`; a double click on its ruler shows the whole clip.
- **What is dragged lands where it is let go.** A click never moves what it hits; beside the keys of a timeline it sets the playhead. A drag beside things opens a box that selects; Shift or Ctrl adds to what is selected, Esc drops the box.
- **Undo says what it undoes**: "Undo: Move node". A module names every step, as short as a button. One drag, or one text that was typed, is one step (`hand::rests`); a change that is not over yet is already what Undo names (`unkept`). The buttons are `history::undo_buttons`, the panel is `history::History`.
- **The big canvas** has the canvases and nodes of a whole project. A click on a canvas goes in it, and the tool works with that same press; it is moved by its name, a node and a group by their title. Undo is about the drawing while the user is in a canvas, and about the board otherwise; a step from a panel counts as being in the canvas. Zoomed out far, a node shows only its name. A node that has others like it, such as the filters, has a drop-down that turns it into one of them: what fits of its settings and its wires stays. The menu of a canvas can add a node that goes with it; it stands on the left and is joined. A dot that stands for a colour shows it beside its name; while that colour is gone the dot stays for its wire, greyed. What a node says of a picture stands in the node, as a few short lines. Templates are in the add menu, the user's own before those that come with the module; replacing or deleting one asks first. A map stands in the corner when not all is in sight.
- **Full screen and focus** are the two buttons beside the name of a canvas. Full screen gives it the whole work area, and the same button goes back to where the view was. In focus everything else is dark and feels nothing; only the button, its entry in the menu of the name, or Shift+Esc ends it, never a click beside. Shift+Esc also leaves full screen.
- **Flipped and turned.** A view can be flipped, to see mistakes, and in full screen also turned. Nothing of the canvas changes, and every tool works as the hand sees it. Each view has its own, and nothing of it is saved. Rulers show only in full screen, and not while the view is turned, as their numbers would be wrong.
- **What helps to lay out** (guides, grids, page lines, rulers) is in no picture and has its switches in one menu of the tool bar. The switches are of this computer; the numbers, such as the step of the grid, are in the drawing for everyone. A guide is pulled out of a ruler, moved by itself, and let go over a ruler to take it away. Shapes snap to what shows.
- **Drawing rulers and a symmetry** are on a layer of their own: its eye turns them off, and their handles show while it is the current layer.
- **The column of tools** has the order that the user drags it into. Shift takes a whole group along, and the right button puts Kiln's own order back.
- **Painting.** Paint hides the pointer of the system over a canvas and shows its own: the edge of the brush, a small cross, and the tool where the edge is too small to see. All of it is light with a dark edge, so that it shows on any picture. It is as large as the brush paints with the press of the pen. What changes the brush under the pointer (a held key, Alt with the right button) says the new size beside it, and a tool that was just taken says its name for a moment. A tool that cannot paint says why in a message. The left button paints with the first colour, the right one with the second.
- **Selections.** What is selected has a moving line in light and dark, and under it a small bar with what is done most; it goes away while something is dragged. Shift adds, Alt takes away, both keep the overlap, and the pointer shows a small sign for it. A selection is part of undo, but is in no file. Escape drops what was begun, such as a polygon or a drag, and then, with a tool that selects, the selection; undo takes back one corner of a polygon at a time. The bar shows only with those tools.
- **Something open on a canvas**, such as the box of a transform or the frame of a crop, puts Cancel and Apply in the bar. Enter applies it, Escape drops it, and undo steps back inside the box, or drops the frame. Going on with something else (another tool, layer or canvas) applies the box and drops the frame, so nothing gets lost and nothing is cut by accident.
- **What comes from another canvas** is a layer there, with the name of its source over its own. It is changed only where it was made: painting on it says "Edited on Hero", with a button that goes there, and so does its row. Here the user can move, scale and turn it, mix it, and paint on layers around it. Its wire and the layer are one thing: cutting one takes the other, unless something uses the dot of that layer. "Make it mine" ends that and keeps the picture. When its source is missing, the row says so and the place stays.
- **Guides.** What is only to look at has an open eye in its row, its wire is faint, and it is in nothing that goes out. A wire that would go round in a circle becomes one by itself.
- **The box round a layer** has handles at its corners and sides to scale with, and round ones outside the corners to turn with; a press close outside turns too. Shift keeps the shape, turns by 15 degrees or moves straight, Alt goes from the middle, Escape puts it back. On a small box the inside moves it, and the handles are taken from outside. The bar has the same as numbers; when nothing can be moved it is grey and says why.
- **Lists of layers.** The topmost layer is first. Small print over a name says how the layer is mixed; the brush in the accent colour marks where paint goes, a tick the others that are picked. Delete works over the panel and nowhere else. What was deleted has a button to come back, also when undo has forgotten it.
- **Filters.** One that has settings opens as a panel over the one of the layers, which comes back when it closes, and the canvas shows it at once. It is something open on a canvas: Cancel and Apply are in the bar. Going on with something else drops it, as it changes the whole layer, and a message says so. The user can paint meanwhile: the filter is off the layer until the button is let go. Tools that move or select wait, and say for which filter.
- **Scribbles.** What the user draws with Scribble flats are strokes, and the flat colours follow a moment later. Undo, copies and files go by the strokes, so colours that arrive late are never a step of their own.
- **Colours.** The Colour panel has the only pair of colours. Corners beside the wheel belong to the buttons there: the wheel feels only its ring and what is in it. The Palettes panel shows the palette of the drawing, or the colours of the canvas when it may have only a few; then a colour that changes takes the picture with it.
- **What was open stays open.** The tool, the colours, the brush and the layer in use are remembered per project on this computer (`Project::state`), never in a file that others get. Where the panels are is the same in every project.
- **Undo during a stroke** takes back only that stroke (`Module::cancel`). Anything else that comes between, such as a window that closes, ends the stroke and keeps it (`Module::finish`).
- **Wires.** While one is pulled, the dots that it fits light up, and what it cannot go on says why. Let go on nothing, it opens the add menu. Near the edge the view goes along, faster the nearer. What cannot be done on the board, such as deleting a canvas in use, says why at its foot, with a button that goes there.
- **Not with the keyboard yet** on the big canvas: joining, cutting and leading a wire round things, moving and resizing. Its other keys are actions (`board::ACTIONS`, and `board::ROOM` for the canvas the user is in), which the user can change and the help shows.
- **The graph of a timeline** stands at its foot, on the same scale. The names at the left hide and show lines. The wheel zooms time, and over the numbers at the left the values. They fit by themselves until the user zooms or moves them. Shift moves a key only in time, Ctrl only its value; Alt moves one handle alone.
- A right click on a point of a curve or a handle of a gradient takes it away. On a key or a node it opens the menu.
- What cannot be used now, such as a timeline while the game runs, says why in its middle (`Setup::locked`).

| To | Use |
|---|---|
| show a picture or a scene to work on | `Canvas`, with `canvas::grid` and `canvas::Ruler` |
| show canvases and nodes, joined by wires | `BoardView` |
| set values over time | `Timeline`, and `time::Graph` for their curves |
| show sound or film over time | `time::TimeView`, `time::ruler` and `time::playhead`, with lanes of its own |
| say how one value answers another | `curve::CurveView` |
| set colours from one to the next | `gradient::Editor`, `gradient::ready_made` |

## Code
The editor is in `crates/code`. Every module that shows code uses it, also for code that can only be read (`Editor::read_only`).

- **The text keeps its own undo**, as one step for a while of typing: a pause, a click or a move of the caret ends it. How long the pause is, is a setting.
- **Every key does the same** with one caret, several carets and a selection. A new key goes into `Text` first (`crates/code/src/typing.rs`), where it is tested without a screen.
- **Only lines in view are laid out.** Nothing that is done for every picture may go through the whole text.
- **Colours** come from the table of the language, and from a language server for one version of the text (`Exact`). The user picks one of three themes; their colours are the only ones that are no roles. Code that does nothing is weaker than other text may be.
- **The left edge**, from the left: bookmark and changed lines, breakpoint (another colour when it only stops at times), mistake, number, fold. A click sets a breakpoint, on the right of the number it folds.
- **Mistakes** are underlined, have a dot at the left, stand on the map, and say what is wrong beside their line. Not on the line that is being typed. The worst one of a line is the one shown.
- **Suggestions** stand under the caret, the call that is being typed above it. The list takes up, down, Enter, Tab and Esc before the editor hears them (`suggest::keys`).
- Esc closes one thing at a time: the list, the extra carets, the find bar. Tab indents, so while code is being typed the keyboard cannot leave the editor, as in every code editor. Where it can only be read, Tab and Esc work as everywhere.

| To | Use |
|---|---|
| show or edit code | `Editor`, with a `Text` and `Marks` |
| change a text from code | `Text::edit`, or `Text::become_text` when a formatter gives all of it |
| find in a text without the bar | `find::Finder` |
| say something about a word | `tips::Tip` in `Marks::tips` |

## Actions and keys
What a module can do is an `Action` in an `ActionList` of `crates/commands`: its name, icon, tip and keys are written there and nowhere else. A menu takes `ActionList::as_item`, a bar `ActionList::as_button`. Every module has a list, also when it has no keys.

- **The user can change** every key of a module, in the settings; the help (F1) only shows them. `Keys` knows which ones count now, so a text never names a key itself.
- **Kiln's own keys** (`crates/commands/src/fixed.rs`) do the same everywhere. No action can take them. `docs/keys.md` has what modules share.
- **Space** plays when it is let go, and not when the mouse was pressed meanwhile: held with a drag it moves the view. An action that cannot wait says so (`Action::at_once`).
- **While the user types**, only keys with Ctrl or Alt and the F keys run something, and never the arrows, Delete or Ctrl+A. A control reached with Tab keeps Space, Enter and the arrows.
- **Two actions with the same keys** are allowed: the user sees a warning beside both, and keys that the user gave win over those an action has by itself. Between two lists there is no warning: what is under the pointer (the UV layout) hears its keys before the rest of the module does.
- **The keys of a module** are those people know from other programs of its field. Where the field has no habit of its own: Ctrl+D duplicates, Ctrl+A picks everything, Ctrl+F finds, Delete deletes, F2 renames, Esc cancels, Shift keeps a line straight or a shape in its proportions while dragging. In 3D views W, E and R move, rotate and scale.
- **The help** has a line on what the module is for, its keys, and short topics (`Topic::read`). What only the mouse does is an action too (`Action::gesture`), so it is found there.
- **The search** (`search::Search`) lists what is near at hand before anything is typed, the favourites first. Actions of a module that is not on the screen are found, not listed (`Entry::far`).

## Saving and exporting
`crates/saving`. Kiln knows where files go and suggests it; the user only answers when that matters.

| To | Use |
|---|---|
| save a file of the module, or export into the project | `SaveInto::file`, or `SaveInto::folder` for several files. The module says the kinds of folder that suit it, the best first |
| open a file, or save one with no thought of a project | `Choose`: the system's own window. Never one of our own for this |
| export | `ExportCard`: the one Export button at the right end of the top bar. A module whose export needs a page of its own uses `export::page_button` |

- The question starts in the folder that was used last for that type of file, else in the one for its kind. It shows the full place before anything is written.
- **Nothing is replaced unasked.** When the name is taken, the main button is Keep both, and Replace is another one, in red. An export of several files can only say that those with the same names are replaced, before it writes them.
- The card has the same rows in every module: name, format, the module's own, where it goes, and one main button that names the format. It keeps its size while a format is picked (`keep_rows`).
- The button is filled, as the main action of the screen, unless there is nothing to export or the module has another main action (`quiet`).
- Picking from a list in a card closes the list and leaves the card open.

## The window
`crates/window`. A module gives a `Kind` (its name, colour, files, nodes and actions) and is a `Module`. It never draws its group, a File menu, a Save button or a question about unsaved work.

- **The top bar**, from the left: Home, the menu, the project, Add; from the right: the main action of the module (its Export button), help, settings, search, the team, a new view, Undo and Redo, whether all is saved. The right side always keeps its room. What the module puts in the middle must also be actions, as a narrow window leaves it out; the narrowest shows icons for Home, the project and what is not saved.
- **The menu** has every row on every screen. One that cannot be used is grey and says why. The actions of the module follow, one submenu for each group; a group called Edit joins Undo and Redo.
- **Every menu of a right click** also opens with Shift+F10 or the menu key, for the control that has the keyboard.
- **Each module is a group on the big canvas** of the project, and there are no tabs of modules. Only modules that were added are there. A click in a group, or in something of it, shows the bar and the panels of that module. Going to a module, from Home, the search or the add menu, goes to its group and adds it when it is missing. What is added never lands on another module. The user can delete a module's group when nothing of another module uses what is in it, and Undo brings it back.
- **A drawing with one canvas has one name**, which is also that of its file: renaming one renames all. With several canvases it gets a thin frame with its name, and each canvas has a name of its own. The file gets its new name when the project is saved.
- **New in a module**: the add menu has "New drawing" everywhere, and while the user is in one, what the module adds to it ("New canvas", `Kind::parts`). A module that has to know something first, such as a size, asks in one dialog (`Module::asks`); nothing is made before the answer.
- **A file with damaged parts opens with what can be read.** A message says what could not, and the old file is kept when it is saved over. What a newer Kiln wrote stays in the file.
- **Only what the user goes into is read.** Until then a canvas shows the picture that was kept when it was last saved. What was read stays read while the project is open.
- **Saving is for the whole project**, and goes on behind the work. **Nothing is lost without a question**: leaving the project and closing Kiln ask first, in the window where it was asked. The question names every file, and Save waits until they are written. A save that fails closes nothing.
- **Safety copies** are made every two minutes of what is not saved. After a crash Kiln offers them; they come back as not saved, over nothing.
- **A file that another program changed** is read again by itself, unless there is work in it: then the user chooses.
- **A module that breaks** says so in its own group, with Try again. The rest goes on, and its files stay as they were.
- **Messages** are said with `Requests::say`, bottom right, one at a time: 4 seconds for what is done, 7 for a warning, 10 for an error. All stay on the page Messages, with their details to copy. A message never asks anything.
- **A view** is one more window on the same canvas, with a place and a zoom of its own, and the same keys, menu and questions. What changes in one shows in all. Closing it closes nothing else. A project opens where it was left.
- **A file that is in no project** opens alone: one canvas fills the work area, with the tools and the panels of its module, and nothing leads to a big canvas. The top bar has its name where that of the project is. It is saved where it is, as one file with everything in it, and Kiln puts only the version before (`.bak`) beside it. It asks the same questions about work that is not saved, and Ctrl+W closes it. Something new still goes in a project: the one that was open last. When the file has several canvases, a message says so and the search leads to the others.
- **The settings are a screen**, like Home: the project stays open behind it.

## Home
`crates/home`.

- **From the left**: the projects, then the modules and the recent files. In a narrow window the projects are below.
- **A module is pinned, in the list, or hidden**, by a right click. Up to six are pinned; they open with Ctrl+1 to Ctrl+6, and are moved by dragging them or in their menu. The number on a tile stands for Ctrl and that number; its tip has the whole. A hidden one stays in the search and in a closed list below the modules. There is no page to arrange them.
- **Everything fits at 1366 by 768** without scrolling. Tiles are one row high, and nothing on the page is bigger.
- **Letters typed on Home** begin a search.
- **A project shows its version of Kiln** only when it is another one: grey when older, in the warning colour when newer.
- **Nothing is said before it is known**: the line of a tile stays empty until the files were counted.

## Wallpaper and pattern
`crates/backdrop`. The program draws them; a module never does.

- **A wallpaper lies behind the panels**, over the whole window, dark enough that words stay easy to read at every strength. Panels, headers and the gaps between them let it through. Controls, fields, menus and windows that float are solid.
- **Never behind what must be exact**: canvases, views, previews, colours and code. A work area calls `see_through::cover` before it draws; the canvas, the nodes and the code editor do it themselves.
- **A module for judging colours** says so (`Kind::is_plain`): it has no wallpaper until the user chooses one for it. Paint is not one of them.
- **The user's own pictures** are in the same list as Kiln's. Kiln keeps a copy. Adult pictures are hidden until the user asks for them. One that is hidden or gone is as if it was not chosen.
- **The pattern and the sparks are on Home only**, behind the modules and the files, not behind the projects. They stand still while the window is behind another.
