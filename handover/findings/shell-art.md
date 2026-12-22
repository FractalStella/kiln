# Shell, Home, Settings and art modules: findings

Review of 357 screenshots of release v0.32.0. Findings only, no plan. Shots are in `ui-audit/screens/shell-art/`.

## Summary

- 133 findings
- Critical: 3
- High: 34
- Medium: 71
- Low: 25

Critical:
- PA-01 · Critical · Paint · Every filter and adjustment window is blank
- RI-01 · Critical · Rig · Red frames around everything in Animate
- X-01 · Critical · Every panel is a dock, every dock can float

High:
- SH-01 · Shell · File menu runs off the screen
- SH-02 · Shell + Paint · Two "file" vocabularies stacked in one menu
- SH-03 · Shell · Undo and Redo are in File
- SH-04 · Shell · Settings is split over two windows and four menu rows, reachable from three places
- SH-05 · Shell · Team and Git Tracker are filed under Settings and drawn as windows
- SH-06 · Shell · Windows ignore Esc and pile up
- SH-08 · Shell · Wallpaper shows through windows and text
- SH-12 · Shell · Search cannot find project commands
- PA-02 · Paint · Filter and adjustment panels cover the picture and cannot move
- PA-03 · Paint · Dialog title strip stops short of the right edge
- PA-04 · Paint · Tooltips cover what you just opened
- PA-07 · Paint · Image actions are in File; Image has two rows
- PA-08 · Paint · Links to hidden modules in the File menu
- PA-11 · Paint · Brush settings are a tall popup that cannot float
- HO-01 · Home · Guide sends beginners to hidden modules
- HO-09 · Dialogs · Five kinds of confirm dialog
- BR-01 · Brushes · Real product names and look-alike badges on every row
- BR-02 · Brushes · Too many settings at once
- BR-03 · Brushes · Same job as Paint's brush popup, built separately in look
- PA-25 · Paint · Docks do not adapt at 1024 × 700
- RE-01 · Ref · Add pictures has four doors, notes and arrange have three
- RI-02 · Rig · One bar with 22 to 25 buttons, most without a name
- RI-03 · Rig · Panels opened as popups or stock windows
- RI-04 · Rig · Same message in four places
- HI-01 · All eight · None uses the dock host
- HI-02 · Particles, Vector, Tiles, UI, Scenes, Texture · Selected is the same solid orange as Export
- HI-03 · Photo, Texture, Vector, Scenes, Particles · Buttons and text cut at the panel edge
- X-02 · One module bar
- X-03 · One "selected", one "on"
- X-04 · One export dialog
- X-05 · One property row and one slider
- X-06 · One layer list
- X-10 · Nothing visible may lead to a hidden module
- X-14 · Small windows

Sections: A Shell, B Paint, C Home and dialogs, D Brushes, E Fonts, B2 Paint at 1024, F Ref, G Rig, H hidden modules, X across modules, R what makes Paint clean, Y owner's earlier messages, Z images.

## A. Shell (top bar, menus, windows, palette)

### SH-01 · High · Shell · File menu runs off the screen
- Shot: shell3-file-menu-scrolled.png, paint-a-burger-file.png
- Wrong: with a canvas open the File submenu has 27 rows and is taller than 900 px. Preferences, Help, Feature usage and About are cut off and the wheel does not reach them. On a 768 px laptop Export and Delete canvas go too.
- Fix: every menu goes through one container that is limited to the window height and scrolls (the Layer menu already does). Also cut the content: see SH-02, PA-07.

### SH-02 · High · Shell + Paint · Two "file" vocabularies stacked in one menu
- Shot: shell3e-file-menu-empty.png, paint-a-burger-file.png
- Wrong: "New Paint" (Ctrl N) and "New canvas…"; "Open…" and "Open canvas"; "Rename…" and "Rename canvas…"; "Save", "Save as…", "Save as single file…". The user cannot tell which one makes a picture. "New Paint" is not a thing a painter knows, and design.md says Ctrl+N makes a canvas in Paint.
- Fix: a module that has its own documents replaces the shell's New, Open and Rename rows instead of adding a second set. One New, one Open, one Save group.

### SH-03 · High · Shell · Undo and Redo are in File
- Shot: shell3e-file-menu-empty.png, paint-b-burger-edit.png
- Wrong: Undo and Redo sit in File, while Edit starts with Copy. They are also in the top bar.
- Fix: move them to the top of Edit in every module (Edit always exists). Keep the top bar pair as the visible buttons.

### SH-04 · High · Shell · Settings is split over two windows and four menu rows, reachable from three places
- Shot: shell1-settings-menu.png, shell2-looks-and-storage.png, shell2-preferences.png, shell3e-file-menu-empty.png
- Wrong: "Looks and storage" and "Preferences" are both settings. Interface size and density are in Preferences while window layout, pattern, updates and speed are in the other. Preferences and Help are also in File. Breaks one entry point per feature.
- Fix: one Settings screen with a category list on the left (Interface, Look, Layout, Sound, Updates, Storage, Shortcuts, Privacy). The top bar Settings button opens it directly. Remove Preferences and Help from File. Ctrl+comma opens the same screen.

### SH-05 · High · Shell · Team and Git Tracker are filed under Settings and drawn as windows
- Shot: shell1-settings-menu.png, shell2-team-and-account.png, shell2-git-tracker.png, shell1-user-chip.png
- Wrong: both are modules (docks, module bar, main action) opened as a big modal window over a dimmed Paint. They cannot be moved, docked, popped out or kept open beside the work. design.md: a module is never a popup. Team has two entries (user chip and Settings).
- Fix: open them as normal module tabs. Team from the user chip only, Git Tracker from Home and search only.

### SH-06 · High · Shell · Windows ignore Esc and pile up
- Shot: shell4-result-about.png, shell4-result-feature-usage.png, shell4-palette-new-project.png, shell4-palette-shortcuts.png
- Wrong: About, Feature usage and Help stay open on Esc and stack three deep. Feature usage lands on top of the module bar and hides the burger and tab.
- Fix: one shared window frame: Esc closes the top one, new windows open centred below the top bar, at most one shell info window at a time.

### SH-07 · Medium · Shell · Four different window frames
- Shot: shell1-f1-help.png, shell2-preferences.png, shell2-git-tracker.png, paint-d-dlg-new-canvas.png, shell1-search.png
- Wrong: (1) tinted title strip with a large × (Help, About, Preferences), (2) no strip, small × (Team, Git Tracker, Settings), (3) tinted strip with no × (Paint dialogs), (4) no title at all (search). The strip also changes colour with focus, so stacked windows have plain and tinted strips.
- Fix: one frame with two kinds: dialog (title, Cancel and main action, Esc) and floating panel (title, dock button, ×). Same strip, same ×.

### SH-08 · High · Shell · Wallpaper shows through windows and text
- Shot: shell1-f1-help.png, shell2-git-tracker.png, shell2-team-and-account.png, shell1-search.png, shell4-result-about.png
- Wrong: the heat lines draw inside Help, About, the search box, Team and Git Tracker, straight through paragraphs and buttons ("Clone from GitHub…" has a line through it). design.md says floating windows stay opaque. The pattern is also much stronger on empty screens than on working ones and competes with the message.
- Fix: no pattern inside any window, menu or popup; on empty screens use the same quiet strength as with a document open.

### SH-09 · Medium · Shell · Help is a wall of typewriter text
- Shot: shell1-f1-help.png, shell1-help-menu.png, shell4-result-shortcuts.png
- Wrong: monospace lines aligned with spaces (columns do not line up), "Ctrl + / Ctrl - - interface size" is unreadable, long paragraphs, then the module's own keys in a loose grid with the key and its meaning 350 px apart. No search, no groups, no key caps.
- Fix: replace with the shared shortcuts window (search, groups, key caps, click to rebind): first group "Everywhere", then the current module.

### SH-10 · Medium · Shell · Two shortcut screens
- Shot: shell4-palette-shortcuts.png, paint-a-burger-file.png
- Wrong: search finds "Help and shortcuts" and "Keyboard shortcuts"; Paint's File menu has "Keyboard shortcuts…" with a diamond icon, the top bar has Help.
- Fix: one screen (SH-09), opened by F1 and the Help button. Remove the Paint File row.

### SH-11 · Medium · Shell · Search results are centred and hard to scan
- Shot: shell1-search.png, shell4-palette-about.png
- Wrong: names are centred so every row starts at a different x; the kind is a loose grey word on the right ("Workspace", "Module", "Project", "Here", "File"), "Here" means nothing; no icons; the first row is a solid orange slab. "Open Kiln Rig" repeats "Open Kiln" on every row. A one-result list keeps a 350 px empty box.
- Fix: left-aligned rows with the module or action icon, name, key caps on the right; grouped by heading (Modules, Files, Commands in Paint); selected row in the neutral selected style; height follows the results.

### SH-12 · High · Shell · Search cannot find project commands
- Shot: shell4-palette-new-project.png, shell4-palette-project-settings.png, shell4-palette-recover.png (and the shell4-result-* pairs)
- Wrong: "new project", "project settings" and "recover" say "Nothing matches".
- Fix: register project commands (New, Open, Project settings, Clone, Import, Recover) as actions, so search lists them. "Nothing matches" should offer the closest hits.

### SH-13 · Medium · Shell · Shortcut hints shown three ways
- Shot: shell1-tab-context.png, paint-b-burger-view.png, shell3e-file-menu-empty.png
- Wrong: key caps straight after the label with a ragged edge (File), plain right-aligned text "Ctrl+Shift+P" (tab menu), plain text after the label "Ctrl+Quote" (View). In the tab menu "Pop out" and "Close" have no icon so their labels start further left than the other rows.
- Fix: one menu row: icon slot always reserved, label, key caps right-aligned in one column. "Ctrl+Quote" becomes Ctrl and '.

