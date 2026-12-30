# Design

## The rules that come first (owner, 2026-12-22)
The look of Kiln is the accepted pictures: one per module, in the project folder ui-audit/choices/modules-v3/. Where this guide and a picture differ, the picture wins, and this guide gets fixed; except the colours, which follow the table below (the pictures still show the charcoal the owner replaced on 2026-12-27). A feature a picture does not show still keeps a place.

1. **One piece per job.** Every button, menu, dialog, panel, tab, list and picker is the shared one. Find it in docs/architecture.md, "Shared pieces", before building UI. If it cannot do what you need, improve it there.
2. **One entry point per feature.** A control stands in one place. A menu row, a key and Search may lead to the same action; a second button may not. Removing a repeat needs the owner's yes, module by module.
3. **One filled button per screen:** the main action, Export where the module has one, at the right end of the top bar (`Tab::bar_end`). A screen without Export may fill its own main action. Where the accepted picture fills another action (Board: New card), that is the filled one and Export stays in the top bar, quiet (`ExportCard::quiet`). An open dialog counts as its own screen.
4. **One selected look.** A chosen row, tile, choice or tool gets the quiet SELECTED fill. Rows add a 2 px light edge on the left, tiles a light outline, buttons and drop-downs a 1 px light edge. It is one colour everywhere, also where the pictures vary by a shade. Never an orange fill, bold text or another size.
5. **Orange means "this one":** the open tab's line, the current tool's icon, what is selected in the work area, the playhead, ticks, and the main button. Never decoration.
6. **Nothing is darker than the panel it sits on:** fields, lists, tiles, pictures and the area around a canvas are the same or lighter. Only header strips, the top and status bars, and the seams between panels are darker.
7. **Nothing moves or resizes by itself.** Bars are solid and fixed, never floating over the work. A panel or window changes size only when the user drags it or resizes Kiln's window. A list keeps a margin for its scroll bar, so it is as wide with the bar as without (call `theme::bars_beside` before an area that scrolls sideways). The kit's numbers and drop-downs keep the width of the longest they showed, and a tool bar the height of its tallest tool. The tests in `tests/unit/ui/theme/stillness.rs` hold these.
8. **A setting that does not apply** is greyed with the reason in its tooltip, not removed. A tool for another mode is not shown.

## Habits per module, one kit for all (Fractal, 2026-12-11; made clear 2026-12-22)
- Inside a module, the habits of the apps its people already use come first: which key does what, which tools there are, what a drag does, which panels are open at the start. Someone who paints expects what painting apps do. Write such a choice in the module's note (docs/modules/<Name>.md).
- This is never a reason for separate code or a separate look: the keys run through the shared key list, the panels through the shared docks, the menus through the shared menu.
- Before following or adding a rule, ask how it affects a specialist using that module.
- Paint is the baseline the other modules are compared with. All its tools stand in the left column, none under a "more tools" button (owner, redesign).
- A long list (such as the brushes) can be dragged with a pen, not only scrolled with a wheel (owner, redesign).

## General
- Icons stand on their own next to their label (no tinted box behind them). Tool and action icons are neutral, the current tool's is orange. Icons of things (a picture, a scene, a sound) take the colour of their kind.
- Surfaces are one flat colour (no gradients, gloss or glow). Depth comes only from a soft shadow under what floats. Only what is active or selected stands out.
- Not: grey, navy, flat generic cards, gradients, gloss, intro animations, cartoon art.
- Show only real information: every number or stat comes from the user's work, never decoration.

