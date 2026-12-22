# Writing, planning and team modules: review of every screenshot (22 Dec 2026)

**317 findings:** 65 high, 172 medium, 80 low, from 364 screenshots. Findings only, no plan and no code changes.

By kind:

- Uniformity: 126
- Bug: 66
- Layout: 44
- Clutter: 41
- Duplicate: 27
- Floating: 8
- Godot look: 5

## The main points

- **Orange means too much.** One solid orange marks the main action, the selected row, active toggles and list choices, often on one screen (ALL-01, ALL-02).
- **The same action has several homes.** Every burger holds only File, and most modules add a second ☰ that repeats what is on screen (ALL-05).
- **Panels are fixed.** Almost none can be moved, folded or floated, and the popups that should float are stock windows (ALL-03, ALL-04).
- **Nothing folds at 1024 px.** In Git Tracker the Commit button is off screen, and in Particles text is drawn over text (ALL-08, GIT-25, PAR-01).
- **Working bugs to fix first:** Board settings can't show column names (BRD-01), New card can vanish under My cards (BRD-03), the roadmap has no bars (BRD-05), deleting a card gives no way back on screen (BRD-35), and Notes' H button writes broken headings (NOT-01).
- **Photo, Pixel and UI design repeat Paint and Forge.** All three are hidden today. I suggest merging them rather than polishing them (PHO-01, PIX-01, UID-01).

## How to read this

- IDs are fixed, so the plan can point to them. `ALL` entries are shared fixes that clear many module entries at once.
- Severity: high = broken, or seen on every use. Medium = slows or confuses. Low = polish.
- "Hidden" modules are not shown to users today. Their findings matter only if they come back, or for what they show about the shared kit.
- Where a fix says remove or drop, the function keeps one home elsewhere. Kiln's rules ask for the user's yes before a control is removed or a module is merged.
- The user's messages in `user-feedback.md` were used as the reference. Numbers in brackets in the first section point to their 13-point list. Three of their wishes shape the fixes: the background pattern stays but not behind content, docks come before popups, and there is no module switcher.
- Not visible in a still picture, so not judged here: hover delays, lag, scrolling by dragging with a pen, cursor shapes, dragging docks.

## How the images were checked

- The example and empty screens were viewed whole, at both window sizes where both exist.
- For the other shots, every area that differs from the module's main screen was viewed at full size. In shots with a moving background pattern, very faint differences were ignored.
- Paint's own shots were the comparison for "clean".
- A few points were also checked in the code, and say so. The rest is judged from the pictures alone. "Check by hand" marks what a picture can't prove.

## Repeats in every module here

Each of these is one fix in shared code that clears many entries below. Numbers in brackets point to the user's 13-point list.

### ALL-01 · High · Uniformity
- **Module:** Repeats in every module here
- **Shot:** board-ex-1600, notes-ex-1600, story-ex-1600, particles-ex-1600, cut-ex-1600, present-ex-1600, uidesign-ex-1600
- **Wrong:** Solid orange means the main action, the selected row, an active toggle, the current item of a list and the active tool, often five times on one screen. (1, 8)
- **Fix:** One rule in the kit: solid orange for one main action per screen. Selected rows get the quiet fill with a 2 px edge, and active toggles the tinted outline, as in Paint.

### ALL-02 · High · Uniformity
- **Module:** Repeats in every module here
- **Shot:** git-tab-history, git-tab-branches, code-tab-problems, photo-tool-text, uidesign-preview, cut-ex-1600
- **Wrong:** "Selected" for tabs and segments is orange, pink, amber, teal, blue, green, cream or white, as an outline, an underline, a pill or a fill. The colour depends on the icon or label. (1, 12)
- **Fix:** One tab and one segmented control, with one selected colour.

### ALL-03 · High · Floating
- **Module:** Repeats in every module here
- **Shot:** story-ex-1600, board-ex-1600, git-tab-history, scribe-ex-1600, cut-ex-1600, particles-ex-1600, uidesign-ex-1600
- **Wrong:** Panels can't be dragged, floated or folded in almost every module here. Some have dock-style tabs that don't act like docks. (3)
- **Fix:** Move every side panel to the shared dock host that Paint uses.

### ALL-04 · High · Floating
- **Module:** Repeats in every module here
- **Shot:** git-tools-files, board-settings-window, code-editor-settings, scribe-link-btn, story-export-window, board-filter
- **Wrong:** Work happens in fixed popups and stock windows. They open in different corners, some cover the shell's own bar, they close after one action, and most ignore Esc. (3, 12)
- **Fix:** Tools you keep open (Git commands, filter, node list) become docks that can float. Questions use the one shared dialog, centred, with Esc.

### ALL-05 · High · Duplicate
- **Module:** Repeats in every module here
- **Shot:** scribe-document, scribe-more, board-more, database-more, cut-more, particles-more, notes-more-menu
- **Wrong:** Every burger holds only File, while a second ☰ in the module bar holds the module's real menu and repeats what the bar and right click already offer. (4, 13)
- **Fix:** The burger holds the module's menus and the second ☰ goes. Each action keeps one home.

### ALL-06 · High · Uniformity
- **Module:** Repeats in every module here
- **Shot:** story-ex-1600, board-ex-1600, cut-ex-1600, code-ex-1600
- **Wrong:** Every module bar is a rounded frame with a line in the module's colour, set 4 px in from the window edge. Paint's bar is flush, with neither. (2)
- **Fix:** The shared flush bar.

### ALL-07 · High · Clutter
- **Module:** Repeats in every module here
- **Shot:** git-project-created, tm-open, code-empty-1600, translate-empty-1600, uidesign-empty-1600, settings-looks-and-storage
- **Wrong:** The background pattern runs behind text, buttons and dialogs, at full strength on empty pages.
- **Fix:** Keep the pattern, which the user likes, but only on empty workspace. Panels, dialogs and empty state text get a plain surface.

### ALL-08 · High · Layout
- **Module:** Repeats in every module here
- **Shot:** story-ex-1024, notes-ex-1024, board-ex-1024, gt1024-open, particles-empty-1024, present-ex-1024, cut-ex-1024
- **Wrong:** Nothing folds at 1024 px. Panels keep their width, bars clip or overlap, and the work area is what shrinks. (2, 6)
- **Fix:** Shared bars that move their last items into ▾, and docks that fold to an icon strip.

### ALL-09 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** code-new-project, git-new-project-window, scribe-link-btn, cut-export, gt2-discard, story-new-character-prompt
- **Wrong:** Dialogs differ in title strip, margins, button order, button side and wording (OK, Apply, Create, Close). (12)
- **Fix:** The shared dialog: title, content, then Cancel and a filled main button at the bottom right.

### ALL-10 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** scribe-insert, scribe-insert-btn, board-card-context, code-tree-rclick, cut-clip-rclick, present-more
- **Wrong:** Menus show keys as plain text, as key caps or not at all. Icons are on all, some or none of the rows, and rows with an icon turn bold and shift right. Submenus have two kinds of arrow. (12)
- **Fix:** One menu row with a fixed icon column, key caps and one arrow.

### ALL-11 · Medium · Bug
- **Module:** Repeats in every module here
- **Shot:** blk-menu, scribe-font, uidesign-from-template, uidesign-ex-1600, sc-fmt-para, git-tab-branches
- **Wrong:** Buttons and menu rows pick their icon from words in their label: "Options" gets a gear, "Text" a T, a card called "Gallery unlock screen" a padlock. Rows get icons at random, and user text triggers it. (9)
- **Fix:** Icons are chosen by the code for each action, never guessed from text.

### ALL-12 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** notes-ex-1600, board-ex-1600, git-project-created, database-more, present-arrange, mind-node-bar-more
- **Wrong:** One icon has many meanings: the stack is layers, details, card and projects. The tick is save, OK, commit and selected. The grid is sort, align, tidy and insert. Import and export arrows also mean order. (9)
- **Fix:** One meaning for each icon, with the usual icon looked up first.

### ALL-13 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** mind-ex-1600, scribe-ex-1600, present-ex-1600, cut-ex-1600
- **Wrong:** Many icons are characters from a font (arrows in boxes, a thumbs up, "•≡", "+", "▾") mixed with drawn ones, so sizes, weights and baselines differ. (9)
- **Fix:** Drawn icons only.

### ALL-14 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** scribe-text-colour, team-add-person, board-new-card, photo-tool-pen, pixel-ex-1600, uidesign-add-button
- **Wrong:** Colour is picked in six ways: dots, squares, loose swatches, a palette, a stock picker with RGB numbers and a bare box. None is Paint's wheel. (5)
- **Fix:** One shared colour control: swatches, then Paint's wheel.

### ALL-15 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** cut-keyframe, particles-ex-1600, photo-ex-1600, uidesign-add-button, story-node-selected
- **Wrong:** Property rows put the label at the left, centred or at the right, with or without a slider, and values in boxes of many widths. (7)
- **Fix:** The shared slider row and one property grid: labels left, values in one column.

### ALL-16 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** notes-empty-1600, story-empty-1600, tm-open, code-empty-1600, photo-empty-1600, uidesign-empty-1600, mind-empty-1600
- **Wrong:** Empty screens have six looks: a card with a plus or a cursor, a bare circle, a star, a branch, a framed box, or nothing. Most have a stray short line. (12)
- **Fix:** One empty state: icon, one line, one main button.

### ALL-17 · Medium · Layout
- **Module:** Repeats in every module here
- **Shot:** story-ex-1600, board-status-dd, cut-empty-1600, photo-tool-pen, present-new-slide, particles-preset-fire
- **Wrong:** Selecting something or changing tool adds and removes panels and rows, so the work area and buttons move under the pointer. (6)
- **Fix:** Panels stay open and show a short hint when nothing is selected. Option bars have a fixed height.

### ALL-18 · Medium · Layout
- **Module:** Repeats in every module here
- **Shot:** notes-ex-1600, board-ex-1600, git-project-created, database-ex-1600, team-add-person, uidesign-screen-menu
- **Wrong:** Text fields have no visible frame, and their text sits 2 to 7 px higher than the buttons and labels beside them.
- **Fix:** One framed field with centred text, in the kit.

### ALL-19 · Medium · Clutter
- **Module:** Repeats in every module here
- **Shot:** cut-ex-1600, photo-ex-1600, pixel-ex-1600, uidesign-ex-1600, git-tools-files
- **Wrong:** Text buttons are used where a professional tool has icons, up to eleven in a block, all with the same weight.
- **Fix:** An icon with a tooltip for common actions, text for the main one.

### ALL-20 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** story-ex-1600, notes-ex-1600, scribe-ex-1600, board-ex-1600
- **Wrong:** Status bars are 20 to 42 px high, boxed or not, and some modules have none.
- **Fix:** Paint's thin status bar everywhere: facts at the left, zoom at the right.

### ALL-21 · Medium · Uniformity
- **Module:** Repeats in every module here
- **Shot:** cut-clip-rclick, code-editor-rclick, scribe-edit
- **Wrong:** None of these modules uses the shared shortcut list, which today only Paint fills. Their keys can't be changed and aren't listed in one place. (11)
- **Fix:** Each module declares its actions in the shared list, and menus read their keys from it. (Checked in the code.)

### ALL-22 · Medium · Layout
- **Module:** Repeats in every module here
- **Shot:** team-add-person, story-empty-1600, code-empty-1600, particles-ex-1600, pixel-export
- **Wrong:** Text is centred in some lists, forms and menus and left aligned in others. (7)
- **Fix:** Left for lists, forms and menus. Centred only for empty states.

### ALL-23 · Medium · Godot look
- **Module:** Repeats in every module here
- **Shot:** git-tab-release, git-tab-branches, particles-export, uidesign-add-button, code-ex-1600
- **Wrong:** The words Godot, "export presets", "CPUParticles2D" and "Godot Button" show in five places, next to property lists laid out like the engine's inspector.
- **Fix:** Say Forge and use plain names. Keep file format names only where a file is made.

### ALL-24 · Low · Bug
- **Module:** Repeats in every module here
- **Shot:** git-project-created, notes-ex-1600
- **Wrong:** Counts ignore the singular: "1 projects", "1 links, 1 backlinks".
- **Fix:** One helper for counts.

### ALL-25 · Low · Uniformity
- **Module:** Repeats in every module here
- **Shot:** story-node-selected, scribe-text-colour, cut-ex-1600, uidesign-ex-1600
- **Wrong:** British and American spelling are mixed (colour and color), as are "x" and "×", and capitals and sentence case for section names.
- **Fix:** British spelling, "×" and sentence case everywhere.

### ALL-26 · Low · Clutter
- **Module:** Repeats in every module here
- **Shot:** board-ex-1600, story-ex-1600, pixel-ex-1600, scribe-empty-1600, cut-ex-1600
- **Wrong:** Wide scrollbars show even when nothing scrolls.
- **Fix:** Thin bars that show only when there is something to scroll.


## Shell seen from these modules

Only what these shots show of the shell. The shell itself is judged in `shell-art.md`.

### SHL-01 · Medium · Bug
- **Module:** Shell seen from these modules
- **Shot:** board-ex-1600, photo-export, database-export, cdel-after
- **Wrong:** A hovered or open orange button turns bright #ff7a2e with white text, which is hard to read.
- **Fix:** Keep the dark orange and lighten it slightly on hover.

### SHL-02 · Medium · Layout
- **Module:** Shell seen from these modules
- **Shot:** board-ex-1600, bd-delete, team-not-me
- **Wrong:** The top bar's width depends on the user's name and on "Saved automatically" or "Untitled", so Search, undo and redo move between screens and accounts.
- **Fix:** A fixed place for each item, with the avatar only.

### SHL-03 · Medium · Uniformity
- **Module:** Shell seen from these modules
- **Shot:** cut-ex-1600, board-ex-1600, code-ex-1600, story-ex-1600
- **Wrong:** The burger and tab change colour with each module (olive, teal, pink, lavender, amber), and module icons are the same small rectangle in different colours. (8, 9)
- **Fix:** One colour for the shell, and a real icon for each module.

### SHL-04 · Medium · Layout
- **Module:** Shell seen from these modules
- **Shot:** database-ex-1600, translate-ex-1600, present-ex-1600, story-ex-1600
- **Wrong:** The coloured underline of the open tab starts under the label and not under the icon, so it sits off centre in the tab.
- **Fix:** Underline the full tab.