### SH-14 · Medium · Shell · Menu rows have two heights and two weights
- Shot: shell1-settings-menu.png, paint-b-dock-menu-layers.png, paint-b-palette-presets.png vs paint-b-burger-layer.png
- Wrong: burger menus use 32 px rows in regular white; Settings, dock menus, palette menus and combo lists use 36 px rows in semibold grey. Hover fills the text width only in some menus (Save as… row) and the whole row in others.
- Fix: one row (28 to 30 px, regular weight, full-width hover).

### SH-15 · Medium · Shell · Icons stand for the wrong thing
- Shot: shell3e-file-menu-empty.png, shell1-settings-menu.png
- Wrong: Save, Save as and Save as single file are green ticks; Feature usage is three lines; Help and About share the same question mark; Looks and storage is three blobs.
- Fix: floppy for save, chart for usage, "i" for About. See PA-20 for the full icon list.

### SH-16 · Medium · Shell · Feature usage takes a prime spot and is cramped
- Shot: shell4-result-feature-usage.png
- Wrong: "Since 2026-" is cut by the Export counts button; "Not counting" has a × icon that looks like a close button; module icons are nearly invisible; the list shows internal names (Home, Kiln windows). "Add tester files" is a developer tool.
- Fix: move it into Settings > Privacy with the on/off switch; keep export and tester files behind a menu or the dev build.

### SH-17 · Low · Shell · About shows a raw text file
- Shot: shell4-result-about.png
- Wrong: typewriter text with ===== underlines, sideways scrollbar, lines cut at the right; "Engine tab" is an old name for Forge.
- Fix: a list of components with licence name, click to read; wrap the text.

### SH-18 · Medium · Shell · Preferences window: loose and inconsistent
- Shot: shell2-preferences.png
- Wrong: Interface size is set by a slider and by four chips below it; the chips' icons are the same "fit" brackets four times; "Layout" here means density while Settings has another "Layout" for windows; toggles start at a different x from the sliders; the preview takes a third of the window to show one button.
- Fix: rename to Density; one control for size (four steps plus a number field); every control starts at the same column; drop or shrink the preview.

### SH-19 · Medium · Shell · Settings > Look: cards in cards, wrong grouping
- Shot: shell2-looks-and-storage.png
- Wrong: three docks inside a window, each with bordered cards inside; dock title "Look" next to tab "Look" next to card "Kiln look"; the "Pictures" dock opens on a "Pattern" card; "Ligatures" sits under Pattern; "Follow the window" is a full-width button above two half-width ones; "Finished releases only" is green as if it were a success; headings use a different typeface (Chakra Petch) from the rest.
- Fix: flat list of sections inside the one Settings screen (SH-04), no nested borders, one heading font. Move Ligatures to Interface.

### SH-20 · Low · Shell · Pattern previews that show nothing
- Shot: shell2-looks-and-storage.png
- Wrong: "Rising embers" and "No pattern" thumbnails are both blank; selected tile has an orange ring and a tick.
- Fix: draw a still with embers; one selected mark.

### SH-21 · Medium · Shell · Top bar is crowded on the right and mixes levels
- Shot: every shot, e.g. example/paint-ex.png
- Wrong: version, project name, search, undo, redo, user, Settings, Help and Export stand in one row with no grouping. "v0.32.0 Untitled" reads as one phrase though one is the program version and the other the project. The version is not useful while working.
- Fix: three groups with a gap: project name on the left by the tabs; search; then undo/redo + module action. Version only in About, or in the update badge when there is one. Settings and Help as icons.

### SH-22 · Medium · Shell · The burger is the loudest control on the screen
- Shot: every shot
- Wrong: a filled, outlined orange-brown box, tinted by module, next to a tab that also has an underline and Export in solid orange. It looks permanently pressed.
- Fix: a plain icon button in the normal control style; colour only when open.

### SH-23 · Low · Shell · Tab menu wording
- Shot: shell1-tab-context.png
- Wrong: "Add to new group" does not say what a group is; "Close other tabs" is enabled with only one tab open; the menu covers the tab it belongs to.
- Fix: "New tab group"; disable rows that do nothing; open below the tab.

### SH-24 · Medium · Team, Git · Same action two or three times on one screen
- Shot: shell2-team-and-account.png, shell2-git-tracker.png
- Wrong: Team shows "Add person" three times and "Connect GitHub" twice; two filled main buttons at once. Git shows "New project" twice. "Use my git name" is unexplained. Team has an empty People dock beside an empty Team dock, both saying nothing is there.
- Fix: on an empty screen hide the bar actions the empty state already offers; one filled button.

### SH-25 · Low · Git · Filters and Search look unfinished
- Shot: shell2-git-tracker.png
- Wrong: six filter chips for zero projects; "Search" is bare grey text with no field; "Godot" is named in the interface; "0 projects" under a dock titled Projects.
- Fix: hide filters until there are projects; shared search field; "Kiln games" instead of Godot (Git may keep the name for plain Godot projects, ask the owner).

## B. Paint

### PA-01 · Critical · Paint · Every filter and adjustment window is blank
- Shot: paint-e-filter-gaussian-window.png and all gaps/paintf-adjust-*.png (6) and gaps/paintf-filter-*.png (19)
- Wrong: choosing any filter or adjustment opens a 440 × 770 px black panel over the right of the canvas with only a small icon in its corner. No title, sliders, Apply or Cancel can be seen, though the effect is already live on the picture. The earlier audit called this "parameters not visible"; the panel itself is there and empty, in all 25 cases.
- Likely cause (code read, not run): `adjust_card` in src/modules/paint/tabs/paint/adjust_ui.rs:334 opens its title row with `ui.with_layout(right_to_left(Align::Center))`, which claims the full height available, so the title is centred far down and the body and buttons are pushed below the screen.
- Fix: give the title row a fixed height (a `horizontal` row or `allocate_ui_with_layout` with `size::HEADER`). Add a screenshot test that opens one adjustment and checks Apply is on screen. Confirm by hand on a real machine first.

### PA-02 · High · Paint · Filter and adjustment panels cover the picture and cannot move
- Shot: gaps/paintf-filter-motion.png, gaps/paintf-adjust-balance.png
- Wrong: the card is fixed to the canvas's top right and hides a third of the picture you are judging.
- Fix: a floating panel on the shared dock host: drag by its title, dock, remember its place. Opens beside the canvas when there is room.

### PA-03 · High · Paint · Dialog title strip stops short of the right edge
- Shot: paint-d-dlg-new-canvas.png, paint-d-dlg-resize.png
- Wrong: the tinted strip ends about 60 px (New canvas) and 35 px (Resize) before the window's edge, and the title is centred on the short strip. Export, Delete and Rename are right.
- Fix: the body is wider than the width given to `dialog_window` (chrome.rs:131). Make the frame follow the widest row or keep the body inside the width; add to the overflow test.

### PA-04 · High · Paint · Tooltips cover what you just opened
- Shot: paint-d-symmetry-drop.png, paint-b-brush-library.png, paint-e-view-workspace-sub.png
- Wrong: the Symmetry tooltip hides the popup's first row (Mirror, Radial, Kaleidoscope); the folder tooltip hides the "Could not open" error; "Layout grid colour" hides "Clear guides".
- Fix: no tooltip on a button whose popup is open; close the tooltip on click.

### PA-05 · Medium · Paint · "Could not open" stays forever and explains nothing
- Shot: paint-b-brush-library.png, paint-b-brushes-category.png, paint-b-palette-menu.png, paint-b-palette-presets.png
- Wrong: a red line in the Brushes dock that pushes the layout and is still there several actions later. It does not say what failed or what to do.
- Fix: the shared toast: "Could not open the brush folder", with Copy path; leaves by itself.

### PA-06 · Medium · Paint · Empty state asks three times
- Shot: empty/paint-empty.png
- Wrong: "New canvas…" (centre), "New canvas" (Layers dock) and + (tab strip): two filled main buttons at once. The Layers text sends people to the File menu although the button is right below. The + badge is a black disc that is nearly invisible.
- Fix: one filled button in the centre. The Layers dock just says "No canvas open".

### PA-07 · High · Paint · Image actions are in File; Image has two rows
- Shot: paint-a-burger-file.png, paint-b-burger-image.png
- Wrong: Resize, Rename, Duplicate, Linear blending, References and Timelapse are in File. Image only holds two submenus, so Levels needs three hops.
- Fix: Image gets Resize, Duplicate, Turn and flip, Linear blending and the six adjustments directly. File keeps New, Open, Import, Save, Export, Delete.

### PA-08 · High · Paint · Links to hidden modules in the File menu
- Shot: paint-a-burger-file.png
- Wrong: "Open in Generate" (and "Open animation in Anim nodes") open Texture tabs. Texture is on the HIDDEN list (src/app/suite.rs:501) and chrome.rs:491 has no check for that, so users can be sent to a module they are not meant to see.
- Fix: only show a link when `suite::built` says the target is available.

### PA-09 · Medium · Paint · Toggles in menus drawn four ways
- Shot: paint-a-burger-file.png, paint-b-burger-view.png, paint-d-sub-references.png, paint-b-brushes-view-toggle.png
- Wrong: Linear blending is an outlined orange chip; Guides, Snap and Tile 3×3 swap their icon for a tick; Show references is a switch; the brush view menu marks the choice with an orange chip as wide as its text. With the tick, the off state shows an unrelated icon, so on/off cannot be read at a glance.
- Fix: one rule for menus: a tick in a fixed column for on/off, a dot for one-of-many. No chips or switches in menus.

