# Forge, its Godot look, and the 67 earlier shots: review

Findings only, no code changed. Forge shots: `ui-audit/forge-2026-12-22/` (retaken 22 Dec on beta 27, which is `release` after PR 250; Forge is unchanged since). Other shots: `ui-audit/shots/` (67).

**Read this first**
- Every FG and GL finding was checked against the new shots. **Open** = still there. **Changed** = partly fixed or different now. **Gone** = fixed. Shot names are files in `forge-2026-12-22/`.
- None of FG-01 to FG-44 or GL-01 to GL-12 is fully gone. Changed: FG-13, FG-15, FG-27, FG-30, GL-08. PR 250 removed the items in "Removed by PR 250".
- New findings are FG-45 to FG-58 (section 13), including the request to note windows that change size (FG-51, with FG-10).
- Code pointers come from the earlier review and were not re-traced.
- Not covered: Windows, a controller, and a game with real content (the sample is an empty 3D project).
- `shots/` findings (other modules) are unchanged from the earlier review.
- `shots/` files are v0.32.0, the version still on `release`. Their findings are from the picture unless a file is named. Status there is Likely.
- 20 modules are hidden in the release (`HIDDEN`, src/app/suite.rs:501). Their findings are marked *(hidden)* and can wait.
- Checked against `user-feedback.md`. "Pt n" is a point of the user's 13-point list (21 Dec).
- F = `src/modules/forge/tabs/forge`

## 1. The five causes behind most findings

1. **One colour setting paints every chosen row orange.** `src/ui/theme.rs:272` sets `selection.bg_fill = ACCENT_FILL`, and `kit::selectable_label` / `selectable_value` / `Button::selectable` use it. The design guide says a selected row is the SELECTED fill with a 2 px edge. Fix it in the kit once and FG-01, FG-20, and most orange rows in Story, Notes, Particles, Tiles, Cut, UI, Rooms, Scenes and Texture change together. Text selection shares this setting, so it needs its own value.
2. **Forge has its own docks** (`F/core/docking.rs`, 901 lines) while Paint uses the shared `ui::dock::host`.
3. **Forge has about 40 stock `egui::Window`s.** None use `theme::dialog_window`. Titles, close buttons, button sides and positions all differ.
4. **Old modules were never moved to docks and bars.** They show outlined boxes, text buttons and symbols from the font.
5. **Icons fall back.** T, circle, folder, tick and × are used for unrelated actions.

## 2. Forge: bugs

### FG-01 · High · Forge · Orange means six different things
- Shot: 07-stage.png, 20-parts-menu.png, 45-windows-menu.png, 29b-view-language.png
- Wrong: filled orange marks the main action, the open tab, the current tool, a switched-on option, a chosen row and a hovered row. Six filled orange buttons on the Stage at once. In 57 two menu rows look chosen.
- Fix: cause 1. Then one filled button per screen (Play). `+ Node` and New script become quiet buttons. Chosen tool: tinted icon with outline, like Paint's rail.
- Status: Open. Still six or more filled orange controls on the Scene view; menus use orange rows for on, hover and chosen. Code: theme.rs:272, stage_overlay.rs rail fills ACCENT_FILL.

### FG-02 · High · Forge · Ctrl+O shows a wrong message
- Shot: 17-ctrl-o.png
- Wrong: it says "This module keeps its data by itself: there are no files to open". Forge's own help lists Ctrl+O as "Open a scene". The message also covers the New script button.
- Fix: the shell passes Ctrl+O to the module when it has its own open action. Move the message away from controls.
- Status: Open. Same message, over the New script button. Code: src/app/shell.rs:744, F/core/help.rs.

### FG-03 · High · Forge · Help window does not fit the screen
- Shot: 11-help-and-shortcuts.png, 12-help-scrolled.png
- Wrong: taller than 1080 px and does not scroll, so the last shortcuts cannot be read. Its title sits over the top bar and menu button. 12 is identical to 11 after scrolling.
- Fix: replace with Paint's `ShortcutsWindow` (searchable, scrolls), fed by Forge's action list.
- Status: Open. Now opened by Help and shortcuts but still titled "Stage help", still off the screen, the wheel does nothing. Code: F/core/help.rs:44, also in tasks.md.

### FG-04 · High · Forge · Changes tab hides its commit button
- Shot: 35-changes.png
- Wrong: the button is cut off, there are two scrollbars inside each other, and 3 of 8 files show.
- Fix: pin the message and button at the bottom, one scrolling list above. If the space is too small, place them side by side.
- Status: Open. Commit button cut at the bottom edge at 1920x1080.

### FG-05 · High · Forge · The 3D view is squeezed on small screens
- Shot: 54-laptop-1366.png, 55-narrow-1024.png
- Wrong: at 1366×768 the view is about 755×300, a fifth of the window. At 1024×700 it is about 445×295 and the buttons cover a third of it. Docks keep their width. The menu folds to "Menu" though half the bar is free.
- Fix: the shared dock host with its adaptive rules (`ui::dock::adaptive`): fold docks to icon strips, close the bottom dock first.
- Status: Open. View about 760x300 at 1366x768; at 1024x700 the view bar controls cover each other (FG-48).

### FG-06 · Medium · Forge · Tooltip covers the tabs you are about to click
- Shot: 30-links.png, 31-animate.png, 32-tiles.png, 33-audio.png, 34-output.png
- Wrong: "Drag to move this panel…" stays over the sub-tabs, headers and values.
- Fix: show it only on the drag handle, after the normal delay, and place it away from the dock's contents.
- Status: Open. "Drag to move X" appears right after clicking a tab. Code: F/core/docking.rs:640.

### FG-07 · Medium · Forge · Create new node points the wrong way
- Shot: 22-add-node.png
- Wrong: it says "Pick a node on the left" but the list is on the right.
- Fix: "Pick a node, or search". See GL-01 for the whole window.
- Status: Open. Text is unchanged. Code: F/assets/add_part.rs:323.

### FG-08 · Medium · Forge · The scene list offers the open scene itself
- Shot: 23-parts-link.png
- Wrong: you can choose to place `main.tscn` inside `main.tscn`.
- Fix: leave out the open scene and any scene that contains it, or grey them with the reason.
- Status: Open. main.tscn still offered inside itself. Code: panels.rs:816 passes every file.

### FG-09 · Medium · Forge · Shortcuts list is cut to three letters
- Shot: 46-editor-settings-shortcuts.png, 48-keys-and-navigation.png
- Wrong: names read "Sel…", "Mo…", "Rot…" with 300 px free beside them. The list is read-only and sends you to another window.
- Fix: remove this page. Keep one shortcuts window.
- Status: Open. Names still "Sel…", "Mo…". The page still only sends you to a second window.