- Each module's layout fits its job, modelled on the app people already use for it, so users know where to click without being told.
- The work gets the room: the scene, game or document fills the screen; tools take as little space as they can.
- Panels (inspector, library, output) are docks: they can be opened, moved, floated and hidden, and open at their smallest useful size.
- What opens how:
  - Dialog: Kiln needs an answer before it goes on (a new file, import options, a confirmation). Title, content, Cancel, then the main button at the right (`ui::dialog`). Its other choices, More and Cancel have a fill and an edge like any button, with an icon where the label names an action. It alone hears the keyboard and starts in its first field, with the text of a one-line field selected so that typing replaces it. Esc is Cancel, Enter the main button; a click outside does nothing. A main button that deletes for good is red (DANGER_FILL) and Enter does not press it; a quieter choice beside it says what is lost in its tooltip. One question names the thing: never two in a row for the same action.
  - Popup: a few settings opened from a button (Export, a colour, brush settings). It has a pin when it is useful to keep open: pinned, it is a panel that can move and dock.
  - Panel: a tool panel or a list to work in. A module or a document is a tab, never a popup. What a thing is stays the same between versions.
- Every change can be undone with Ctrl+Z, in every module. Two exceptions. One (owner, 2026-12-25): Paint's Quick access undoes from its set menu, because its sets are app-wide and Ctrl+Z belongs to a canvas. Another: what visitors of a public board see (Share publicly, a hidden card) changes only in its own window or menu, so that Ctrl+Z never shows them something that was hidden. A delete that cannot be undone (a file on disk) asks first.
- One Ctrl+Z undoes one step the user saw happen, never several at once or something invisible (a selection, a scroll); if the change is off-screen, the view moves to show it.
- Nothing happens unasked: no sound starts, no window opens and no dialog appears unless the user did something to cause it.
- The project handles the in-between steps: Kiln knows where sources, exports and assets go, and files them there itself. It asks only when the answer matters to the person (where a finished export goes), never what the project already decides.
- The current project is the world: recent files, git, search and lists show this project only, unless the user asks for more (the shared library is the exception).
- Kiln only replaces files it made itself; it never overwrites a file the user made or changed without asking.
- Fewer boxes: inside a panel, separate areas with a margin and a slightly different shade, not outlines (the thin edge of a control is the exception: it says it can be pressed). At most one border style; never a box inside a box. Margins are inside panels; between docks there is no gap (next rule).
- Docked panels (tool column, bars, side panels) touch the window edges and each other: vertical panels run from top to bottom, horizontal ones from left to right, and they resize together when one changes. Only a thin seam (SPLIT, in WINDOW_GAP) splits them, never an outline, with an inner margin so nothing sits on the edge (`theme::dock`, `theme::flush_dock` under a panel frame; Redesign system 2026-12-14). Floating cards keep their space and shadow. (Fractal, 2026-12-10, QA-0007; 2026-12-11.)
- Text sizes, one per role:
  - Small, 11: secondary details (units, shortcut keys, hints, metadata).
  - Body, 12: most text (buttons, labels, lists, values).
  - Heading, 16: headings inside panels and cards, and the question on a start screen.
  - Icon, 16: a big single character in a picture of a thing (a letter in a tile). An action never uses a font symbol: it has an icon.
  - Title, 22: screen titles and full-page section titles.
  - Display, 28: large headings, rare (the home page).
  In code: `theme::text::SMALL`, `BODY`, `HEADING`, `TITLE`, `DISPLAY`, `ICON`, never a written number.
  Labels in sentence case; no small spaced-out capital letters for section titles.
