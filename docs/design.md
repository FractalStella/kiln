# Design

## Two scopes (Fractal, 2026-12-11)
- Global scope: everything outside a module (Home, the shell, Settings, the shared library, messages). Kiln's own rules below apply as written.
- Module scope: inside a module, the habits of the apps that module's people already use come first. Someone who paints expects what painting apps do, someone who models expects what modelling apps do. Kiln has specialists coming from those apps, one per module, so when a rule below would make a module feel foreign to them, the field's standard wins inside that module. Write the exception in the module's note (docs/modules/<Name>.md) so it is a choice, not an accident.
- Before following or adding a rule, ask how it affects a specialist using that module.

- Icons stand on their own next to their label, in their group's colour (no tinted box behind them).
- Surfaces are one flat colour (no gradients, gloss or glow). Depth comes only from a soft shadow under cards and a lit top edge. Only what is active or selected stands out.
- Not: grey, navy, flat generic cards, gradients, gloss, intro animations, cartoon art.
- Show only real information: every number or stat comes from the user's work, never decoration.

- Each module's layout fits its job, modelled on the app people already use for it, so users know where to click without being told.
- The work gets the room: the scene, game or document fills the screen; tools take as little space as they can.
- Panels (inspector, library, output) are docks: they can be opened, moved, floated and hidden, and open at their smallest useful size.
- Popups where the field's standard apps use them: making a new file (New canvas), import and export options, settings, confirmations, tooltips. A module, a tool panel, a list to work in or a document is never a popup: it is a tab, a window, a dock or a full screen, and stays that way between versions.
- Every change can be undone with Ctrl+Z, in every module. A delete that cannot be undone (a file on disk) asks first.
- One Ctrl+Z undoes one step the user saw happen, never several at once or something invisible (a selection, a scroll); if the change is off-screen, the view moves to show it.
- Nothing happens unasked: no sound starts, no window opens and no dialog appears unless the user did something to cause it.
- The project handles the in-between steps: Kiln knows where sources, exports and assets go, and files them there itself. It asks only when the answer matters to the person (where a finished export goes), never what the project already decides.
- The current project is the world: recent files, git, search and lists show this project only, unless the user asks for more (the shared library is the exception).
- Kiln only replaces files it made itself; it never overwrites a file the user made or changed without asking.
- Fewer boxes: inside a panel, separate areas with a margin and a slightly different shade, not outlines. At most one border style; never a box inside a box. Margins are inside panels; between docks there is no gap (next rule).
- Docked panels (tool column, bars, side panels) touch the window edges and each other with no gap: vertical panels run from top to bottom, horizontal ones from left to right, and they resize together when one changes. Each is split from its neighbours by a dark WINDOW_GAP gap, never an outline, with an inner margin so nothing sits on the edge (`theme::dock`, `theme::dock_bar`, `theme::flush_dock` under a panel frame; Redesign system 2026-12-14). Floating cards keep their space and shadow. (Fractal, 2026-12-10, QA-0007; 2026-12-11.)
- Text sizes, one per role:
  - Small, 11: secondary details (shortcut keys, hints, metadata).
  - Body, 13: most text (buttons, labels, lists).
  - Heading, 16: headings inside panels and cards, and the question on a start screen.
  - Icon, 16: symbols drawn as text that act as icons (+, −, ▶).
  - Title, 22: screen titles and full-page section titles.
  - Display, 28: large headings, rare (the home page).
  In code: `theme::text::SMALL`, `BODY`, `HEADING`, `TITLE`, `DISPLAY`, `ICON`, never a written number.
  Labels in sentence case; no small spaced-out capital letters for section titles.