### FG-10 · Medium · Forge · Editor settings window jumps in size
- Shot: 46-editor-settings-shortcuts.png, 46b-after-shortcuts-back-to-autosave.png
- Wrong: it grows from 420 to 807 px on Shortcuts and stays tall with two settings on the next page.
- Fix: fixed height with scrolling content. The shared settings page solves this.
- Status: Open. Confirmed: after Shortcuts the window stays tall on Autosave, which has one setting.

### FG-11 · Medium · Forge · GDScript chip looks like a button and does nothing
- Shot: 41-gdscript-chip.png, 50-script-editor.png
- Fix: draw it as plain text, or make it filter the list.
- Status: Open. Click does nothing. A second chip, Ember, appears once a .kn script exists.

### FG-12 · Medium · Forge · Empty text fields are invisible
- Shot: 434-game-settings-tab4.png, 43-game-settings.png
- Wrong: an empty field has almost no fill, so there is nothing to click.
- Fix: field fill from the kit, plus a hint. Check the FIELD colour on dock surfaces across Kiln.
- Status: Open. The 32 layer name fields are completely invisible.

### FG-13 · Medium · Forge · Empty camera preview covers a quarter of the view
- Shot: 58-camera-selected.png
- Wrong: only an orange frame, no picture and no label.
- Fix: do not draw it until there is a picture. Name the camera.
- Status: Changed. Now a corner preview, but it is still an empty orange frame with no picture or label.

### FG-14 · Medium · Forge · Same engine error fills the Output
- Shot: 34-output.png, 52-play.png
- Wrong: raw engine text (`Condition "status < 0" is true. Returning: ERR_CANT_OPEN`) repeated many times.
- Fix: group repeats with a count. Put a plain sentence first and the raw text under "Details".
- Status: Open. Repeats are not grouped. The audio warning itself comes from the test container.

### FG-15 · Low · Forge · Small layout slips
- Shot: 05-forge-3d.png, 06-forge-main.png, 42-ship.png, 10-menu-project.png, 11-help-and-shortcuts.png, 07-stage.png
- Perspective sits 3 px high in its pill (07). Gone probably, the pill was rebuilt.
- New project: the name "In…" button is unclear, and 05 says "Goes in Demo/Demo" (01b, 05).
- Forge home: right column ends at x 1906, the card above at 1897 (06).
- Ship: Back button touches the window edge, the page starts at 16 (42).
- Budget: every bar says 1 KB but the bars differ in length (42).
- Home says "main main" (06).
- Project menu starts with a stray line (10-menu-project).
- Help lists F twice (11).
- Sun gizmo lines poke out at the top of the view (07).
- Status: Changed. Gone: the Perspective pill offset. Still there: "In…", "Demo/Demo", right column edge, Back button at the edge, Budget bars, "main main", stray line atop the Project menu, F listed twice, gizmo lines at the top of the view (also over the 2D/3D pill).

## 3. Forge: lack of uniformity

### FG-20 · High · Forge · Docks are not Kiln's docks
- Shot: 07-stage.png, 20-parts-menu.png, 37-bottom-menu.png
- Wrong: different header, different menu (8 rows of text, orange current choice, "Hide (Editor › Windows brings it back)"). Paint has 5 short rows with icons.
- Fix: move Forge to `ui::dock::host`. The menu, floating, folding and workspaces then come for free.
- Status: Open. Same 8-row menu. Code: docking.rs:800; tasks.md has it last in line, I would move it first.

### FG-21 · High · Forge · Windows look like another program
- Shot: 11-help-and-shortcuts.png, 14-f1.png, 18-ctrl-n.png, 22-add-node.png, 23-parts-link.png, 44-editor-settings.png, 48-keys-and-navigation.png
- Wrong: some have a collapse triangle, some a ×, some neither. Buttons left or right. Some centred, one over the tabs. The orange line pattern shows through 00-new-project.
- Fix: one `theme::dialog_window` for all: × at right, buttons bottom right with the main one last, solid background, Esc closes.
- Status: Open.

### FG-22 · High · Forge · Menus mix four styles
- Shot: 10-menu-*.png, 25-node-context.png
- Wrong: labels start at three different x positions in one menu. Keys as plain text here, as key caps in Paint. Two arrow shapes. Title Case and sentence case mixed.
- Fix: every row through `theme::menu_item_icon` / `sub_menu`, with an always-reserved icon column and key caps at the right.
- Status: Open. File menu now has key caps on one row only (Quick open), plain key text on the rest, and > and ▸ arrows together. Code: menubar.rs still uses `Button::shortcut_text` beside `menu_item`.

### FG-23 · Medium · Forge · Icons that say something else
- Shot: 03-home.png, 10-menu-file.png, 10-menu-editor.png, 31-animate.png, 36-files-more.png, 40-code.png, 44-editor-settings.png
- T (text) for scripts, Format, indentation and line number (06, 24, 50, 51)
- Folder for Go to the Stage (40) and Open Board (03)
- Circle, the fallback, for Outline, Asset library, Build only and Upgrade project files (36, 43, 45, 50)
- Tick for Save, × for Clear, Reopen and "0 errors" (10-menu-file, 34, 50)
- Move arrows for Record movement (31). The same icon for Undo edit and Restore (52), and for Fold and Unfold (51)
- Gear for full screen, stick figure for a settings page (10-menu-editor, 44)
- Fix: one table of action to icon in the theme. A missing icon fails a test instead of drawing a circle.
- Status: Open. Copy, Duplicate, Paste and Copy path also share one icon (25).

### FG-24 · Medium · Forge · Six-colour tool column
- Shot: 07-stage.png, 53-stage-2d.png, 54-laptop-1366.png
- Wrong: each tool has its own tint, and the column folds into two uneven columns.
- Fix: TEXT_SECONDARY icons, accent for the chosen one. Paint's own rail has the same rainbow, so decide once for both.
- Status: Open. Pan and List select are gone; colours and two-column folding remain. Code: stage_overlay.rs `tint(name)`.

### FG-25 · Medium · Forge · Inspector shows things twice
- Shot: 07-stage.png
- Wrong: the Script card appears in General and again in its own Script section. Position, Rotation and Scale appear in Common and again in Transform. Section titles are centred, others left.
- Fix: General shows changed, pinned and common rows. Rows shown there are left out below. One Script section.
- Status: Open.  Code: F/inspect/inspector_pages.rs:296, 308 and 329.