### SHL-05 · Medium · Uniformity
- **Module:** Shell seen from these modules
- **Shot:** git-project-created, team-add-person, settings-looks-and-storage
- **Wrong:** Team, Git Tracker and Settings open as large windows over whatever module was open, so they are the only modules with no tab. (2)
- **Fix:** Open them as tabs like every other module.

### SHL-06 · Low · Uniformity
- **Module:** Shell seen from these modules
- **Shot:** translate-ex-1600, code-ex-1600, board-ex-1600
- **Wrong:** The bar says "Saved automatically" in small grey text in some modules and "Untitled" in normal text in others.
- **Fix:** One style: file name, then a quiet saved state.

### SHL-07 · Low · Clutter
- **Module:** Shell seen from these modules
- **Shot:** board-ex-1600
- **Wrong:** The version number stands in the top bar on every screen, next to the file name.
- **Fix:** Move it to Help.


## Story

### STO-01 · High · Bug
- **Module:** Story
- **Shot:** story-ex-1600, story-ex-1024
- **Wrong:** The sample story opens with nodes on top of each other: Random is half under a Line, that Line is under the next Line, and Set var, Call and Line sit edge to edge. Ports, "next" rows and close marks are hidden, so the first thing a new user sees looks broken.
- **Fix:** Lay the sample out with real gaps, and make Tidy use each node's measured size plus a gap. Run Tidy on load when nodes overlap.

### STO-02 · High · Bug
- **Module:** Story
- **Shot:** story-node-selected, story-node-context, story-more-menu
- **Wrong:** The portrait box in the opened Line node is black, while the closed node, the Character dock and Play test all show Brom's face.
- **Fix:** Draw the same portrait texture in the opened node.

### STO-03 · High · Bug
- **Module:** Story
- **Shot:** story-characters-window, story-ink-text
- **Wrong:** The buttons under the portraits wrap out of their columns: remove, remove, remove, Paint on one row, then Paint, Paint on the next. You cannot tell which Paint belongs to which face.
- **Fix:** One card per expression with its own name field and a small Paint and bin icon inside it.

### STO-04 · High · Bug
- **Module:** Story
- **Shot:** story-export-window-after-esc
- **Wrong:** Esc leaves the Export the dialogue window open. New conversation, New character and Add expression use the same stock frame.
- **Fix:** Move all four to the shared `dialog_window`, with Esc, Enter and the Cancel key cap that Paint's dialogs have.

### STO-05 · High · Uniformity
- **Module:** Story
- **Shot:** story-ex-1600, story-ink-text
- **Wrong:** Solid Export orange means four things on one screen: the selected conversation, the selected character, the Characters and Ink text toggles, and the Export action. In story-ink-text five blocks are orange and none stands out.
- **Fix:** Rows use the SELECTED fill with the 2 px edge, as Paint's layers do. Toggles use the tinted outline look. Only Export stays filled.

### STO-06 · High · Layout
- **Module:** Story
- **Shot:** story-play-test, story-ink-text
- **Wrong:** With Ink text and the right dock open the canvas is 450 px of 1600, and the graph being tested is mostly off screen.
- **Fix:** Put Ink text and Play test on the dock host so they can share tabs, float or fold, and centre the playing node.

### STO-07 · High · Layout
- **Module:** Story
- **Shot:** story-ex-1024
- **Wrong:** At 1024 px the nodes turn into blank coloured boxes with no title at all, while empty canvas remains above and below.
- **Fix:** Keep at least the type or speaker name readable at every zoom, and fit to the graph with a minimum readable zoom.

### STO-08 · Medium · Clutter
- **Module:** Story
- **Shot:** story-ex-1600
- **Wrong:** At the default zoom node text is about 7 px high, with header names, "happy · left" and a tiny "x" that nobody can hit.
- **Fix:** Open at a zoom where body text is 11 px or more. Show the close mark only on hover, or drop it since Del and the menu do it.

### STO-09 · Medium · Clutter
- **Module:** Story
- **Shot:** story-node-selected
- **Wrong:** Picking a node blows it up to a 360 px editor on the canvas, over its neighbours and its own wires.
- **Fix:** Keep the node its size and edit it in an Inspector dock tab beside Play test and Character. The dock can be floated by anyone who wants it near the node.

### STO-10 · Medium · Duplicate
- **Module:** Story
- **Shot:** story-ex-1600, story-characters-window
- **Wrong:** Characters opens from the bar button, from the list on the left and as a tab in the right dock. Play test is a bar button and a dock tab.
- **Fix:** Keep the left list (click opens the dock) and the dock tabs. Remove the Characters bar button. Keep Play as the one bar action.

### STO-11 · Medium · Duplicate
- **Module:** Story
- **Shot:** story-empty-1600, story-more-menu
- **Wrong:** Add the sample story sits in the left panel and in the ☰ menu.
- **Fix:** Keep it in the empty state only.

### STO-12 · Medium · Duplicate
- **Module:** Story
- **Shot:** story-more-menu, story-play-test, story-ink-text
- **Wrong:** Panel visibility has three controls: switches in ☰, the bar toggles and a close button inside the panel (Ink text has "× Close", the right dock a lone ×).
- **Fix:** Use the shared dock header menu and fold, with a View > Panels list in the burger. Remove the other two.

### STO-13 · Medium · Clutter
- **Module:** Story
- **Shot:** story-empty-1600
- **Wrong:** The empty screen has three filled orange buttons (Add the sample story, New conversation, Export) and says there is no conversation twice.
- **Fix:** One filled button in the canvas empty state, the sample as a quiet link under it, and no card in the left list. Disable Export with a reason.

### STO-14 · Medium · Uniformity
- **Module:** Story
- **Shot:** story-empty-1600
- **Wrong:** The left empty cards use a bare circle and a mouse cursor as pictures, with a short stray line below each, and their text is not centred against the icon.
- **Fix:** Use the shared empty state, with a speech bubble and a person icon, or one muted line of text in lists.

### STO-15 · Medium · Floating
- **Module:** Story
- **Shot:** story-addnode-menu, story-canvas-context
- **Wrong:** The node list is a fixed popup 600 px wide for text that needs 270 px. It covers the graph and closes after each pick.
- **Fix:** Size it to its content (about 300 px) and let it be pinned as a floating or docked Nodes palette you drag from.

### STO-16 · Medium · Uniformity
- **Module:** Story
- **Shot:** story-node-context
- **Wrong:** Right-clicking a node shows no menu, only the opened node. Right-clicking the canvas shows the full Add node list.
- **Fix:** Give nodes a normal menu (Duplicate, Cut, Copy, Play from here, Delete) from the shared menu rows.

### STO-17 · Medium · Clutter
- **Module:** Story
- **Shot:** story-play-test
- **Wrong:** Play test shows debug text: "log", "tags: b", "- reset -", "variables (change them while you play)", plus five buttons over two rows (Start, From selected, Continue, Reset vars, Back).
- **Fix:** Transport icons in one row (restart, back, continue, play from selected). Variables and Log as folding sections, and tags as small chips.

### STO-18 · Medium · Uniformity
- **Module:** Story
- **Shot:** story-characters-window, story-play-test, story-node-selected, story-export-game-files-window
- **Wrong:** Labels are lower case ("name", "color", "speaker", "face", "side", "tags", "file name", "expressions & portraits") while the rest of Kiln uses sentence case, and "color" is US spelling beside Paint's "Colour".
- **Fix:** Sentence case and "Colour" everywhere, through one shared property row.

### STO-19 · Medium · Layout
- **Module:** Story
- **Shot:** story-node-selected
- **Wrong:** Speaker, face and side values start at different x positions and their arrows do not line up.
- **Fix:** Use the shared label and value columns.

### STO-20 · Medium · Uniformity
- **Module:** Story
- **Shot:** story-ex-1600
- **Wrong:** The module bar is a framed box with a lavender underline. Paint's bar is flush with the window and has neither.
- **Fix:** One flush bar for every module, as in Paint. The module colour stays on the burger and the tab.

### STO-21 · Medium · Uniformity
- **Module:** Story
- **Shot:** story-ex-1600
- **Wrong:** Bar buttons have three rest looks side by side: Play test and Tidy have no fill, Characters and Ink text are filled, and Fit is a bare icon.
- **Fix:** One quiet button look at rest. Icon and label for all, or icons only.

### STO-22 · Medium · Clutter
- **Module:** Story
- **Shot:** story-export-window, story-export-game-files-window
- **Wrong:** Exporting takes two steps with different looks: a menu, then a window that repeats the counts, lists folder paths in small text and has two help notes, and whose button reads "Export…" again.
- **Fix:** Export opens one dialog: pick the format, the name and the place. Put the plugin note after success, with a button that turns the plugin on.

### STO-23 · Low · Uniformity
- **Module:** Story
- **Shot:** story-export-window, story-export-game-files-window, story-new-conversation-prompt
- **Wrong:** Icons mislead: plus for "Game files", a tick for "Save .zip" and for OK. The prompt's main button says OK and is grey.
- **Fix:** Export icon for exports, floppy for save. Name the button "Create conversation" and give it the filled look, Cancel first, as Paint's New canvas does.

### STO-24 · Low · Uniformity
- **Module:** Story
- **Shot:** story-variables-tab, story-functions-tab
- **Wrong:** Each variable is a bordered card with two dark wells and its own ×, so three variables take 280 px of height.
- **Fix:** A compact table with name, type and start value, one 30 px row each, and a bin on hover.

### STO-25 · Low · Uniformity
- **Module:** Story
- **Shot:** story-functions-tab, story-variables-tab
- **Wrong:** The function help names code calls in a coloured note, and the hint under variables is a loose line of small text.
- **Fix:** Move both to a tooltip or a "How to use" link.

### STO-26 · Low · Uniformity
- **Module:** Story
- **Shot:** story-ex-1600
- **Wrong:** Conversations and Characters use a white text "+", smaller and in another colour than Paint's green plus icon.
- **Fix:** Use the shared plus icon button.

### STO-27 · Low · Layout
- **Module:** Story
- **Shot:** story-characters-window, story-play-test
- **Wrong:** The dock has a blank row holding only a ×, then a line, before its content starts.
- **Fix:** Put the close in the dock header and start content at the 8 px inset.

### STO-28 · Low · Clutter
- **Module:** Story
- **Shot:** story-empty-1600
- **Wrong:** The background pattern is strong on the empty canvas, and an orange line runs through the plus icon and beside the text.
- **Fix:** Lower the pattern strength in work areas, or keep it out of the empty state's block.

### STO-29 · Low · Layout
- **Module:** Story
- **Shot:** story-ex-1600
- **Wrong:** The status bar starts at the canvas edge, not the window edge, and is blank when there is no conversation.
- **Fix:** Use one full-width status bar from `theme::bar`, as Paint does.


## Notes