- Every control's name says what it does and to what ("Apply to layer", not "Apply"; "Delete 12 files", not "Clean up"). An icon-only button always has a tooltip.
- One way to do each action: no two buttons for the same thing in different places.
- Each module has one main action (Export, Record, Render...), at the right of its top bar; everything about it sits behind that button.
- Module top bar: mode and document name on the left; main action then a few others on the right; rarely used actions in a ⋯ menu.
- Show only what applies now: tools for the current mode, properties for the current selection.
- Titles, buttons and labels use sentence case ("Add a module", not "Add A Module").
- Little text on screen: no line that repeats a heading or sells a feature; a needed instruction is one short sentence.
- Every input says what it expects: a unit next to numbers (px, s, %), and a greyed example inside empty text fields (e.g. "player_jump").
- A button's tooltip says what it does and its keys ("Pencil (B)"), built from the tab's action (`Action::tooltip`); an explanation of a tool goes there too, not in a help text. F1 lists, for each open tab, its name, its description and the keys and mouse gestures of its actions, all generated, so they cannot drift. A concept bigger than one button goes in the module's docs note.
- Everything lines up: one grid per screen, columns aligned to the left, no mix of alignments (for example the Home wall, and the rows in Settings).
- Kiln's look comes from its forge theme (warm dark colours, the ember accent, moving heat lines) and the wallpaper, which dims behind panels. Colours come from the palette below.
- Animations are quiet and never make you wait.
- Decoration (heat lines, wallpaper, sparks) never slows the work: it is cheap to draw, drawn after the real content each frame, and skipped when the frame is already late or the window is not focused.
- An error says what failed, where, and what to do next; clicking it opens that place.
- Anything slower than a moment shows progress, and the screen stays usable meanwhile.
- After a big action (import, export), the next step is on screen.
- Status stays true: nothing claims done or pending when it isn't. A module or game package that has not been through the rework yet (`Module::reworked`, `"reworked"` in kiln_plugin.json) has a small red corner on its card (`theme::not_reworked_corner`), with no text: on the Add-a-module list and Forge's package cards, not on Home's tiles (owner, QA-0047: a corner on every tile looked bad).
- An empty screen says what to do next, with the button for it.
- Icons and colour over plain lists of text: every action that can have an icon gets one, and related things share a colour. On/off settings are toggles. One filled main-action button per screen.
- Saving: new work saves into the project. "Save to library" puts a copy in the shared library, which any project can reuse and which stays when a project is deleted. The library never keeps two copies of the same thing. As few file dialogs as possible.


