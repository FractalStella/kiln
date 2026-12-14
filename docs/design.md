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
- Docked panels (tool column, bars, side panels) touch the window edges and each other with no gap: vertical panels run from top to bottom, horizontal ones from left to right, and they resize together when one changes. Each is outlined with the one border (BORDER), with an inner margin so nothing sits on the edge (`theme::dock`, `theme::dock_bar`). Floating cards keep their space and shadow. (Fractal, 2026-12-10, QA-0007; 2026-12-11.)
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
| Ctrl+D | Duplicate | Paint: deselect, as in painting apps |
| Ctrl+A | Select all | A 3D module may add things, as modelling apps do |
| Ctrl+F | Find | |
| Delete | Delete the selection | |
| F2 | Rename | |
| Esc | Cancel, or clear the selection | |
| Shift while dragging | Constrain (straight lines, keep proportions) | |

## Colours
Every colour in Kiln is one of these roles; code uses the role's name, never a raw colour (docs/coding.md). Approved 2026-12-09.

Contrast: every group colour is at least 7:1 on SURFACE. Three pairs are under 4.5:1 on purpose (the owner's raised-contrast decision, QA-0018): light text on ACCENT_FILL (4.1:1), TEXT_MUTED on SURFACE_RAISED (4.1:1) and TEXT_MUTED on SURFACE_SELECTED (3.5:1). Keep text on them short and not small.

Surfaces, darkest to lightest (warm, like coal and copper):
- BACKGROUND #0c0605: the window's back
- SURFACE_SUNKEN #110b09: inputs, meters
- SURFACE #160f0d: panels, cards
- SURFACE_RAISED #6a3425: buttons and anything on top, at rest
- SURFACE_SELECTED #7a3c2a: a hovered or pressed button, and the background of a selected card. It is only a slight lift over SURFACE_RAISED, so a selection is marked by the ACCENT edge or bar, not by this shade (Fractal, 2026-12-11).
- BORDER #a8714f: the one border style (3:1 or more on SURFACE: QA-0018)

Text:
- TEXT #fff4e8: main text
- TEXT_SECONDARY #e0d0c2: secondary text
- TEXT_MUTED #b8a396: hints, dim labels

Accents:
- ACCENT #ff7a2e: the main accent: selection, focus (the ember orange)
- ACCENT_FILL #d44a00: the one filled main-action button per screen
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

## Key caps
- A shortcut shown on a button or menu entry goes at the end of its label after two spaces ("Duplicate  Ctrl+D", "Search  Ctrl+K"); the kit (`theme::btn`, `menu_item`, `icon_text_button`, through `theme::split_keys`) draws it as small key caps, apart from the label (QA-0057). Shortcuts are a modifier, a function key or one letter, digit or punctuation key.
- A key cap is 16 high with a 3 corner and SPACE_S inside, caps SPACE_XS apart, SPACE_L after the label; outlined in its own text colour at alpha 140 (the one exception to one border style: a key looks like a key). Keys that are not all keys ("F12  or  Ctrl+click") stay plain small text. On a button the caps are TEXT_SECONDARY (TEXT_MUTED small text is under 4.5:1 on the fill); in a menu TEXT_MUTED, TEXT_SECONDARY on hover.

## Forge (the engine) must not read as Godot
- Goal: someone who has never seen Godot must not recognise Godot; someone who lives in Unity or Godot finds every habit still works under Kiln's names. Kiln Engine is a general-purpose engine, blank by default; new projects are 2D, 3D or empty with only a scene; genre systems (visual novel, maps, gacha) are optional packages never named on the start page.
- Play and Stop are always visible.
- Habit test: do the muscle memories from Unity and Godot work (keys, mouse, menus, drag and drop)? A missing habit is a bug. Tools on Q W E R T; WASD flies only while the right mouse button is held.
- Identity test: Godot-friendly (Godot's class names, layout logic and habits are welcome) but with Kiln's own look: Kiln's colour roles (primary, secondary, ...) used where Godot uses its colours (for example one colour per node family), no Godot icons, no Godot panel re-skinned in a new colour, Godot never named in the UI.

## Background picture (redesign)
- The picture sits behind see-through panel chrome (panel backgrounds and the gaps between panels), under a warm tint set by Strength.
- Never draw it where colour or pixels must be exact: colour wheel and sliders, swatches and palettes, canvases, viewports and previews, thumbnails and layer images, text fields and code. Define these areas once in the shared panel system (the existing wallpaper::exclude), not per module. A picture behind the colour wheel causes visible lines.
- Shown on the Settings board ("Where the picture never shows"). Keep the existing Look controls (strength, per-module pick, random pool, adult toggle, heat lines, motion, sparks, reset).