### PA-10 · Medium · Paint · Controls and forms inside menus
- Shot: paint-b-burger-view.png, paint-d-sub-timelapse.png, paint-b-palette-menu.png, paint-d-sub-open-canvas.png
- Wrong: View has a lone "32 px" field and swatch with no label; Timelapse is a full panel (record, replay, Full/Short, three exports); the palette menu has "Colours 16 · Extract from canvas"; Open canvas is a browsable list with a view switch.
- Fix: grid size and colour go in the guides settings; Timelapse becomes a dockable panel; Extract palette… opens a small dialog; canvases open from the + button and Home.

### PA-11 · High · Paint · Brush settings are a tall popup that cannot float
- Shot: paint-d-brush-picker-drop.png
- Wrong: 14 pages of settings in a dropdown attached to the tool bar. It hides the canvas you test on, closes on a click outside, and its last row is cut (Flip Y). The Brushes module edits the same settings.
- Fix: make it a panel that opens floating and can be docked. Same panel, same code as the Brushes module.

### PA-12 · Medium · Paint · Same setting, different control and name
- Shot: paint-d-brush-picker-drop.png, paint-c-brush-tool.png
- Wrong: Size is a filled bar in the tool bar and a thin line with a knob in the popup; "Steady" in the bar is "Stabilizer" in the popup; in the popup "Size" and "Tip type" are brighter than their siblings and the switches are bold.
- Fix: one slider style per place (filled bar in bars, thin in panels, no round knob); one name: Stabilizer; one label weight.

### PA-13 · Medium · Paint · Tool bar is not the same shape per tool
- Shot: paint-c-brush-tool.png, paint-d-bar-eraser.png, paint-d-bar-rect.png, paint-d-bar-fill.png, paint-d-bar-select.png, paint-e-edit-transform.png
- Wrong: icons before some sliders, none in Fill; values are sliders in Brush, plain number chips in Fill and Select; "Hard round" and "Eraser settings" open a popup but have no arrow; Smooth, Symmetry, Pixel-perfect and Ruler are four filled orange chips in a row when on. Labels sit 3 px lower than the bar's other text.
- Fix: fixed order: tool, preset (with arrow), values, switches. One value control. On = accent icon without a filled box.

### PA-14 · Medium · Paint · Same choice in the rail and in the bar
- Shot: paint-d-bar-rect.png, paint-d-bar-select.png
- Wrong: Rect and Ellipse are two rail tools and also a switch in the Rect bar; the select bar has an Ellipse toggle.
- Fix: one Shape tool and one Select tool in the rail with the variants in the bar, not both. No flyouts (owner).

### PA-15 · Medium · Paint · Rail: holes, random key badges, six colours
- Shot: example/paint-ex.png
- Wrong: 20 tools in two columns with three empty cells; six tools carry a key cap that covers half their icon (S, K, N, C, Y) and the other fourteen have none; icons in six hues although group colours repeat elsewhere with other meanings.
- Fix: group with a thin gap instead of holes; keys only in tooltips; neutral icons with the current one in accent (or at most colour by group, quieter).

### PA-16 · Medium · Paint · Default dock heights waste the best space
- Shot: example/paint-ex.png, empty/paint-empty.png
- Wrong: at 900 px the Colour dock cuts the second palette row in half, Brushes shows 2 of 57 brushes, Layers has empty space, and each dock has its own scrollbar.
- Fix: better default split (smaller wheel, Brushes at least 5 rows); size docks to whole rows.

### PA-17 · Low · Paint · Dock tabs switch between icon and label
- Shot: empty/paint-empty.png, example/paint-ex.png, paint-e-layer-effects-window.png
- Wrong: Layers + three icons, then Layers + History with labels, then two icons + Effects. The set of tabs and their look depends on the state.
- Fix: fixed set; current tab icon + label, the others icon only, always.

### PA-18 · Low · Paint · Layers dock noise
- Shot: example/paint-ex.png
- Wrong: permanent hint "Ctrl or Shift click to pick layers"; an orange box around every visible eye, so a normal state is as loud as the current tool; a "Rulers" layer in the list when no ruler was made; six unlabelled toggles.
- Fix: hint goes in the tooltip; eyes neutral, dimmed when hidden; rulers layer only once one exists.

### PA-19 · Medium · Paint · Dialog buttons and fields differ per dialog
- Shot: paint-d-dlg-delete.png, paint-d-dlg-rename.png, paint-d-dlg-export.png, paint-d-dlg-resize.png, paint-d-dlg-new-canvas.png
- Wrong: the main button is filled in Export, Resize and New canvas, plain in Rename and Delete; New canvas shows an Esc cap on Cancel, the others do not; buttons are left-aligned under the text; Export has icons instead of labels for name and colour space; in New canvas four kinds of "selected" are visible at once (filled row, outlined + underlined, filled chip, ringed swatch); Print looks like an empty heading because its list is below the fold.
- Fix: one footer: right-aligned, Cancel then the main action filled (red fill for delete). Text labels on fields. One selected look.

### PA-20 · Medium · Paint · One icon, many meanings
- Shot: paint-b-burger-filter.png, paint-b-burger-edit.png, paint-a-burger-file.png, paint-d-dlg-export.png
- Wrong: Gaussian blur = Vignette (three lines); Lens blur = Halftone; Motion blur = Offset (move cross); Radial blur = Rotate; Add noise = Glow; Pixelate = Dither = Layout grid = TIFF; Emboss = Posterize = Layers = PSD; Copy = Paste = Copy canvas. An empty circle (the fallback) is used for Open in Generate, Make seamless, Tip from clipboard and WebP. Float uses a folder.
- Fix: no icon where there is no clear one (filters, file formats). Keep icons for common commands. Test that no menu shows the fallback circle.

### PA-21 · Low · Paint · Filter list
- Shot: paint-b-burger-filter.png
- Wrong: 20 rows; "Offset…" and "Offset by half" are one feature; "PSX 15-bit" is jargon.
- Fix: groups Blur, Sharpen, Pixel, Stylise, Tile as submenus or headings; "Offset by half" becomes a button in Offset.

### PA-22 · Low · Paint · Nothing on right-clicking the canvas
- Shot: paint-b-ctx-canvas.png
- Fix: a short menu (Undo, Paste, Select all, Transform, Flip view), or say in the docs that right-click picks a colour, if that is the plan.

### PA-23 · Low · Paint · Spelling mix
- Shot: example/paint-ex.png, paint-b-brushes-category.png, paint-b-palette-presets.png
- Wrong: brush "Watercolor" in category "Watercolour"; "Grayscale" beside "Colour".
- Fix: one spelling (the app uses British) with a word list test.

### PA-24 · Low · Paint · Status bar empty when no canvas is open
- Shot: empty/paint-empty.png
- Fix: hide it, or show the project folder.

## C. Home, project dialogs, guide

### HO-01 · High · Home · Guide sends beginners to hidden modules
- Shot: harness/guide_plan.png, harness/guide.png
- Wrong: the "A small 2D game" plan has Open Pixel, Open Tiles and Open Audio. All three are on the HIDDEN list (src/app/suite.rs:501). guide.rs builds the button from the module catalogue without checking `built` (guide.rs card closure). The plan rows on the first page also show Texture, Jams, Mind, Playtest and Audio icons.
- Fix: build plans only from available modules (Paint for the character, Level or Forge for the level), or hide a step whose module is hidden. Add a test.

### HO-02 · Medium · Home · Plan cards are half empty and uneven
- Shot: harness/guide_plan.png, harness1024/guide_plan.png
- Wrong: five cards of different heights (315 to 380 px) with 200 px of nothing under the button. The code sets the inner minimum height to the tallest card after content is already placed, so each card gets "own height + tallest".
- Fix: set the height once around the frame, equal for all, sized to content.

### HO-03 · Medium · Home · Two search fields side by side
- Shot: harness/wall.png
- Wrong: "Search Kiln Ctrl K" in the bar and "Find a module or file" in the page, the second with a heavy white focus frame that is the brightest thing on Home.
- Fix: one. On Home the big field is the search (same results as Ctrl K) and the bar field is hidden there. Softer focus ring.

### HO-04 · Medium · Home · Project actions in two places
- Shot: harness/wall.png, harness/prefs.png
- Wrong: the project is chosen in a dropdown on the left and again in a Projects card on the right; New project and Open folder are on the right, Clone from GitHub on the left. "Open folder" does not say it opens a project. Both sides say "No project".
- Fix: one project area: current project (dropdown with recent projects, New, Open, Clone, Settings). The right column shows only the open project's work.

### HO-05 · Medium · Home · Every module listed twice
- Shot: harness/wall.png
- Wrong: six pinned tiles, then the same six again in the columns (10 modules in all). Three of five groups have one entry (Game: Forge, Writing: Story, Levels: Level) with a coloured heading and rule each. Outlined rows inside outlined groups add 20 boxes.
- Fix: one list of 10 with pinned first, or keep the columns and drop pinning until there are more modules. No outline on rows.

### HO-06 · Low · Home · Headings jump between states
- Shot: harness/wall.png, harness/wall_project.png
- Wrong: "All modules" shows only with a project open, pushing the list down 34 px. "Arrange modules", a rare action, sits in the first spot of the section. "drag a module here" reads as if the row were empty though it is full.
- Fix: same layout in both states; Arrange as a small icon at the end of the heading; hint only on an empty slot.

### HO-07 · Low · Home · Project cards say little
- Shot: harness/wall_project.png
- Wrong: "Mine" asks "Who are you?" and the only button is "Someone else…"; "Tasks: No open tasks" and "Open Board" with a folder icon; fixed-height boxes with an empty lower half; their left edge is 4 px to the right of the heading.
- Fix: "Choose your name"; Board's own icon; boxes sized to content; one left edge.