### FG-26 · Medium · Forge · Settings rows do not line up
- Shot: 43-game-settings.png, 44-editor-settings.png, 442-editor-settings-p2.png
- Wrong: labels, help, switches, text and Browse all start at different x. Checkboxes in one window, switches in the other.
- Fix: one settings row from the kit: label left, control in a fixed column, help under the label.
- Status: Open. Editor settings labels are also cut: "Check spelling in com…", "Show known Godot m…".

### FG-27 · Medium · Forge · One thing, several names
- Shot: 06-forge-main.png, 40-code.png, 48-keys-and-navigation.png, 50-script-editor.png
- Ship, Build and Export for one job (42)
- Scene, Stage and 3D for one place (40). Traits and Inspector
- "Ember, C#-style" and "Ember · C#-like" (scripts.rs:8, ide_ui.rs:742)
- "Save everything" and "Save all"
- "Favorites" here, "Favourites" elsewhere (add_part.rs:222)
- Fix: a short word list in docs/design.md. Suggested: Export, Scene, Properties, C#-style, Save all.
- Status: Changed. Worse: the tab is now "Scene", but the windows still say "Stage settings", "Stage help" and the Code page "Go to the Stage".

### FG-29 · High · Forge · Several tab systems (Pt 12)
- Shot: 07-stage.png, 30-links.png, 31-animate.png, 34-output.png, 48-keys-and-navigation.png, 50-script-editor.png, 43-game-settings.png
- Wrong: dock tabs, sub-tabs, scene tabs, bottom-panel tabs and settings tabs are drawn separately. Selected is an orange block, a white outline or an underline depending on the row.
- Fix: two looks for all of Kiln: tabs (underline, as Paint's canvas tabs) and `theme::segmented` for views inside a panel.
- Status: Open.  Code: dock_tabs.rs:158 and :246, view.rs:1478 `tab_chip`, forge_ui.rs:590, glyphs.rs:273 `tab_bar`.

### FG-38 · High · Forge · Its own shortcuts and colour picker (Pt 5, 11)
- Shot: 48-keys-and-navigation.png
- Wrong: Forge has its own key bindings and rebinding page, and picks colours with egui's stock picker in at least 12 places. Paint has the shared shortcuts window and the good colour wheel.
- Fix: list Forge's actions in `Tab::actions` so `ShortcutsWindow` serves them. The kit's colour button opens `theme::colour_wheel`, which changes every module at once.
- Status: Open. The rebinding page is visible in this shot. Colour pickers from code only. Code: settings.rs:195 to 214, keymap.rs, colour buttons in panels.rs:701, psettings.rs:533, theme_ed.rs, special_cards.rs:76 and others.

### FG-39 · Medium · Forge · Things jump when state changes (Pt 6)
- Shot: 07-stage.png, 53-stage-2d.png, 52-play.png, 58-camera-selected.png
- Wrong: the tool column goes from one column to two between 3D and 2D, the view pill moves with its width, and Play swaps the layout.
- Fix: fixed positions. Controls that do not apply are greyed, not removed.
- Status: Open.  Code: stage_overlay.rs `per_col`, `pill_at`.

### FG-28 · Low · Forge · Dialog fields and buttons vary
- Name is 16 px in one dialog and 13 px in others. Create is right in 05, left in 00, 18 and 22. Create is greyed with no reason (00).
- `res://` paths shown to users (18, 43, 50).
- Fix: with FG-21. Show paths as "scenes/main".
- Status: Open.

## 4. Forge: clutter

### FG-30 · High · Forge · Four rows before the scene
- Shot: 07-stage.png, 04-forge-open.png
- Wrong: Kiln's bar, Forge's bar, scene tabs, then a pill over the view. Forge's menus sit in a second menu bar beside Kiln's menu button. With no project the second bar is an empty box.
- Fix: do as Paint does. Menus go in Kiln's menu button (`Tab::menus`), Play and Stop go in the top bar (`Tab::bar_end`), and one thin row holds scene tabs and view options.
- Status: Changed. Menus are shorter, but the four rows before the scene remain. Narrow windows fold them into one "Menu" (55b-narrow-menu.png). Code: menubar.rs still draws File to Help.

### FG-31 · High · Forge · Node right-click menu has about 20 rows
- Shot: 25-node-context.png
- Wrong: nearly full height. "Copy Node Path" and "Copy this node's path" are both there.
- Fix: about 9 rows: Add child, Rename, Cut, Copy, Paste, Duplicate, Focus, Delete, More ▸. Remove one path row.
- Status: Open. Both path rows still there. Code: scene_ops.rs:773 and panels.rs:1439.

### FG-32 · Medium · Forge · Links is written like code
- Shot: 30-links.png
- Wrong: a form of signal, node, method, Deferred, One shot and extra values, above 14 raw signal names. "All groups in this scene" sits in the middle.
- Fix: list connections first in words ("When pressed, Door opens"). "Connect…" beside each signal. Deferred and One shot under Advanced. Groups in their own section.
- Status: Open.  Code: panels.rs:1633, 1715.

### FG-33 · Medium · Forge · Play shows a second set of tools
- Shot: 52-play.png
- Wrong: every dock vanishes, the tools become words at x=0, and there are two undo arrows.
- Fix: keep the docks and the tool column in place. Only the view changes. Game options go in one ▾.
- Status: Open. Still word tools (Play, Select, Move, Rotate, Scale) and two undo arrows; all docks vanish. Code: game_view.rs:18.

### FG-34 · Medium · Forge · Code page offers four ways to make a script
- Shot: 40-code.png, 50-script-editor.png
- Wrong: Scripts is titled three times. Two script lists and two "Find a script" fields. Half the page is empty.
- Fix: one list at the left as a dock, one New script button, recent files in the middle.
- Status: Open.

### FG-35 · Medium · Forge · Script editor's bar and More menu
- Shot: 50-script-editor.png, 51-script-more.png
- Wrong: errors and line number sit in the tool bar. More has 17 rows, including "Open in Code" and "Work out the selection".
- Fix: errors, line and language go to the status bar. Run and Save stay. Text actions go to Edit.
- Status: Open. More menu has 18 rows.

### FG-36 · Medium · Forge · Forge home is mostly empty
- Shot: 06-forge-main.png, 03-home.png
- Wrong: progress bar with no meaning (40%, never exported), counts in code font, a big "Demo ▼".
- Fix: continue the last scene, recent scenes, changed files. Drop the bar.
- Status: Open.

### FG-37 · Low · Forge · Add a module page
- Shot: 02-add-modules.png
- Wrong: every description is cut, ten orange "+ Add", six groups with one card each.
- Fix: two-line descriptions, quiet Add buttons, one list with a filter.
- Status: Open.

### FG-40 · Medium · Forge · Search results are hard to scan
- Shot: 15-ctrl-k.png, 16-palette-save.png
- Wrong: names are centred, the kind column does not reach the right edge. Typing "save" lists perspective, maximise and pseudo-language before Save. "Workspace", "Module" and "Here" are not explained.
- Fix: names left, kind and keys right. Matches in the name rank first. (Same window as SH-11.)
- Status: Open. "save" still lists perspective, maximise and pseudo-language before Save.

### FG-41 · Medium · Forge · Add a script
- Shot: 24-parts-plus.png, 49-new-script.png
- Wrong: three language cards in two rows, an orange sentence for a normal fact ("It will be attached to…"), a preview without colours that starts with `using Godot;`. The window sits at a different height each time.
- Fix: a small drop-down for language, "Attach to Empty" as a tick box, no preview until asked.
- Status: Open.  Code: F/script/scripts.rs:224, 269.

### FG-42 · Medium · Forge · Help is a wall of text (Pt 10)
- Shot: 11-help-and-shortcuts.png, 13-help-nodes.png, 14-f1.png
- Wrong: 40 rows of keys. The Nodes list uses 370 of 610 px, with chips that look clickable. F1 is typewriter text and has no Forge keys.
- Fix: FG-03 for keys. Node lines move into Add a node (GL-01). A few key hints on the view, as Model has.
- Status: Open.

### FG-43 · Low · Forge · Options hidden in the wrong place
- Shot: 36-files-more.png, 21-parts-more.png, 26-traits-more.png
- Files ⋯ holds a slider and switches, and "Forward again" though Back is a visible arrow (36-files-more.png)
- Nodes ⋯ uses an open folder for "Open every branch" and × for "Close every branch" (21-parts-more.png)
- Traits ⋯ holds a second History, and New and Open resource (26-traits-more.png)
- Status: Open.

### FG-44 · Medium · Forge · Ship page
- Shot: 42-ship.png
- Wrong: presets, release profiles and web hosting are three places for one job. "Save changes" is far from what it saves. Coloured side bars and an extra outlined box.
- Fix: choose a platform, then Export. Everything else under Advanced. Saves by itself.
- Status: Open.

### Removed by PR 250
- Gone: the eye View drop-down and the Arrange drop-down, the layers menu, Edit › Layout, the duplicate scene and file commands, and six of the ten Debug switches (10-menu-debug.png, 10-menu-file.png).
- Still there, moved: the layout name field is now in Editor › Windows (45-windows-menu.png). Perspective is now Camera ▾ plus the view cube (29c-view-camera.png, 29d-view-persp.png).

## 5. The Godot look

**No engine patch is needed for the interface.** There is no Godot editor interface in Forge. Every bar, dock, tree and dialog is drawn by Kiln (egui). Only the picture inside the view comes from the engine. Most of that is set in Kiln's host scripts (`godot/host/*.gd`). Two items need one engine rebuild: part of GL-06, and GL-11.

### GL-01 · High · Create new node window
- Shot: 22-add-node.png
- Godot part: Recent and Favorites left, class tree right, description under it, Create and Cancel. Same layout as Godot's. Shows classes nobody can place (CanvasItem, AnimationMixer).
- Become: a picker by purpose (Shapes, Characters, Light, Sound, Interface, Physics) with an icon, a plain name and one line. The class name small and grey.
- Keep: Ctrl+A, search by Godot class name, double-click to create, favourites, "All nodes" for the full tree.
- How: Kiln side (F/assets/add_part.rs). The Nodes help list (13) already has the plain lines, reuse it.
- Status: Open.

### GL-02 · High · Inspector sections
- Shot: 07-stage.png
- Godot part: sections by class (Node3D, Node), then Thread Group, Physics Interpolation, Auto Translate, Editor Description.
- Become: sections by purpose (Transform, Look, Physics, Script). Engine-only groups under one closed "Advanced".
- Keep: search by property name, pins, reset arrow, copy property path, dragging onto fields.
- How: Kiln side (inspector_pages.rs `Which::Class`, `traits_card::friendly`). A name table is needed.
- Status: Open.

### GL-03 · High · Layout: tree left, files under it, inspector right, tabbed panel below
- Shot: 07-stage.png, 53-stage-2d.png
- Become: one right-hand column (Nodes above, Properties below), files as a dock that opens when needed, the bottom panel closed until used. Tools stay with the scene view: the user said a left icon rail fits Paint but not Forge (Pt 2).
- Keep: every panel, the user's saved layout, and a "Classic" workspace with today's positions.
- How: Kiln side, after FG-20. The default layout is a taste choice, so the user should see a mockup.
- Status: Open.

### GL-04 · Medium · Main switch 2D / 3D / Script
- Shot: 07-stage.png, 53-stage-2d.png
- Godot part: Godot's top switch. It is there twice, in opposite order: "2D 3D" in the tab row and "3D 2D" in the pill.
- Become: no switch. The scene's root decides. One 2D/3D toggle only when a scene has both.
- Keep: the 2D and 3D shortcuts.
- How: Kiln side (main_screen.rs:57, stage_overlay.rs:97)
- Status: Open.

### GL-05 · Medium · 2D view on Godot's grey
- Shot: 53-stage-2d.png, 52-play.png
- Godot part: the mid-grey is Godot's default clear colour. It is the strongest "this is Godot" signal on screen.
- Become: Kiln's dark canvas in the editor, with the game's own frame drawn. New projects get a Kiln default colour.
- Keep: existing projects keep their colour while playing.
- How: editor from a host script. New projects in `F/project/newgame.rs` `project_file`, which sets no clear colour today. **Inferred** from the grey's value and the missing setting, not traced in the engine.
- Status: Open.

### GL-06 · Medium · 3D view colours
- Shot: 07-stage.png
- Godot part: thin white and yellow lines, a cyan and olive mix. The background (#201c1b) is lighter than Kiln's own.
- Become: theme colours: accent for the selection, grey for the rest, one set of axis colours.
- Keep: line shapes and handles, since hands know them.
- How, two parts:
  - No engine work: background, preview frame, crosshair, script and 2D lines, onion skin (`view.gd:43`, `view.gd:187`, `lines.gd:162-333`, `anim.gd:338`, `thumbs.gd:115`). Send the colours from Rust once.
  - **Engine rebuild:** selection box, paths, sounds, rays, shapes, probes and particles. Their colours are written in C++ (`godot/patches/module/kiln_tools.h:516 to 662`). Best fix: `scene_lines` takes a colour table. A slower stopgap without a rebuild: recolour the returned list in `lines.gd:138`.
- Status: Open.

### GL-07 · Medium · Project settings
- Shot: 43-game-settings.png, 431-game-settings-tab1.png to 437-game-settings-tab7.png
- Godot part: "Application / Boot splash", "Application / Config", and tabs Localization, Autoloads, Layer names, Groups, Plugins.
- Become: Game (name, icon, start scene), Window, Controls, Graphics, Sound, Advanced. Autoloads becomes "Always loaded".
- Keep: search by Godot key, access to every setting under Advanced, and project.godot unchanged on disk.
- How: Kiln side (psettings.rs, projset.rs:553)
- Status: Open. Plugins and Input Map are still tabs here.

### GL-08 · Medium · Wording taken from Godot
- Shot: 23-parts-link.png, 25-node-context.png, 22-add-node.png
- "Instantiate child scene" → "Place a scene" (scene_ops.rs:747, panels.rs:816). "Place a scene" already exists as a dialog title, so use one
- "Copy Node Path", "Save branch as scene…", "Make local" → "Copy path", "Save as its own scene…", "Unlink from the original"
- "Create new node" → "Add a node"
- "Move Up", "Change Type" → sentence case
- Keep: the Godot words as search terms in Ctrl+K
- How: Kiln side
- Status: Changed. "Move down" and "Change type…" are sentence case now. "Instantiate child scene", "Copy Node Path", "Create new node" remain.

### GL-09 · Medium · Godot named in the interface
- Shot: 40-code.png, 50-script-editor.png, 10-menu-help.png, 446-editor-settings-p6.png
- "Checking with Godot…" and "Checked by Godot" (engine_lint.rs:57 to 64)
- "Reference: Ember, Kiln and Godot…" (editor_prefs.rs:310), "Show known Godot messages" (:160)
- "with Godot inside" on the engine page (engine_dl.rs:218)
- "so the game runs like a new Godot launch…" (play.rs:37), "as Godot needs" (history.rs:223), "Known Godot issue" (known_messages.rs:6)
- Fix: "Checking the script", "Reference", "engine". Keep the name for Import from Godot, project version warnings, `.po` files, the mouse style choice and the licence credit.
- Status: Open.

### GL-10 · Medium · Audio and animation panels
- Shot: 33-audio.png, 31-animate.png
- Godot part: bus strips with mute, solo, "+ effect" and a "Save layout" file button.
- Become: a mixer in Kiln's slider style that saves with the project. Animation shares one timeline look with Rig.
- Keep: bus order, sends, effects, and `default_bus_layout.tres` written in the background.
- How: Kiln side (panels.rs:1098, anim_panel.rs)
- Status: Open.

### GL-11 · Low · Hiding 3D gizmos by kind
- Shot: 28-view-gizmos.png
- Lights, cameras, shapes and bones cannot be hidden separately today: `scene_lines` takes one on/off value.
- How: **engine rebuild**, in the same change as GL-06's colour table, so one rebuild covers both.
- Status: Open. One switch for "Lights, cameras, shapes and bones".

### GL-12 · Low · Scene tree
- Shot: 07-stage.png, 26-traits-more.png
- Godot part: a colour per node family, chips for script and signal, "Empty" and class names beside names.
- Become: grey icons, the class shown on hover, a badge only for warnings, with the reason in the tooltip.
- Keep: drag to reorder, lock, eye, right-click.
- How: Kiln side (panels.rs:1104 `tree_row`)

**Rule to settle:** docs/design.md says both "Godot's class names, layout logic and habits are welcome" and "no Godot panel re-skinned". GL-01 to GL-03 depend on which one wins. It also asks for "one colour per node family", which causes GL-12.
- Status: Open.

## 6. Pop-ups that should be able to float

Floating was tested on 22 Dec (56-parts-floating.png): "Float in a window" works, with the problems in FG-49.

As docks, so they can dock, float or hide:
- Add a node, kept open while building (add_part.rs:180)
- Import settings (import_ed.rs:47), Theme editor (theme_ed.rs:55), Visual shader (vshader.rs:244)
- Find and replace in the project (find_replace.rs:78), Code tools (code_tools.rs:211)
- Animation libraries (anim_ed.rs:162), Picked key (anim_panel.rs:564)
- Changed from the original (scene_ops.rs:309)
- Asset library (asset_lib.rs:227), Kits & Hub (hub.rs:2505)
- Snap settings (arrange.rs:80), better as a drop-down on the Snap button

Stay as dialogs: New scene, New folder, Rename, Delete, Unsaved changes, Go to line, Fix errors first, Breakpoint condition.

Merge into Kiln Settings: Editor settings (editor_prefs.rs:415), Stage settings (settings.rs:217).

## 7. One way in per feature

| Feature | Ways in today | Keep |
|---|---|---|
| 2D / 3D | tab row, view pill (still both on 22 Dec, in opposite order) | one, only for mixed scenes |
| New script | Nodes bar, Inspector ×2, Code page ×4 | Inspector's Script section, Code's New script |
| Script list | Code page, inside the editor | the dock |
| Script files | tabs beside scene tabs, and the Code tab | the Code tab |
| Node path | two rows in one menu | one |
| Shortcuts | F1, Help window, Editor settings, Stage settings | Kiln's shortcuts window |
| Interface size, accent colour | Editor settings, Kiln Settings | Kiln Settings |
| Menus | Forge's bar, Kiln's menu button | Kiln's menu button |
| Undo | Edit menu, top bar, "Undo edit" while playing | Edit menu, top bar |
| Git changes | Changes tab, Git Tracker | Git Tracker, with a count in Forge |
| Export | Ship page, presets, release profiles | one Export page |
| Transform | Common, Transform | one |

Kiln's rule is strict here. Menu plus shortcut is not counted as two.

## 8. The other modules (`shots/`)

### Everywhere

- **SX-01 · High · Rows in lists are filled orange.** dialogue, notes, particles, tiles, texmix, uidesign, vector, brushes, rooms, scenes, cut. In brushes.png two "selected" looks sit side by side. Fix: cause 1.
- **SX-02 · High · Text cut at the right edge, with no way to reach it.** photo ("Dele", "Sharper"), texmix ("Dele"), scenes ("Delete scer", "Everything you make here enc"), vector (Right, Bottom, Group). Fix: rows wrap, labels shrink to icons, and a layout test catches overflow.
- **SX-03 · Low · Nine shots show a blank page.** daw, music, studio, soundfx, generate, patterns, shaders, nodes and library: only the background pattern. The earlier design audit puts this down to these modules being hidden and shot without a window, so these pages have not been judged. *(hidden)*
- **SX-04 · High · Settings, Team and Git Tracker open over a copy of themselves.** customize, team, projects: the same page shows behind the window. Fix: draw the page or the window, not both.
- **SX-05 · Medium · The pattern runs behind text.** projects, team, translate, guide. Fix: solid surfaces under text.
- **SX-06 · Medium · Boxed panels instead of docks.** cut, foley, jams, mind, particles, photo, pixel, playtest, present, rooms, scenes, scribe, texmix, tiles, uidesign, vector. They cannot float, fold or move. Fix: `ui::dock::host`.
- **SX-07 · Medium · The chosen segment has many colours.** Orange, white, green, blue, teal, pink or purple underline. Orange and teal sit side by side in model.png, white and orange in pose.png. Fix: one colour.
- **SX-08 · Medium · Three controls for on or off.** Switch, tick box and orange button. tiles uses orange "Grid", pixel a switch, vector a tick box. Fix: switch for settings, icon toggle in bars.
- **SX-09 · Medium · Slider labels are on the right** in photo, texmix and vector, on the left elsewhere. A slider at 0.00 in the middle is filled from the left. Fix: `theme::slider_row`, filled from zero.
- **SX-10 · Medium · Symbols from the font used as icons.** present, scribe, wavedit, photo, vector, mind, cut. Fix: Kiln's icons.
- **SX-11 · Medium · The +N tab counter hangs 5 px low** and touches the bottom of the bar. All shots with many tabs. All tab icons are the same coloured rectangle.
- **SX-12 · Low · Capitals differ.** LABELS and DATES beside Sub-tasks and Your entry. "Median Point". name, pos, rot in lower case.
- **SX-13 · Low · Text sits higher in fields than its label.** jams, playtest, scenes, wall.

### By module

- **SX-20 · High · Level · level.png, level.jpg** · The bar wraps to two rows with 17 controls. "Object" is there twice (mode and menu). Two search fields in Textures. The Textures strip is cut in half. Fix: view options in one ▾, one search, a taller strip.
- **SX-21 · Medium · Level, Model · level.png, model.png** · Up is Y in Level and Z in Model. Two tools look chosen at once. Key hints show in the view and again in the status bar. Fix: one up axis (a decision for the user), one chosen tool, hints once.
- **SX-22 · Medium · Model · model.png, model.jpg** · Five drop-downs in the bar. Stray lines cross the shape pictures. The "Nothing selected" card is cut. "Env" is short for Environment. "Pillar.001" is Blender's naming.
- **SX-23 · High · Rig · rig2d.png, rig2d.jpg** · 27 items in the bar. While animating, every dock gets a red frame. The bone's small bar covers the bone's end. Duplicate and Delete exist in three places. Fix: a tool rail, one red mark on the timeline.
- **SX-24 · Medium · Pose · pose.png** · Names cut ("Wooden manne…") and two figures with the same name. Sun and Height have no values. "Scene" is titled twice.
- **SX-25 · Medium · Rooms · rooms.png** · Tools are centred words with the key in brackets. Lengths overlap walls and show twice between rooms. Export is under "Save" at the right, not at the top.
- **SX-26 · Medium · Paint · paint.png, paint.jpg** · Six of the tools have key labels, the others none. Two brushes visible. A colour per tool group. The palette is cut. "scenario ok" is only the test's message, not a bug.
- **SX-27 · Medium · Brushes · brushes.png** · Up to four app logos on each of 13 rows. Fix: show them only when a setting does not carry over.
- **SX-28 · Medium · Fonts · font.png, font.jpg** · The letter grid is there twice. Font info has a button and a dock. The type test's preview is squeezed out.
- **SX-29 · Low · Ref · ref.png** · Close to Paint and a good example. Delete and Add are each there twice.
- **SX-30 · Medium · Board · board.png, board.jpg** · Three rows of bars. "2 pt 2" is not explained. Dates in orange look like warnings. New card and Preview are both orange. An extra black square under Cover.
- **SX-31 · Medium · Notes · notes.png, notes.jpg** · Three unnamed icons change the view. New note is there twice. A stray "Notes" label under the list. Links are orange, mentions teal.
- **SX-32 · High · Story · dialogue.png** · Sample boxes overlap and hide wires. Text is about 7 px when fitted. Characters is a button and a list. Fix: tidy the sample, zoom no smaller than readable.
- **SX-33 · Medium · Team, Git Tracker · team.png, team.jpg, projects.png, projects.jpg** · Add person three times on one page. New project twice. "0 projects" beside "No projects found".
- **SX-34 · Medium · Code · code.png** *(hidden)* · File tabs are purple pills, panel tabs blue pills. "C# not installed" is said twice. The open file's name is red. Fix: Paint's tabs, one message.
- **SX-35 · Medium · Settings · customize.png, prefs.png** · Two settings windows with different looks. Interface size has a slider and buttons. Updates sit under Look, Ligatures under Pattern. Docks inside a pop-up.
- **SX-36 · Medium · Home · wall.png, wall_project.png, wall_project.jpg** · Pinned modules appear again below. The right cards start 4 px off their title. "Who are you?" only offers "Someone else…" when the team list is empty (overview.rs:606 to 615).
- **SX-37 · Low · Guide · guide.png, guide_plan.png** · Step cards have five heights and are half empty. Step numbers cut the icons. Two back buttons.
- **SX-38 · Low · Forge without a project · engine.png** · An empty outlined bar with "Forge" under the Forge tab. The three buttons have two widths.
- **SX-39 · High · Mind · mind.png** *(hidden)* · The tool column is broken: buttons drift to the left as they go down. An empty bar above.
- **SX-40 · Medium · Jams · jams.png, jams.jpg** *(hidden)* · The deadline is shown four times. Dates are cut. A × sits before each checklist line. "now" is crossed by its own line.
- **SX-41 · Medium · Cut · cut.png** *(hidden)* · Five orange buttons. Tabs wrap in uneven rows. Clip names touch the top edge.
- **SX-42 · Medium · Photo · photo.png** *(hidden)* · Repeats Paint's crop, layers and adjustments. Turn left and Turn right share an icon. Fix: ask whether it stays.
- **SX-43 · Medium · Pixel · pixel.png** *(hidden)* · Only one layer row fits. Its own palette and colour picker instead of Paint's.
- **SX-44 · Medium · Particles, Tiles · particles.png, tiles.png** *(hidden)* · Orange dots mean visible, an eye elsewhere. "From" and "to" fields are 3 px apart in height. The Hearts preset draws crosses.
- **SX-45 · Medium · Texture · texmix.png** *(hidden)* · Normal map is there twice. Mixing modes are seven buttons, a drop-down in Paint.
- **SX-46 · Medium · Scenes · scenes.png** *(hidden)* · Grey text on an orange step card is hard to read.
- **SX-47 · Medium · Present · present.png** *(hidden)* · About 20 buttons in a second bar. "+ Slide" and "+ New slide".
- **SX-48 · Medium · Scribe · scribe.png** *(hidden)* · A second menu bar. Zoom is there three times, Insert and the word count twice.
- **SX-49 · Medium · Audio edit · wavedit.png** *(hidden)* · Four rows of bars. Play and Pause are separate. No Export button.
- **SX-50 · Low · Sounds · foley.png** *(hidden)* · The red record button has no label. The list is boxed, the details are not.
- **SX-51 · Medium · UI · uidesign.png** *(hidden)* · Names repeat ("Colour · Colour"). Two of eleven Add buttons have icons.
- **SX-52 · Low · Vector · vector.png** *(hidden)* · To front and To back use the move icon, Ungroup a folder.
- **SX-53 · Low · Database · database.png** *(hidden)* · Clean. Column A is orange in three places for one chosen cell.
- **SX-54 · Low · Playtest · playtest.png** *(hidden)* · Two ways to report. Add picture and Paste picture three times each.
- **SX-55 · Low · Translate · translate.png** *(hidden)* · An empty page that sends you to Forge's Translations tab, which tasks.md plans to remove. Remove one or build the other.

## 9. What to copy from Paint, and what not to

Copy:
- menus in Kiln's menu button, one thin tool bar that changes with the tool, tool rail
- docks with short icon menus, a floating zoom pill, a quiet status bar, one orange button

Do not copy:
- the tool rail's colours (SX-26)
- New canvas's title strip, which stops short of the right edge, and its orange row and resolution button (paint-d-dlg-new-canvas.png)
- the empty Gaussian blur window (paint-e-filter-gaussian-window.png)

The last two are PA-03 and PA-01 in `shell-art.md`.

## 10. Against the user's own words

- Shared docks (Pt 3), shared menus (Pt 12), tabs (Pt 12), shortcuts (Pt 11) and colour wheel (Pt 5) are all still separate in Forge: FG-20, FG-22, FG-29, FG-38.
- "Same icons, different meaning" (Pt 9): FG-23.
- "Things should never be cropped" (15 Dec): FG-04, FG-09, SX-02, SX-22, SX-24.
- "Prioritize docks over popups" (15 Dec): section 6.
- "One entry point" (15 Dec): section 7.
- Compact, no big buttons, modules visible on Home (14 Dec): the Forge home in FG-36 must stay on one screen.
- The user keeps Forge, Paint, Fonts, Brushes, Rig, Ref, Model, Level, Story, Board, Notes, Team, Git Tracker and Settings (14 Dec). Everything marked *(hidden)* comes after those.

## 11. Not covered by any picture

- Docking a floated panel by dragging it, or a panel on a second screen
- Animation with keys, a tile map in use, the debugger stopped at a line, the profiler
- A 2D or interface scene with nodes in it, and a game that shows something while playing
- Import settings, Theme editor, Visual shader, Asset library, Kits & Hub, Cutscenes, Data
- Windows and a controller

## 12. Images reviewed

**forge-2026-12-22/ (91)** (the 59 older shots in forge/ are from before PR 250)

- 00-new-project.png
- 00b-typing-goes-behind-dialog.png
- 01-after-create.png
- 02-add-modules.png
- 02a-home-empty.png
- 03-home.png
- 03b-home-with-forge.png
- 04-forge-open.png
- 05-forge-3d.png
- 06-forge-main.png
- 06b-forge-home-reopen.png
- 07-stage.png
- 10-menu-debug.png
- 10-menu-edit.png
- 10-menu-editor.png
- 10-menu-file.png
- 10-menu-help.png
- 10-menu-project.png
- 11-help-and-shortcuts.png
- 12-help-scrolled.png
- 13-help-nodes.png
- 14-f1.png
- 15-ctrl-k.png
- 16-palette-save.png
- 17-ctrl-o.png
- 18-ctrl-n.png
- 20-parts-menu.png
- 21-parts-more.png
- 22-add-node.png
- 22b-after-esc.png
- 23-parts-link.png
- 24-parts-plus.png
- 25-node-context.png
- 26-traits-more.png
- 27-view-shaded.png
- 28-view-gizmos.png
- 29-view-heat.png
- 29b-view-language.png
- 29c-view-camera.png
- 29d-view-persp.png
- 29e-view-stats.png
- 30-links.png
- 31-animate.png
- 32-tiles.png
- 33-audio.png
- 34-output.png
- 35-changes.png
- 36-files-more.png
- 36b-files-new.png
- 37-bottom-menu.png
- 39-game-tab.png
- 40-code.png
- 41-gdscript-chip.png
- 42-ship.png
- 43-game-settings.png
- 431-game-settings-tab1.png
- 432-game-settings-tab2.png
- 433-game-settings-tab3.png
- 434-game-settings-tab4.png
- 435-game-settings-tab5.png
- 436-game-settings-tab6.png
- 437-game-settings-tab7.png
- 438-packages.png
- 439-translations.png
- 44-editor-settings.png
- 441-editor-settings-p1.png
- 442-editor-settings-p2.png
- 443-editor-settings-p3.png
- 444-editor-settings-p4.png
- 445-editor-settings-p5.png
- 446-editor-settings-p6.png
- 447-editor-settings-p7.png
- 45-windows-menu.png
- 45b-split-menu.png
- 46-editor-settings-shortcuts.png
- 46b-after-shortcuts-back-to-autosave.png
- 48-keys-and-navigation.png
- 48b-settings-navigation.png
- 48c-settings-engine.png
- 48d-settings-import.png
- 49-new-script.png
- 50-script-editor.png
- 51-script-more.png
- 52-play.png
- 53-stage-2d.png
- 54-laptop-1366.png
- 55-narrow-1024.png
- 55b-narrow-menu.png
- 56-parts-floating.png
- 57-floating-right-click-no-menu.png
- 58-camera-selected.png

**shots/ (67)**

- board.jpg
- board.png
- brushes.png
- code.png
- customize.png
- cut.png
- database.png
- daw.png
- dialogue.png
- engine.png
- foley.png
- font.jpg
- font.png
- generate.png
- guide.png
- guide_plan.png
- jams.jpg
- jams.png
- level.jpg
- level.png
- library.png
- mind.png
- model.jpg
- model.png
- music.png
- nodes.png
- notes.jpg
- notes.png
- paint.jpg
- paint.png
- particles.png
- patterns.png
- photo.png
- pixel.png
- playtest.png
- pose.png
- prefs.png
- present.png
- projects.jpg
- projects.png
- ref.png
- rig2d.jpg
- rig2d.png
- rooms.png
- scenes.png
- scribe.png
- scroll_reflow.jpg (test picture, no finding)
- scroll_reflow.png (test picture, no finding)
- shaders.png
- sheet0.png (contact sheet of the other shots, nothing new)
- sheet1.png (contact sheet of the other shots, nothing new)
- sheet2.png (contact sheet of the other shots, nothing new)
- sheet3.png (contact sheet of the other shots, nothing new)
- sheet4.png (contact sheet of the other shots, nothing new)
- soundfx.png
- studio.png
- team.jpg
- team.png
- texmix.png
- tiles.png
- translate.png
- uidesign.png
- vector.png
- wall.png
- wall_project.jpg
- wall_project.png
- wavedit.png

**Paint, for comparison (6 of shell-art/)**

- paint-a-burger.png
- paint-b-dock-menu-layers.png
- paint-b-ctx-canvas.png
- paint-d-dlg-new-canvas.png
- paint-e-filter-gaussian-window.png
- paint-e-view-docks-sub.png

**Could not open:** none.

## 13. New findings from the 22 Dec shots

### FG-45 · High · Shell · Typing goes behind the New project window
- Shot: 00b-typing-goes-behind-dialog.png, 01-after-create.png
- Wrong: the text typed after clicking New project lands in "Find a file" behind the dialog. The text stays after creating, so Home says nothing matches and looks empty.
- Fix: a dialog takes keyboard focus and focuses its first field. Clear the search when the project changes.
- Status: Open

### FG-46 · High · Forge · New script ignores the project's language
- Shot: 24-parts-plus.png, 49-new-script.png, 40-code.png
- Wrong: the top bar says GDScript, but the window preselects Ember C#-style. Choosing a language card on Code asks for the language again.
- Fix: preselect the project language, or the card just clicked.
- Status: Open

### FG-47 · High · Forge · Game tab is broken-looking with no game running
- Shot: 39-game-tab.png
- Wrong: a lone move gizmo on a blank page, and the Output panel below has no tab row and is cut off.
- Fix: show the scene camera's picture, or one line and a Play button. No gizmo.
- Status: Open

### FG-48 · High · Forge · View bar buttons wrap and overlap
- Shot: 58-camera-selected.png, 54-laptop-1366.png, 55-narrow-1024.png
- Wrong: with a camera selected, "Drop to floor" and "Look through camera" wrap to two lines. At 1366 and 1024 wide the 2D/3D pill covers Shaded, Gizmos or Stats.
- Fix: one row that lays out left and right groups together and moves overflow into ⋯.
- Status: Open

### FG-49 · High · Forge · A floated panel cannot be put back
- Shot: 56-parts-floating.png, 57-floating-right-click-no-menu.png
- Wrong: the window has no dock menu, right-click does nothing, and × removes the panel entirely (only Editor › Windows brings it back). It opens over the tool column and scene tabs.
- Fix: with FG-20: floating panels keep the dock menu, and × returns them to their dock. (Dragging it back was not tested.)
- Status: Open

### FG-50 · High · Shell and Forge · Esc does not close windows, and they pile up
- Shot: 14-f1.png, 15-ctrl-k.png, 18-ctrl-n.png, 48-keys-and-navigation.png
- Wrong: Help and shortcuts stays open after Esc, under Ctrl+K, Ctrl+O and Ctrl+N. Stage settings opens beside Editor settings.
- Fix: Esc closes the top window. One settings window at a time.
- Status: Open

### FG-51 · Medium · Forge · Windows change size with their content
- Shot: 46b-after-shortcuts-back-to-autosave.png, 48b-settings-navigation.png, 48c-settings-engine.png, 48d-settings-import.png, 24-parts-plus.png, 49-new-script.png
- Wrong: Stage settings is a different height on each tab. Add a script is a different height each time. Editor settings keeps the Shortcuts height (FG-10).
- Fix: fixed size per window, content scrolls.
- Status: Open

### FG-52 · Medium · Forge · On and off is drawn four ways in menus
- Shot: 10-menu-debug.png, 10-menu-editor.png, 27-view-shaded.png, 28-view-gizmos.png, 29b-view-language.png, 45-windows-menu.png, 45b-split-menu.png, 51-script-more.png
- Wrong: switches, filled orange rows, a radio dot and a tick. A green tick is also the icon of plain commands (10-menu-file.png).
- Fix: one checked-row look in the kit menu.
- Status: Open

### FG-53 · Medium · Forge · The Windows menu uses other names than the panels
- Shot: 45-windows-menu.png
- Wrong: Library for Files, Animation for Animate, Audio mixer for Audio, Version control for Changes, and a "Library and tools" row beside Library.
- Fix: one name per panel, taken from the dock itself.
- Status: Open

### FG-54 · Medium · Forge · One Ember script shows as two
- Shot: 06b-forge-home-reopen.png
- Wrong: Forge home lists new_script.kn and the generated new_script.gd.
- Fix: hide files marked kiln-generated-from.
- Status: Open

### FG-55 · Medium · Forge · Changes disagrees with Home about the branch
- Shot: 35-changes.png, 03b-home-with-forge.png
- Wrong: Changes says "no branch", Home says "master". Seen in a repository with no commits.
- Fix: one git status source and one label.
- Status: Open

### FG-56 · Medium · Forge · Game settings has five levels of navigation
- Shot: 43-game-settings.png, 431-game-settings-tab1.png, 438-packages.png, 439-translations.png
- Wrong: Project/Packages/Translations, then eight tabs, then Basic/Advanced and search, then a ten-item sidebar, then cards.
- Fix: one sidebar plus search (with GL-07).
- Status: Open

### FG-57 · Low · Forge · Two language chips follow you everywhere
- Shot: 50-script-editor.png, 58-camera-selected.png
- Wrong: GDScript and Ember chips sit in the top bar on every page, and the script bar adds "GDScript" and "Ember · C#-like". None says what a click does.
- Fix: show the language only in the script editor.
- Status: Open

### FG-58 · Low · Forge · Stats shows an impossible camera lag
- Shot: 29e-view-stats.png
- Wrong: "camera lag 29219 ms". It may come from the test container.
- Fix: check on a real computer first.
- Status: To check.