- Every control's name says what it does and to what ("Apply to layer", not "Apply"; "Delete 12 files", not "Clean up"). An icon-only button always has a tooltip.
- Everything about the main action sits behind its button.
- Module bar (`theme::module_bar`): flush, without a frame, 28 high in every module. Mode, tools and the current tool's values on the left, view controls on the right (Export is in Kiln's top bar, in every module). Tool strips are solid and fixed above the work, never floating over it. The module's menus sit in Kiln's one ☰ (`Tab::menus`), never in a second ☰.
- Rarely used actions go under More in their menu.
- A menu row is 22 high: a 14 icon (or a tick box, or a ring for one of several), the name, key caps or › at the right. A menu opens under its button, never covers the top bar and scrolls when it is taller than its room (`ui::menu`).
- Show tools for the current mode and properties for the current selection.
- Titles, buttons and labels use sentence case ("Add a module", not "Add A Module").
- British spelling, one word per thing ("Shuffle", "Nothing selected"), "×" between sizes, `util::time::ago` for ages, and counts as "{n} layer(s)" through `util::text::pl`. The word list is tests/unit/words_tests.rs.
- Little text on screen: no line that repeats a heading or sells a feature; a needed instruction is one short sentence.
- Every input says what it expects: a unit next to numbers (px, s, %), and a greyed example inside empty text fields (e.g. "player_jump").
- A button's tooltip says what it does and its keys ("Pencil (B)"), built from the tab's action (`Action::tooltip`); an explanation of a tool goes there too, not in a help text. F1 lists the keys and mouse gestures of the actions, generated, so they cannot drift. A concept bigger than one button is a help topic of that tab (`assets/help/topics/<tab id>.txt`): a title, one or two sentences, and `[keys] what they do` lines only for what has no action.
- Everything lines up: label, value and icon of a row sit on one middle line; one grid per screen, columns aligned to the left, no mix of alignments (for example the Home wall, and the rows in Settings).
- Kiln's look comes from its forge theme (warm dark colours, the ember accent, heat lines on Home) and the wallpaper, which dims behind panels. Colours come from the palette below.
- Animations are quiet and never make you wait.
- Decoration (heat lines, wallpaper, sparks) never slows the work: it is cheap to draw and skipped when the frame is already late or the window is not focused.
- An error says what failed, where, and what to do next; clicking it opens that place.
- Anything slower than a moment shows progress, and the screen stays usable meanwhile.
- After a big action (import, export), the next step is on screen.
- Status stays true: nothing claims done or pending when it isn't. A module or game package that has not been through the rework yet (`Module::reworked`, `"reworked"` in kiln_plugin.json) has a small red corner on its card (`theme::not_reworked_corner`), with no text: on the Add-a-module list and Forge's package cards, not on Home's tiles (owner, QA-0047: a corner on every tile looked bad).
- An empty screen says what to do next, with the button for it.
- Every action that can have an icon gets one, always the same one, and no two actions share one (the table: `ACTIONS` in src/ui/theme/icons.rs). The usual pictures: bin delete, disk save, hand pan, open eye visible. On/off settings are the one switch, `kit::switch`: a box with an orange tick, as in the accepted pictures. In a bar an icon that lights up (`theme::icon_toggle`).
- Saving: new work saves into the project. "Save to library" puts a copy in the shared library, which any project can reuse and which stays when a project is deleted. The library never keeps two copies of the same thing. As few file dialogs as possible.