### HO-08 · Medium · Home · Content pinned to 180 px left with the lower half bare
- Shot: harness/wall.png
- Wrong: on 1600 × 900 the bottom 40% is only wallpaper, while recent files (planned in design.md, M-Home) are not there.
- Fix: put Recent files with thumbnails under the pinned row; hide it when empty.

### HO-09 · High · Dialogs · Five kinds of confirm dialog
- Shot: modals/modal_recover.png, modals/modal_unsaved_close.png, modals/modal_new_project.png, modals/modal_kit_addons.png, modals/modal_import_godot.png, modals/modal_drop_choice.png
- Wrong: main button first on the left in Recover, New project, Clone, Import, Addons and Project settings, but last on the right in Unsaved changes. Some buttons have icons (× Later, bin Discard, × Not now), others not. Unsaved has an icon by its title, the rest do not. Titles are small text without the strip Paint's dialogs have. Widths 370, 430, 450, 470 and 490.
- Fix: all on the one dialog frame (SH-07): title strip, text, right-aligned footer, main action last. Two widths.

### HO-10 · Medium · Dialogs · Missing glyph and placeholder text
- Shot: modals/modal_unsaved_close.png, modals/modal_import_godot.png, modals/modal_kit_addons.png
- Wrong: Save changes shows an empty circle because the "save" glyph does not exist (app/shell/windows.rs:146). "Make  a Kiln game?" and " needs it to play…" have a gap where a name should be: probably only because the harness passes no name, check in the real app.
- Fix: add the glyph; write the sentence so it still reads if the name is empty.

### HO-11 · Medium · Dialogs · "499418 h ago"
- Shot: modals/modal_recover.png
- Wrong: age is shown in hours whatever its size, and the sentence is tangled ("not saved when it last closed from … ago"). The number itself comes from the harness's fake date, the format does not.
- Fix: a shared "ago" helper (minutes, hours, days, then a date): "Kiln closed before saving your work, yesterday at 14:20."

### HO-12 · Medium · Project settings · Cramped and unclear
- Shot: modals/modal_project_settings.png, modals1024/modal_project_settings.png
- Wrong: labels sit at the top, middle or bottom of their row; "This computer only" wraps to three lines twice; the fields stop 70 px short of the edge; "Pinned" is a checkbox with a label left while the next one has its label right; radio and checkbox off states are nearly invisible; "Game files / Git / Make them again on each computer" is not understandable; "Take off the list…" is red though nothing is deleted.
- Fix: shared property rows; one note "Colour and notes stay on this computer"; "Keep game files in Git: No, rebuild on each computer / Yes"; plain "Remove from list…".

### HO-13 · Low · Dialogs · Wording
- Shot: modals/modal_new_project.png, modals/modal_clone_from_git_error.png, harness/wall.png
- Wrong: "In…" as the folder button; "Clone from GitHub" opens "Clone from Git" whose button is "Download and open"; the error is yellow (warning) and gives no next step.
- Fix: "Folder" with a Change button; one name for clone; error in the error colour with "Check the address or your connection" and Try again.

### HO-14 · Medium · Home · 1024 px: project cards below the fold
- Shot: harness1024/wall.png, harness1024/wall_project.png
- Wrong: New project is not visible without scrolling, a permanent scrollbar appears although design.md says Home fits.
- Fix: follows from HO-04.

### HO-15 · Low · Settings at 1024
- Shot: harness1024/customize.png
- Wrong: three docks in a window leave one pattern tile per row.
- Fix: follows from SH-04 and SH-19.

(modals/modal_confirm_off.png and modals1024/modal_confirm_off.png show plain Home with no dialog: the shot missed, so the "turn off" question is unreviewed.)

## D. Brushes

### BR-01 · High · Brushes · Real product names and look-alike badges on every row
- Shot: example/brushes-ex.png, brushes-apps-toggle.png
- Wrong: "Clip Studio Paint", "Photoshop" and "Procreate" are named, and up to four small app badges sit before each of ~20 settings. design.md: never name a real product except tools Kiln integrates (the badges have a written exception, the names do not). It is also the largest source of clutter in the module: 60+ coloured marks on one page.
- Fix: no badges on rows. One "Works in" filter at the top; when a target is chosen, rows it lacks are dimmed. Ask the owner whether app names stay in the export and preview lists.

### BR-02 · High · Brushes · Too many settings at once
- Shot: example/brushes-ex.png, brushes-category-tip-shape.png
- Wrong: 20 categories and 15 to 25 rows each, all at one level; "Spacing dynamics" is 17 unlabelled icons over two lines; "Engine", "Limits & properties", "Materials" give no hint of what is inside.
- Fix: a Basic view (size, opacity, flow, spacing, tip, texture, pressure) and All settings; 5 to 6 groups that fold; spacing dynamics as a picker "Add a driver".

### BR-03 · High · Brushes · Same job as Paint's brush popup, built separately in look
- Shot: example/brushes-ex.png vs paint-d-brush-picker-drop.png
- Wrong: categories, names, slider style, row height and order differ between the two.
- Fix: one brush settings panel used in both (matches the planned merge of Paint and Brushes, F21).

### BR-04 · Medium · Brushes · Selected brush is a solid orange slab
- Shot: example/brushes-ex.png
- Wrong: "Watercolor" is the same colour as Export, centred like a button, while the chosen category beside it is a neutral row. "My brushes" is a text field in "This set" and also a heading below. Saved brushes use + and × beside a star with no words.
- Fix: neutral selected row, left aligned, with a stroke preview as in Paint; rename the set field; + and × become "Add to set" and a bin in the row menu.

### BR-05 · Medium · Brushes · Sliders are louder than the values
- Shot: brushes-category-tip-shape.png
- Wrong: 24 px white-ringed knobs with orange tracks on every row; Paint uses thin quiet sliders. The panel is a column of circles.
- Fix: the thin panel slider everywhere.

### BR-06 · Medium · Brushes · Label problems
- Shot: brushes-category-tip-shape.png
- Wrong: "Roundness / thickn…", "Rotation (stroke ↔ …" are cut although there is room; brighter labels mean "changed" with nothing saying so; switches put their label at a third x position; "50 px", "70.0 %", "0 °", "0.00" use four number formats.
- Fix: property row with fixed label column; a small dot for changed (as in the category list); one number format.

### BR-07 · Medium · Brushes · Preview column wastes space and repeats warnings
- Shot: example/brushes-ex.png
- Wrong: preview strokes are 260 px wide in a 700 px column; "4 of your changes don't exist here · shown at 80%" three times in yellow; on Dark the strokes are almost invisible (dark blue on black).
- Fix: full-width strokes; one summary line; pick a light stroke colour on Dark.

### BR-08 · Low · Brushes · Title shown three times
- Shot: brushes-category-tip-shape.png
- Wrong: "Tip shape" in the category list, as dock tab and as heading. The dock tab renames itself with the choice.
- Fix: dock tab stays "Settings", one heading.

### BR-09 · Medium · Brushes · 1024 px: previews cut off
- Shot: 1024/narrow-brushes-ex.png
- Wrong: the preview column runs past the window edge: background choice, app names and strokes are cut.
- Fix: adaptive dock folding (shared host).

### BR-10 · Low · Brushes · Module bar is an outlined card
- Shot: every Brushes, Fonts, Rig, Vector shot
- Wrong: a rounded outlined box floating 4 px inside the window, while Paint's bar is flush. Fonts adds a second outlined bar under it.
- Fix: one flush bar for all modules.

## E. Fonts

### FO-01 · Medium · Fonts · The character grid is there twice
- Shot: example/font-ex.png
- Wrong: the centre is the grid and the Glyph dock repeats the same grid in small, below the glyph's own settings.
- Fix: show the small grid only in Draw mode.

### FO-02 · Medium · Fonts · Three layers of tabs plus duplicates
- Shot: example/font-ex.png
- Wrong: mode switch (Characters, Draw, Print & scan), dock tabs (Sets, Accents), filter (All, Not drawn yet), and a "Font info" button for a dock that is already open. "4 / 94 drawn" in the bar, "4 of 52 drawn" in the page, "4/52" in the dock, "94 characters" in the status bar.
- Fix: drop the Font info button (dock is in the View menu); show progress once.

### FO-03 · Medium · Fonts · Export popover: title three times, justified text
- Shot: fonts-export-btn.png
- Wrong: "Export" button, "Export" section, "Export font" heading, then "Save .ttf…". The note at the bottom is stretched to both edges; the name field's text touches its edge; the open Export button turns bright orange.
- Fix: the shared export dialog (see X-04), left-aligned text.

### FO-04 · Medium · Fonts · Menu mixes everything
- Shot: fonts-top-menu.png
- Wrong: page actions that are also on Print & scan, a drawing setting as a switch (Pen pressure), a delete, a fallback-circle icon, a tick for "Save template pages…", rows without icon starting further left.
- Fix: template actions live on Print & scan only; pen pressure in the Draw bar; delete in the glyph menu.

### FO-05 · Medium · Fonts · Print & scan is a page of boxes
- Shot: fonts-rclick-set.png (same page as fonts-tab-print.png)
- Wrong: three tall outlined cards, two thirds empty, each with boxed notes with a teal edge; the intro box starts 4 px left of the cards and ends 24 px short of them; a lone switch, a lone slider.
- Fix: three steps in one column beside a larger page preview; plain text instead of note boxes.

### FO-06 · Low · Fonts · Type test has no room to show type
- Shot: example/font-ex.png, 1024/narrow-font-ex.png
- Wrong: the sample line shows the input text in the interface font and the drawn result is squeezed to a 6 px strip at the bottom of the dock.
- Fix: default height that fits one line at the chosen size.