## Shortcuts
A module may list its keys as `ui::actions::Action`s so the user can change them (Paint: More > Keyboard shortcuts, `ui/shortcuts_window.rs`); choices are saved Kiln-wide in shortcuts.json by `ui/keymap.rs`, whose `RESERVED` list is the fixed keys below plus the shell's. Tooltips, menu labels and F1 read keys from `ui::keymap`, never hard-code them.
There is no single shortcut table for all of Kiln: each module maps its keys like the standard apps of its field (module scope, above). Only these keys mean the same in every module (plus the shell's own: Ctrl+K command palette, Ctrl+, settings, Ctrl+Shift+M messages, Ctrl+Shift+D developer overlay):

| Keys | Does |
|---|---|
| Ctrl+Z / Ctrl+Y (also Ctrl+Shift+Z) | Undo / redo |
| Ctrl+S / Ctrl+Shift+S | Save / save as |
| Ctrl+O | Open |
| Ctrl+C / Ctrl+X / Ctrl+V | Copy / cut / paste |
| F1 | Help for this module |

Defaults for a module whose field has no stronger habit (a module follows its field instead when it differs, and says so in its note):

| Keys | Usual meaning | Example of a module that differs |
|---|---|---|
| Ctrl+N | New file | Paint: a new canvas in the open project, as painting apps do (`Tab::claims_new_key`) |
| Ctrl+D | Duplicate | Paint: deselect, as in painting apps |
| Ctrl+A | Select all | A 3D module may add things, as modelling apps do |
| Ctrl+F | Find | |
| Delete | Delete the selection | |
| F2 | Rename | |
| Esc | Cancel, or clear the selection | |
| Shift while dragging | Constrain (straight lines, keep proportions) | |

## Colours
Chrome roles follow 'Redesign system' at the end of this file (step 1 of docs/design/redesign-modules/PLAN.md, landed 2026-12-14); the group, state and axis colours below are unchanged.
Every colour in Kiln is one of these roles; code uses the role's name, never a raw colour (docs/coding.md).

Contrast: every text role passes AA (4.5:1) on every chrome surface, the selected row included, and the ember is over 4.5:1 on all of them (tests/unit/ui/theme/contrast_tests.rs). The label on ACCENT_FILL (#b84000) passes too (4.7:1).

Chrome surfaces, darkest to lightest (quiet warm charcoal; replaced the old SURFACE_SUNKEN, SURFACE, SURFACE_RAISED, SURFACE_SELECTED and BORDER on 2026-12-14):
- WINDOW_GAP #080606: the dark 1 to 3 px gap that splits docks; never an outline
- FIELD #0f0c0b: text fields, meters, inputs
- BACKGROUND #120f0e: the window's back, the work area around a canvas
- PANEL_HEADER #151110: a panel header (tabs, menu, fold)
- DOCK #1a1614: docks, panels, cards, floating windows
- CONTROL #241e1b: a control at rest (no outline: a control is found by its fill)
- SEPARATOR #2a221e: thin lines inside a panel; never around a control
- HOVER #2e2622: a hovered control or row
- SELECTED #2f2723: a pressed control, and a selected row with a 2 px TEXT_SECONDARY edge on its left

Text:
- TEXT #f3ebe4: main text
- TEXT_SECONDARY #c9bbb0: secondary text, the selected-row edge
- TEXT_MUTED #a39385: hints, dim labels, units and keys

Accents:
- ACCENT #ff7a2e: the ember orange, only for what is current (active tab underline, active tool, playhead, selected key)
- ACCENT_FILL #b84000: the one filled main action per screen, at the right of the module bar
- DECORATION #e8b65e: small details only: outlines, ornaments (the old gold)

States:
- DANGER #f14d4c: errors
- WARNING #f0b840: warnings
- SUCCESS #88c868: done
- INFO #3fc4b2: information
- PLAY #4a803e: Play
- STOP #a63e30: Stop

Groups (one colour per kind of thing: node families, file types; same brightness so none looks more important):
- GROUP_1 #ed8b8b, GROUP_2 #df9a53, GROUP_3 #afb151, GROUP_4 #6fc082, GROUP_5 #25c2c2, GROUP_6 #5cb4ef, GROUP_7 #a3a0f3, GROUP_8 #d58ecf

3D axes (red, green, blue, as in other 3D tools):
- AXIS_X #eb4e42, AXIS_Y #6ecd50, AXIS_Z #508cf5

A printed page (Scribe's paper, the vector page):
- PAPER #fdfbf7, PAPER_TEXT #1c1816

Transparency: `theme::a(ROLE, alpha)`. An image drawn with its own colours uses the tint `NO_TINT`. Pictures (the loading flame, the Hearth bricks, the badges of the apps brushes come from) and the user-chosen code themes Calm and High contrast keep their own colours, marked `// not a role: <picture|code theme>` on the line above their `const`, or at the end of the line; nothing else may write a colour (the `every_colour_is_a_role` test checks it).

## Spacing (proposal, to review)
Every gap comes from this scale, by name; nothing in between.

- SPACE_XS 2: an icon and its label
- SPACE_S 4: items in a row (buttons in a toolbar)
- SPACE_M 8: rows in a list, fields in a form
- SPACE_L 16: between groups, inside panels and cards
- SPACE_XL 24: between sections of a screen
- BORDER_WIDTH 1: the one border width
- Thin slider (docks): a 3 px track, SPACE_XS under the row, filled TEXT_SECONDARY (docks and the Adjust windows; the filled bar stays in tool bars; Left and Right step the bar under the pointer).

## Sizes (theme::size, Redesign system)
- HEADER 28 (panel header), ROW 30 (body row; ROW_TALL 34 with a thumbnail), CONTROL 22 (control rows and their controls), ICON 16, BADGE 12 (an icon on a thumbnail corner, `theme::corner_badge`), TOOL_BUTTON 32, FOOTER 30.
- INSET 8 from every panel edge; gaps GAP_S 4, GAP_M 8, GAP_L 12; SPLIT 2 (the dark gap between docks); TAB_UNDERLINE 2; SELECTED_EDGE 2; tooltips after TOOLTIP_DELAY 0.5 s.
- Text: text::PANEL 12 for panel tabs, body rows and values; SMALL 11 for units and keys.
- One panel frame for every panel: crate::ui::dock (PanelSpec: tabs, menu, fold, control rows, body, footer). The dock host draws it; the body fills its frame; the dock moves by dragging its tab.

## Key caps
- A shortcut shown on a button or menu entry goes at the end of its label after two spaces ("Duplicate  Ctrl+D", "Search  Ctrl+K"); the kit (`theme::btn`, `menu_item`, `icon_text_button`, through `theme::split_keys`) draws it as small key caps, apart from the label (QA-0057). Shortcuts are a modifier, a function key or one letter, digit or punctuation key.
- A key cap is 16 high with a 3 corner and SPACE_S inside, caps SPACE_XS apart, SPACE_L after the label; outlined in its own text colour at alpha 140 (the one exception to one border style: a key looks like a key). Keys that are not all keys ("F12  or  Ctrl+click") stay plain small text. On a button the caps are TEXT_SECONDARY (TEXT_MUTED small text is under 4.5:1 on the fill); in a menu TEXT_MUTED, TEXT_SECONDARY on hover.

## Forge (the engine) must not read as Godot
- Goal: someone who has never seen Godot must not recognise Godot; someone who lives in Unity or Godot finds every habit still works under Kiln's names. Kiln Engine is a general-purpose engine, blank by default; new projects are 2D, 3D or empty with only a scene; genre systems (visual novel, maps, gacha) are optional packages never named on the start page.
- Play and Stop are always visible.
- Habit test: do the muscle memories from Unity and Godot work (keys, mouse, menus, drag and drop)? A missing habit is a bug. Tools on Q W E R T; WASD flies only while the right mouse button is held.
- Identity test: Godot-friendly (Godot's class names, layout logic and habits are welcome) but with Kiln's own look: Kiln's colour roles (primary, secondary, ...) used where Godot uses its colours (for example one colour per node family), no Godot icons, no Godot panel re-skinned in a new colour, Godot never named in the UI.

## Redesign system (Fractal, 2026-12-14; all kept modules)
Mockups: docs/design/redesign-modules/*.png (13 modules, Home, Shell, Adaptive, States, Access) and docs/design/paint-ui/redesign/*.png (Paint). Plan: docs/design/redesign-modules/PLAN.md. Kept modules: Forge; Paint, Fonts, Brushes, Rig, Ref; Model; Level; Story; Board, Notes, Team, Git Tracker; Code (shown since 2026-12-21, when Forge lost its own editor); Settings. The others are hidden from users for now.

### Look
- Quiet warm charcoal chrome. Surfaces: window gap #080606, back #120f0e, dock #1a1614, header #151110, field #0f0c0b, control #241e1b, hover #2e2622, line #2a221e, selected #2f2723. Text: #f3ebe4, #c9bbb0, #a39385. Dark 1 to 3 px gaps split docks, never outlines.
- Ember orange #ff7a2e only marks what is current (active tab underline, active tool, playhead, selected key). One filled main action per screen in #b84000 at the right of the module bar. Selected rows: selected fill plus a 2 px edge in the secondary text colour.
- Icons over text, each in its group colour; related things share a colour. Every icon-only button has a tooltip label. Sentence case, units beside numbers, 11 px for units and keys.
- One panel frame for every panel (data, drawn by the dock host): 28 px header with tabs, menu and fold; optional 22 px control rows; 30 to 34 px body rows; 30 px footer. 12 px body text. 8 px inset from every panel edge; gaps 4, 8, 12. Icons 16 px, corner badges 12 px (Fractal, 2026-12-17).
- Behaviour rules for every module are in docs/design/paint-ui/redesign/README.md (five control states, tooltips after 500 ms, nothing moves under the pointer, popovers anchored, one toast with Undo, confirm only the irreversible, empty and error states with a fixing button, motion 80 and 120 ms).

### Layout
- The work gets the room; tools take little. Module bar: document or project name left, a few actions, the main action right, rare actions in a menu. Status bar shows only real facts.
- Adaptive (Fractal, 2026-12-17: no fixed layouts per screen size, the room decides): the docks keep the user's own tree at every window size; when the work area would drop under 60% of the width they narrow together towards their least width, then the left side and then the right fold to icon strips whose panels open as floating cards that can be pinned; Tab hides all panels. The layout choice (Follow the window, Docks, Icon strips) is Kiln-wide. Built once in crate::ui::dock::adaptive; saved workspaces in crate::ui::dock::workspace with a switcher in the module bar.
- Layout rules (Fractal, 2026-12-15), checked by `panel_check::paint_layout_rules` at 1366, 1600, 1920 and 2560 px: nothing is ever cut or pushed off screen; left and right margins are equal (`size::INSET`) with no stray gaps; items sit on one centred line; a bar's centre slot is centred in the window when it fits; one type scale for docked chrome (`theme::chrome_scale`: `text::PANEL`, `text::SMALL`, `size::CONTROL`); one entry point per feature. Bars and tool columns are built only from `theme::bar` (left, centre, right slots; wraps instead of cutting) and `theme::rail` (equal margins, floating scrollbar), never from bare rows with written margins.
- Size tokens added 2026-12-18 (`theme::size`, cleanup stage 5): `DOCK_TOOLS` (Paint's tool docks 260 / min 256 / max 420), `NUMBER_W` 74 (a number field), `DROP_WIDE` 500 and `DROP_NARROW` 300 (drop-down panels), `GALLERY_W` 472, `WINDOW_NARROW_W` 340. A design width for a popover or window goes through `theme::fit_width(ctx, w)`, never wider than the window less a gap each side. Paint modules must not write a new local size const for a width that a token or `fit_width` covers.
- Docks (Fractal, 2026-12-15, drawing-app habit): every panel is a tab in one dock tree per module (`crate::ui::dock::tree`, drawn by `crate::ui::dock::host`). Drag any tab: a window edge makes a new column or row, a dock's tab bar or middle adds it as a tab, its outer quarters split it above, below, left or right, the seam between two docks (at any depth) puts it between them with both kept, an edge's side by the work area adds a column there, anywhere else floats it; the landing spot is outlined while dragging and the panel lands exactly there. Seams resize. Templates and saved workspaces store the same tree.
- Inside a module follow the habits of the apps its users know, with Kiln's identity (links to where things are used in the project, the project palette, Forest-jam style sample content). Never name a real product in the UI, except tools Kiln really integrates (Blender, Ink, GDScript, Godot).

### Shell and Home (M-Home, M-Shell)
- Home keeps today's structure: header "What are you making?" with a find field; Project dropdown, "New to making games?", Clone from GitHub (optional, needs a network), Git Tracker shortcut; Pinned row (6 slots, numbers 1 to 6, "drag a module here"); Recent files with thumbnails; Arrange modules; compact grouped module columns (Art, Planning, 3D with Levels, Writing with Forge, Kiln) with only the kept modules.
- Everything fits at normal window sizes without scrolling and without a visible scrollbar.
- No module switcher dropdown, no project templates, no big module tiles. Modules open from Home, the pinned row, Search (Ctrl K) or the open-module tabs in the top bar (Home first, then one tab per open module with its group dot, close on hover).
- Top bar: Kiln and tabs left; Search Ctrl K, username, Settings, Help and version / update status right (icons only under 1200 px).
- Dialogs name the thing and put the safe choice first. The update toast never blocks (Later, Restart to update).

### Background picture and pattern
- The picture and the heat-line pattern with sparks sit behind see-through chrome (panel backgrounds and the gaps between panels), under a warm tint set by Strength.
- Never draw them where colour or pixels must be exact: colour wheel and sliders, swatches and palettes, canvases, viewports and previews, thumbnails and layer images, text fields and code. Define these areas once in the shared panel system (extend wallpaper::exclude), never per module. A picture behind the colour wheel caused visible lines.
- How it is built (step 2): the shell paints the window's back, the picture (alpha set by Strength: the tint) and the pattern on the background layer before any panel; while either shows, chrome surfaces (`theme::chrome`: docks, panel headers, gaps; `theme::back_fill` for the back) are see-through at CHROME_ALPHA, otherwise exact. Floating windows, menus, controls and fields stay opaque. Solid areas: `wallpaper::solid(ui, rect, Solid::..)` before drawing (an opaque backing now, cut out of the picture and pattern from the next frame); `wallpaper::exclude(rect)` for canvases and views that paint themselves opaque.
- Keep every Look control (strength, per-module pick, random pool, adult toggle, heat lines, pattern strength, motion, sparks, reset). Settings shows the list as "Where the picture never shows".

### States and accessibility (M-States, M-Access)
- Every list and canvas has an empty state with one clear action; loading shows skeleton rows or a progress bar; errors say what happened with Try again and details; offline says online extras are off and everything else works; a missing file offers Relink.
- Text roles pass AA (4.5:1) on every panel colour, selected row included. UI scale 90 to 150%. Keyboard focus is a 2 px ring on every control, row, field and tab; Tab order follows reading order.