## Shortcuts
Every 3D view uses the same keys and axes (owner, 2026-12-22): W, E, R show the move, rotate and scale gizmo, and Y is up. The keys, axis names and axis colours are in `gfx::gfx3d::gizmo` (`mode_key`, `mode_for_key`, `AXIS_NAMES`, `axis_color`): use them, never write the letters again. One exception (owner, 2026-12-29): the new Model uses Blender's keys, so G, R and S move, rotate and scale there (`modules::model::screen::keys`). Q and E fly the camera only while the right button is held.
Every module lists its actions and keys as `ui::actions::Action`s, grouped in a `ui::key_list::KeyList` that stands in the registry `modules::key_lists`. F1 (`ui/help.rs`) is the one place that shows them, for every module, beside the help topics, and changes any of them; no module has a help window or a page of keys of its own. Choices are saved Kiln-wide in shortcuts.json by `ui/keymap.rs`, whose `RESERVED` list is the fixed keys below plus the shell's. Tooltips, menu labels and F1 read keys from `ui::keymap` or the list (`tip`, `row`), never hard-code them; F1 and tooltips show every shortcut of an action ("Delete / Backspace"), menus and buttons the first; hints still written by hand in a module whose code looks for its default keys (`Runs::InTab`) are turned into the user's keys where they are drawn (`key_list::shown`).
The defaults differ per module, like the standard apps of its field (Habits, above); the code that reads, shows and changes them is one. Only these keys mean the same in every module (plus the shell's own: Ctrl+K, Ctrl+P or F3 command palette, Ctrl+Tab and Ctrl+Shift+Tab next and previous module, Ctrl+W close, Alt+Enter fullscreen, Ctrl+, settings, Ctrl+Shift+M messages, Ctrl+Shift+D developer overlay):

| Keys | Does |
|---|---|
| Ctrl+Z / Ctrl+Y (also Ctrl+Shift+Z) | Undo / redo |
| Ctrl+S / Ctrl+Shift+S | Save / save as |
| Ctrl+O | Open |
| Ctrl+C / Ctrl+X / Ctrl+V | Copy / cut / paste |
| F1 | Help and shortcuts, starting at this module |

Defaults for a module whose field has no stronger habit (a module follows its field instead when it differs, and says so in its note):

| Keys | Usual meaning | Example of a module that differs |
|---|---|---|
| Ctrl+N | New file | Paint: a new canvas in the open project, as painting apps do. Notes: a new note in the open file (`Tab::claims_new_key`) |
| Ctrl+D | Duplicate | Paint: deselect, as in painting apps |
| Ctrl+A | Select all | A 3D module may add things, as modelling apps do |
| Ctrl+F | Find | |
| Delete | Delete the selection | |
| F2 | Rename | |
| Esc | Cancel, or clear the selection | |
| Shift while dragging | Constrain (straight lines, keep proportions) | |

## Colours
Every colour in Kiln is one of these roles; code uses the role's name, never a raw colour (docs/coding.md).

Contrast: every text role passes AA (4.5:1) on every surface it is used on, the selected row included, and the label on ACCENT_FILL too. State and group colours pass 4.5:1 as text on DOCK and BAR, and 3:1 as icons on CONTROL and SELECTED (tests/unit/ui/theme/contrast_tests.rs). Two states of one control differ by 3:1 somewhere: the light edge or outline carries it, not the fill. Exception (owner, 2026-12-25): code that is never used is faded in the code editor, so it keeps its colours and passes less.

Surfaces, darkest to lightest:

| Role | Colour | For |
|---|---|---|
| WINDOW_GAP | #0d0705 | the thin seam between panels; never an outline |
| PANEL_HEADER | #130a07 | the top bar, tab strips, panel headers, the status bar |
| DOCK | #1a0f0a | panels, cards, dialogs. BACKGROUND, the area around a canvas, is this same colour |
| BAR | #332015 | tool bars, tool columns, section headings, menus, the search field in the top bar, the ground of a graph, list or picture inside a panel (a tile's name strip is CONTROL) |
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
States are never coloured by hand: `theme::look` draws a row, tile, choice, control or main button in its `State` (rest, hover, pressed, selected, off, error; a main or delete button that is off is a grey control with a muted label, so it does not look pressable), and `theme::focus_ring` the 2 px ring of key focus. The main button keeps its colour under the pointer and gains a light outline, so its label stays readable.

Text:
- TEXT #fff4ea: main text
- TEXT_SECONDARY #efd9c8: secondary text
- TEXT_MUTED #dcbda6: hints, dim labels, units and keys (a touch lighter than the pictures, to stay readable on a hovered control)

Accents:
- ACCENT #ff7a2e: the ember orange, only what rule 5 lists, as lines and icons; as text only on DOCK and darker (it is 3.9:1 on SELECTED)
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

Kinds: one colour per kind of thing, from the one table in `src/ui/theme/kinds.rs`; files, nodes, layers, badges and the 3D view all ask it.
- Things (`theme::Thing`): pictures GROUP_8, models GROUP_6, materials GROUP_2, lights GROUP_3, sounds GROUP_7, zones (colliders, areas, spawn points, paths) GROUP_4, effects (shaders, particles) GROUP_5, films (cameras, videos, animations) GROUP_1. Scenes, scripts, text, data and folders are neutral. Kiln's own documents take their module's colour (`suite::colour_of`).
- Changes in git (`theme::Change`): added SUCCESS, changed DECORATION, renamed INFO, removed and conflict DANGER.
- Wires of a node graph (`theme::Port`), by what they carry.
- Timeline rows (`theme::Track`). The keys on them are light: their shape says how they move on (see the timeline rules).
- Tools and actions are not things: `theme::TOOL`, ACCENT while current; `theme::icon_ink` makes only delete, stop and record red and play green.
- WARNING and DANGER only mean a warning, an error, or something that destroys or records; never decoration (the `warning_and_danger_are_never_decoration` test checks it).

3D axes (red, green, blue, as in other 3D tools):
- AXIS_X #eb4e42, AXIS_Y #6ecd50, AXIS_Z #508cf5

A printed page (Scribe's paper, the vector page):
- PAPER #fdfbf7, PAPER_TEXT #1c1816, NOTE #d8c08c (a sticky note, with PAPER_TEXT)

Transparency: `theme::a(ROLE, alpha)`. An image drawn with its own colours uses the tint `NO_TINT`. Pictures (the loading flame, the hearth marks) and the user-chosen code themes Calm and High contrast keep their own colours, marked `// not a role: <picture|code theme>` on the line above their `const`, or at the end of the line; nothing else may write a colour (the `every_colour_is_a_role` test checks it).

## Spacing (proposal, to review)
Every gap comes from this scale, by name; nothing in between.

- SPACE_XS 2: an icon and its label
- SPACE_S 4: items in a row (buttons in a toolbar)
- SPACE_M 8: rows in a list, fields in a form
- SPACE_L 16: between groups, inside panels and cards
- SPACE_XL 24: between sections of a screen
- BORDER_WIDTH 1: the one border width
- Slider: one bar with its value and unit at the right, filled in SLIDER_FILL, from zero when the range crosses it, its text in TEXT or TEXT_SECONDARY. In a panel its name stands in the label column, in a tool bar inside the bar. Left and Right step the bar under the pointer, double-click types a number. A bar without its number shows a light handle where it stands.
- Property row (`kit::prop_row`): the name at the left in a column of 36% of the panel (150 at most), the value in the column beside it, the row 480 at most; everything on one middle line. A row of x, y and z joins its fields 2 apart, each with a 2 px edge in its axis colour, and shows its unit once, after the name.
- Section heading: a BAR band across the panel with the title semibold; one that folds has its arrow at the left. A fold inside another is a quiet row, its body set in by 16.

## Sizes (theme::size, Redesign system)
- One size of control in every module (owner, 2026-12-22). HEADER 28 (tab strip, panel header), TOP_BAR 32 (used from task 3.1), BAR 28, STATUS 24, ROW 24 (ROW_TALL 34 with a picture), MENU_ROW 22 (used from task 2.4), CONTROL 22, ICON_BUTTON 24 wide, FIELD_H 20 (used from task 2.3), ICON 16, BADGE 12 (an icon on a thumbnail corner, `theme::corner_badge`), TOOL_BUTTON 30 in a 38 wide column, FOOTER 30. Buttons, switches and choices take their height from the style (`interact_size`), so a screen gives a button a width at most, never a height.
- The right side is 344 wide in every module, and can be dragged no narrower than 320, where its rows still fit (`size::DOCK_SIDE`). The dock host sets it; a module not on the host yet gets it with its own task.
- INSET 8 from every panel edge; gaps GAP_S 4, GAP_M 8, GAP_L 12; SPLIT 2 (the seam between docks); TAB_UNDERLINE 2 (the orange line on top of the open tab, which takes the colour of what it opens: DOCK for a panel, BAR for a document. A module tab in the top bar is SELECTED, with no line); SELECTED_EDGE 2; tooltips after TOOLTIP_DELAY 0.5 s, none on a control that was just pressed until the pointer leaves it (`theme::steady_tip`); a dock tab never shows a drag hint on hover, its drop preview shows while dragging.
- One panel frame for every panel: crate::ui::dock (PanelSpec: tabs, menu, fold, control rows, body, footer). The dock host draws it; the body fills its frame; the dock moves by dragging its tab.

## Timeline (`ui::timeline`, from the accepted Rig picture)
- Names at the left, a BAR lane per row; the row of what is selected is SELECTED. The ruler counts frames (Cut: minutes and seconds), with dots between the numbers.
- The playhead is the only orange: a line, and its frame on an orange plate on the ruler. A key is light, a selected one has an orange outline. Its shape says how the value moves on: diamond for straight or eased, square for held until the next key, round for a curve with handles.
- The bar above it is the same everywhere: the clip and views at the left; the play buttons, then "Frame 9 of 24 at 24 fps" in the middle; keys, options and zoom at the right.
- Press the ruler to move the playhead, drag a key to move it, drag beside the keys for a selection box, drag the bar at the end of the ruler for the length. The wheel zooms (over the names it scrolls the rows), a double-click on the ruler fits the clip.

## Key caps
- A shortcut in a menu row stands at the right edge, on a button at the end of its label. In code it follows the label after two spaces ("Duplicate  Ctrl+D"); the kit (`theme::btn`, `ui::menu::item`, `icon_text_button`, through `theme::split_keys`) draws it as small key caps, apart from the label (QA-0057). Shortcuts are a modifier, a function key or one letter, digit or punctuation key.
- A key cap is 16 high with a 3 corner and SPACE_S inside, caps SPACE_XS apart, SPACE_L after the label; outlined in its own text colour at alpha 140 (the one exception to one border style: a key looks like a key). Keys that are not all keys ("F12  or  Ctrl+click") stay plain small text. On a button the caps are TEXT_SECONDARY (TEXT_MUTED small text is under 4.5:1 on the fill); in a menu TEXT_MUTED, TEXT_SECONDARY on hover.

## Forge (the engine) must not read as Godot
- Goal: someone who has never seen Godot must not recognise Godot; someone who lives in Unity or Godot finds every habit still works under Kiln's names. Kiln Engine is a general-purpose engine, blank by default; new projects are 2D, 3D or empty with only a scene; genre systems (visual novel, maps, gacha) are optional packages never named on the start page.
- Play and Stop are always visible.
- Habit test: do the muscle memories from Unity and Godot work (keys, mouse, menus, drag and drop)? A missing habit is a bug. Tools on Q W E R T; WASD flies only while the right mouse button is held.
- Identity test: Godot-friendly (Godot's class names, layout logic and habits are welcome) but with Kiln's own look: Kiln's colours by kind used where Godot uses its colours, no Godot icons, no Godot panel re-skinned in a new colour, Godot never named in the UI.

## Redesign system (Fractal, 2026-12-14; all kept modules)
Where this part and "The rules that come first" differ, those win.
Mockups: docs/design/redesign-modules/*.png (13 modules, Home, Shell, Adaptive, States, Access) and docs/design/paint-ui/redesign/*.png (Paint). Plan: docs/design/redesign-modules/PLAN.md. Kept modules: Forge; Paint, Fonts, Brushes, Rig, Ref; Model; Level; Story; Board, Notes, Team, Git Tracker; Code (shown since 2026-12-21, when Forge lost its own editor); Settings. The others are hidden from users for now.

### Look
- Near-black chrome with warm brown tiles and controls ("Furnace", owner's pick 2026-12-27; the earlier charcoal looked grey and pale), its colours and sizes as listed above. Thin seams split docks, never outlines; only what can be pressed has an edge (CONTROL_EDGE).
- Every icon-only button has a tooltip label. Sentence case, units beside numbers.
- One panel frame for every panel (data, drawn by the dock host): 28 px header with tabs, menu and fold; optional 22 px control rows; body rows; 30 px footer. 8 px inset from every panel edge; gaps 4, 8, 12. Icons 16 px, corner badges 12 px (Fractal, 2026-12-17).
- Behaviour rules for every module are in docs/design/paint-ui/redesign/README.md (five control states, tooltips after 500 ms, nothing moves under the pointer, popovers anchored, one toast with Undo, confirm only the irreversible, empty and error states with a fixing button, motion 80 and 120 ms).

### Layout
- The work gets the room; tools take little. Documents are tabs above the module bar. The status bar (`theme::status_bar`) is 24 high in every module, from window edge to window edge, and shows only real facts, each in a fixed place that does not move when a number changes; a message shows there for 5 seconds. One short hint may stand there only while a tool of several steps is on: everything else about a tool is in its tooltip and in F1, never drawn over the work.
- Adaptive (Fractal, 2026-12-17: no fixed layouts per screen size, the room decides): the docks keep the user's own tree at every window size; when the work area would drop under 60% of the width they narrow together towards their least width, then the left side and then the right fold to icon strips whose panels open as floating cards that can be pinned. The height counts too (task 2.6): a dock is never open shorter than its least useful height. In a column too short for every dock, the ones used longest ago fold to their headers and a click on one opens it; a column too short for one dock is an icon strip; top and bottom rows shrink, then fold, to leave the work area 60% of the height, and one the user opens again stays open. None of this changes the saved layout. Tab hides all panels. The layout choice (Follow the window, Docks, Icon strips) is Kiln-wide. Built once in crate::ui::dock::adaptive; saved workspaces in crate::ui::dock::workspace with a switcher in the module bar.
- Layout rules (Fractal, 2026-12-15), checked by `panel_check::paint_layout_rules` at 1366, 1600, 1920 and 2560 px: nothing is ever cut or pushed off screen; left and right margins are equal (`size::INSET`) with no stray gaps; items sit on one centred line; a bar's centre slot is centred in the window when it fits; one type scale for docked chrome (`theme::chrome_scale`: `text::BODY`, `text::SMALL`, `size::CONTROL`); one entry point per feature. Bars and tool columns are built only from `theme::module_bar`, `tool_strip`, `status_bar` and, inside them, `theme::bar` (left, centre, right slots; one line, a bar too narrow for its controls wraps onto a second) and `theme::rail` (equal margins, floating scrollbar), never from bare rows with written margins.
- Size tokens added 2026-12-18 (`theme::size`, cleanup stage 5): `DOCK_TOOLS` (Paint's tool docks at the left and floating, 260 / min 256 / max 420), `NUMBER_W` 74 (a number field), `DROP_WIDE` 500 and `DROP_NARROW` 300 (drop-down panels), `GALLERY_W` 660 (owner, 2026-12-29: the canvas list with pictures), `WINDOW_NARROW_W` 340. A design width for a popover or window goes through `theme::fit_width(ctx, w)`, never wider than the window less a gap each side. Paint modules must not write a new local size const for a width that a token or `fit_width` covers.
- Docks (Fractal, 2026-12-15, drawing-app habit): every panel is a tab in one dock tree per module (`crate::ui::dock::tree`, drawn by `crate::ui::dock::host`). Drag any tab: a window edge makes a new column or row, a dock's tab bar or middle adds it as a tab, its outer quarters split it above, below, left or right, the seam between two docks (at any depth) puts it between them with both kept, an edge's side by the work area adds a column there, anywhere else floats it; its menu does the same and can open it in a window of its own for another screen (closing that window puts it back); the landing spot is outlined while dragging and the panel lands exactly there. Seams resize. Templates and saved workspaces store the same tree.
- Inside a module follow the habits of the apps its users know, with Kiln's identity (links to where things are used in the project, the project palette, Forest-jam style sample content). Never name a real product in the UI, except tools Kiln really integrates (Blender, Ink, GDScript, Godot).

### Shell and Home (M-Home, M-Shell)
- Home (redesign 3.5): a Projects column; "What are you making?"; Pinned row (6 slots, numbers 1 to 6; a pinned module shows only there); More modules tiles; To do cards; Recent files with pictures. Search is the top bar's (Ctrl K) only.
- Everything fits at normal window sizes without scrolling and without a visible scrollbar.
- No module switcher dropdown, no project templates, no big module tiles (Home's tiles are one row high). Modules open from Home, the pinned row, Search (Ctrl K) or the open-module tabs in the top bar (Home first, then one tab per open module with its icon, close on hover).
- Top bar, the same in every module and for every account (`app/shell/tab_strip.rs` and `top_bar.rs`): Kiln (it is Home), ☰ (File, Edit, then the module's menus; a plain icon button, coloured only while open), the open modules' tabs and the project drop-down at the left; what runs the module in the middle (Play in Forge, Run in Code); at the right, in this order, the file's name with a quiet saved state, Undo, Redo, Git, Team, Search (Ctrl K), Settings, Help and Export. Git and Team open Git Tracker and Team: they are modules inside, but they serve the whole project, so they stand here and never on Home (owner, 2026-12-27). Git carries the project's state, Team a person in your colour (the warning colour while nobody is picked). No holes (owner, 2026-12-27): what a screen does not have (Export, Undo, a file) takes no room. From Git's count leftwards the bar may shift; Team, Search, Settings, Help and Export keep their widths. What comes and goes (the team's new work, an update of Kiln) stands left of all that. The version is in Settings > About, and on Home in the file's place. Undo and Redo are also the first rows of Edit in every module (`Tab::edit_items` adds the rest). Unsaved work has one mark: an orange dot after the tab's name, beside the close cross.
- Dialogs name the thing and put the safe choice first. The update toast never blocks (Later, Restart to update).

### Background picture and pattern
- The heat-line pattern with sparks shows, faint, on Home only, behind the whole page: between the tiles and under the headings, with no solid backing behind the page's content (owner, 2026-12-26; replaces "only in the empty areas"). Tiles, cards and the Projects column are opaque and cover it. Never behind windows, menus or work. The picture sits behind see-through chrome (panel backgrounds and the gaps between panels), under a warm tint set by Strength.
- Never draw them where colour or pixels must be exact: colour wheel and sliders, swatches and palettes, canvases, viewports and previews, thumbnails and layer images, text fields and code. Define these areas once in the shared panel system (extend wallpaper::exclude), never per module. A picture behind the colour wheel caused visible lines.
- How it is built (step 2): the shell paints the window's back, the picture (alpha set by Strength: the tint) on the background layer before any panel; while it shows, chrome surfaces (`theme::chrome`: docks, panel headers, gaps; `theme::back_fill` for the back) are see-through at CHROME_ALPHA, otherwise exact. Floating windows, menus, controls and fields stay opaque. Solid areas: `wallpaper::solid(ui, rect, Solid::..)` before drawing (an opaque backing now, cut out of the picture from the next frame); `wallpaper::exclude(rect)` for canvases and views that paint themselves opaque.
- Keep every Look control (strength, per-module pick, random pool, adult toggle, heat lines, pattern strength, motion, sparks, reset). Settings shows the list as "Where the picture never shows".

### States and accessibility (M-States, M-Access)
- Every list and canvas has an empty state with one clear action; loading shows skeleton rows or a progress bar; errors say what happened with Try again and details; offline says online extras are off and everything else works; a missing file offers Relink.
- Text roles pass AA (4.5:1) on every panel colour, selected row included. UI scale 90 to 150%. Keyboard focus is a 2 px ring on every control, row, field and tab; Tab order follows reading order.