### FO-07 · Low · Fonts · Draw page
- Shot: fonts-tab-draw.png
- Wrong: "The teal lines show the width" but the lines are grey; "Room around it" and "Side room" are home-made terms (type tools say side bearing); Steady has no number while Size has one; the tool column is an outlined box.
- Fix: draw the lines in the colour the text says; term plus tooltip; same slider row for both; shared rail.

### FO-08 · Low · Fonts · Status bar repeats settings
- Shot: example/font-ex.png
- Wrong: "Exports .ttf", "Fallback: off", an empty circle before the name.
- Fix: only facts that change with the work.

### FO-09 · Low · Fonts · First screen
- Shot: empty/font-empty.png
- Wrong: "Start your font" is a wide outlined card with two equal plain buttons above a grid that already invites a click.
- Fix: one line and one button, or drop it.

## B2. Paint at 1024 px

### PA-25 · High · Paint · Docks do not adapt at 1024 × 700
- Shot: 1024/narrow-paint-ex.png
- Wrong: the wheel is cut in half; hex, palette and swatches are not reachable without scrolling in a 100 px dock. design.md says under 60% work area the docks narrow and then fold to icons; here the canvas is at 67% so nothing happens, but the height is the problem.
- Fix: the adaptive rule must look at height too: stack docks as tabs or fold one when a dock would show less than its least useful height.

## F. Ref

Ref is, after Paint, the calmest module: floating bars, flush docks, neutral selected row. Keep its base.

### RE-01 · High · Ref · Add pictures has four doors, notes and arrange have three
- Shot: example/ref-ex.png, ref-top-menu.png, ref-rclick-board.png, ref-rclick-picture.png, ref-palette-plus.png, ref-text-T.png
- Wrong: Add pictures is in the bar, the Items dock (+), the board menu and the picture menu. Add a note is in the ☰ menu, the dock (T) and both right-click menus. Keep on top is in the bar and both menus. The picture menu repeats the whole board menu.
- Fix: bar button for pictures, dock footer for notes, right-click only for the thing clicked. Remove the ☰ menu.

### RE-02 · Medium · Ref · Same settings in the bar and in the menu
- Shot: ref-rclick-picture.png
- Wrong: flip, turn, grey, lock, opacity and delete are in the picture bar and again in the menu, with a slider and checkboxes inside the menu.
- Fix: the menu keeps commands only (flip, turn, front, back, remove); opacity stays in the bar.

### RE-03 · Medium · Ref · Three menu looks in one module
- Shot: ref-top-menu.png, ref-rclick-picture.png
- Wrong: ☰ has icons and key caps; right-click has no icons and plain grey keys; checkboxes push their label right.
- Fix: the one menu row (SH-13).

### RE-04 · Medium · Ref · Status bar used as a manual
- Shot: example/ref-ex.png
- Wrong: "Right-click: flip H · turn R · grey G · lock · front ] · back [ I picks a colour · Tab hides panels" is always there. It says "front ]", the menu says Ctrl+].
- Fix: facts only (items, selection, zoom); keys in tooltips and F1.

### RE-05 · Medium · Ref · Empty state is a bare paragraph
- Shot: empty/ref-empty.png
- Fix: the shared empty state with an Add pictures button and "or drop and paste".

### RE-06 · Low · Ref · Small things
- Shot: ref-keep-on-top.png, example/ref-ex.png
- Wrong: a new note is a huge bright yellow box covering the pictures; list shows "Note: Note … note"; hex codes in typewriter font; new pictures are "Picture 1" instead of the file name; "Keep on top" is a checkbox among icon buttons; docks have a fold arrow but no menu, so they cannot be moved.
- Fix: smaller default note in a softer tone; name from the file; pin icon toggle; shared dock host.

## G. Rig

### RI-01 · Critical · Rig · Red frames around everything in Animate
- Shot: gaps/rig-base.png, harness/rig2d.png
- Wrong: every panel, the bar and the stage get a red outline plus a filled red "ANIMATE" label. It looks like an error, is the loudest screen in Kiln, and breaks "no outlines, orange only for current". Setup instead tints the timeline brown.
- Fix: say the mode once: the Setup / Animate switch, plus a small record dot on the timeline when edits make keys. No frames.

### RI-02 · High · Rig · One bar with 22 to 25 buttons, most without a name
- Shot: gaps/rig-base.png, harness1024/rig2d.png
- Wrong: tools, look, wind, camera, assets, drive controls, modes, view, preview, duplicate, delete, open, new, save and export in one row. Two identical "overlapping squares" icons 80 px apart mean Overlays and Duplicate; an empty circle means Drive controls; a play icon opens a mini preview.
- Fix: tools go to a left rail like Paint; mode switch in the centre; Look, Wind, Camera, Assets and Drive become dock panels; Open, New, Save go to File; duplicate and delete live with the selection.