### NOT-01 · High · Bug
- **Module:** Notes
- **Shot:** notes-toolbar-heading
- **Wrong:** The H button on a line that is already a heading writes "## # Mira", and the preview then shows a stray "#".
- **Fix:** Make H cycle the level of the current line (none, #, ##, ###) and never add a second marker.

### NOT-02 · High · Bug
- **Module:** Notes
- **Shot:** notes-toolbar-url
- **Wrong:** The URL button inserts "[text](https://)" in front of the heading, so the heading merges with the next paragraph in the preview.
- **Fix:** Insert at the caret, wrap the selected words, and leave the address part selected for typing.

### NOT-03 · High · Bug
- **Module:** Notes
- **Shot:** notes-ex-1024
- **Wrong:** At 1024 px the split view button stays on but only the source shows. The preview is gone with no sign of why.
- **Fix:** Stack source over preview when narrow, or fold the side docks first, so the chosen view is always the one drawn.

### NOT-04 · High · Uniformity
- **Module:** Notes
- **Shot:** notes-ex-1600, notes-tag-click
- **Wrong:** The selected note is a solid orange bar in the same colour as New note, and the picked tag is lavender text on that orange, hard to read.
- **Fix:** SELECTED fill with the 2 px edge for the row. Picked tag: the shared tinted chip with normal text.

### NOT-05 · Medium · Bug
- **Module:** Notes
- **Shot:** notes-link-click, notes-toolbar-url
- **Wrong:** Preview paragraphs are justified, so short lines get wide gaps between words.
- **Fix:** Left-align preview text.

### NOT-06 · Medium · Bug
- **Module:** Notes
- **Shot:** notes-new-note, notes-bottom-delete-btn, notes-note-context
- **Wrong:** The status bar says "1 links, 1 backlinks" and "0 links, 1 backlinks".
- **Fix:** Use a shared plural helper.

### NOT-07 · Medium · Bug
- **Module:** Notes
- **Shot:** notes-ex-1600, notes-search-typed
- **Wrong:** A lone small "Notes" label floats under the last folder with nothing beside it.
- **Fix:** Name it as the drop place it is, shown only while dragging ("Move out of folders"), or remove it.

### NOT-08 · Medium · Uniformity
- **Module:** Notes
- **Shot:** notes-ex-1600
- **Wrong:** The view buttons are a T, a layer stack and an eye. The stack means layers in Paint and marks the Details tab here, the T marks notes, rows and Story's tab, and the eye means visibility.
- **Fix:** One shared segmented control: Write, Split, Read, with page, two-column and book icons and tooltips.

### NOT-09 · Medium · Clutter
- **Module:** Notes
- **Shot:** notes-ex-1600
- **Wrong:** The formatting bar is eight filled text buttons of different widths (H, B, I, List, Task, URL, [[ ]], #).
- **Fix:** Quiet icon buttons of one size with tooltips and keys, or show them only when text is selected.

### NOT-10 · Medium · Clutter
- **Module:** Notes
- **Shot:** notes-ex-1600, notes-link-click
- **Wrong:** The note's name shows four times: list row, title above the editor, "# Mira" in the source and the preview heading. Folder and word count also repeat, in the header, Details and the status bar.
- **Fix:** Drop the header block. Keep the title in the text, the folder in Details and the counts in the status bar.

### NOT-11 · Medium · Duplicate
- **Module:** Notes
- **Shot:** notes-ex-1600, notes-more-menu, notes-note-context
- **Wrong:** Delete note sits in three places (☰, the row menu, the bin at the foot). New note sits in two (bar and foot), plus the folder menu.
- **Fix:** Row menu and Del for delete, the bar button for new. Remove the ☰ entry and the foot bin and plus. Keep New folder in the list header.

### NOT-12 · Medium · Duplicate
- **Module:** Notes
- **Shot:** notes-ex-1600, notes-details-switch
- **Wrong:** Details is shown by a switch in the bar while the same dock has its own tab. A big switch for a panel does not exist in Paint.
- **Fix:** Use the shared View > Panels list and dock fold. Remove the switch.

### NOT-13 · Medium · Duplicate
- **Module:** Notes
- **Shot:** notes-empty-1600, notes-empty-more-menu
- **Wrong:** Import a folder is the orange button in the middle and also the first row of ☰. The empty screen offers importing first and never says how to make a first note.
- **Fix:** Empty state: New note as the main button, Import a folder as a quiet one. Import and Export move to the burger's File.

### NOT-14 · Medium · Layout
- **Module:** Notes
- **Shot:** notes-ex-1024
- **Wrong:** Neither dock folds at 1024 px. The two of them take 450 px of the width.
- **Fix:** Use the dock host's adaptive folding.

### NOT-15 · Medium · Clutter
- **Module:** Notes
- **Shot:** notes-ex-1600
- **Wrong:** Tags take four rows of loose coloured text in five hues with no meaning, above the folder tree.
- **Fix:** One wrapping row of small chips in one neutral colour, folded behind a Tags header.

### NOT-16 · Medium · Uniformity
- **Module:** Notes
- **Shot:** notes-ex-1600
- **Wrong:** Links are orange in Links out, teal in Mentioned in, and plain bold white in the preview, where nothing says they can be clicked.
- **Fix:** One link colour in all three places.

### NOT-17 · Low · Uniformity
- **Module:** Notes
- **Shot:** notes-note-context
- **Wrong:** Pin to the top has a crosshair icon.
- **Fix:** A pin icon.

### NOT-18 · Low · Uniformity
- **Module:** Notes
- **Shot:** notes-ex-1600, notes-new-note
- **Wrong:** New notes land silently in the folder of the open note.
- **Fix:** Show the folder in the button's tooltip, and offer "New note in this folder" only on folders.

### NOT-19 · Low · Uniformity
- **Module:** Notes
- **Shot:** notes-ex-1600
- **Wrong:** The status bar is 42 px high here, about 20 px in Story and 26 px in Paint.
- **Fix:** One status bar height from the shared bar.

### NOT-20 · Low · Clutter
- **Module:** Notes
- **Shot:** notes-search-typed
- **Wrong:** Search results show raw text cut in the middle of words ("rm closes the ferry 2. [[Mira]]", "guarded wi").
- **Fix:** Cut at word edges, strip the markup and highlight the match.

### NOT-21 · Low · Clutter
- **Module:** Notes
- **Shot:** notes-empty-1600
- **Wrong:** The bar is an empty framed strip with a coloured line under it, and the left panel repeats "No notes yet" beside a dead plus icon.
- **Fix:** Hide the unused bar parts, and leave the left list blank or with one muted line.

### NOT-22 · Low · Layout
- **Module:** Notes
- **Shot:** notes-ex-1600
- **Wrong:** The search field touches the tab underline above it.
- **Fix:** Keep the 8 px gap used in Paint's docks.


## Board

### BRD-01 · High · Bug
- **Module:** Board
- **Shot:** board-settings-window
- **Wrong:** In Board settings the column names are squeezed to one letter (B, T, D, R, D). They can't be read or edited, and Doing and Done look the same.
- **Fix:** Give the name field the free width. Put the colour, limit and order controls in fixed columns after it, and reorder by dragging.

### BRD-02 · High · Bug
- **Module:** Board
- **Shot:** board-settings-window, board-settings-window-after-esc
- **Wrong:** Board settings opens at the top-left corner over the shell's own tabs and burger, is taller than the window at 900 px (Types is cut off) and ignores Esc.
- **Fix:** Use the shared dialog: centred, scrolls inside, closes with Esc, can be dragged. Three tabs: Board, Columns, Labels and types.

### BRD-03 · High · Bug
- **Module:** Board
- **Shot:** board-new-card, board-my-cards
- **Wrong:** With My cards on, New card adds a card that does not appear. The list stays empty while the count goes from 2 to 3.
- **Fix:** Give the new card the active filter's values (owner = me), or show it with a "Hidden by your filter" toast and a Clear button.

### BRD-04 · High · Bug
- **Module:** Board
- **Shot:** board-my-cards
- **Wrong:** My cards empties every column, the counts still say 2, 2 and 3, and nothing explains why.
- **Fix:** Show "2 of 9" style counts for the filtered cards, and one empty message with Clear filters. When no one is marked as you, say so and link to Team.

### BRD-05 · High · Bug
- **Module:** Board
- **Shot:** board-roadmap-view
- **Wrong:** The roadmap shows no bars at all. The six dated cards are off to the left, and their names are printed over the day grid from the 5th to the 18th.
- **Fix:** Freeze a name column outside the grid, open the view on the span that holds the cards, and draw a due-date marker for cards with only one date.

### BRD-06 · High · Uniformity
- **Module:** Board
- **Shot:** board-boards-menu, board-status-dd, board-split, board-list-view, board-ex-1600
- **Wrong:** Solid New card orange is also used for the current row in every list, both open boards, Split when on, the sorted column header, the Preview tab, None in the icon grid and the column state.
- **Fix:** One selected look from the kit. Orange fill only on New card.

### BRD-07 · High · Clutter
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** There are three stacked bars before the first card (shell tabs, board tabs, view bar) and then a column header row: 190 px of chrome. The view bar alone holds 13 controls.
- **Fix:** Put board tabs in the module bar's left slot. Make the views one compact dropdown or icon set, fold Search, My cards and Filter into one filter control, and move Split into Display.

### BRD-08 · Medium · Duplicate
- **Module:** Board
- **Shot:** board-more, board-boards-menu, board-tab-context
- **Wrong:** New board, Open boards from a file and Save this board as a file are in both ☰ and Boards ▾. Duplicate and Board settings are in both ☰ and the tab menu. "+" makes a board too.
- **Fix:** One Boards ▾ menu for all of it, a tab right-click for that one board, and files in the burger's File. Remove ☰.

### BRD-09 · Medium · Duplicate
- **Module:** Board
- **Shot:** board-ex-1600, board-empty-1600
- **Wrong:** A card can be added from the orange button and from "+ Add card" in every column.
- **Fix:** Keep the column link, since it sets the status. Make the main button the quick-entry version with a key, or drop it.

### BRD-10 · Medium · Clutter
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** A plain card shows up to eight things: type icon, key, priority bars, label chip, due date, checklist, comments, points and an avatar, in six colours.
- **Fix:** Default to title, labels, due date and owner. The rest stays available in Display, off by default. Points in the muted text colour.

### BRD-11 · Medium · Clutter
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** The card panel is a long form: seven property rows, 12 swatches, a black box, labels, description, sub-tasks and checklist, needing a scroll at 900 px.
- **Fix:** Title and description first, then only the properties that are set, with "+ Add property". Cover and icon in one small menu.

### BRD-12 · Medium · Uniformity
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** In the card panel, Status, Priority, Owner, Start, Due, Estimate and Parent fields have six widths and three arrow styles (filled triangle, chevron, none), and values start at three x positions.
- **Fix:** The shared property row with one value column and one dropdown arrow.

### BRD-13 · Medium · Bug
- **Module:** Board
- **Shot:** board-cover-colour
- **Wrong:** The colour popup is egui's stock picker with "U8", R, G, B and a clipboard icon, its handle spills out of the frame, and "no colour" shows as solid black.
- **Fix:** Use Paint's wheel popup. Show "none" as a crossed-out swatch.

### BRD-14 · Medium · Uniformity
- **Module:** Board
- **Shot:** board-start-cal, board-due-cal
- **Wrong:** Dates are typed as YYYY-MM-DD, and the arrow opens a list of guesses without a calendar.
- **Fix:** A date popup with a month grid and the quick picks on its side, floating like other popups.

### BRD-15 · Medium · Bug
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** Preview is lit in orange while the box shows an editing hint and nothing to preview.
- **Fix:** Highlight the mode that is really shown. When the text is empty go straight to Edit. Better: click to edit, no switch.

### BRD-16 · Medium · Bug
- **Module:** Board
- **Shot:** board-filter
- **Wrong:** Filter's checkboxes are nearly invisible dark squares, sit beside a slider switch in the same list, and for types come after the icon.
- **Fix:** One checkbox style with a visible edge, always first in the row.

### BRD-17 · Medium · Clutter
- **Module:** Board
- **Shot:** board-filter
- **Wrong:** The filter popup is 610 px high for four tests, one owner list and six types, and closes off the cards it filters.
- **Fix:** Two columns of chips. Allow it to be pinned as a floating panel so the board updates in view.

### BRD-18 · Medium · Floating
- **Module:** Board
- **Shot:** board-ex-1600, board-new-card
- **Wrong:** The card editor is a fixed right column. In split view it leaves each board one and a half columns.
- **Fix:** A dock tab on the shared host that can float, fold, or open large in the middle.

### BRD-19 · Medium · Layout
- **Module:** Board
- **Shot:** board-ex-1024
- **Wrong:** At 1024 px the card panel keeps 350 px and only two and a bit columns stay visible.
- **Fix:** Fold it to an overlay card at narrow widths.

### BRD-20 · Medium · Layout
- **Module:** Board
- **Shot:** board-ex-1600, board-empty-1024
- **Wrong:** Column names sit at the top of the header, while the counts and ••• sit lower, so the row looks broken.
- **Fix:** Centre all three on one line.

### BRD-21 · Medium · Layout
- **Module:** Board
- **Shot:** board-ex-1600, board-split
- **Wrong:** A full-length vertical scrollbar shows beside the board although nothing scrolls. In split view there are four bars.
- **Fix:** Show the shared thin bar only when there is something to scroll.

### BRD-22 · Medium · Layout
- **Module:** Board
- **Shot:** board-list-view
- **Wrong:** List headers do not line up with their columns: Type, Status, Owner and Due start 12 px right of their values, Est. further. The table stops at 1040 of 1600 px.
- **Fix:** Same inset for header and cells, and let Title take the spare width.

### BRD-23 · Medium · Uniformity
- **Module:** Board
- **Shot:** board-column-menu
- **Wrong:** The column menu mixes a segmented row, swatches, a number field and actions. Sort uses a grid icon, both moves use the same four-arrow icon, and Delete has no bin and no red.
- **Fix:** Put state, colour and limit in Board settings > Columns. Leave Sort, Fold, Move and Delete with the right icons.

### BRD-24 · Medium · Uniformity
- **Module:** Board
- **Shot:** board-card-context
- **Wrong:** Half the card menu's rows have icons and half do not. Status, Priority, Type and Label use filled triangles where Notes uses thin chevrons, and Archive has an empty circle.
- **Fix:** Shared menu rows with an icon each, one submenu arrow, an archive box icon.

### BRD-25 · Medium · Uniformity
- **Module:** Board
- **Shot:** board-ex-1600, board-boards-menu, board-empty-1600
- **Wrong:** Overflow has three marks (••• filled button, ☰, ▾), and add has three (+ icon, "+ Add card" text, a small "+" tile).
- **Fix:** ⋯ for overflow and one add button.

### BRD-26 · Low · Uniformity
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** Section names switch between capitals (LABELS, DESCRIPTION, CHECKLIST) and sentence case (Sub-tasks).
- **Fix:** Sentence case.

### BRD-27 · Low · Uniformity
- **Module:** Board
- **Shot:** board-more, board-boards-menu
- **Wrong:** Save has a tick icon, and "Keep this board in a live file" has no icon. "Live file" is not explained.
- **Fix:** A floppy icon, and a plain name such as "Share this board as a synced file".

### BRD-28 · Low · Uniformity
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** My cards uses a running figure, Filter two circles, and Display an eye. Split has no icon.
- **Fix:** Person, funnel, sliders and split-view icons.

### BRD-29 · Low · Bug
- **Module:** Board
- **Shot:** board-search-typed
- **Wrong:** A search with no result in Archive says "No archived cards. Right-click a card to archive it."
- **Fix:** Say nothing matches "kiln" and offer Clear.

### BRD-30 · Low · Layout
- **Module:** Board
- **Shot:** board-ex-1600
- **Wrong:** The search field has no frame, no magnifier and sits 2 px higher than its neighbours.
- **Fix:** The shared search box.

### BRD-31 · Low · Clutter
- **Module:** Board
- **Shot:** board-calendar-view
- **Wrong:** The calendar always draws six weeks, so January 4 to 10 fills a row. Day cells are nearly the same shade as the background.
- **Fix:** Draw only the weeks needed and raise the cell contrast slightly.

### BRD-32 · Low · Bug
- **Module:** Board
- **Shot:** board-calendar-view
- **Wrong:** Only one of six dated cards is in December and nothing says the rest are overdue.
- **Fix:** An "Overdue: 5" link beside Today.

### BRD-33 · Low · Uniformity
- **Module:** Board
- **Shot:** board-archive-view, board-split
- **Wrong:** Archive's selected tab is outlined in white and the others in orange. A split board's underline takes the board colour (pink), which reads as another state.
- **Fix:** The same selected look for every view tab.

### BRD-34 · Low · Uniformity
- **Module:** Board
- **Shot:** board-icon-btn
- **Wrong:** The icon grid holds 65 emoji-like drawings in another style than Kiln's icons, with a bright orange None.
- **Fix:** Keep a smaller set drawn like the module icons, and make None a crossed-out tile.

### BRD-35 · High · Bug
- **Module:** Board
- **Shot:** bd-dock-bottom, bd-delete, cdel-after
- **Wrong:** Deleting a card removes it at once, with no question, message or Undo on screen. The panel closes and the board slides back.
- **Fix:** A message "Card deleted" with Undo. No question needed if undo works. (Undo itself was not tested.)

### BRD-36 · Medium · Bug
- **Module:** Board
- **Shot:** blk-menu
- **Wrong:** The "+ Blocks…" list shows a green play icon on "Rig Mira's idle loop" and a padlock on "Gallery unlock screen": icons are guessed from words in the card's title. Those two rows also shift right and turn bold.
- **Fix:** Never pick an icon from text a user typed. Show the card's type icon on every row.

### BRD-37 · Medium · Uniformity
- **Module:** Board
- **Shot:** blk-menu, lnk-menu
- **Wrong:** The link lists have no search, wrap long titles onto two uneven lines, and cover the panel's buttons.
- **Fix:** The shared picker with search and one line per card.


## Git Tracker

### GIT-01 · High · Uniformity
- **Module:** Git Tracker
- **Shot:** git-empty-1600, git-project-created
- **Wrong:** A whole module is drawn as a window floating over Board, with Board's bar and orange button showing at its sides. It has no tab, no burger entry of its own, and can't sit next to another module.
- **Fix:** Open Git Tracker as a normal module tab with the shared bar, docks and status bar.

### GIT-02 · High · Uniformity
- **Module:** Git Tracker
- **Shot:** git-tools-files, git-tools-branches, git-tools-merge, git-tools-rewrite, git-tools-issues, git-tools-setup
- **Wrong:** Git commands is a raw stock window: collapse triangle, heavy title strip, resize corner. It is pinned to the top-left corner over the shell tabs, and each page has a different height.
- **Fix:** Remove the window. Move its pages into the module (see the next two findings).

### GIT-03 · High · Duplicate
- **Module:** Git Tracker
- **Shot:** git-tools-files, git-commit-typed
- **Wrong:** There are two commit forms. Changes has tick boxes, summary and Commit. Git commands has Stage all, message, Amend and Commit staged. They follow two different models (tick versus stage).
- **Fix:** One commit form in Changes. Amend and Stash go in a small menu on its button.

### GIT-04 · High · Duplicate
- **Module:** Git Tracker
- **Shot:** git-tab-branches, git-tools-branches, git-tools-merge
- **Wrong:** New branch and merging exist in the Branches tab and again in Git commands, with different words ("Create and switch" and "New branch", "Merge a branch…" and "Merge into master").
- **Fix:** One Branches tab: list on the left, New branch, Merge and Rename on the row's menu, tags as a second section.

### GIT-05 · High · Bug
- **Module:** Git Tracker
- **Shot:** git-commit-done
- **Wrong:** After a commit the message says "Press Push to share it", but there is no Push button. The project has no remote yet, only Publish to GitHub.
- **Fix:** Say "Publish to GitHub to share it" when there is no remote. Put Pull and Push next to the branch name once there is one.

### GIT-06 · High · Clutter
- **Module:** Git Tracker
- **Shot:** git-empty-1600, git-filter-godot, git-search-typed
- **Wrong:** The pattern lines run at full strength across the whole window, through the headline, the hint and the dock header. This is the hardest screen to read in the set.
- **Fix:** No pattern inside panels, windows or behind text. At most a faint one in empty work areas.

### GIT-07 · Medium · Bug
- **Module:** Git Tracker
- **Shot:** git-search-typed, git-filter-godot
- **Wrong:** A search or filter with no match says "No projects found. Clone one or make a new project", as if there were none at all.
- **Fix:** "No project matches kiln" with a Clear button.

### GIT-08 · Medium · Duplicate
- **Module:** Git Tracker
- **Shot:** git-empty-1600, git-more-menu
- **Wrong:** New project is in the bar and in the middle. Clone from GitHub is in the middle and in ☰.
- **Fix:** One "Add project" button in the bar with New and Clone. The empty state repeats only that one action.

### GIT-09 · Medium · Duplicate
- **Module:** Git Tracker
- **Shot:** git-more-menu, git-tools-issues, git-publish-github, git-filter-not-cloned
- **Wrong:** Signing in to GitHub starts from four places, with two designs, one of which asks for an "OAuth app client id".
- **Fix:** One GitHub account row in Settings. Everything else links there or opens the same sign-in dialog. Drop the client id field.

### GIT-10 · Medium · Uniformity
- **Module:** Git Tracker
- **Shot:** git-publish-github
- **Wrong:** The sign-in panel has no title bar and tight 6 px margins, Cancel at the bottom left, a loose text row "Other ways to sign in", and pattern lines crossing it. No other dialog looks like this.
- **Fix:** The shared dialog with buttons at the bottom right.

### GIT-11 · Medium · Bug
- **Module:** Git Tracker
- **Shot:** git-new-project-error-state
- **Wrong:** "Demo game" is refused with "Use letters, digits, . _ -", which does not say that the space is the problem.
- **Fix:** Accept any name and show the folder it becomes ("Folder: demo-game").

### GIT-12 · Medium · Clutter
- **Module:** Git Tracker
- **Shot:** git-project-created
- **Wrong:** The header stacks four rows (name and kind, buttons, full path, branch) above the tabs, and says "5 changed" three times on one screen.
- **Fix:** One row: name, branch dropdown, counts, then Publish at the right. The path goes in a tooltip and the menu.

### GIT-13 · Medium · Uniformity
- **Module:** Git Tracker
- **Shot:** git-project-created, git-tab-history, git-filter-not-cloned, git-tools-issues
- **Wrong:** The selected tab's outline changes colour each time: pink on Changes, amber on History, orange on Branches and Release, teal on Issues and Not cloned, white on Files, Merge and Setup.
- **Fix:** One selected colour for tabs.

### GIT-14 · Medium · Clutter
- **Module:** Git Tracker
- **Shot:** git-tab-release
- **Wrong:** Release puts engine presets, itch.io, Steam, a changelog and a Patreon post in one long page of small fields. Three unlabelled dark boxes have no example text.
- **Fix:** One card per place you publish to, added on demand, with the fields inside.

### GIT-15 · Medium · Godot look
- **Module:** Git Tracker
- **Shot:** git-tab-release, git-project-created
- **Wrong:** Release tells people to add export presets "in Godot (Project > Export)", and the header button is "Open in Godot", although Forge does both.
- **Fix:** Link to Forge's Ship page and say "Open in Forge".

### GIT-16 · Medium · Uniformity
- **Module:** Git Tracker
- **Shot:** git-tab-history, git-tab-release, git-commit-done
- **Wrong:** Three empty looks in one module: a left card with a plus icon, a centred bold line, and a big round icon.
- **Fix:** The shared empty state. Never a plus icon that does nothing.

### GIT-17 · Medium · Uniformity
- **Module:** Git Tracker
- **Shot:** git-tools-branches, git-tools-rewrite, git-tools-files
- **Wrong:** A tick marks Stage all, Commit, Tag and Revert. The branch icon marks clone, sign in, publish and rewrite. A pencil marks Stash. "Copy it here" is the cherry-pick command, and "Rewrite history" is a button on a page of that name.
- **Fix:** One icon per action, and plain names that say what happens ("Undo a commit", "Copy a commit to this branch").

### GIT-18 · Medium · Layout
- **Module:** Git Tracker
- **Shot:** git-project-created
- **Wrong:** The Commit button is far from the file list, the description box is two lines high, and the diff pane keeps 595 px while file names get 260.
- **Fix:** Resizable split between files and diff, with the commit box docked at the foot of the file list.

### GIT-19 · Medium · Floating
- **Module:** Git Tracker
- **Shot:** git-project-created
- **Wrong:** The Projects dock and the diff can't be moved, folded or floated, though they carry a dock-style tab.
- **Fix:** Put both on the shared dock host.

### GIT-20 · Low · Bug
- **Module:** Git Tracker
- **Shot:** git-project-created
- **Wrong:** "1 projects".
- **Fix:** The shared plural helper.

### GIT-21 · Low · Uniformity
- **Module:** Git Tracker
- **Shot:** git-project-created
- **Wrong:** "Private" is a bare switch beside the publish button. It is unclear whether it applies now or on publish.
- **Fix:** Ask in the publish dialog.

### GIT-22 · Low · Uniformity
- **Module:** Git Tracker
- **Shot:** git-more-menu
- **Wrong:** The six command rows are greyed with no reason shown. One has no icon, and one shows an empty circle.
- **Fix:** Hide them until a project is picked (they disappear with the window anyway).

### GIT-23 · Low · Uniformity
- **Module:** Git Tracker
- **Shot:** git-new-project-window, git-clone-window
- **Wrong:** Create comes before Cancel here and Cancel before Create in Paint. There is no ×, and Clone's Folder field is empty with no example.
- **Fix:** The shared dialog button order and a filled default folder.

### GIT-24 · Low · Uniformity
- **Module:** Git Tracker
- **Shot:** git-project-context
- **Wrong:** Right-clicking a project shows no menu.
- **Fix:** Add Open folder, Open in Forge, Copy path and Remove from list.

### GIT-25 · High · Bug
- **Module:** Git Tracker
- **Shot:** gt1024-open
- **Wrong:** At 1024 px the summary, description, Commit button and the diff are all below the fold. Only "Who are you?" shows, over 150 px of empty space.
- **Fix:** Commit area pinned at the bottom, the file list scrolling, and the diff on click.

### GIT-26 · Medium · Uniformity
- **Module:** Git Tracker
- **Shot:** gt2-discard
- **Wrong:** The Discard all question is another dialog design: no title strip, the danger button first and in the same grey as Cancel, 6 px margins.
- **Fix:** The shared dialog, with Cancel first and a red main button.

### GIT-27 · Low · Uniformity
- **Module:** Git Tracker
- **Shot:** gt2-open, gt-open
- **Wrong:** "Who are you?" is amber text in a grey button above the commit fields, and nothing says that it must be filled in before the greyed Commit works.
- **Fix:** "Set your name to commit" as a line with a link.


## Team

### TEA-01 · High · Uniformity
- **Module:** Team
- **Shot:** team-empty-1600
- **Wrong:** Team is a module drawn as a window over Board, with another module's bar and orange button showing around it. It holds a short list and a form.
- **Fix:** Make it a section of Settings (People and account), or a normal module tab. Not a third kind of screen.

### TEA-02 · High · Duplicate
- **Module:** Team
- **Shot:** team-empty-1600, team-remove
- **Wrong:** Add person is on screen three times when the list is empty (bar, foot of the list, middle) and twice otherwise.
- **Fix:** One Add person button in the list header. The empty state uses the same action, and the bar goes.

### TEA-03 · Medium · Duplicate
- **Module:** Team
- **Shot:** team-empty-1600, team-remove, team-not-me
- **Wrong:** Connect GitHub sits in the bar and in the empty state. "Use my git name" appears in the bar next to a "This is me" button on the person.
- **Fix:** One GitHub account row in Settings. Keep "This is me" on the person only.

### TEA-04 · Medium · Uniformity
- **Module:** Team
- **Shot:** team-empty-1600, team-role-typed
- **Wrong:** The names in the list are centred in a solid orange bar, while Notes, Story and Paint left-align their rows. The avatar sits outside the selected row.
- **Fix:** The shared list row: avatar and name left-aligned inside it, role in muted text at the right.

### TEA-05 · Medium · Clutter
- **Module:** Team
- **Shot:** team-empty-1600
- **Wrong:** A 1300 px window holds seven fields. The fields have no visible box, and Notes looks like a label with nothing after it.
- **Fix:** A compact 420 px form with the shared field look, and a Notes box that can be seen.

### TEA-06 · Medium · Layout
- **Module:** Team
- **Shot:** team-empty-1600
- **Wrong:** "This is you / Not me" floats under Notes and Remove from the team is pinned 330 px lower at the window's foot.
- **Fix:** Both in the person's header: a "You" chip, and a ⋯ menu with Remove.

### TEA-07 · Medium · Layout
- **Module:** Team
- **Shot:** team-not-me, team-remove
- **Wrong:** Clicking Not me drops the name from the shell's top bar, so Search, undo, redo and the project name all jump 50 px to the right.
- **Fix:** Keep a fixed slot for the user chip, showing the avatar only.

### TEA-08 · Medium · Uniformity
- **Module:** Team
- **Shot:** team-colour-pick
- **Wrong:** Colour is ten fixed dots. Board's labels use 12 squares plus a custom swatch, and Paint has a wheel.
- **Fix:** One shared swatch row with "More" opening Paint's wheel.

### TEA-09 · Medium · Clutter
- **Module:** Team
- **Shot:** team-remove
- **Wrong:** The pattern lines run through the two-line hint and the buttons of the empty state.
- **Fix:** Same fix as Git Tracker: no pattern behind text.

### TEA-10 · Low · Uniformity
- **Module:** Team
- **Shot:** team-connect-github
- **Wrong:** The sign-in panel says "Sign in to ask GitHub", which explains nothing.
- **Fix:** "Sign in to add your GitHub collaborators."

### TEA-11 · Low · Uniformity
- **Module:** Team
- **Shot:** team-empty-1600
- **Wrong:** "Your contacts" is a loose label in the bar beside a Team title and a People tab. That makes three names for one list.
- **Fix:** One name: People.

### TEA-12 · Low · Uniformity
- **Module:** Team
- **Shot:** team-add-person
- **Wrong:** A new person is saved as "New person" straight away, with no blank row or focus on the name.
- **Fix:** Focus the Name field and drop the row if nothing is typed.

### TEA-13 · Medium · Layout
- **Module:** Team
- **Shot:** tm1024-open
- **Wrong:** At 1024 px the window keeps a 260 px empty People column and the three Add person buttons.
- **Fix:** One column when empty.


## Settings and Preferences

### SET-01 · High · Bug
- **Module:** Settings and Preferences
- **Shot:** settings-preferences, settings-prefs-layout-large, settings-prefs-size-150
- **Wrong:** The pattern spills out below the Preferences window: orange lines are drawn over the Board for about 150 px under its lower edge.
- **Fix:** Clip the pattern to the window's own rectangle, or better, don't draw it in windows at all.

### SET-02 · High · Duplicate
- **Module:** Settings and Preferences
- **Shot:** settings-menu, settings-looks-and-storage, settings-preferences
- **Wrong:** Settings is split over four entries that open three kinds of screen: a big sheet (Looks and storage), a small window (Preferences), and two modules (Team, Git Tracker). "Layout" is a density in one and a dock mode in the other.
- **Fix:** One Settings screen with a list on the left: Appearance, Layout, Sound, Keyboard, People and account, Storage, Updates, About. Git Tracker leaves this menu.

### SET-03 · High · Clutter
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage
- **Wrong:** The Look page has three dock columns, five boxed cards inside them, and an empty right column 80% unused. The bar holds two tabs and nothing else.
- **Fix:** One column of plain sections with label left and control right, 640 px wide.

### SET-04 · Medium · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage, settings-layout-icon-strips, settings-preferences
- **Wrong:** Picking one of a few options has five looks: outlined segment, tinted chip with tick (Stable), tinted chip with icon (Comfortable), stacked segments (Window layout) and a tile with outline and tick.
- **Fix:** One segmented control for short choices, and one tile look for pictures.

### SET-05 · Medium · Layout
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage, settings-layout-icon-strips
- **Wrong:** The three layout choices do not fit their column, so Follow the window sits alone on one row and the other two below. The icons touch their labels.
- **Fix:** A row of three equal segments in the wider page.

### SET-06 · Medium · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage
- **Wrong:** The Look, Pictures and Layout panels wear dock tabs but can't be moved. Card titles use another, wider typeface than the rest of Kiln.
- **Fix:** Plain section headings in the normal type scale.

### SET-07 · Medium · Clutter
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage
- **Wrong:** Ligatures sits under Pattern, though it is a text setting (Story has its own Ligatures switch too). Kiln look is a whole card for one Reset button.
- **Fix:** Ligatures moves to Appearance > Text and leaves Story. Reset becomes a link at the end of the section.

### SET-08 · Medium · Layout
- **Module:** Settings and Preferences
- **Shot:** settings-storage-tab
- **Wrong:** Storage cards have two widths (782 and 1230 px), two text styles for the same job and two status styles (orange at the right, grey below).
- **Fix:** One list row per item: name, note, size or status, action.

### SET-09 · Medium · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-storage-tab
- **Wrong:** "nothing yet", "not installed" and "490 bytes" are all in warning-like orange, with an orange bar that is always full.
- **Fix:** Muted text for facts, and one bar for total use.

### SET-10 · Medium · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-storage-tab
- **Wrong:** "C# with Unity-style completion" names another product, and "Measure again" has a ruler icon.
- **Fix:** Drop the product name. Use the reload icon, or measure on opening.

### SET-11 · Medium · Duplicate
- **Module:** Settings and Preferences
- **Shot:** settings-preferences
- **Wrong:** Interface size is a slider, a typed value and four preset chips with a "fit" icon each.
- **Fix:** A dropdown or stepper with the values, one control.

### SET-12 · Medium · Layout
- **Module:** Settings and Preferences
- **Shot:** settings-prefs-layout-large
- **Wrong:** Picking Large also changes Interface size to 115%, which matches no preset, and the preview cuts its own Add button.
- **Fix:** Keep density and size independent, and let the preview grow.

### SET-13 · Medium · Layout
- **Module:** Settings and Preferences
- **Shot:** settings-prefs-size-150
- **Wrong:** At 150% the Preferences window covers the column headers, and Board loses its fifth column with no folding.
- **Fix:** Let docks and bars adapt by available room, as Paint's do.

### SET-14 · Low · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-preferences
- **Wrong:** Volume, Mute and Feature usage: Mute is a second row for what a click on the speaker does, and Feature usage has an eye icon and no explanation.
- **Fix:** Click the speaker to mute. Move Feature usage to a Privacy section with one line of text.

### SET-15 · Low · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-preferences
- **Wrong:** The preview has Paint and Code tabs, though Code is a hidden module.
- **Fix:** A preview of the real screen behind the window is enough. Remove the mock-up.

### SET-16 · Low · Uniformity
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage
- **Wrong:** Rising embers and No pattern look the same (both blank) in the tiles.
- **Fix:** Draw a still with visible embers.

### SET-17 · Low · Layout
- **Module:** Settings and Preferences
- **Shot:** settings-looks-and-storage, settings-pattern-per-module
- **Wrong:** The scroll area cuts the "A different pattern for one module" row in half, and opening it shows nothing until you scroll.
- **Fix:** Scroll the opened section into view.


## Scribe (hidden)

Hidden from users today (`HIDDEN` in suite.rs). Severity is what it would be if the module came back.

### SCR-01 · High · Clutter
- **Module:** Scribe (hidden)
- **Shot:** scribe-ex-1600
- **Wrong:** Five rows of chrome sit above the page: shell bar, document bar, text menu bar, a 24-control toolbar and the ruler. Then a 42 px framed bar sits below.
- **Fix:** Menus move into the burger, as in Paint. One toolbar with style, font, size, B I U, lists and Insert. The rest shows when text is selected.

### SCR-02 · High · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** scribe-edit, scribe-format, scribe-document, scribe-more
- **Wrong:** Scribe has a raw text menu bar of its own, a burger with only File, and a ☰ on the right: three menu systems with three looks. Keys are plain text in the menu bar and key caps in ☰.
- **Fix:** One set of menus in the burger, built from the shared menu rows.

### SCR-03 · High · Duplicate
- **Module:** Scribe (hidden)
- **Shot:** scribe-document, scribe-export, scribe-page-setup, scribe-more, scribe-insert, scribe-insert-btn, scribe-view, scribe-zoom
- **Wrong:** Export is in the Document menu and the Export button. Page setup is in Document and in the bar. Insert is a menu and a toolbar button with different items. Zoom is in View, the toolbar and the status bar. The outline is in View and ☰. Find is in Edit and ☰.
- **Fix:** One home each: File (open, export, page setup), toolbar Insert, status bar zoom, View > Panels for the outline.

### SCR-04 · Medium · Bug
- **Module:** Scribe (hidden)
- **Shot:** scribe-link-btn, scribe-spellcheck, scribe-insert-btn, scribe-burger
- **Wrong:** The Link window stays open through later actions. It covers the toolbar and ruler, and its Apply button carries an empty circle as an icon.
- **Fix:** A small popup anchored to the selected words. Esc cancels, Enter applies.

### SCR-05 · Medium · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** scribe-ex-1600
- **Wrong:** The left align button is solid orange, the brightest thing beside Export. Align, list and indent icons are text characters of uneven size.
- **Fix:** The tinted selected look, and drawn icons for align, lists and indents.

### SCR-06 · Medium · Bug
- **Module:** Scribe (hidden)
- **Shot:** scribe-ex-1600, scribe-ex-1024
- **Wrong:** A dark fade is drawn over the white page at the bottom, and at the right when narrow, so the paper looks dirty.
- **Fix:** No scroll fade over a canvas or page.

### SCR-07 · Medium · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** scribe-text-colour, scribe-highlight
- **Wrong:** The colour popups are small wrapped grids with rows that don't line up (Auto and None push the first row), and no custom colour.
- **Fix:** The shared swatch grid with Paint's wheel behind "More".

### SCR-08 · Medium · Clutter
- **Module:** Scribe (hidden)
- **Shot:** scribe-page-setup
- **Wrong:** Page setup is a 600 px popup using half its width. The header and footer fields have no labels.
- **Fix:** The shared dialog at 360 px, with "Header" and "Footer" labels.

### SCR-09 · Medium · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** scribe-spellcheck, scribe-ex-1600
- **Wrong:** Outline and Proofreading are boxed cards with rounded outlines, not docks. They can't move, fold or float. Proofreading has its own ×.
- **Fix:** Shared docks, as tabs on one side.

### SCR-10 · Medium · Bug
- **Module:** Scribe (hidden)
- **Shot:** scribe-spellcheck
- **Wrong:** Proofreading says "Nothing to fix" in green although no dictionary is installed, so spelling was never checked.
- **Fix:** Say spelling is off until a dictionary is added, and make adding one the main action.

### SCR-11 · Medium · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** scribe-export, scribe-insert-btn
- **Wrong:** In the export and insert lists some rows have icons and some do not. Link has a folder icon, and "Web page, print it to PDF" is a workaround written as a menu row.
- **Fix:** An icon on every row, a chain for Link, and a real PDF export or no mention of it.

### SCR-12 · Low · Layout
- **Module:** Scribe (hidden)
- **Shot:** scribe-ex-1600, scribe-empty-1600
- **Wrong:** The status bar reads "Page 1 of 1 62 words" with no separator. The word count also shows at the top.
- **Fix:** "Page 1 of 1 · 62 words", only in the status bar.

### SCR-13 · Low · Layout
- **Module:** Scribe (hidden)
- **Shot:** scribe-ex-1600
- **Wrong:** The bar's minus and plus are different sizes and colours (a white text minus, a wide button with a green plus).
- **Fix:** The zoom pill Paint uses.

### SCR-14 · Low · Layout
- **Module:** Scribe (hidden)
- **Shot:** scribe-ex-1600, scribe-empty-1600
- **Wrong:** The toolbar shifts by a pixel or more when the style name or size changes width.
- **Fix:** Fixed widths for the style and size fields.

### SCR-15 · Low · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** scribe-size, scribe-style, scribe-font
- **Wrong:** The size list doesn't mark the current size, while style and font mark it in solid orange. The font list cuts its search field in half.
- **Fix:** One dropdown list look, with search at the top.

### SCR-16 · Medium · Bug
- **Module:** Scribe (hidden)
- **Shot:** tbl-table, tbl-tablectx
- **Wrong:** Choosing a size in Insert > Table left the page unchanged in the shots.
- **Fix:** Check by hand. The click may have missed the submenu.

### SCR-17 · Medium · Bug
- **Module:** Scribe (hidden)
- **Shot:** sc-ctx-text, sc-ctx2-text
- **Wrong:** Right click on text opened no menu, although the code has one.
- **Fix:** Check by hand. If real, add Cut, Copy, Paste, Link and spelling.

### SCR-18 · Low · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** sc-ins-table, sc-ins-special, sc-fmt-para
- **Wrong:** Table sizes are a list of five fixed texts, special characters are an uneven grid with the marks at different heights, and only "Normal text" in the style list has an icon (a T).
- **Fix:** A grid picker for tables, equal cells for characters, no single icons.

### SCR-19 · Low · Uniformity
- **Module:** Scribe (hidden)
- **Shot:** sc-ctx2-text
- **Wrong:** The status bar reads "0 of 62 words selected" when nothing is selected.
- **Fix:** Show it only with a selection.


## Mind (hidden)

Hidden from users today. Mind's shot list is mostly tool clicks, so the tool rail was checked in every state.

### MIN-01 · High · Bug
- **Module:** Mind (hidden)
- **Shot:** mind-ex-1600, mind-empty-1600, mind-ex-1024
- **Wrong:** The tool rail slants. Each button sits 1 to 3 px further left than the one above, so the first starts at x 27 and the last at x 11. The panel is 78 px wide for one 40 px column.
- **Fix:** Use Paint's tool rail: one fixed column, equal buttons, no drift.

### MIN-02 · High · Uniformity
- **Module:** Mind (hidden)
- **Shot:** mind-ex-1600, mind-tool-pen
- **Wrong:** Tool icons are symbols from a font, of mixed weight and style: an arrow that looks like "go up", a thumbs up, a slanted block for highlight, a dot in a circle for sticker.
- **Fix:** Real icons from Kiln's icon set.

### MIN-03 · Medium · Uniformity
- **Module:** Mind (hidden)
- **Shot:** mind-ex-1600, mind-empty-1600
- **Wrong:** The framed bar across the top is empty except for ☰ and Export. With a tool chosen it shows one line of help.
- **Fix:** Paint's options bar: the chosen tool's options (colour, size, shape) in this bar.

### MIN-04 · Medium · Layout
- **Module:** Mind (hidden)
- **Shot:** mind-tool-note, mind-tool-pen, mind-tool-shape
- **Wrong:** A tool's colour appears as an unlabelled swatch at the bottom of the rail, which makes the rail grow. Shapes open a popup of nine words.
- **Fix:** Colour in the options bar. Shapes as a grid of drawn shapes.

### MIN-05 · Medium · Uniformity
- **Module:** Mind (hidden)
- **Shot:** mind-node-selected, mind-card-selected
- **Wrong:** The floating bar has solid orange on Bold and on alignment, the same as Export. Alignment icons are arrows in boxes. The bar covers the first branch of the map.
- **Fix:** Tinted selected state and text alignment icons. Place the bar where it covers nothing selected or connected.

### MIN-06 · Medium · Bug
- **Module:** Mind (hidden)
- **Shot:** mind-node-context, mind-task-context, mind-canvas-context, mind-empty-rclick, mindr-ctx
- **Wrong:** There is no right click menu on a node, a card or the canvas. The code has none, only one on the shape tool.
- **Fix:** The ☰ actions of the floating bar on right click, plus Paste and Add on the canvas.

### MIN-07 · Medium · Uniformity
- **Module:** Mind (hidden)
- **Shot:** mind-list-toggle, mind-tool-last
- **Wrong:** The current frame and template are marked by a green tick, and the tick pushes the label right so rows don't line up. The tick on "User journey" is on a list of actions, where nothing is current.
- **Fix:** A fixed icon column. No tick on actions.

### MIN-08 · Medium · Clutter
- **Module:** Mind (hidden)
- **Shot:** mind-zoom-pct, mind-shape-added
- **Wrong:** Text in notes grows until it fills the note, so three words fill a card in 50 px letters.
- **Fix:** A normal size by default, shrinking only when it doesn't fit.

### MIN-09 · Low · Uniformity
- **Module:** Mind (hidden)
- **Shot:** mind-export-menu, mind-node-bar-more
- **Wrong:** Send to back uses the export icon and Bring to front the import icon. Export repeats its own name as a heading inside its menu.
- **Fix:** Layer order icons. No heading that repeats the button.

### MIN-10 · Low · Uniformity
- **Module:** Mind (hidden)
- **Shot:** mind-more-menu, mind-empty-more-menu
- **Wrong:** Minimap is a switch inside a menu, while other menus use ticks. It is offered on an empty board where no minimap shows.
- **Fix:** One toggle style for menus.

### MIN-11 · Low · Layout
- **Module:** Mind (hidden)
- **Shot:** mind-ex-1024, mind-zoom-minus
- **Wrong:** Goals, Ideas and the other branches are unreadable at the zoom the board opens at (40 to 56%).
- **Fix:** Fit to the content, and don't open below a readable zoom.

### MIN-12 · Low · Clutter
- **Module:** Mind (hidden)
- **Shot:** mind-empty-1600
- **Wrong:** An empty board gives no first step, only a dot grid over the background lines.
- **Fix:** The shared empty state: add a note, or start from a template.


## Translate (hidden)

Hidden from users today. All four shots show the same page, with only the background pattern moved.

### TRA-01 · Medium · Clutter
- **Module:** Translate (hidden)
- **Shot:** translate-ex-1600, translate-empty-1600, translate-ex-1024, translate-empty-1024
- **Wrong:** The module is a placeholder that sends people to Forge's Translations tab. The background lines run through the text.
- **Fix:** Keep it hidden, or remove the tile until it exists. One home for translations: this module or the Forge tab, not both.

### TRA-02 · Low · Uniformity
- **Module:** Translate (hidden)
- **Shot:** translate-empty-1600
- **Wrong:** A "coming" page uses a star, and the underline of the tab sits 10 px to the right of its label.
- **Fix:** The shared empty state, and the underline across the tab.


## Code (hidden)

Hidden from users today.

### COD-01 · High · Uniformity
- **Module:** Code (hidden)
- **Shot:** code-ex-1600, code-ex-1024
- **Wrong:** Files are pills with a T icon, and the bottom panel is seven more pills, each a different colour when selected (blue, amber, green). No other module has tabs like these.
- **Fix:** Shared document tabs and shared dock tabs, with one selected look.

### COD-02 · High · Clutter
- **Module:** Code (hidden)
- **Shot:** code-ex-1600, code-csharp-download, code-debug-btn
- **Wrong:** "C# is not installed" is said twice at once, in the bar and in a strip over the code, and again in Output after Debug. The bar's text tells you to go to Settings while the strip has the button.
- **Fix:** One strip with one button, closable. Nothing in the bar.

### COD-03 · High · Bug
- **Module:** Code (hidden)
- **Shot:** code-editor-settings, code-new-project, code-tree-plus
- **Wrong:** Code settings, New project and New file are stock windows with three layouts. Code settings opens in the top left corner over Kiln's logo and the ☰.
- **Fix:** The shared dialog, centred, with Cancel then the filled main button.

### COD-04 · Medium · Uniformity
- **Module:** Code (hidden)
- **Shot:** code-new-project, code-empty-new-project
- **Wrong:** Create comes before Cancel here, and both are on the left. The New file window has no title for its field and an "OK" that isn't filled.
- **Fix:** The same button order and place as every dialog. "Create" instead of "OK".

### COD-05 · Medium · Clutter
- **Module:** Code (hidden)
- **Shot:** code-editor-rclick
- **Wrong:** The right click menu has 20 rows and 4 groups. Go to, peek, base, derived and implementation take five rows.
- **Fix:** Keep Go to definition, Find references, Rename, Quick actions and Cut, Copy, Paste. The rest goes in one "Go to" submenu.

### COD-06 · Medium · Uniformity
- **Module:** Code (hidden)
- **Shot:** code-editor-rclick
- **Wrong:** Menu text uses Title Case, unlike the rest of Kiln. Cut, Copy and Paste share one icon, Format has a T, and some rows have no icon.
- **Fix:** Sentence case, and an icon for each action or none at all.

### COD-07 · Medium · Uniformity
- **Module:** Code (hidden)
- **Shot:** code-tree-rclick, code-tab-rclick
- **Wrong:** The file tree menu has an icon only on Delete. The tab menu offers only Pin and Close.
- **Fix:** Shared menu rows. Add Close others and Close all to the tab.

### COD-08 · Medium · Duplicate
- **Module:** Code (hidden)
- **Shot:** code-empty-1600, code-empty-new-project, code-ex-1600
- **Wrong:** Open folder and New project are in the bar and again in the middle of the empty page, and the file tree has an open icon as well.
- **Fix:** In the burger's File menu, and on the empty page only.

### COD-09 · Medium · Layout
- **Module:** Code (hidden)
- **Shot:** code-empty-1600, code-empty-1024
- **Wrong:** The two buttons of the empty page are not centred under the title: they start 260 px left of centre and end 48 px right of it.
- **Fix:** The shared empty state, centred.

### COD-10 · Medium · Duplicate
- **Module:** Code (hidden)
- **Shot:** code-tab-search, code-ex-1600
- **Wrong:** Search and Found are two tabs with the same icon for one task, next to a Filter field in the tree.
- **Fix:** One Search tab that holds its results.

### COD-11 · Medium · Bug
- **Module:** Code (hidden)
- **Shot:** code-debug-btn, code-run-btn
- **Wrong:** Run and Debug can be pressed although C# is not installed. Run ends in "dotnet: not found, exited with code 127".
- **Fix:** Offer the install when Run is pressed.

### COD-12 · Medium · Bug
- **Module:** Code (hidden)
- **Shot:** code-csharp-download
- **Wrong:** A failed download prints a raw error in red: "io: invalid peer certificate: UnknownIssuer".
- **Fix:** "Couldn't download C# support. Check your connection." with Retry, and the details behind a link.

### COD-13 · Medium · Godot look
- **Module:** Code (hidden)
- **Shot:** code-ex-1600, code-tab-terminal
- **Wrong:** File tree, editor, and a bottom panel with Output, Debugger and Search is the layout of an engine's script editor. None of the panels can move or float.
- **Fix:** Shared docks for Files, Problems, Terminal and Output, which can be moved and floated.

### COD-14 · Low · Uniformity
- **Module:** Code (hidden)
- **Shot:** code-ex-1600, code-tree-plus
- **Wrong:** The tree's five toolbar icons use four colours, and the last is a blue cursor for "find the open file".
- **Fix:** One colour, and a target icon.

### COD-15 · Low · Bug
- **Module:** Code (hidden)
- **Shot:** code-ex-1600
- **Wrong:** The open file is red in the tree because it has an error, which hides which row is selected. The underline marks "+=" and not the name in the message.
- **Fix:** A small error dot on the row, with normal text. Check the range (this may be only the sample data).

### COD-16 · Low · Layout
- **Module:** Code (hidden)
- **Shot:** code-ex-1600
- **Wrong:** "Tally" and "Open folder" touch in the bar, while the other items have 18 px between them.
- **Fix:** Even spacing.

### COD-17 · Low · Uniformity
- **Module:** Code (hidden)
- **Shot:** code-tab-problems, code-tab-tests, code-tab-terminal
- **Wrong:** "Input file" stays on every bottom tab although it is only for running.
- **Fix:** Only on Output.

### COD-18 · Low · Bug
- **Module:** Code (hidden)
- **Shot:** code-empty-editor-settings, code-empty-open-folder
- **Wrong:** Neither click opened anything from the empty page. Editor settings opens with a project.
- **Fix:** Check by hand. Open folder uses a system window that the shot can't show, so only Editor settings is suspect.


## Cut (hidden)

Hidden from users today.

### CUT-01 · High · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600, cut-empty-1600
- **Wrong:** Three things are solid orange at rest besides Export: Select, Play and Snap, plus the 1x speed. Tabs in the same screen use a different selected look (outline with an underline).
- **Fix:** Export alone is solid. Tools, Snap and speed use the tinted selected look.

### CUT-02 · High · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600, cut-tab-effects, cut-ex-1024
- **Wrong:** Tabs wrap onto two uneven rows (3 + 2 or 2 + 2) that don't line up, on both sides of the screen.
- **Fix:** Shared dock tabs in one row, with overflow in ▾.

### CUT-03 · High · Duplicate
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600, cut-more, cut-clip-rclick, cut-export, cut-empty-1600
- **Wrong:** Close gaps is on the timeline bar and in ☰. Zoom in on… is a tool and an Animate preset. Effects is a tab on both sides. The video size is in ☰ and in Export. Add media shows twice when empty.
- **Fix:** One home each. ☰ goes away.

### CUT-04 · Medium · Bug
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600
- **Wrong:** The viewer says "Nothing on the video tracks here" while the playhead stands on boss_fight.mp4.
- **Fix:** If the file is missing or can't be shown, say that. (The sample's media doesn't exist, so this is probably the wrong message.)

### CUT-05 · Medium · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600
- **Wrong:** Tools are six text buttons over the viewer. Other canvas modules have a rail at the left with icons.
- **Fix:** A tool rail, as in Paint.

### CUT-06 · Medium · Bug
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600, cut-ex-1024
- **Wrong:** Clip names sit at the top edge of the clip and lose their upper pixels ("intro_flyover" has no dot on the i). The Titles row is cut off at the bottom.
- **Fix:** Centre names in the clip, and make the row area a whole number of rows.

### CUT-07 · Medium · Layout
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1024
- **Wrong:** At 1024 the media names run under the + button ("intro_flyover.r", "on the").
- **Fix:** Shorten with "…" and give the name the free width.

### CUT-08 · Medium · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-export
- **Wrong:** The Export window has no title strip, a "Close" with ×, centred labels, and a warning about ffmpeg as small print. A thin line crosses the whole screen behind it.
- **Fix:** The shared dialog with Cancel. Say ffmpeg is missing only when it is. Remove the stray line.

### CUT-09 · Medium · Bug
- **Module:** Cut (hidden)
- **Shot:** cut-tab-transitions, cut-tab-animate, cut-tab-effects
- **Wrong:** Transitions, Animate and Invert show "…" in place of a preview.
- **Fix:** Draw the previews before showing the tab, or show an icon. (They may still have been loading.)

### CUT-10 · Medium · Clutter
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600
- **Wrong:** "on the timeline" is written under every media file, and VIDEO, PIC and AUDIO are large coloured blocks.
- **Fix:** Thumbnails with a small dot for "used".

### CUT-11 · Medium · Floating
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600, cut-empty-1600
- **Wrong:** The media, clip and timeline panels are outlined boxes that can't be moved, folded or floated. With nothing selected the clip panel vanishes, so the viewer and play buttons jump 156 px to the right.
- **Fix:** Shared docks. The clip panel stays, with "Select a clip".

### CUT-12 · Low · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-ex-1600
- **Wrong:** Transport buttons are of three widths, with icons in boxes. The playhead time shows twice, in orange and in amber.
- **Fix:** One transport group, and one time display.

### CUT-13 · Low · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-clip-rclick
- **Wrong:** The clip menu has plain text keys and no icons, unlike menus with key caps.
- **Fix:** Shared menu rows.

### CUT-14 · Low · Uniformity
- **Module:** Cut (hidden)
- **Shot:** cut-keyframe
- **Wrong:** Position, size and crop are bare numbers (0.00) without a unit or a slider.
- **Fix:** Slider rows with units.


## Database (hidden)

Hidden from users today. The cleanest of the hidden modules.

### DAT-01 · High · Duplicate
- **Module:** Database (hidden)
- **Shot:** database-more, database-cell-rclick, database-header-rclick, database-sort-menu
- **Wrong:** Sort, insert and delete are in four places with four wordings ("Insert row below" and "Add a row under the selected one"). Undo and Redo are in ☰ as well as in the top bar.
- **Fix:** Right click for cells and headers. The bar keeps Sort and Chart. ☰ goes away.

### DAT-02 · Medium · Uniformity
- **Module:** Database (hidden)
- **Shot:** database-cell-rclick, database-header-rclick, database-more
- **Wrong:** The grid icon stands for sort, insert row and insert column. Fill uses the sparkle icon, which stands for generated or magic things elsewhere. Half the rows in ☰ have no icon.
- **Fix:** Sort arrows, row and column icons, a fill-down arrow.

### DAT-03 · Medium · Uniformity
- **Module:** Database (hidden)
- **Shot:** database-ex-1600, database-empty-1600
- **Wrong:** A second bar holds a cell name, a column name, a formula field and two text buttons with tiny "▾" characters. The fields have no frame and sit 2 px higher than the buttons beside them.
- **Fix:** One bar, shared dropdown buttons, framed fields on one line.

### DAT-04 · Medium · Clutter
- **Module:** Database (hidden)
- **Shot:** database-ex-1600
- **Wrong:** The "Item" field that renames the column looks like a value and has no label.
- **Fix:** Double click a header to rename it, and drop the field.

### DAT-05 · Medium · Layout
- **Module:** Database (hidden)
- **Shot:** database-ex-1600, database-ex-1024
- **Wrong:** The table stops at its last column and leaves half of a 1600 px screen empty, with a tight fixed column width.
- **Fix:** Columns wide enough for their text, saved per column.

### DAT-06 · Low · Uniformity
- **Module:** Database (hidden)
- **Shot:** database-sort-menu
- **Wrong:** Labels read "Sort by A A→Z, 1→9".
- **Fix:** "Sort A to Z" and "Sort Z to A", with the column named in a heading.

### DAT-07 · Low · Bug
- **Module:** Database (hidden)
- **Shot:** database-cell-edit
- **Wrong:** While a cell is edited its text switches to a monospaced font and jumps up 2 px, and the frame breaks at the corners.
- **Fix:** The same font and position while editing.

### DAT-08 · Low · Uniformity
- **Module:** Database (hidden)
- **Shot:** database-export, database-ex-1600
- **Wrong:** Export opened nothing in the shot (probably the system save window), while other modules open a menu. Import has a place of its own in the bar.
- **Fix:** Import in the burger's File menu, and Export with the shared menu.

### DAT-09 · Low · Bug
- **Module:** Database (hidden)
- **Shot:** database-empty-1600, database-empty-1024
- **Wrong:** A cell far from the selection is lit up (F10, D7) with nothing pointing at it.
- **Fix:** Probably the test pointer. Check that hover clears when the pointer leaves.


## Particles (hidden)

Hidden from users today.

### PAR-01 · High · Bug
- **Module:** Particles (hidden)
- **Shot:** particles-empty-1024
- **Wrong:** At 1024 the background switch and the particle count are drawn on top of each other, so neither can be read.
- **Fix:** A bar that folds its last items into ▾.

### PAR-02 · High · Bug
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1024, particles-empty-1024
- **Wrong:** At 1024 the left panel cuts Delete ("Delet"), the scratch button and the right column of presets.
- **Fix:** Fit the grid to the panel width, one column when narrow.

### PAR-03 · High · Uniformity
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600, particles-shape-combo
- **Wrong:** The selected emitter, the chosen look and the current dropdown row are solid orange, like Export. Every emitter also has a solid orange dot as its on switch.
- **Fix:** Quiet selected rows, and an eye icon for on and off.

### PAR-04 · Medium · Bug
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600, particles-empty-1600
- **Wrong:** Range rows step down: in Life, Speed and Spin the first field is 2 px lower than the label's row and the second 4 px lower. "Smoke" sits 1 px higher than "Star".
- **Fix:** One shared range row, vertically centred.

### PAR-05 · Medium · Uniformity
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600
- **Wrong:** Property labels are centred in their column, so no edge lines up. Values are small bare numbers with no slider.
- **Fix:** Left aligned labels and shared slider rows.

### PAR-06 · Medium · Bug
- **Module:** Particles (hidden)
- **Shot:** particles-preset-fire
- **Wrong:** Clicking the Fire preset adds nothing visible to say it replaced your effect. "Bring back my last effect" appears under the scratch button and pushes the presets down.
- **Fix:** A message with Undo. Nothing moves.

### PAR-07 · Medium · Duplicate
- **Module:** Particles (hidden)
- **Shot:** particles-more, particles-ex-1600
- **Wrong:** ☰ holds only Add an emitter (also the + in the list) and Use my own picture (also Picture… in Look).
- **Fix:** Remove ☰.

### PAR-08 · Medium · Uniformity
- **Module:** Particles (hidden)
- **Shot:** particles-scratch
- **Wrong:** The guide has its own box, colours and button order, and marks a section with two loose orange lines.
- **Fix:** A shared guide card, or drop it.

### PAR-09 · Medium · Godot look
- **Module:** Particles (hidden)
- **Shot:** particles-export, particles-ex-1600
- **Wrong:** Export names a Godot class, "Godot scene (CPUParticles2D)", and the panel lists raw emitter properties.
- **Fix:** "Forge effect", placed first.

### PAR-10 · Medium · Floating
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600
- **Wrong:** The panels are fixed boxes with no header, and can't be moved or floated.
- **Fix:** Shared docks: Emitters, Presets, Settings.

### PAR-11 · Low · Bug
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600
- **Wrong:** The Snow preset shows a single dot at the top edge, and Hearts shows crosses.
- **Fix:** Start previews mid-effect, and use a heart shape.

### PAR-12 · Low · Uniformity
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600
- **Wrong:** Pause and Restart are text here and icons in Cut. Dark, Light and Checker use a third selected look. "150%" can't be recognised as a control.
- **Fix:** Shared transport icons, segmented control and zoom pill.

### PAR-13 · Low · Layout
- **Module:** Particles (hidden)
- **Shot:** particles-ex-1600
- **Wrong:** "Emitters" is small grey text while "Presets" is a normal heading. The name of the effect sits 2 px higher than "3 emitters".
- **Fix:** One heading style, one baseline.


## Photo (hidden)

Hidden from users today. Photo repeats Paint, so the main question is whether it should exist.

### PHO-01 · High · Duplicate
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600, photo-tool-pen, photo-tool-text
- **Wrong:** Layers, pen, text, crop, flip and picture adjustments are all in Paint too, each with a second and weaker version here.
- **Fix:** Merge what Paint lacks (paste a screenshot, arrow, hide a part) into Paint, and drop the module.

### PHO-02 · High · Bug
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600, photo-ex-1024, photo-tool-crop
- **Wrong:** The right panel cuts its last buttons at every size: "Dele", "De", "Sharper". Delete for layers can't be read.
- **Fix:** An icon row for layer actions as in Paint's Layers dock. Filters wrap onto the next line.

### PHO-03 · High · Uniformity
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600
- **Wrong:** Layers are ticks and names without a picture, and no row shows which layer is selected, although "Adjust this layer" depends on it.
- **Fix:** Paint's Layers dock.

### PHO-04 · Medium · Layout
- **Module:** Photo (hidden)
- **Shot:** photo-tool-crop, photo-tool-pen, photo-tool-text
- **Wrong:** Tool settings are added at the top of the panel, so Picture size, Layers and Adjust all jump down by 134 to 182 px when you change tool.
- **Fix:** Tool settings in the options bar.

### PHO-05 · Medium · Uniformity
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600, photo-tool-pen, photo-tool-text
- **Wrong:** The selected tool is outlined in cream for Move, orange for Pen and Crop, blue for Text.
- **Fix:** One selected look.

### PHO-06 · Medium · Uniformity
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600
- **Wrong:** Slider labels are at the right here, with the value in the middle, and full opacity reads "1.000". Elsewhere labels are at the left and opacity is 100%.
- **Fix:** The shared slider row.

### PHO-07 · Medium · Uniformity
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600, photo-tool-crop
- **Wrong:** Turn left and Turn right have the same icon. The flip buttons add a boxed arrow after the word. Trim uses a T.
- **Fix:** Mirrored turn icons, two flip icons with tooltips, a trim icon.

### PHO-08 · Medium · Uniformity
- **Module:** Photo (hidden)
- **Shot:** photo-tool-pen
- **Wrong:** The colours are six loose swatches with no wheel, and black can't be seen on the panel.
- **Fix:** Paint's colour dock, with an outline on dark swatches.

### PHO-09 · Medium · Layout
- **Module:** Photo (hidden)
- **Shot:** photo-empty-1600, photo-empty-1024
- **Wrong:** With no picture, the right side is a large empty box. The start card has two equal buttons with "(Ctrl+V)" as plain text.
- **Fix:** Hide the panel until there is a picture, and use the shared empty state.

### PHO-10 · Low · Layout
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600
- **Wrong:** The hint line touches the lower edge of the picture.
- **Fix:** A status bar of its own.

### PHO-11 · Low · Bug
- **Module:** Photo (hidden)
- **Shot:** photo-ex-1600, photo-ex-1024
- **Wrong:** The Fit button stands against "640 × 400 px" with almost no gap.
- **Fix:** Even spacing. Put the size in the status bar.

### PHO-12 · Low · Uniformity
- **Module:** Photo (hidden)
- **Shot:** photo-export
- **Wrong:** The JPG row holds a slider inside a menu.
- **Fix:** Quality in the save step.

### PHO-13 · Low · Bug
- **Module:** Photo (hidden)
- **Shot:** photo-layer-rclick
- **Wrong:** Right click on a layer has no menu.
- **Fix:** The same menu as Paint's Layers dock.


## Pixel (hidden)

Hidden from users today. Of the hidden modules this one looks most like Paint, with a real icon rail and tinted selection.

### PIX-01 · High · Duplicate
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600
- **Wrong:** Pixel is a second painting program with its own colour panel, palette, layers, frames and onion skin, all of which Paint has.
- **Fix:** Make it a pixel mode of Paint (hard brush, grid, palette limits), later.

### PIX-02 · High · Bug
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600, pixel-ex-1024
- **Wrong:** Only one layer row fits the timeline. The sample has two layers, but the second is hidden below a scrollbar with no space for it.
- **Fix:** A taller default height that shows at least four layers, and can be dragged.

### PIX-03 · Medium · Uniformity
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600
- **Wrong:** Layer and frame actions are eight text buttons ("+ Frame", "+ Empty", "Delete layer"). Paint uses icons.
- **Fix:** Paint's timeline and layer controls.

### PIX-04 · Medium · Uniformity
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600
- **Wrong:** Mirror, Filled box and Onion skin are switches in the bar for every tool. Filled box only matters for the box tool, and Onion skin belongs to the timeline.
- **Fix:** Show each option where it applies.

### PIX-05 · Medium · Uniformity
- **Module:** Pixel (hidden)
- **Shot:** pixel-export
- **Wrong:** Export rows are centred text without icons. In other modules they are left aligned with icons.
- **Fix:** Shared menu rows.

### PIX-06 · Medium · Layout
- **Module:** Pixel (hidden)
- **Shot:** pixel-more
- **Wrong:** New sprite and Open a picture are in ☰, with size fields inside the menu.
- **Fix:** The burger's File menu, with a New dialog like Paint's.

### PIX-07 · Medium · Clutter
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600, pixel-old-hardware
- **Wrong:** "Old hardware" has a heading of its own for one dropdown that few people use.
- **Fix:** Move it into the New dialog or the palette menu.

### PIX-08 · Medium · Floating
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600
- **Wrong:** The colour panel and timeline are fixed boxes.
- **Fix:** Shared docks.

### PIX-09 · Low · Layout
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600
- **Wrong:** The two dropdowns in the same column have different widths, and scrollbars show when there is nothing to scroll.
- **Fix:** Full width dropdowns, and scrollbars only when needed.

### PIX-10 · Low · Layout
- **Module:** Pixel (hidden)
- **Shot:** pixel-empty-1600, pixel-frame-plus
- **Wrong:** "Frame 1 of 1" and "Frame 2 of 3" have different widths, so every button after them moves.
- **Fix:** A fixed width for the counter.

### PIX-11 · Low · Bug
- **Module:** Pixel (hidden)
- **Shot:** pixel-ex-1600
- **Wrong:** The Export button is 2 px further left than in other modules, because this bar has another height and no coloured line.
- **Fix:** One shared bar.

### PIX-12 · Low · Bug
- **Module:** Pixel (hidden)
- **Shot:** pixel-canvas-rclick
- **Wrong:** Right click on the canvas has no menu.
- **Fix:** The same behaviour as Paint's canvas.


## Present (hidden)

Hidden from users today.

### PRE-01 · High · Bug
- **Module:** Present (hidden)
- **Shot:** present-ex-1024
- **Wrong:** At 1024 the object bar scrolls sideways with its own scrollbar, which cuts Delete and pushes the slide down 14 px.
- **Fix:** Fold the last items into ▾. Never a scrollbar in a bar.

### PRE-02 · High · Uniformity
- **Module:** Present (hidden)
- **Shot:** present-ex-1600
- **Wrong:** Fill, centre and middle are solid orange beside a solid orange Play. Alignment uses four kinds of icon (boxed arrows, a double arrow, a bar arrow, text bullets).
- **Fix:** The tinted selected look, and one set of drawn alignment icons.

### PRE-03 · Medium · Uniformity
- **Module:** Present (hidden)
- **Shot:** present-ex-1600
- **Wrong:** Play is the solid button and Export is plain text here. In every other module Export is solid.
- **Fix:** Decide once: Export solid at the far right, Play next to it in the quiet style.

### PRE-04 · Medium · Duplicate
- **Module:** Present (hidden)
- **Shot:** present-ex-1600, present-slide-menu, present-thumb-rclick, present-more
- **Wrong:** A new slide can be made from the bar, the list and its right click menu. Duplicate, move and delete are in ☰ and in the right click menu.
- **Fix:** + in the slide list with layouts, and right click for the rest.

### PRE-05 · Medium · Uniformity
- **Module:** Present (hidden)
- **Shot:** present-arrange, present-more
- **Wrong:** All six align rows use the grid icon, and all four order rows use import and export icons. Move slide up and down share an icon here, and have proper arrows in the right click menu.
- **Fix:** A drawn icon for each.

### PRE-06 · Medium · Uniformity
- **Module:** Present (hidden)
- **Shot:** present-ex-1600, present-empty-1600
- **Wrong:** Dropdowns are made of text with a tiny "▾", and some have none ("Sans" also opens a list). The Fill button is tinted with the object's own colour, so it looks selected.
- **Fix:** Shared dropdowns. A colour swatch beside "Fill".

### PRE-07 · Medium · Uniformity
- **Module:** Present (hidden)
- **Shot:** present-font, present-build
- **Wrong:** The current choice is solid orange in these menus and a tick in others.
- **Fix:** A tick.

### PRE-08 · Medium · Bug
- **Module:** Present (hidden)
- **Shot:** present-ex-1600
- **Wrong:** The text colour button is a dark box with a dark "A" that can't be seen.
- **Fix:** An A with a colour bar under it.

### PRE-09 · Medium · Clutter
- **Module:** Present (hidden)
- **Shot:** present-empty-1600
- **Wrong:** A blank slide shows two bars and five dropdowns about the slide and the deck ("Master background").
- **Fix:** A side panel with Slide and Deck, closed by default.

### PRE-10 · Medium · Bug
- **Module:** Present (hidden)
- **Shot:** present-canvas-rclick
- **Wrong:** Right click on the slide has no menu. Only the slide list has one.
- **Fix:** Cut, Copy, Paste, Order, Delete.

### PRE-11 · Low · Layout
- **Module:** Present (hidden)
- **Shot:** present-ex-1600, present-empty-1600
- **Wrong:** A stray divider stands at the far left of the bar, before + Slide.
- **Fix:** Remove it.

### PRE-12 · Low · Clutter
- **Module:** Present (hidden)
- **Shot:** present-empty-1600
- **Wrong:** The thumbnail of a blank slide is an empty dark box, though the slide shows prompts.
- **Fix:** Show the prompts faintly in the thumbnail.


## UI design (hidden)

Hidden from users today.

### UID-01 · High · Duplicate
- **Module:** UI design (hidden)
- **Shot:** uidesign-ex-1600, uidesign-add-button
- **Wrong:** This module makes game menus, which Forge also does. Its output is Godot controls.
- **Fix:** One editor for game UI, inside Forge.

### UID-02 · High · Godot look
- **Module:** UI design (hidden)
- **Shot:** uidesign-add-button
- **Wrong:** The details panel says "Godot Button" under the title, and "Row", "Column" and "Centre" are engine containers.
- **Fix:** Remove engine names.

### UID-03 · High · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-ex-1600, uidesign-sizes
- **Wrong:** The selected screen, the selected layer and the Sizes toggle are solid orange, as wide as their text.
- **Fix:** Full width quiet rows and tinted toggles.

### UID-04 · High · Bug
- **Module:** UI design (hidden)
- **Shot:** uidesign-add-button
- **Wrong:** The details panel cuts "Up" and the end of the Align control. "Down" drops to the next line, away from Up.
- **Fix:** Order buttons as icons in the Layers header.

### UID-05 · Medium · Clutter
- **Module:** UI design (hidden)
- **Shot:** uidesign-ex-1600
- **Wrong:** Layers repeat themselves: "Colour · Colour", "Centre · Centre", "Text · Text". Each row has a bright round dot in a box as its on switch.
- **Fix:** A type icon and the name, with an eye on hover.

### UID-06 · Medium · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-ex-1600
- **Wrong:** Of the eleven Add buttons only Text and Check box have an icon, and they wrap onto five uneven rows.
- **Fix:** An even grid with an icon for each.

### UID-07 · Medium · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-ex-1600
- **Wrong:** "+ Screen" has a green icon and "+ From template" a typed plus. The ☰ after each screen moves with the length of its name.
- **Fix:** One "+" in the Screens header with templates in its menu. ☰ at the right edge.

### UID-08 · Medium · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-screen-menu, uidesign-options-menu
- **Wrong:** The screen menu holds a text field, whose text sits 7 px too high in its box.
- **Fix:** Rename and Delete as menu rows, with renaming in place.

### UID-09 · Medium · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-preview, uidesign-ex-1600
- **Wrong:** Design is outlined in orange and Preview in green when selected. Preview keeps the side panels.
- **Fix:** One selected look.

### UID-10 · Medium · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-ex-1600, uidesign-add-button
- **Wrong:** The name in the tab is "UI" while the shot list and tile call it UI design. "x" is a letter here and "×" elsewhere.
- **Fix:** One name, and "×".

### UID-11 · Medium · Bug
- **Module:** UI design (hidden)
- **Shot:** uidesign-add-button
- **Wrong:** A new button lands on top of the existing Play button and outside the menu column. The Text label is centred on a tall field while its text is at the top.
- **Fix:** Add into the selected or last container.

### UID-12 · Low · Bug
- **Module:** UI design (hidden)
- **Shot:** uidesign-layer-rclick
- **Wrong:** Right click on a layer has no menu.
- **Fix:** Rename, Duplicate, Delete.

### UID-13 · Low · Bug
- **Module:** UI design (hidden)
- **Shot:** uidesign-empty-1600, uidesign-empty-1024
- **Wrong:** "Title menu" sits 1 px higher than "Empty screen", with rounder corners. The pattern runs behind the words.
- **Fix:** The shared empty state.

### UID-14 · Low · Clutter
- **Module:** UI design (hidden)
- **Shot:** uidesign-empty-1600
- **Wrong:** Add buttons, Snap, Sizes and Screen size can be used with no screen to apply them to.
- **Fix:** Grey them out until there is a screen.

### UID-15 · Low · Uniformity
- **Module:** UI design (hidden)
- **Shot:** uidesign-from-template
- **Wrong:** Only Options has an icon, a gear, and it looks like the settings of the menu.
- **Fix:** None, or one for each.


# Every image reviewed

364 images: 319 in `screens/writing-team/` and 45 in `screens/shell-art/gapswt/`.

**Could not be opened:** none.

## Shots that show nothing new or missed their target

- `board-column-context`: no menu in the picture
- `board-add-label`: same as the main screen
- `board-search-typed`: shows the Archive view
- `notes-toolbar-layers`, `notes-folder-field`: same as the main screen
- `git-discard-all-confirm`: shows the New project dialog (`gt2-discard` has the right one)
- `git-after-create`: same picture as `git-new-project-error-state`
- `git-empty-1024`: shows only Board (`gt1024-open` has the right one)
- `git-tools-terminal-click`: shows the Changes tab
- `story-node-context`: same as `story-node-selected`
- `story-conversation-context`: also has the New conversation prompt open
- `cut-add-media`, `cut-snap`, `cut-tool-crop`, `cut-tool-mask`: same as the main screen
- `database-import-csv`, `photo-open`, `photo-resize`, `present-picture`, `pixel-layer-plus`: same as the main screen (the ones that open a system file window can't show it)
- `code-tab-output`: same as the main screen, where Output is already open
- `code-empty-editor-settings`, `code-empty-open-folder`: nothing opened
- `translate-*`: four pictures of one page
- `*-end` shots in `gapswt`: the state after the last step, mostly the same as the shot before
- `mind-base`, `mindc-selected`, `mindr-ctx`: Mind's connector bar and a node menu were the target and do not show

## Not covered by any shot

- System file windows
- Mind's connector bar
- Board's picture window
- Git's commit, invite and itch.io dialogs
- Settings' questions before removing something
- A live debug session in Code

## board (34)

- board-add-card-inline.png
- board-add-label.png
- board-archive-view.png
- board-boards-menu.png
- board-burger.png
- board-calendar-view.png
- board-card-context.png
- board-column-context.png
- board-column-menu.png
- board-cover-colour.png
- board-display.png
- board-due-cal.png
- board-empty-1024.png
- board-empty-1600.png
- board-ex-1024.png
- board-ex-1600.png
- board-filter.png
- board-icon-btn.png
- board-kind-dd.png
- board-list-view.png
- board-more.png
- board-my-cards.png
- board-new-card.png
- board-owner-dd.png
- board-parent-dd.png
- board-priority-dd.png
- board-roadmap-view.png
- board-search-typed.png
- board-settings-window.png
- board-settings-window-after-esc.png
- board-split.png
- board-start-cal.png
- board-status-dd.png
- board-tab-context.png

## code (24)

- code-burger.png
- code-csharp-download.png
- code-debug-btn.png
- code-editor-rclick.png
- code-editor-settings.png
- code-empty-1024.png
- code-empty-1600.png
- code-empty-editor-settings.png
- code-empty-new-project.png
- code-empty-open-folder.png
- code-ex-1024.png
- code-ex-1600.png
- code-filter-typed.png
- code-new-project.png
- code-open-folder.png
- code-run-btn.png
- code-tab-output.png
- code-tab-problems.png
- code-tab-rclick.png
- code-tab-search.png
- code-tab-terminal.png
- code-tab-tests.png
- code-tree-plus.png
- code-tree-rclick.png

## cut (18)

- cut-add-media.png
- cut-burger.png
- cut-clip-rclick.png
- cut-empty-1024.png
- cut-empty-1600.png
- cut-ex-1024.png
- cut-ex-1600.png
- cut-export.png
- cut-keyframe.png
- cut-more.png
- cut-snap.png
- cut-split.png
- cut-tab-animate.png
- cut-tab-effects.png
- cut-tab-transitions.png
- cut-title.png
- cut-tool-crop.png
- cut-tool-mask.png

## database (16)

- database-add-column.png
- database-burger.png
- database-cell-edit.png
- database-cell-rclick.png
- database-chart-menu.png
- database-empty-1024.png
- database-empty-1600.png
- database-ex-1024.png
- database-ex-1600.png
- database-export.png
- database-filter-typed.png
- database-header-rclick.png
- database-import-csv.png
- database-more.png
- database-new-row.png
- database-sort-menu.png

## git (28)

- git-after-create.png
- git-clone-window.png
- git-commit-done.png
- git-commit-typed.png
- git-discard-all-confirm.png
- git-empty-1024.png
- git-empty-1600.png
- git-file-context.png
- git-file-selected.png
- git-filter-godot.png
- git-filter-not-cloned.png
- git-more-menu.png
- git-new-project-error-state.png
- git-new-project-window.png
- git-project-context.png
- git-project-created.png
- git-publish-github.png
- git-search-typed.png
- git-tab-branches.png
- git-tab-history.png
- git-tab-release.png
- git-tools-branches.png
- git-tools-files.png
- git-tools-issues.png
- git-tools-merge.png
- git-tools-rewrite.png
- git-tools-setup.png
- git-tools-terminal-click.png

## mind (30)

- mind-burger.png
- mind-canvas-context.png
- mind-card-selected.png
- mind-empty-1024.png
- mind-empty-1600.png
- mind-empty-dbl.png
- mind-empty-more-menu.png
- mind-empty-rclick.png
- mind-ex-1024.png
- mind-ex-1600.png
- mind-export-menu.png
- mind-fit.png
- mind-grid-toggle.png
- mind-list-toggle.png
- mind-more-menu.png
- mind-node-bar-more.png
- mind-node-context.png
- mind-node-selected.png
- mind-shape-added.png
- mind-task-context.png
- mind-tool-conn.png
- mind-tool-hand.png
- mind-tool-last.png
- mind-tool-note.png
- mind-tool-pen.png
- mind-tool-region.png
- mind-tool-shape.png
- mind-tool-text.png
- mind-zoom-minus.png
- mind-zoom-pct.png

## notes (26)

- notes-bottom-add-btn.png
- notes-bottom-delete-btn.png
- notes-bottom-folder-btn.png
- notes-burger.png
- notes-details-switch.png
- notes-empty-1024.png
- notes-empty-1600.png
- notes-empty-burger.png
- notes-empty-import.png
- notes-empty-more.png
- notes-empty-more-menu.png
- notes-ex-1024.png
- notes-ex-1600.png
- notes-folder-context.png
- notes-folder-field.png
- notes-link-click.png
- notes-more-menu.png
- notes-new-note.png
- notes-note-context.png
- notes-search-typed.png
- notes-tag-click.png
- notes-toolbar-T.png
- notes-toolbar-eye.png
- notes-toolbar-heading.png
- notes-toolbar-layers.png
- notes-toolbar-url.png

## particles (14)

- particles-bg-light.png
- particles-burger.png
- particles-emitter-add.png
- particles-empty-1024.png
- particles-empty-1600.png
- particles-ex-1024.png
- particles-ex-1600.png
- particles-export.png
- particles-look-picture.png
- particles-more.png
- particles-pause.png
- particles-preset-fire.png
- particles-scratch.png
- particles-shape-combo.png

## photo (15)

- photo-burger.png
- photo-bw.png
- photo-empty-1024.png
- photo-empty-1600.png
- photo-ex-1024.png
- photo-ex-1600.png
- photo-export.png
- photo-flip.png
- photo-layer-rclick.png
- photo-open.png
- photo-paste.png
- photo-resize.png
- photo-tool-crop.png
- photo-tool-pen.png
- photo-tool-text.png

## pixel (16)

- pixel-burger.png
- pixel-canvas-rclick.png
- pixel-empty-1024.png
- pixel-empty-1600.png
- pixel-ex-1024.png
- pixel-ex-1600.png
- pixel-export.png
- pixel-frame-plus.png
- pixel-layer-plus.png
- pixel-load-palette.png
- pixel-mirror.png
- pixel-more.png
- pixel-old-hardware.png
- pixel-palette-plus.png
- pixel-tool2.png
- pixel-tool5.png

## present (17)

- present-arrange.png
- present-build.png
- present-burger.png
- present-canvas-rclick.png
- present-empty-1024.png
- present-empty-1600.png
- present-ex-1024.png
- present-ex-1600.png
- present-export.png
- present-font.png
- present-more.png
- present-new-slide.png
- present-picture.png
- present-play.png
- present-shape-menu.png
- present-slide-menu.png
- present-thumb-rclick.png

## scribe (23)

- scribe-burger.png
- scribe-document.png
- scribe-edit.png
- scribe-empty-1024.png
- scribe-empty-1600.png
- scribe-ex-1024.png
- scribe-ex-1600.png
- scribe-export.png
- scribe-font.png
- scribe-format.png
- scribe-highlight.png
- scribe-insert.png
- scribe-insert-btn.png
- scribe-link-btn.png
- scribe-more.png
- scribe-page-setup.png
- scribe-size.png
- scribe-spellcheck.png
- scribe-style.png
- scribe-text-colour.png
- scribe-tools.png
- scribe-view.png
- scribe-zoom.png

## settings (9)

- settings-layout-icon-strips.png
- settings-looks-and-storage.png
- settings-menu.png
- settings-pattern-per-module.png
- settings-preferences.png
- settings-prefs-esc-test.png
- settings-prefs-layout-large.png
- settings-prefs-size-150.png
- settings-storage-tab.png

## story (22)

- story-add-expression-from-texture.png
- story-addnode-menu.png
- story-burger.png
- story-canvas-context.png
- story-characters-window.png
- story-conversation-context.png
- story-empty-1024.png
- story-empty-1600.png
- story-ex-1024.png
- story-ex-1600.png
- story-export-game-files-window.png
- story-export-window.png
- story-export-window-after-esc.png
- story-functions-tab.png
- story-ink-text.png
- story-more-menu.png
- story-new-character-prompt.png
- story-new-conversation-prompt.png
- story-node-context.png
- story-node-selected.png
- story-play-test.png
- story-variables-tab.png

## team (8)

- team-add-person.png
- team-add-person-sidebar.png
- team-colour-pick.png
- team-connect-github.png
- team-empty-1600.png
- team-not-me.png
- team-remove.png
- team-role-typed.png

## translate (4)

- translate-empty-1024.png
- translate-empty-1600.png
- translate-ex-1024.png
- translate-ex-1600.png

## uidesign (15)

- uidesign-add-button.png
- uidesign-add-screen.png
- uidesign-burger.png
- uidesign-empty-1024.png
- uidesign-empty-1600.png
- uidesign-ex-1024.png
- uidesign-ex-1600.png
- uidesign-export.png
- uidesign-from-template.png
- uidesign-layer-rclick.png
- uidesign-options-menu.png
- uidesign-phone-size.png
- uidesign-preview.png
- uidesign-screen-menu.png
- uidesign-sizes.png

## gapswt (45)

- bd-delete.png
- bd-dock-bottom.png
- bd-dock-bottom2.png
- bd-end.png
- bdock-bottom.png
- bdock-end.png
- blk-end.png
- blk-menu.png
- cdel-after.png
- cdel-end.png
- gt-end.png
- gt-open.png
- gt1024-end.png
- gt1024-open.png
- gt2-discard.png
- gt2-open.png
- lnk-end.png
- lnk-menu.png
- mind-base.png
- mind-end.png
- mindc-end.png
- mindc-selected.png
- mindr-ctx.png
- mindr-end.png
- sc-ctx-end.png
- sc-ctx-text.png
- sc-ctx2-end.png
- sc-ctx2-text.png
- sc-doc-end.png
- sc-doc-pagesetup.png
- sc-fmt-case.png
- sc-fmt-end.png
- sc-fmt-para.png
- sc-ins-end.png
- sc-ins-special.png
- sc-ins-table.png
- tbl-end.png
- tbl-table.png
- tbl-tablectx.png
- tm-end.png
- tm-open.png
- tm1024-end.png
- tm1024-open.png
- tmadd-addperson.png
- tmadd-end.png