### RI-03 · High · Rig · Panels opened as popups or stock windows
- Shot: gaps/rigm8-tb440.png (Wind), gaps/rigm8-tb480.png (Camera), gaps/rigm8-end.png (Assets, Drive controls), gaps/rigm-tb640.png (Preview)
- Wrong: Wind is a 600 px dropdown with ten settings over the stage; Camera too; Assets, Drive controls and Preview are egui's stock windows with a fold triangle, cover the tool bar and the Export button, and cannot dock.
- Fix: all five as dock panels that can float (the owner's "popups should be able to float" case).

### RI-04 · High · Rig · Same message in four places
- Shot: gaps/rigm-tb156.png, gaps/rigm-tb188.png
- Wrong: after choosing Bone: a banner over the character, the status bar with the same sentence, a "SETUP · rest pose" label, "SETUP · locked" in the timeline, and "Setup · rest pose · Tab = Animate" across the timeline. In Mesh, an orange text line is added above the banner. The banner hides the head you work on and stays when you change tool.
- Fix: one toast that leaves by itself; one lock note in the timeline.

### RI-05 · Medium · Rig · Layout jumps with tool and mode
- Shot: gaps/rig-base.png vs gaps/rigm-tb156.png
- Wrong: choosing Bone or Mesh inserts a second bar and pushes everything down 50 px; Simple changes the buttons and their positions; the timeline row gains and loses buttons.
- Fix: the tool option bar is always there; Simple dims or hides at the end of the row only.

### RI-06 · Medium · Rig · Shortcut list as an inspector
- Shot: gaps/rigm-tb156.png, gaps/rigc-end.png
- Wrong: with nothing selected the Inspector shows a list of orange typewriter key boxes. A different key style from the rest of Kiln, and it duplicates F1.
- Fix: neutral empty state; keys in F1 via `Tab::actions`.

### RI-07 · Medium · Rig · Layers dock differs from Paint's
- Shot: gaps/rigm12-tb640.png, gaps/rig-base.png
- Wrong: actions at the top instead of the footer; 40 px rows without thumbnails; names indented 135 px with a gap; label sits lower than its icon; lock nearly invisible; the selected row adds an opacity field and shows its name in an orange button cut to "Swit…".
- Fix: Paint's layer row and footer (shared list).

### RI-08 · Medium · Rig · Inspector styling
- Shot: gaps/rigm12-tb640.png, gaps/rigc-rclick-layer.png
- Wrong: orange bar beside every section, so nothing stands out; orange type tags; small labels in a different size from other modules; outlined header card; field columns start at different places; buttons in loose rows ("Key switch", "Bind options to bones", "To group").
- Fix: shared section headers and property rows.

### RI-09 · Medium · Rig · Layer menu
- Shot: gaps/rigc-rclick-layer.png
- Wrong: 15 rows; lock, unlock, hide and show as separate rows though the row already has toggles; keys in brackets "(Ctrl+G)"; import and export arrows for Bring forward and Send backward; a folder for Show selected; submenus without icons start further left.
- Fix: shared menu row; Lock/Unlock and Hide/Show as one row each; right icons.

### RI-10 · Medium · Rig · Look menu gives no picture
- Shot: gaps/rigm4-tb390.png
- Wrong: ten filter names in two lines of text, current one a solid orange chip, "color" beside "Colour" elsewhere.
- Fix: a small grid with a preview each, or live preview on hover.

### RI-11 · Medium · Rig · Timeline row
- Shot: gaps/rig-base.png
- Wrong: 15 controls in one row; "Clip" and "Keys" are menus without an arrow; Key all beside an unlabelled diamond; "length 2.00 s" in lower case; Clean up in red; last tick "2.0" cut; − and + float under the track names; tracks named only X and Y with no layer name.
- Fix: transport left, clip and length centre, view options in a menu; track names "Head · X".

### RI-12 · Low · Rig · Wording
- Shot: gaps/rigm8-end.png, gaps/rigm8-tb440.png
- Wrong: "like Live2D parameters" names a product; Assets tells users to use Generate and Patterns, which are hidden; "handles on canvas", "follow playhead", "search" in lower case; "Bone gravity x"; "1 clips"; notes stretched to both edges.
- Fix: sentence case, no product names, available modules only, plural helper.

### RI-13 · Medium · Rig · 1024 px
- Shot: harness1024/rig2d.png
- Wrong: 20 unlabelled icons in the bar; the timeline controls wrap and leave one 10 px strip of tracks.
- Fix: follows RI-02 and RI-11.

## H. Hidden modules (Pixel, Photo, Particles, Vector, Tiles, UI, Scenes, Texture)

These eight are on the HIDDEN list, so users do not see them now. Severity is for the day they return. Do not polish them one by one: the shared pieces (section X) fix most of this, and Pixel, Photo and Vector are candidates to merge into Paint. Until then the only urgent rule is that nothing visible links to them (X-10).

### HI-01 · High · All eight · None uses the dock host
- Shot: example/pixel-ex.png, example/photo-ex.png, example/vector-ex.png, example/scenes-ex.png, example/uidesign-ex.png
- Wrong: outlined fixed boxes 4 px inside the window, with no header, menu, folding, moving or floating. Paint's docks are flush and can do all of this.
- Fix: dock host and flush bar (X-01, X-02) before any other work on them.

### HI-02 · High · Particles, Vector, Tiles, UI, Scenes, Texture · Selected is the same solid orange as Export
- Shot: example/particles-ex.png, example/tiles-ex.png, example/scenes-ex.png, gaps/tex-shaders-base.png, texmix-pattern-combo.png
- Wrong: selected layer, emitter, scene, screen, shader, blend mode, toggles (Grid, Fog, 3D cube, Code) and combo rows are all orange slabs. Shaders shows five at once. Only Generate and Patterns have a quiet selected row.
- Fix: X-03.

### HI-03 · High · Photo, Texture, Vector, Scenes, Particles · Buttons and text cut at the panel edge
- Shot: example/photo-ex.png, example/texmix-ex.png, example/scenes-ex.png, 1024/narrow-vector-ex.png, 1024/narrow-scenes-ex.png, 1024/narrow-particles-ex.png
- Wrong: at 1600 px already "Dele" (Photo, Texture), "De" and "Sharper" (Photo), "Delete scer" and the Line text (Scenes), Group and Right touching the edge (Vector). At 1024 px also "Righ", "Botto", "Delet", "From Sto" and the second preset column in Particles. Scene names are always cut ("Meeting Ember · …") although only the step count is hidden.
- Fix: button rows wrap or become an icon footer; add these screens to the overflow test at both sizes.

### HI-04 · Medium · Photo, Pixel, Texture, Vector, Scenes · Text buttons where Paint has an icon footer
- Shot: example/pixel-ex.png, example/photo-ex.png, example/vector-ex.png, example/texmix-ex.png
- Wrong: Up, Down, Duplicate, Delete, Group, Merge, "+ Add a layer" are text buttons of uneven width in loose rows. Photo has about 30 in one panel, Vector 13.
- Fix: one layer list with one footer (X-06).

### HI-05 · Medium · Photo, Texture, Vector, Particles · Sliders and labels the wrong way round
- Shot: example/texmix-ex.png, example/vector-ex.png, gaps/tex-generate-base.png, gaps/texs-end.png, example/particles-ex.png
- Wrong: three layouts inside Texture alone: slider, value, label (Build, Screen effects); label above slider (Generate, Patterns); centred label before the control (Shaders). Opacity is "1.000", not 100%. Labels after a number of changing width never line up. In Particles the second field of a pair sits 2 to 4 px lower.
- Fix: X-05.

### HI-06 · Medium · Pixel, Photo · Duplicate Paint
- Shot: example/pixel-ex.png, pixel-top-menu.png, example/photo-ex.png, photo-tool-crop.png
- Wrong: both redo Paint's tools, layers, colour and export with fewer features. Pixel gives its layers one visible row in the timeline while the canvas is mostly bare, has "Filled box" in the bar for every tool, and hides a New sprite form that "starts over" in ☰. Photo's tools are text chips without icons and its panel shifts down when the tool changes.
- Fix: merge into Paint: Pixel as a workspace, Photo's crop, arrow and hide as tools. Ask the owner first, features must not be lost.

### HI-07 · Low · Photo · Icons and one thing to check
- Shot: example/photo-ex.png, photo-blur.png
- Wrong: Turn left and Turn right share one icon; Flip uses emoji arrows; Trim has the text icon. In photo-blur the red arrow is grey-brown: either a bug in Blur or left over from an earlier click in the script. Check by hand.
- Fix: X-07.

### HI-08 · Medium · Particles · Several doors for one action
- Shot: example/particles-ex.png, particles-top-menu.png, particles-make-from-scratch.png, particles-rclick-emitter.png
- Wrong: adding an emitter is under + and in the ☰ menu, with "Make one from scratch" beside them, which works on the whole effect and does not say so. Duplicate and Delete are under the list and in the right-click menu. Visibility is an orange dot. The Snow preset looks blank and Hearts look like crosses.
- Fix: + for emitters, "New effect" for the whole; eye icons; still previews taken at a good moment.

### HI-09 · Medium · Vector · One endless panel
- Shot: example/vector-ex.png, vector2-align-left.png
- Wrong: look, position, align, arrange, page and layers in one scrolling column, so with a shape selected the layer list is below the fold; the object's name floats between Gradient fill and At with no label; To front and To back share the move cross; Middle uses emoji arrows; the lock icon looks the same locked or not; layer names are centred.
- Fix: Layers as its own dock; align as six icons; properties in groups.

### HI-10 · Medium · Tiles · Too many "on" styles and doors
- Shot: example/tiles-ex.png, tiles-tileset-plus.png, tiles-top-menu.png, tiles-layers-plus.png, tiles-export.png
- Wrong: in one view selected is an orange outline (Map), a blue outline (Pick tiles), a filled slab (Grid, layer) and an orange dot (visible). New tileset, Import and Add a layer are both under + and in ☰; "Save this tileset as PNG" is in ☰ and Export. The Opacity slider has no value. The layer box shows two rows and scrolls while the panel below is empty. The tile preview strip is 32 px high in a 370 px wide panel. The status pill hangs off the map's lower edge.
- Fix: one entry each, X-03, let the list and tiles use the free space.

### HI-11 · Medium · UI design · Panel and naming
- Shot: example/uidesign-ex.png, uidesign-add-screen.png, uidesign-export.png, uidesign-tab-preview.png
- Wrong: eleven Add buttons of which two have an icon; "Colour · Colour", "Centre · Centre" and "Text · Text" say the type twice; ☰ beside each screen opens a rename form and sits at a different x per row; visibility is a white dot in a box; new screens are "Screen" then "Screen 4"; Preview keeps all editing panels open; the Sizes strip cuts a third of the stage; the click on Export showed no menu in the shot.
- Fix: Add as one icon grid; type only as icon; rename by double-click; preview hides the panels.

### HI-12 · Medium · Scenes · Unclear controls
- Shot: example/scenes-ex.png, empty/scenes-empty.png, scenes-character-combo.png
- Wrong: "Step" in the bar has an undo-like arrow and stands apart from "+ Step" below; step cards read "1 —"; the menu picture is a setting inside each scene; name fields have no field background, so they read as labels; the empty state has a filled button brighter than Export and text that names a menu path; "1 steps".
- Fix: shared property rows and fields; name the bar action for what it does; plural helper.

### HI-13 · Medium · Texture · Five tabs that feel like five programs
- Shot: example/texmix-ex.png, gaps/tex-generate-base.png, gaps/tex-patterns-base.png, gaps/tex-shaders-base.png, gaps/tex-nodes-base.png, gaps/texs-end.png
- Wrong: name field, project state, view options and export are in different places per tab. "Generate" is a tab and also a mode inside Patterns. Build has "Normal map" (a view) and "Normal map…" (a file) in one bar. Screen effects has no module bar content, a "TEMPLATES - click to add to the stack" caption, 20 full-width buttons and its own export row. 3D preview has a bright orange frame. "color" and "colour" both appear.
- Fix: one layout: list left, preview centre with one view bar, properties right, one Export.

### HI-14 · Medium · Texture · Node graph
- Shot: gaps/tex-nodes-base.png, gaps/texn-add-node.png
- Wrong: node text is about 8 px and hard to read at the default zoom; three hint lines on the canvas; "+ Add node" opens a 600 px wide list with words only at the left edge; node headers are saturated red, blue and purple; close is a letter x.
- Fix: the shared node canvas style (same as Story and Mind), readable default zoom, narrow searchable add list, hints in F1.

### HI-15 · Medium · Texture · Export popover is a form
- Shot: gaps/texg-export.png, gaps/texp-export.png, gaps/texn-export.png
- Wrong: 15 rows, with frame grid, loop, size and fps typed inside a menu; GIF has an icon and the other four formats do not; the node version puts the same formats in one wrapped line; "Export" repeated as heading.
- Fix: X-04.

### HI-16 · Low · Texture · Colour picker is the stock one
- Shot: texmix-dark-colour.png
- Wrong: egui's square with "U8" and R, G, B drag fields, covering the settings above it.
- Fix: X-08.

## X. Across modules

Fix these first. Each is one shared piece, and most findings above disappear with them.

### X-01 · Critical · Every panel is a dock, every dock can float
- Shot: gaps/rigm8-end.png, paint-d-brush-picker-drop.png, gaps/paintf-filter-motion.png, shell2-git-tracker.png
- Wrong: only some modules use the dock host. Elsewhere: fixed boxes, dropdowns holding whole panels, stock windows, modal windows.
- Fix: `dock::host` everywhere. Rule: if it has settings you try out while looking at the work, it is a dock (floating or docked); if it asks one question, a dialog; if it is a list of commands, a menu. Owner's words: "Prioritize docks over popups".
- To convert: Paint brush settings, filters, adjustments and timelapse; Rig wind, camera, assets, drive controls and preview; Ref docks; all panels of the hidden modules. Pen pressure goes to Settings instead (owner).

### X-02 · High · One module bar
- Shot: example/paint-ex.png vs example/brushes-ex.png, gaps/rig-base.png, example/vector-ex.png
- Wrong: flush in Paint; outlined, inset and with a coloured underline elsewhere; doubled in Fonts; 25 items in Rig. Tools are icons in a rail (Paint) or text chips in the bar (Photo, Vector, Tiles).
- Fix: `theme::bar`, flush, fixed order: mode, current tool's options, view, Export. Tools always in the left rail, all visible, no flyouts.

### X-03 · High · One "selected", one "on"
- Shot: example/tiles-ex.png, paint-d-dlg-new-canvas.png, gaps/tex-shaders-base.png, shell1-search.png
- Wrong: at least seven looks: solid orange, orange outline with underline, white, blue, green or pink outline, neutral row, ring, tick.
- Fix: selected row = neutral fill with an accent edge or icon; current tab = one underline; on = accent icon or switch. Solid orange only for the one main action on a screen.

### X-04 · High · One export dialog
- Shot: fonts-export-btn.png, vector2-export.png, tiles-export.png, gaps/texg-export.png, particles-export.png, paint-d-dlg-export.png
- Wrong: Paint has a dialog; the others a popover with a repeated title, mixed icon and no-icon rows, or forms inside a menu. The open button turns brighter orange.
- Fix: one dialog: format list left, options right, file name, Export. Modules supply formats only.

### X-05 · High · One property row and one slider
- Shot: brushes-category-tip-shape.png, example/texmix-ex.png, gaps/tex-generate-base.png, gaps/rigm12-tb640.png
- Wrong: label before, after, above or centred; round white knobs in most modules and thin bars in Paint; 0.600, 1.30, 1.000 and 70.0 % side by side.
- Fix: `slider_row`: label left in a fixed column, thin slider, value right-aligned. Percent for 0 to 1 values.

### X-06 · High · One layer list
- Shot: example/paint-ex.png, gaps/rig-base.png, example/photo-ex.png, example/vector-ex.png, example/uidesign-ex.png
- Wrong: visibility is an eye, checkbox, orange dot or white dot; names left or centred; actions above, below, as text or as icons.
- Fix: Paint's row and footer as a shared list, used by Rig, Ref and the hidden modules.

### X-07 · Medium · One icon, one meaning
- Shot: paint-b-burger-filter.png, gaps/rig-base.png, example/photo-ex.png, texmix-add-layer-menu.png, gaps/texn-presets.png
- Wrong: icons repeat with other meanings (PA-20, RI-02), fall back to an empty circle, or appear on two rows of a list because the label happens to match an icon name ("Grid", "Checker" with a tick, "Flipbook" with a mirror).
- Fix: icons are chosen per command, never by label. A list has icons on all rows or none. Test: no fallback circle, no icon with two commands in one module.

### X-08 · Medium · One colour picker
- Shot: texmix-dark-colour.png, example/pixel-ex.png vs example/paint-ex.png
- Fix: Paint's wheel, palette and recent colours as the popup behind every swatch. No pattern behind it.

### X-09 · Medium · One menu row, one empty state, one window frame
- Shot: see SH-07, SH-13, SH-14, HO-09, RE-05; empty/photo-empty.png, empty/tiles-empty.png
- Fix: `menu_item`, `theme::empty_state`, `dialog_window` for all. Empty state: icon, one line, one button.

### X-10 · High · Nothing visible may lead to a hidden module
- Shot: harness/guide_plan.png, paint-a-burger-file.png, gaps/rigm8-end.png
- Wrong: the guide (HO-01), Paint's File menu (PA-08) and Rig's Assets text (RI-12) do.
- Fix: one helper that returns nothing for a hidden module, and a test over all links and texts.

### X-11 · Medium · Godot and other product names
- Shot: particles-export.png, tiles-export.png, gaps/texs-code.png, gaps/texn-export.png, modals/modal_import_godot.png, example/brushes-ex.png
- Wrong: "Godot scene (CPUParticles2D)…", "GODOT 4 SHADER", "Godot 4 screen shader", and app names in Brushes.
- Fix: "Kiln game" for our own path. Keep "Godot" only where a file really is for plain Godot or comes from it, without class names.

### X-12 · Medium · Hints written on the canvas and in the status bar
- Shot: gaps/tex-nodes-base.png, example/ref-ex.png, vector2-tool-points.png, example/photo-ex.png
- Fix: status bar holds facts; one short hint only while a multi-step tool is running; the rest in F1.

### X-13 · Low · Spelling and case
- Shot: gaps/tex-shaders-base.png, example/paint-ex.png, gaps/rigm8-tb440.png, example/particles-ex.png
- Fix: British "colour", sentence case, "×" not "x" between sizes, plural helper. A word list test catches it.

### X-14 · High · Small windows
- Shot: 1024/narrow-paint-ex.png, 1024/narrow-brushes-ex.png, 1024/narrow-vector-ex.png, harness1024/rig2d.png
- Wrong: only the top bar adapts. Panels keep their width and height and cut their content.
- Fix: folding belongs to the dock host and looks at width and height. Nothing cut at 1024 × 700 as a test for every visible module.

## R. What makes Paint clean (reference for the other modules)

- The canvas gets the room: two narrow side columns, everything else is work area.
- Docks are flush panels separated by thin dark gaps, with no outline around them.
- One dock header: icon and name, tabs in the same row, menu at the end. The same on every dock.
- Tools live in one rail on the left, always in the same place, all visible.
- One bar shows only the current tool's options and changes with the tool, not in height.
- Selected rows are quiet: neutral fill. Orange is kept for the current tool and the main action.
- Lists show pictures (layer thumbnails, brush strokes), names left aligned.
- List actions are one row of small icons in the dock footer.
- Text is 12 px, one weight for labels, compact rows.
- Sliders are thin bars with the value inside or at the right.
- Zoom is a small floating pill; the status bar has facts only.
- Docks can be dragged, tabbed, floated and saved as workspaces.

Still to improve in Paint, in order:
- blank filter windows (PA-01), then make them floating panels (PA-02)
- brush settings as a dock (PA-11)
- File and Image menus sorted (PA-07, SH-02)
- quieter tool bar with one shape for all tools (PA-13)
- one mirror tool instead of Symmetry modes (owner, see Y)
- one icon per meaning (PA-20)
- default dock sizes, also on small windows (PA-16, PA-25)

## Y. Checked against the owner's earlier messages

- Tools: "put all available tools in the left side bar". So PA-14 means one rail tool per real tool with its variant in the bar, never a flyout or a "more" button.
- Symmetry: "replaced by a single mirror tool where you can draw a line and mirror anywhere". This replaces the fix in PA-04 and PA-13 for that popup.
- Brush name in the bar: "sending to settings its weird". Use an icon with a short label ("Brush settings") that opens the dock from PA-11. The name stays plain text or goes.
- Ruler: "enabled but i dont see any rules". Same cause as PA-18: a Rulers layer and an "on" state without any ruler. Show nothing until one is drawn.
- Pen pressure: settings submenu, no dock and no bar icon. Fonts (FO-04) should follow.
- Home: compact, no scrolling, no big buttons, modules visible, no templates, no module switcher. HO-05 must keep all ten modules on screen. HO-08 may add recent files only if everything still fits without scrolling.
- Pattern: stays as background, but not behind things it harms (SH-08, X-08).
- Decided earlier and not reopened: Fonts keeps its sets, Brushes gets a wider settings panel (so BR-06's cut labels should go), every mockup control in Settings gets built.
- Undo in the bar and in Edit (SH-03) is a double entry on paper. Menus normally list every command, so the owner should confirm that the menu does not count as a second entry.

## Z. Images reviewed

- 357 of 357 images opened, none failed to open.
- Method: the resting screen of each module at full size. Shots that differ from it in one place were compared by program and the changed areas viewed at full resolution. Some empty and 1024 px shots were viewed side by side at 50 to 75% size.

Shots that do not show what their name says, so these states are not reviewed:
- modals/modal_confirm_off.png and modals1024/modal_confirm_off.png: plain Home, no dialog
- paint-d-bar-text.png: still the Fill tool, so the Text bar is unseen
- tex-tab-generate, -patterns, -shaders, -nodes and the same four in empty/ and example/: blank, these tabs need a real graphics card (their content was reviewed from gaps/)
- photo-open.png, vector2-open-svg.png: the file dialog is not in the shot
- uidesign-export.png, scenes-export.png: no menu visible
- Right-click shots without a menu: paint-b-ctx-canvas, brushes-rclick-brush-row, fonts-rclick-set, photo-rclick-canvas, pixel-rclick-canvas, scenes-rclick-stage, texmix-rclick-layer, uidesign-rclick-layer, vector2-rclick-circle, -page and -star, gaps/texn-rclick-graph and -node. Either there is no menu or the click missed. Check by hand.

Not in the set at all: the real first-run screens, the update window, dragging a dock, hover and disabled states in motion.

### Top level (174)

- brushes-apps-toggle.png
- brushes-category-tip-shape.png
- brushes-changed-chip.png
- brushes-combo-blend-mode.png
- brushes-combo-draws-like.png
- brushes-combo-painting-mode.png
- brushes-new-brush-menu.png
- brushes-preview-dark.png
- brushes-rclick-brush-row.png
- brushes-save-to-mybrushes.png
- fonts-export-btn.png
- fonts-font-info-btn.png
- fonts-glyph-copy.png
- fonts-rclick-glyph.png
- fonts-rclick-set.png
- fonts-tab-draw.png
- fonts-tab-print.png
- fonts-top-menu.png
- paint-a-burger-file.png
- paint-a-burger.png
- paint-b-brush-library.png
- paint-b-brush-save-popup.png
- paint-b-brushes-category.png
- paint-b-brushes-view-toggle.png
- paint-b-burger-edit.png
- paint-b-burger-filter.png
- paint-b-burger-image.png
- paint-b-burger-layer.png
- paint-b-burger-select.png
- paint-b-burger-view.png
- paint-b-ctx-canvas.png
- paint-b-ctx-layer-row.png
- paint-b-ctx-tab.png
- paint-b-dock-menu-brushes.png
- paint-b-dock-menu-colour.png
- paint-b-dock-menu-layers.png
- paint-b-layer-blend-combo.png
- paint-b-palette-menu.png
- paint-b-palette-presets.png
- paint-c-brush-tool.png
- paint-d-bar-eraser.png
- paint-d-bar-fill.png
- paint-d-bar-gradient.png
- paint-d-bar-rect.png
- paint-d-bar-select.png
- paint-d-bar-text.png
- paint-d-brush-picker-drop.png
- paint-d-dlg-delete.png
- paint-d-dlg-export.png
- paint-d-dlg-new-canvas.png
- paint-d-dlg-rename.png
- paint-d-dlg-resize.png
- paint-d-sub-import.png
- paint-d-sub-open-canvas.png
- paint-d-sub-references.png
- paint-d-sub-timelapse.png
- paint-d-symmetry-drop.png
- paint-d-tb-btn879.png
- paint-d-tb-btn912.png
- paint-d-tb-ruler.png
- paint-e-edit-transform.png
- paint-e-filter-gaussian-window.png
- paint-e-image-adjustments-sub.png
- paint-e-image-turn-flip-sub.png
- paint-e-layer-effects-window.png
- paint-e-view-docks-sub.png
- paint-e-view-paint-settings-sub.png
- paint-e-view-workspace-sub.png
- particles-add-emitter.png
- particles-bg-light.png
- particles-export.png
- particles-make-from-scratch.png
- particles-rclick-emitter.png
- particles-rclick-preset.png
- particles-shape-combo.png
- particles-top-menu.png
- photo-blur.png
- photo-export.png
- photo-fit.png
- photo-open.png
- photo-rclick-canvas.png
- photo-tool-crop.png
- photo-tool-text.png
- pixel-ex.png
- pixel-export.png
- pixel-hardware-combo.png
- pixel-mirror.png
- pixel-palette-combo.png
- pixel-rclick-canvas.png
- pixel-top-menu.png
- ref-add-pictures.png
- ref-keep-on-top.png
- ref-palette-plus.png
- ref-rclick-board.png
- ref-rclick-item.png
- ref-rclick-picture.png
- ref-text-T.png
- ref-top-menu.png
- scenes-add-scene.png
- scenes-add-step.png
- scenes-character-combo.png
- scenes-export.png
- scenes-rclick-scene.png
- scenes-rclick-stage.png
- scenes-tab-play.png
- shell1-export-menu.png
- shell1-f1-help.png
- shell1-help-menu.png
- shell1-search.png
- shell1-settings-menu.png
- shell1-tab-context.png
- shell1-user-chip.png
- shell2-git-tracker.png
- shell2-looks-and-storage.png
- shell2-preferences.png
- shell2-team-and-account.png
- shell3-file-menu-scrolled.png
- shell3e-file-menu-empty-b.png
- shell3e-file-menu-empty.png
- shell4-palette-about.png
- shell4-palette-feature-usage.png
- shell4-palette-new-project.png
- shell4-palette-project-settings.png
- shell4-palette-recover.png
- shell4-palette-shortcuts.png
- shell4-result-about.png
- shell4-result-feature-usage.png
- shell4-result-new-project.png
- shell4-result-project-settings.png
- shell4-result-recover.png
- shell4-result-shortcuts.png
- tex-tab-build.png
- tex-tab-generate.png
- tex-tab-nodes.png
- tex-tab-patterns.png
- tex-tab-shaders.png
- texmix-add-layer-menu.png
- texmix-blend-buttons.png
- texmix-dark-colour.png
- texmix-normal-map.png
- texmix-pattern-combo.png
- texmix-rclick-layer.png
- texmix-send-to-assets.png
- texmix-size-1024.png
- texmix-start-again-blank.png
- tiles-base.png
- tiles-export.png
- tiles-layers-plus.png
- tiles-rclick-map.png
- tiles-tab-draw.png
- tiles-template-combo.png
- tiles-tileset-combo.png
- tiles-tileset-plus.png
- tiles-top-menu.png
- uidesign-add-screen.png
- uidesign-export.png
- uidesign-from-template.png
- uidesign-options-menu.png
- uidesign-rclick-layer.png
- uidesign-screen-menu.png
- uidesign-tab-preview.png
- uidesign-tab-sizes.png
- vector2-align-left.png
- vector2-export.png
- vector2-fill-swatch.png
- vector2-open-svg.png
- vector2-outline-swatch.png
- vector2-page-background.png
- vector2-rclick-circle.png
- vector2-rclick-page.png
- vector2-rclick-star.png
- vector2-snap.png
- vector2-tool-pen.png
- vector2-tool-points.png

### 1024/ (12)

- narrow-brushes-ex.png
- narrow-font-ex.png
- narrow-paint-ex.png
- narrow-particles-ex.png
- narrow-photo-ex.png
- narrow-pixel-ex.png
- narrow-ref-ex.png
- narrow-scenes-ex.png
- narrow-texmix-ex.png
- narrow-tiles-ex.png
- narrow-uidesign-ex.png
- narrow-vector-ex.png

### empty/ (16)

- brushes-empty.png
- font-empty.png
- generate-empty.png
- nodes-empty.png
- paint-empty.png
- particles-empty.png
- patterns-empty.png
- photo-empty.png
- pixel-empty.png
- ref-empty.png
- scenes-empty.png
- shaders-empty.png
- texmix-empty.png
- tiles-empty.png
- uidesign-empty.png
- vector-empty.png

### example/ (16)

- brushes-ex.png
- font-ex.png
- generate-ex.png
- nodes-ex.png
- paint-ex.png
- particles-ex.png
- patterns-ex.png
- photo-ex.png
- pixel-ex.png
- ref-ex.png
- scenes-ex.png
- shaders-ex.png
- texmix-ex.png
- tiles-ex.png
- uidesign-ex.png
- vector-ex.png

### gaps/ (105)

- paintf-adjust-balance.png
- paintf-adjust-curves.png
- paintf-adjust-gradmap.png
- paintf-adjust-hue.png
- paintf-adjust-levels.png
- paintf-adjust-threshold.png
- paintf-end.png
- paintf-filter-dither.png
- paintf-filter-edges.png
- paintf-filter-emboss.png
- paintf-filter-fringes.png
- paintf-filter-gaussian.png
- paintf-filter-glow.png
- paintf-filter-halftone.png
- paintf-filter-highpass.png
- paintf-filter-lens.png
- paintf-filter-motion.png
- paintf-filter-noise.png
- paintf-filter-offset.png
- paintf-filter-pixelate.png
- paintf-filter-posterize.png
- paintf-filter-quantize.png
- paintf-filter-radial.png
- paintf-filter-seamless.png
- paintf-filter-sharpen.png
- paintf-filter-vignette.png
- rig-base.png
- rig-end.png
- rigc-end.png
- rigc-rclick-canvas.png
- rigc-rclick-inspector.png
- rigc-rclick-layer.png
- rigm-tb124.png
- rigm-tb156.png
- rigm-tb188.png
- rigm-tb220.png
- rigm-tb252.png
- rigm-tb310.png
- rigm-tb390.png
- rigm-tb440.png
- rigm-tb480.png
- rigm-tb540.png
- rigm-tb56.png
- rigm-tb572.png
- rigm-tb640.png
- rigm-tb720.png
- rigm-tb790.png
- rigm0-end.png
- rigm0-tb124.png
- rigm0-tb156.png
- rigm0-tb188.png
- rigm0-tb56.png
- rigm12-end.png
- rigm12-tb640.png
- rigm12-tb720.png
- rigm12-tb790.png
- rigm12-tb850.png
- rigm16-tb910.png
- rigm16-tb960.png
- rigm4-end.png
- rigm4-tb220.png
- rigm4-tb252.png
- rigm4-tb310.png
- rigm4-tb390.png
- rigm8-end.png
- rigm8-tb440.png
- rigm8-tb480.png
- rigm8-tb540.png
- rigm8-tb572.png
- tex-generate-base.png
- tex-generate-end.png
- tex-nodes-base.png
- tex-nodes-end.png
- tex-patterns-base.png
- tex-patterns-end.png
- tex-shaders-base.png
- tex-shaders-end.png
- texg-anim.png
- texg-cube.png
- texg-end.png
- texg-export.png
- texg-post.png
- texg-rclick-list.png
- texg-size.png
- texn-add-node.png
- texn-end.png
- texn-export.png
- texn-menu.png
- texn-presets.png
- texn-rclick-graph.png
- texn-rclick-node.png
- texp-draw-tab.png
- texp-end.png
- texp-export.png
- texp-palette.png
- texp-repeat.png
- texs-code.png
- texs-end.png
- texs-fog.png
- texs-menu.png
- texs-new.png
- texs-rclick-shader.png
- texs-screen-effects.png
- tilesn-end.png
- tilesn-new-tileset.png

### harness/ (9)

- customize.png
- guide.png
- guide_plan.png
- prefs.png
- projects.png
- rig2d.png
- team.png
- wall.png
- wall_project.png

### harness1024/ (7)

- customize.png
- guide.png
- guide_plan.png
- prefs.png
- rig2d.png
- wall.png
- wall_project.png

### modals/ (9)

- modal_clone_from_git_error.png
- modal_confirm_off.png
- modal_drop_choice.png
- modal_import_godot.png
- modal_kit_addons.png
- modal_new_project.png
- modal_project_settings.png
- modal_recover.png
- modal_unsaved_close.png

### modals1024/ (9)

- modal_clone_from_git_error.png
- modal_confirm_off.png
- modal_drop_choice.png
- modal_import_godot.png
- modal_kit_addons.png
- modal_new_project.png
- modal_project_settings.png
- modal_recover.png
- modal_unsaved_close.png

