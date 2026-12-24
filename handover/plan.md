# Kiln UI clean-up: the full plan

22 December 2026

This plan fixes all 885 findings, from the reviews of every window, the second look at Forge and your messages, in 110 tasks: 63 for Sonnet and 47 for Opus. Each task is one thread and one pull request, unless it says otherwise. Shared pieces come before the modules, because most of the mess comes from the same few causes.

- **Uniformity:** one selected look, one menu, one dialog, one set of buttons, one icon per action, one dock system.
- **Clutter:** one entry point per feature, one filled button per screen, one bar per module, rare settings folded away.
- **Away from the Godot look:** Forge gets Kiln's docks, its own layout, a new inspector, a new way to add nodes and Kiln's colours. Only two small things need an engine build.
- **Popups that can float:** a pin turns a popup into a panel you can move and dock.
- **Nothing resizes itself:** the cause is known and is fixed first, with a test that keeps it fixed.

## Split with the other Claude

Tasks marked **other Claude** are done by the user's second Claude: 2.6, 2.12, 5.1, 5.2, 5.3, 5.4, 5.5, 5.7, 5.8, 6.11, 6.12, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 8.2, 8.3, and from 23 December 2.17, 2.20, 3.1, 3.3, 3.6, 6.4, 6.7. Nobody else starts them.

- Its brief and its status file are in `handover/` on the temporary branch `claude/project-thread-9p2t9z` of the kiln repository. After one of our tasks merges, update "This side" in `handover/status.md` there.
- That branch is public, never merges into release, and **must be deleted in the final clean-up (9.3)**.

## Your choices

These are yours to make. I will ask them one at a time as cards, with pictures for the design ones. You gave the go-ahead for the rest on 22 December.

1. **Repeated controls:** on 22 December you said Claude may pick which copy stays in every module, without asking each time. Each pull request and result lists what was removed and where it lives now.
2. **Photo and Pixel:** you chose to merge both into Paint, after Paint has every feature they have. (8.3) Animation is kept, out of the way: the panel is hidden until opened.
3. **UI design:** you chose to delete the module, with nothing moved into Forge. (8.4)
4. **Up axis:** you chose Y up in every 3D view, as in Level and the engine. (6.1)
5. **3D keys:** you chose W, E, R for move, rotate and scale, as in Forge and Level. (6.1)
6. **Forge layout, and the look of panels and tabs in all of Kiln (2.6, 2.9, 4.2):** you chose the new Forge layout, and then accepted the pictures of every module as the target look. They are listed under Target pictures. Menus get tighter and every icon shows what it is for.
7. **Export:** you chose Kiln's top bar in every module, as in Paint. (2.21)
8. **Team and Git Tracker:** you chose tabs, like other modules. (3.4)
9. **Other apps in Brushes:** you chose to remove saving brushes for other apps, and to keep only what works in Kiln. (5.6)
10. **Home:** you chose the pinned row. A pinned module no longer shows in its group. (3.5)
11. **Compose and Arrange:** you chose one song screen. (8.10)
12. **Translate:** you chose to delete the empty module. (8.19)
13. **Engine build:** you chose one build, as soon as the 4.10 change is ready.
14. **Rules files:** you said yes to a line in CLAUDE.md that points to the list of shared pieces, and to a reuse check in both reviewers. (0.3)
15. **Smaller controls:** you chose smaller text, rows and controls in all of Kiln, with one size everywhere. (2.2)
16. **Fields:** you chose a soft fill, a little lighter than the panel, for all of Kiln. (2.3)
17. **Lock in Forge's scene tree:** chosen by default, not by you: the lock shows only when a node is locked or hovered. Say so if you want it always visible. (4.7)
18. **Forge's Profiler:** chosen by default, not by you: it becomes a page of the Debugger. Say so if you want it to stay a tab. (4.2)
19. **Merging (23 December, updated):** you chose that finished redesign pieces (this plan, and the fix for the five engine tests) may merge into release together as a batch, with one test run for all of them, without asking. The same checks apply: it compiles, the Linux and Windows tests pass, and each piece is code reviewed. Every test must pass: the exception for the five known engine test failures ended when PR 281 merged. No build is published.
20. **Gizmo colours (4.10):** on 23 December you chose to hold pull request 326 until the next beta. It is merged just before that beta, and both engines ship with it.
21. **Home (3.5):** on 23 December you chose to keep typing-to-search and let the other listed things go.
22. **Tests (24 December):** you chose that after the Forge layout batch (pull request 342) the full tests run once, at the very end of the redesign. Until then a piece merges into release once it compiles and has had its code review, with no test runs per piece or per batch. Pieces merged untested are listed in `handover/status.md` (branch `claude/project-thread-9p2t9z`). The final full run (Linux, Windows and Forge) is task 9.4, before any beta. This replaces every earlier line about tests passing before a merge.

### Repeated controls to remove

The function always stays, in one place. Claude picks which copy stays, and lists each removal with where it lives now:

- **Every module:** the second ☰ in the module bar. Its rows move into Kiln's ☰.
- **Shell:** Undo and Redo in File. They stay in Edit and in the top bar. Three of the four ways into Settings.
- **Home:** the second search field, and the second place for project actions.
- **Forge:** the second 2D and 3D switch, the second New script, and properties shown twice.
- **Paint:** the Ellipse switch in the bar, or the Ellipse tool in the column.
- **Ref:** three of the four Add pictures, two of the three Add a note, and picture settings in the right-click menu.
- **Model:** the workspace drop-down that repeats Shape and Animate, and the extra Add lists.
- **Level:** three of the four camera controls, the World menu that repeats Preset, and the second texture search.
- **Rig:** Duplicate, Delete, Swap set and Play in the bar. They stay in Layers and the timeline.
- **Story:** the second Characters, Play test and Add the sample story.
- **Board:** the second menu for boards, and one of the two ways to add a card.
- **Notes:** two of the three Delete note, one of the two New note and one of the two Import a folder.
- **Team:** two of the three Add person, and one of the two Connect GitHub.
- **Git Tracker:** the second commit form, the second branch page, one of the two New project, and three of the four sign-in buttons.

## Target pictures

You accepted these as the look of Kiln. They are in ui-audit/choices/modules-v3/. A task is done when the running module matches its picture. Where a task and its picture differ, the picture wins. A picture never means that a feature goes: anything it doesn't show keeps a place.

| Module | Picture | Tasks |
|---|---|---|
| Home | home.png | 3.5 |
| Settings | settings.png, settings-end.png, settings-computer.png | 3.2, 3.3 |
| Forge | forge.png | 4.1 to 4.15 |
| Paint | paint.png | 5.1 to 5.4 |
| Brushes | brushes.png | 5.5, 5.6 |
| Fonts | fonts.png | 5.7 |
| Ref | ref.png | 5.8 |
| Model | model.png | 6.2 to 6.6 |
| Level | level.png | 6.4, 6.7, 6.8 |
| Pose | pose.png | 6.9 |
| Rooms | rooms.png | 6.10 |
| Rig | rig.png | 6.11, 6.12 |
| Story | story.png | 7.1, 7.2 |
| Board | board.png | 7.3, 7.4 |
| Notes | notes.png | 7.5 |
| Team | team.png | 3.4, 7.6 |
| Git Tracker | git-tracker.png | 3.4, 7.7, 7.8 |
| Code | code.png | 8.2 |

## How every task runs

- **Model:** the one named on the task. Reviews run on Sonnet. Never max effort.
- **Size:** small is a few files, medium is one area, large is the most one thread should take. A large task may be split into two pull requests.
- **Start:** a fresh thread with the task's text, its findings and the before shots. It looks for an existing piece before writing one.
- **Finish:** draft pull request to release, compile on GitHub, code review. No test runs until 9.4 (choice 22). Pictures and the design review happen once at the end of each phase, not on every task (chosen 22 December). Once the checks and tests pass and the code reviewer is happy, it merges into release without asking you, in batches. You see the results in batches. Repeated controls go without asking, and each one is listed. Closing old drafts still needs your yes, and so does publishing a build.

A task is done only when all of this is true:

- **Its own check passes,** as written under the task. Its tests are written now and run at the end (9.4).
- **Nothing resizes itself.** Every window, popup and panel it touches is in the test from 1.1: untouched for 120 frames, hovered, on each page and with a long message, the size stays the same.
- **It fits** at 1024 x 700 and at 1600 x 900, with nothing cut.
- **No feature is lost.** The pull request lists what moved and where to.
- **Each finding it closes** is ticked. Before and after shots are taken once per phase, in one run, and look problems are fixed together then.

## The order

**Started.** the user gave the go-ahead on 22 December, clean-up first.

1. **First, side by side:** phase 0, phase 1 and removing Translate (8.19). The resizing fix (1.1) goes first. As soon as 0.1 is settled, removing UI design (8.4) and the Brushes clean-up (5.6) follow, before phase 2.
2. **Then the base:** 2.1, then 2.2 to 2.6. These touch every screen, so they merge one by one.
3. **Then the rest of phase 2.** Phase 3 and task 4.1 can start as soon as the pieces they need are in.
4. **Then the visible modules:** phases 4 to 7. Forge, the Paint family, 3D and the writing modules touch different files, so they can run side by side.
5. **Then the hidden modules,** phase 8, only the ones you want back. The exception is Code (8.2), which comes back early if pull request 251 goes in.
6. **Last,** phase 9: the counters become rules, and every window is shot and judged again.

Finding ids are the ones in the review files. COD, CUT and PAR are used in two files, so they carry 3D or WT here.

## Phase 0. Groundwork

Three short jobs that make every later task checkable. 3 tasks, 1 findings.

### 0.1 Settle the open pull requests

*Sonnet · small*

Merge 255 (Paint struct) and 213 (Forge inspector stays still) after review. Finish 251 (code is edited only in the Code module), because it removes Forge's script editor and changes what Forge still needs. Take the useful parts of the paused mockup drafts 147 (Team), 149 (Rig), 151 (Ref) and 157 (Home) into the module tasks below, then ask before closing them.

- **Done when:** No open UI pull request touches the same files as this plan.

### 0.2 One command that shoots every window

*Sonnet · medium*

The audit's screenshots came from temporary hooks. They are saved in ui-audit/plan/screenshot-hooks.patch. Turn them into one test-only command: every module, menu, window and right-click menu, with sample content, at 1600 x 900 and 1024 x 700, Forge included with a ready-made engine. It writes a before and after folder.

- **Done when:** One command rebuilds the audit set in the cloud, and no shot is a blank page.
- **Closes 1:** SX-03

### 0.3 Write the rules down once

*Opus · medium · the CLAUDE.md line is approved*

In docs/design.md: which shared piece to use for which job, one selected look, one filled button per screen, one entry point per feature. Remove the lines that contradict each other (two widget homes, "the field's standard wins" used as a licence for separate code, old top-bar rules). In docs/architecture.md: an index of shared pieces by job. In the two reviewer agents: a "does this already exist?" check.

- **Done when:** A reader finds the right piece for any job in one table. CLAUDE.md says: "Find the shared piece for the job in docs/architecture.md before building UI."

## Phase 1. Fix what is broken today

Real bugs in modules people use now. They do not depend on the shared pieces, so they can run side by side. 11 tasks, 52 findings.

### 1.1 Windows and panels that resize themselves

*Opus · medium* · **Merged (#294)**

Found in the code: 55 of Kiln's 92 windows use the stock setting that grows to the tallest thing ever shown and never shrinks back. When the content also fills the height it is given, the window can get a few pixels taller on every frame. The other windows follow their content, so they change height with every page or message. Fix it at the source: a shared size rule for windows, popups, bars and docks (a set size, content that scrolls inside, only the person's drag changes it), and put the worst windows on it now. Kiln's fixed panel had this same bug once, so the docks get the rule too.

- **Done when:** An automatic test opens every window, popup and dock, draws 120 frames with nothing touched, then hovers, changes page and shows a long message. The size must be the same to the pixel. It fails when the rule is taken out.
- **Closes 3:** NEW-01, FG-10, FG-51

### 1.2 Paint: filter and adjustment windows are blank

*Sonnet · small*

The title row in `paint/adjust_ui.rs` takes the full height, so everything below is pushed off the card. Give the row a fixed height. Add a test that opens all 25 windows and checks that Apply is on screen.

- **Done when:** All 25 windows show their settings, Reset, Cancel and Apply.
- **Closes 1:** PA-01

### 1.3 Board: settings, new cards and delete

*Sonnet · medium*

Column names readable in Board settings, and the window opens on screen and closes with Esc. New card switches off or fits the active filter. My cards says why columns are empty. Deleting a card shows Undo. Empty search and Preview tell the truth.

- **Done when:** Each bug has a test. Add, filter, delete and undo work in the shots.
- **Closes 7:** BRD-01 to 04, BRD-15, BRD-29, BRD-35

### 1.4 Board: roadmap shows no bars

*Sonnet · small*

Open on the dated cards, draw their bars, keep names off the grid, and count overdue cards that are out of view.

- **Done when:** The sample board shows six bars on opening.
- **Closes 2:** BRD-05, BRD-32

### 1.5 Notes: the format buttons break text

*Sonnet · small*

H changes an existing heading instead of adding a second one. URL wraps the selection or goes to the cursor. Preview text is left aligned. Remove the stray "Notes" label.

- **Done when:** Tests for H and URL on a heading, plain text and an empty line.
- **Closes 4:** NOT-01, NOT-02, NOT-05, NOT-07

### 1.6 Git Tracker: commit is out of reach

*Sonnet · small*

Keep the summary and Commit pinned at the foot at every size. "Who are you?" says it must be filled in first. After a commit, name the button that exists. No-match, bad-name messages say what is wrong.

- **Done when:** Commit is on screen at 1024 x 700.
- **Closes 5:** GIT-05, GIT-07, GIT-11, GIT-25, GIT-27

### 1.7 Forge: dead ends and wrong messages

*Sonnet · medium · after 0.1*

Ctrl+O opens a scene. The commit button in Changes is visible. The node hint points the right way. The open scene is not offered inside itself. No empty camera preview. Repeated errors are one line with a count. New script starts in the project's language, the Game tab says what to do when no game runs, and the branch is the same everywhere.

- **Done when:** Each one shot again in Forge with the engine.
- **Closes 9:** FG-02, FG-04, FG-07, FG-08, FG-13, FG-14, FG-46, FG-47, FG-55

### 1.8 Nothing visible leads to a hidden module

*Sonnet · small*

Home's guide, Paint's File menu, Rig's wording and the Preferences preview all point at modules people cannot open. Filter every link through the one hidden list, and add a test that fails when a visible label names a hidden module.

- **Done when:** The test passes, and fails when a link is put back.
- **Closes 5:** ✓ HO-01, ✓ PA-08, ✓ RI-12, ✓ X-10, ✓ SET-15 (merged, PR 260)

### 1.9 Rig: red frames, cut names, export size

*Sonnet · small*

Animate shows one small mark on the mode switch instead of red frames everywhere. Layer names use the free space. The Export window stays inside the screen, and 100% is offered once.

- **Done when:** Animate has no red frames. Names read in full.
- **Closes 6:** RI-01, RIG-01 to 03, RIG-10, RGF-03

### 1.10 3D views: missing floor, stray lines, overlaps

*Sonnet · medium*

The floor stays in Top, Front and Side with Game look on. Shape pictures have no stray lines. No orange speckle where pieces touch. The clip time and crosshair are drawn in the right place.

- **Done when:** The five views shot again are clean.
- **Closes 5:** LVL-01, MDL-21, RMS-07, MLM-16, MLM-23

### 1.11 Story: sample overlaps, blank nodes, black portrait

*Sonnet · medium*

The sample opens tidied. The portrait in an opened node shows the face. Portrait buttons stay under their picture. Zoomed-out nodes keep a readable title.

- **Done when:** The sample opens with no overlaps at both sizes.
- **Closes 5:** STO-01 to 03, STO-07, SX-32

## Phase 2. Shared pieces

The heart of the clean-up. Each task builds or repairs one piece, moves Paint and every easy user onto it, and adds a counter test so the number of rivals can only go down. Module tasks in phases 3 to 8 finish the moves that need layout work. 2.1 comes first; the rest can overlap once it is in. 25 tasks, 216 findings.

### 2.1 One selected look, and orange only for the main action

*Opus · medium · after 0.2, 0.3*

`theme.rs` paints every chosen row solid orange. Give text selection its own colour, chosen rows the quiet fill with a light edge, and make hover and selected easy to tell apart. Add pressed, disabled, error and a 2 px focus ring. Orange buttons keep readable text on hover.

- **Done when:** No list in any shot has a solid orange row. Orange marks only the open tab, the current tool, what is selected in the work area, ticks and the main button. A test allows one filled button per screen and checks 3 : 1 between states.
- **Closes 14:** FG-01, SX-01, X-03, ALL-01, SHL-01, HI-02, BR-04, NOT-04, TEA-04, BRD-06, STO-05, AUC-07, SCN-04, MDL-09

### 2.2 One set of buttons, switches and choices

*Opus · large · after 2.1*

Buttons get a job (main, quiet, danger, tool, icon) instead of colours and sizes. One switch for on and off, one row of choices, one drop-down arrow, one selected colour for all of them. Text, rows and controls get smaller in every module, set in one place. `forge_ui` pieces move into the kit.

- **Done when:** One sheet shows every control in every state, with text and icons centred to within 1 px. No module picks its own colour for "chosen".
- **Closes 15:** SX-07, SX-08, ALL-02, LVL-13, MDL-29, MDL-36, POS-08, POS-09, RIG-15, BRD-16, BRD-33, STO-21, GIT-13, SET-04, SCN-05

### 2.3 One property row, slider and text field

*Opus · medium · after 2.1*

Label left, value right in a fixed column, unit shown, quiet track. Every field uses the soft fill you chose: a little lighter than the panel, joined for x, y and z, never black. The same goes for lists, pictures and tiles: nothing is darker than the panel it sits on. A thin coloured edge marks x, y and z. Labels, values, icons and arrows share one line. One position, rotation and scale row.

- **Done when:** A test measures each row: label, value and icon sit within 1 px of the same middle line. No field is darker than its panel. Empty fields can be seen.
- **Closes 11:** FG-12, SX-09, SX-13, X-05, ALL-15, ALL-18, BR-05, LVL-12, MDL-33, PLT-06, STO-19

### 2.4 One menu

*Opus · medium · after 2.1* · **Merged (#294)**

One row: icon column, name, key caps at the right. Tall menus scroll and stay on screen, open under their button, and never cover the top bar. Icons come from the action, never guessed from words. Rare rows go under More. Every menu in Kiln uses it, ☰, drop-downs and right-click included, with the tight rows and clear icons of the new style.

- **Done when:** Every menu fits at 1024 x 700. The guessing code is gone. A test finds no menu drawn any other way.
- **Closes 12:** SH-01, SH-14, FG-22, FG-52, ALL-10, ALL-11, MDL-04, MDL-17, MLM-20, LVL-11, RGF-07, BRD-36

### 2.5 One dialog

*Opus · medium · after 1.1, 2.1* · **Merged (#301)**

One frame: title, content, Cancel then the main button at the right. It takes the keyboard, closes with Esc, can be moved, and its title strip reaches the edge. One confirm question that names the thing. Windows never pile up.

- **Done when:** A counter test on stock windows starts at 92 and only goes down. Typing goes into the open dialog.
- **Closes 20:** NEW-02, FG-45, FG-50, X-09, PA-03, PA-19, SH-06, SH-07, HO-09, ALL-09, AST-04, MDL-16, RIG-19, STO-04, SCR-04, GIT-10, GIT-23, GIT-26, COD-WT-04, AUC-04

### 2.6 Docks that work at every size

*Opus · large · after 1.1, 2.1* · **other Claude** (user's choice, 23 December) · **Merged (#288)**

Paint's dock host becomes the only one. It looks at height as well as width, folds docks to icon tabs on small screens, keeps a least size per panel, and remembers layouts per module. Panels sit flush with a thin line between them, as in the accepted pictures. The right side is 344 px wide in every module.

- **Done when:** Paint works at 1024 x 700 with the canvas at 60% or more. A sample panel floats, folds, docks and comes back after a restart.
- **Closes 5:** X-01, X-14, PA-25, ALL-03, ALL-08

### 2.7 Popups that can float

*Opus · medium · after 2.5, 2.6* · **Merged (#306)**

A shared pop-out: small cards get a pin that turns them into a floating panel, which can then dock. Used for brush settings, filters, colour, export, 3D preview, UV editor, node editors, history, checker and card details.

- **Done when:** Two samples: open from a button, pin, float, dock, close with Esc.
- **Closes 1:** ALL-04

### 2.8 One bar, one ☰, one status bar

*Opus · medium · after 2.4, 2.6* · **Merged (#301)**

One flush module bar without a frame. Toolbars are solid and fixed, never floating over the work, and tool columns have no gaps. A module's menu lives in Kiln's ☰, and the second ☰ goes. One status bar height with facts in fixed places.

- **Done when:** No shot shows two ☰. Every module bar sits at the same height.
- **Closes 12:** X-02, X-12, ALL-05, ALL-06, ALL-20, ADD-04, SH-02, MDL-31, STO-20, STO-29, NOT-19, BR-10

### 2.9 One tab and one document tab

*Sonnet · medium · after 2.1* · **Merged (#294)**

One dock tab, one document tab with close and unsaved mark, one row of choices for views inside a panel. Paint, Board, Forge scenes and Code use them.

- **Done when:** A counter test on tab drawing code. Open tab as in the accepted pictures: lighter than its strip, joined to its panel, one orange line on top.
- **Closes 5:** FG-29, SHL-04, CUT-3D-07, CUT-WT-02, COD-WT-01

### 2.10 One icon per action

*Opus · medium · after 2.1* · **Merged (#324)**

One table from action to icon, drawn by the usual convention: bin for delete, disk for save, hand for pan, open eye for visible. Font symbols are replaced. A missing icon fails a test instead of drawing a circle.

- **Done when:** No two actions share an icon. No font symbol is used as one.
- **Closes 16:** X-07, SH-15, HO-10, FG-23, PA-20, ALL-12, ALL-13, ALL-19, SX-10, BRD-27, BRD-28, GIT-17, LVL-17, NOT-17, RGF-09, STO-23

### 2.11 One colour per kind of thing

*Opus · medium · after 2.1* · **Merged (#294)**

One table for pictures, scenes, scripts, sounds and so on, one for statuses, one for timeline tracks. Tool icons are neutral, with orange only for the current one. The same colours reach the 3D view.

- **Done when:** A test fails when a warning or danger colour is used as decoration.
- **Closes 5:** FG-24, SHL-03, SX-11, COD-WT-14, COD-WT-15

### 2.12 One colour picker

*Sonnet · medium · after 2.7* · **other Claude** (after 2.7 merges) · **Merged (#307)**

Paint's wheel is large and centred, with the two colours small in the corner and one row of swatches below. Every colour button opens that wheel, with one hex field, swatches and "no colour". The five wrappers and three stock pickers go.

- **Done when:** A search of the code finds no stock colour picker.
- **Closes 6:** X-08, HI-16, ALL-14, BRD-13, TEA-08, TXP-02

### 2.13 One gradient and one curve editor

*Sonnet · medium · after 2.3* · **Merged (#294)**

Paint's gradient and curve editors replace Forge's, Rig's and the 3D ones. From the code audit, no screenshot finding.

- **Done when:** Two gradient editors become one, six curve editors become one.

### 2.14 Empty screens and errors in plain words

*Sonnet · medium · after 2.1* · **Merged (#294)**

One empty state: a picture, one sentence, one or two buttons. One notice that does not cover controls and goes away. Errors say what happened and what to do, with the raw text under Details.

- **Done when:** No shot shows a raw system message or two empty states at once.
- **Closes 11:** ALL-16, PA-05, PA-06, PNT-01, AUR-05, AUR-11, AUF-08, JAM-01, COD-WT-12, STO-14, GIT-16

### 2.15 Keep the pattern behind the work

*Sonnet · small · after 2.5* · **Merged (#324)**

The background pattern stays, faint, and only in Home's empty areas. It never shows behind text, windows, menus or work.

- **Done when:** No line crosses text in any shot.
- **Closes 9:** SH-08, ALL-07, SX-05, SET-01, GIT-06, TEA-09, STO-28, MDL-14, AUC-02

### 2.16 Words, numbers and spelling

*Sonnet · medium* · **Merged (#319)**

British spelling, sentence case, one word per thing, right plurals, no "-0.00", units shown, sensible "ago". Godot and other programs are named only for import, export and licences. A test holds the word list.

- **Done when:** The test runs over every visible label.
- **Closes 32:** X-11, X-13, ALL-23 to 25, HO-11, SX-12, PA-23, PNT-02, MDL-18, MDL-28, MDL-30, MDL-32, LVL-15, LVL-16, MLM-08, MLM-15, MLM-17, RMS-09, RIG-12, STO-18, NOT-06, GIT-20, AUR-12, AUF-04, TXG-04, TXG-05, TXM-03, CUT-3D-11, SCN-07, SCN-09, BRD-26

### 2.17 Nothing moves under the pointer

*Opus · medium · after 1.1, 2.3, 2.8* · **other Claude** · **Merged (#339)**

Scroll bars keep their space. Changing numbers and selected labels keep their width. Settings that do not apply are greyed with the reason, not removed. Button rows stop drifting by a pixel. Lists are left aligned.

- **Done when:** A test selects, hovers and switches tools, and checks that nothing else moves.
- **Closes 8:** ALL-17, ALL-22, ALL-26, POS-02, TXP-04, TXG-03, SCR-14, PIX-10

### 2.18 Tooltips out of the way

*Sonnet · small · after 2.1* · **Merged (#301)**

One tooltip with the normal delay, placed beside its control, never over a menu, tab or panel that was just opened. The drag hint shows only while dragging.

- **Done when:** No shot has a tooltip over the thing just opened.
- **Closes 3:** PA-04, FG-06, MLM-13

### 2.19 One place for shortcuts and help

*Opus · large · after 2.4* · **Merged (#319)**

Every visible module lists its actions once. That feeds key caps, the shortcut editor, F1 and search. Forge's own key table and help window go. F1 is a searchable list, short and grouped.

- **Done when:** Any key of any visible module can be changed in one window.
- **Closes 8:** SH-09, SH-10, SH-13, FG-03, FG-09, FG-38, FG-42, ALL-21

### 2.20 Search that finds everything

*Sonnet · medium · after 2.19* · **other Claude** · **Merged (#339)** (Forge's F3 search still to do, after #331)

Ctrl K and F3 are one search with one list: name left, kind and key right, best match first. It finds project commands and tools, keeps favourites, and does not cover the bar.

- **Done when:** "Normal map", "project settings" and "Geometry nodes" are found from anywhere.
- **Closes 7:** SH-11, SH-12, FG-40, MLM-01, MLM-24, ADD-01, ADD-02

### 2.21 One Export

*Opus · medium · after 2.7 · Export goes in the top bar* · **Merged (#319)**

One Export card for all modules: what, format, size, where, one main button. It says first when there is nothing to export. Same place in every module.

- **Done when:** Every visible module exports from the same place with the same card.
- **Closes 8:** X-04, PNT-03, MDL-27, RIG-14, RIG-17, RIG-20, RGF-10, STO-22

### 2.22 One list with pictures, eyes and folders

*Sonnet · medium · after 2.1* · **Merged (#294)**

Paint's layer row (picture, name, eye, lock, icon footer) becomes the shared list for layers, trees and outliners.

- **Done when:** Paint, Rig and Model use the same row.
- **Closes 3:** X-06, RI-07, RIG-11

### 2.23 One timeline

*Opus · large · after 2.3* · **Merged (#294)**

One ruler, playhead, key and transport for Rig, Model, Forge, Cut and Audio.

- **Done when:** Rig and Model run on it, with the same playhead and buttons.
- **Closes 4:** MLM-19, RI-11, RIG-16, CUT-3D-09

### 2.24 One node canvas

*Sonnet · medium · after 2.4* · **Merged (#301)**

`nodekit` serves Story, shader and material graphs: same nodes, wires, zoom, Add menu and right-click menu.

- **Done when:** Story and one more graph run on it.
- **Closes 1:** HI-14

### 2.25 Help people can read

*Sonnet · medium · after 2.19* · **Merged (#324)**

The help text of every module becomes short topics in one Help window: a list of topics at the left, then a title, one or two sentences and a picture or key caps where they help. It uses the same panels, lists and search as the rest of Kiln. Shortcuts stay in the list from 2.19 and are not repeated here. No useful fact is lost.

- **Done when:** No help page is a block of text, in any module. Help fits at 1024 x 700 and scrolls. Every old fact is still found by search.

## Phase 3. Shell, Home and Settings

What people see first. Needs 2.4, 2.5 and 2.8. 6 tasks, 50 findings.

### 3.1 Top bar and ☰

*Opus · medium · after 2.8* · **other Claude**

Undo and Redo are in Edit, not File. File name, Search, name and version keep fixed widths, so nothing slides between modules. The ☰ is quieter. One unsaved mark. Tab menu wording.

- **Done when:** The top bar is identical in five modules and two accounts.
- **Closes 8:** SH-03, SH-21 to 23, SHL-02, SHL-06, SHL-07, POS-10

### 3.2 One Settings

*Opus · medium · after 2.5* · **Merged (#337)**

Looks, Preferences, Storage, Shortcuts and About become pages of one Settings screen with a list at the left, in its own tab. This computer moves here from Team. Every setting approved in the mockups stays.

- **Done when:** One entry opens Settings. Nothing from today is missing (list in the pull request).
- **Picture:** settings.png, settings-end.png, settings-computer.png in ui-audit/choices/modules-v3/
- **Closes 8:** SH-04, SH-16 to 18, SET-02, SET-11, SET-14, SX-35

### 3.3 Settings pages

*Sonnet · medium · after 3.2* · **other Claude**

Look, pattern, storage and size pages on shared rows: no cards inside cards, pattern pictures that show the pattern, size presets that match, no orange for normal facts.

- **Done when:** Every page fits at 1024 x 700 and 150% size.
- **Picture:** settings.png, settings-end.png, settings-computer.png in ui-audit/choices/modules-v3/
- **Closes 14:** SH-19, SH-20, HO-15, SET-03, SET-05 to 10, SET-12, SET-13, SET-16, SET-17

### 3.4 Team and Git Tracker as modules

*Sonnet · small · after 2.5 · both become tabs* · **Merged (#319)**

Open them as tabs like every other module, not as windows over the one below.

- **Done when:** They open in a tab, and nothing shows behind them.
- **Picture:** team.png, git-tracker.png in ui-audit/choices/modules-v3/
- **Closes 5:** SH-05, SHL-05, GIT-01, TEA-01, SX-04

### 3.5 Home

*Sonnet · medium · after 2.14 · pinned modules show only in the pinned row* · **Merged (#304)**

One search field, project actions in one place, steady headings, useful project cards. The space is used, without scrolling, at both sizes. The name, Git and the pattern stay. Its look matches the new style and the accepted Home picture.

- **Done when:** Home matches the accepted picture and fits at 1024 x 700 with project cards in view.
- **Picture:** home.png in ui-audit/choices/modules-v3/
- **Closes 10:** HO-02 to 08, HO-14, SX-36, SX-37
- **From draft 157:** nothing to take; it shipped in 160.

### 3.6 Project settings and small dialogs

*Sonnet · small · after 2.5, 2.16* · **other Claude** · **Merged (#339)**

Project settings with room and clear labels. Wording of the remaining Kiln dialogs.

- **Done when:** Shots of all nine dialogs match the shared one.
- **Closes 5:** NEW-06 to 08, HO-12, HO-13

## Phase 4. Forge

Where the Godot look lives. No engine build is needed until 4.10. 15 tasks, 41 findings.

### 4.1 Forge on the shared docks

*Opus · large · after 0.1, 2.6* · **Merged (#319)**

Replace Forge's own docking (about 950 lines) with the shared host, same panels, same places. Every panel can fold, float and dock as in Paint, and a closed or floated panel can always be put back.

- **Done when:** Forge's docking file is deleted. The 3D view keeps 60% at 1024 x 700.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 3:** FG-05, FG-20, FG-49

### 4.2 A layout of its own

*Opus · medium · after 4.1 · layout chosen* · **In progress**

The layout you chose: the view on the left, Scene and Properties in one column on the right, Assets and the other panels below. The familiar layout stays as a saved one. `forge-workflow-map.md` lists where every everyday job goes. The Profiler becomes a page of the Debugger (default, not yet confirmed).

- **Done when:** The running app matches the accepted Forge picture. Menus and selection tools match `godot-1` to `godot-3`, and every job in the map is where it says.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 1:** GL-03

### 4.3 Two thin rows above the scene

*Opus · medium · after 2.8, 4.1* · **In progress**

Forge's menus go into Kiln's ☰, Play and Stop into the top bar, and two rows stay above the scene: scene tabs, then tools and view options. Playing changes only the view, not the tools. The 2D and 3D switch is there once. View buttons never wrap or overlap. The language shows only while editing a script.

- **Done when:** Only those two rows between the top bar and the scene. Nothing on screen is there twice.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 6:** FG-11, FG-30, FG-33, FG-48, FG-57, GL-04

### 4.4 Right-click menus

*Sonnet · small · after 2.4* · **Merged (#301)**

The node menu goes from about 20 rows to about 9, with the rest under More. Files, tabs and view menus use the same row.

- **Done when:** Every old action can still be reached (list in the pull request).
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 1:** FG-31

### 4.5 Forge's windows

*Sonnet · large · after 2.5*

Move about 40 stock windows to the shared dialog, in two pull requests: scenes and files, then settings and library.

- **Done when:** No stock window left in Forge.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 2:** FG-21, FG-28

### 4.6 Inspector

*Opus · large · after 2.3, 4.1* · **In progress**

Everyday properties first, each shown once, one Script section, plain section names. Links reads as sentences ("When pressed, Door opens"). Rows stay still while editing.

- **Done when:** A light, a camera and a button show no property twice.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 4:** FG-25, FG-32, FG-39, GL-02

### 4.7 Scene tree and Add a node

*Opus · medium · after 2.5, 2.22* · **Merged (#324)**

A calmer tree with the shared row. The lock shows only when a node is locked or hovered (default, not yet confirmed). Add a node becomes a picture list by purpose with search, instead of Godot's class tree.

- **Done when:** Every node type can still be found by its Godot name.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 2:** GL-01, GL-12

### 4.8 Settings and project settings

*Sonnet · medium · after 3.2, 4.5*

Shared settings rows, grouped by what a person wants to do, with one list at the side instead of five levels. Options move next to the thing they change.

- **Done when:** Labels and controls line up. Every old setting is found by search.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 4:** FG-26, FG-43, FG-56, GL-07

### 4.9 2D and 3D view in Kiln's colours

*Sonnet · medium · after 2.11* · **Merged (#301)**

Background, grid, rulers, selection and thumbnails take Kiln's palette through the host scripts.

- **Done when:** The 2D view is no longer Godot's grey.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 1:** GL-05

### 4.10 Engine build: gizmo colours and hiding by kind

*Opus · medium · after 4.9 · one engine build approved* · **On hold until the next beta (#326)**

Line colours for lights, cameras and shapes, and hiding them by kind, are drawn inside the engine. Do both in one engine change.

- **Done when:** One engine build has run, for this change only. The new colours and hiding by kind show in Forge.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 2:** GL-06, GL-11

### 4.11 Animation, audio and tiles panels

*Opus · large · after 2.23, 4.1* · **In progress**

Animation on the shared timeline, audio on the shared mixer rows, with Kiln's own arrangement.

- **Done when:** Set a key, move it and play it, all from the shared timeline.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 1:** GL-10

### 4.12 Home, Add a module, Ship

*Sonnet · medium · after 2.14, 2.21*

Forge opens on your last scenes and changed files. Ship asks for a platform, then exports. The rest is under Advanced.

- **Done when:** Exporting takes two steps. No empty outlined bars.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 5:** FG-36, FG-37, FG-44, FG-54, SX-38

### 4.13 Scripts after the move to Code

*Sonnet · small · after 0.1*

Pull request 251 removes Forge's script editor. What stays: one New script button, a short Add a script window, and links into Code.

- **Done when:** One way to make a script. No script tools left in Forge.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 3:** FG-34, FG-35, FG-41

### 4.14 Words and small slips

*Sonnet · small · after 4.3*

One name per thing, plain words instead of the engine's, Godot named only where it helps. The small layout slips on the list.

- **Done when:** The word test covers Forge.
- **Picture:** forge.png in ui-audit/choices/modules-v3/
- **Closes 6:** FG-15, FG-27, FG-53, FG-58, GL-08, GL-09

### 4.15 Tools for what you picked

*Opus · large · after 4.2, 4.3, 2.4*

A bar over the view shows the tools for the selected kind of node, always starting at the same place. Its menus are small, with tight rows and 15 px icons, and each collider shape has an icon of its own. Some tools are new to Forge, such as colliders made from a mesh, Wrap in, UV views and screen shapes. The map lists them all.

- **Done when:** Every kind in the map shows its tools. No two icons are the same. Nothing moves when the selection changes.
- **Picture:** forge.png in ui-audit/choices/modules-v3/

## Phase 5. Paint, Brushes, Fonts, Ref

Paint is the model for the rest, so it gets the last polish early. 8 tasks, 41 findings.

### 5.1 Paint: brush settings and filters as floating panels

*Opus · medium · after 1.2, 2.7* · **other Claude** · **Merged (#307)**

Filters and brush settings open as cards that can be moved, pinned and docked, and never cover the picture by default.

- **Done when:** Change a blur while painting beside its panel.
- **Picture:** paint.png in ui-audit/choices/modules-v3/
- **Closes 2:** PA-02, PA-11

### 5.2 Paint: menus

*Sonnet · medium · after 2.4, 2.8* · **other Claude** · **Merged (#307)**

Image actions are in Image. Forms and sliders leave the menus. One look for on and off rows. Filters are grouped. The right button keeps painting with the second colour, and the status hint says so.

- **Done when:** Every old entry can still be reached.
- **Picture:** paint.png in ui-audit/choices/modules-v3/
- **Closes 5:** PA-07, PA-09, PA-10, PA-21, PA-22

### 5.3 Paint: tool bar and tool column

*Opus · medium · after 2.2, 2.11* · **other Claude** · **Merged (#296)**

The same order for every tool, one name and control per setting, each choice in one place. The column has no gaps, neutral icons and keys only in tooltips.

- **Done when:** Ten tools shot side by side have the same shape.
- **Picture:** paint.png in ui-audit/choices/modules-v3/
- **Closes 5:** PA-12 to 15, SX-26

### 5.4 Paint: docks and layers

*Sonnet · medium · after 2.6, 2.22* · **other Claude** · **Merged (#296)**

Better starting heights, so Brushes and Layers get the space. Panel tabs show names only. Quieter Layers dock. Status bar with no canvas open.

- **Done when:** At 1600 x 900 at least six brushes and four layers are visible.
- **Picture:** paint.png in ui-audit/choices/modules-v3/
- **Closes 4:** PA-16 to 18, PA-24

### 5.5 Brushes: one brush editor, shared with Paint

*Opus · large · after 2.3, 2.6, 5.1, 5.6* · **other Claude** · **Merged (#308)**

Paint's brush panel and the Brushes module use the same editor. Everyday settings first, the rest folded. Wide settings panel stays.

- **Done when:** One editor in the code. The same brush looks the same in both.
- **Picture:** brushes.png in ui-audit/choices/modules-v3/
- **Closes 3:** BR-02, BR-03, BR-06

### 5.6 Brushes: only what works in Kiln

*Sonnet · medium · after 0.1 · you chose Kiln only*

Goes first, so 5.5 has less to unify. Saving brushes for other apps goes, with the app badges, the Apps filter, the app previews and their warnings, and every setting Kiln's own brush engine does not use. One preview, Kiln's, full width and readable on Dark. Kiln's own brush file (.kbrush) still saves and opens, and brushes made before still open. One title.

- **Done when:** No other app is named in Brushes. Every setting left changes the stroke in Paint, and a brush using only those paints as before. Nothing is cut at 1024 px. The pull request lists the settings that went.
- **Picture:** brushes.png in ui-audit/choices/modules-v3/
- **Closes 5:** BR-01, BR-07 to 09, SX-27

### 5.7 Fonts

*Sonnet · medium · after 2.6, 2.21* · **other Claude** · **Merged (#323)**

One character grid, one level of tabs, a real type test, a short Export card, a sorted menu, calm Print and scan and Draw pages. The sets stay.

- **Done when:** The letter grid shows once. The type test shows a line of text.
- **Picture:** fonts.png in ui-audit/choices/modules-v3/
- **Closes 10:** FO-01 to 09, SX-28

### 5.8 Ref

*Sonnet · medium · after 0.1, 2.4, 2.8* · **other Claude** · **Merged (#307)**

One way to add pictures, notes and arrange. Settings only in the bar or only in the menu. Short hints instead of a manual in the status bar. A useful empty state.

- **Done when:** Each action has one entry point.
- **Picture:** ref.png in ui-audit/choices/modules-v3/
- **Closes 7:** RE-01 to 06, SX-29
- **From draft 151** (branch claude/project-thread-ccuh4z, never compiled): icon right-click menu with key caps, selection bar above the item with percent opacity, caption, zoom pill, file name as picture name, Copy colours as palette.

## Phase 6. Model, Level, Pose, Rooms, Rig

Model and Level share code, so 6.1 to 6.4 run in order. Rig can run beside them. 12 tasks, 106 findings.

### 6.1 Same axis and same keys in every 3D view

*Opus · medium · Y up, and W, E, R*

Y points up everywhere, with one set of move, rotate and scale keys for Forge, Model, Level, Pose and Rooms. The keys are W, E, R, and Extrude in Model becomes Shift+E, as in Level. Saved files keep their direction.

- **Done when:** The gizmo and floor axes match in all five.
- **Closes 3:** MDL-03, LVL-06, SX-21

### 6.2 Model: panels with room

*Opus · medium · after 2.3, 2.6* · **Merged (#319)**

Properties gets the space, Env and Game use start folded. Material is grouped. Nothing-selected cards fit. The shelf scrolls.

- **Done when:** Position, rotation and scale are visible for a cube at both sizes.
- **Picture:** model.png in ui-audit/choices/modules-v3/
- **Closes 9:** MDL-01, MDL-20, MDL-23, MDL-24, MDL-34, MLM-11, MLM-12, MLM-14, SML-04

### 6.3 Model: bar and tools

*Opus · medium · after 2.8, 6.2* · **Merged (#329)**

Cut the 17 controls to mode, tool options and view. The tool column shows only what the mode can use. Edit mode does not push the view down.

- **Done when:** One row at 1024 px in Object and Edit.
- **Picture:** model.png in ui-audit/choices/modules-v3/
- **Closes 7:** MDL-02, MDL-10, MDL-19, MDL-22, MDL-26, MLM-02, SX-22

### 6.4 Model and Level: one set of menus

*Opus · medium · after 2.4, 6.3* · **other Claude** · **Merged (#339)**

One Add list, one object menu and one View menu, the same from the bar, the outliner and right click. Long menus are grouped. The quick menu says what it is for.

- **Done when:** The three object menus have the same rows in the same order.
- **Picture:** model.png, level.png in ui-audit/choices/modules-v3/
- **Closes 14:** NEW-09, MDL-05 to 07, MDL-11 to 13, MDL-25, MDL-35, LVL-14, MLM-03, MLM-09, MLM-10, MLM-21

### 6.5 Model: Animate like Shape

*Opus · large · after 2.6, 2.23, 6.2* · **In progress** (shares `scene3d` with the other Claude's 6.4 and 6.7)

Animate keeps the same docks, outliner and tool column, and only adds the timeline.

- **Done when:** Switching mode moves nothing but the timeline.
- **Picture:** model.png in ui-audit/choices/modules-v3/
- **Closes 5:** NEW-10, MDL-08, MDL-15, MLM-07, MLM-18

### 6.6 Model: UV editor, nodes and history as panels

*Opus · medium · after 2.7, 2.24* · **Merged (#337)**

They open as docks or floats beside the view. The UV drawing gets most of its panel, and the 40 controls are grouped.

- **Done when:** The UV layout fits its panel at both sizes.
- **Picture:** model.png in ui-audit/choices/modules-v3/
- **Closes 4:** MLM-04 to 06, MLM-25

### 6.7 Level: bar, view and camera

*Sonnet · medium · after 2.8, 6.3* · **other Claude** · **Merged (#339)**

One camera control, one place for world looks, a short View menu, tools grouped once.

- **Done when:** One row at 1024 px.
- **Picture:** level.png in ui-audit/choices/modules-v3/
- **Closes 7:** LVL-04, LVL-05, LVL-07, LVL-10, LVL-18, SML-03, SX-20

### 6.8 Level: Generate, Checker and Textures

*Sonnet · medium · after 2.7* · **Merged (#324)**

Generate and Checker are docks that can float. Messages wrap. One search over textures, and its filter row is not cut.

- **Done when:** Generate a level while looking at it.
- **Picture:** level.png in ui-audit/choices/modules-v3/
- **Closes 5:** LVL-02, LVL-03, LVL-08, LVL-09, MLM-22

### 6.9 Pose

*Sonnet · medium · after 2.6, 2.21* · **Merged (#339)**

Nothing cut in the figure panel. Full names, picture tiles for figures and props, values on Sun and Height, one Export, plain names.

- **Done when:** Every button in the figure panel reads in full at 1024 px.
- **Picture:** pose.png in ui-audit/choices/modules-v3/
- **Closes 9:** SX-24, POS-01, POS-03 to 07, POS-11, POS-12

### 6.10 Rooms

*Sonnet · medium · after 2.6, 2.21* · **Merged (#337)**

The floor plan uses the same docks, tools and Export as the 3D side. Labels are readable and do not cover furniture. Shared walls are measured once. New furniture lands in free space.

- **Done when:** The example plan has no text over text.
- **Picture:** rooms.png in ui-audit/choices/modules-v3/
- **Closes 14:** RMS-01 to 06, RMS-08, RMX-01 to 06, SX-25

### 6.11 Rig: bar and tools

*Opus · medium · after 0.1, 2.8* · **other Claude** · **Merged (#307)**

Split the 22 to 25 controls into a tool column and a short bar with names. Tool options have a fixed row, so the canvas stays still. Each action once.

- **Done when:** One row at 1024 px, and picking a tool moves nothing.
- **Picture:** rig.png in ui-audit/choices/modules-v3/
- **Closes 11:** RI-02, RI-05, RI-13, RIG-05, RIG-08, RIG-09, RGF-01, RGF-02, RGF-04, SML-08, SX-23
- **From draft 149** (branch claude/project-thread-v5yke4, never compiled): vertical tool rail, tool options bar with hint, status facts, Timeline and Clips tabs, Game use dock (rig2d/chrome.rs, bar.rs).

### 6.12 Rig: panels, messages and menus

*Sonnet · medium · after 2.7, 6.11* · **other Claude** · **Merged (#307)**

Preview, Look and weights are panels that can float. The inspector shows properties, not a list of keys. Each message once. Menus with useful rows and pictures. A lighter mesh overlay.

- **Done when:** One message per state. No stock window.
- **Picture:** rig.png in ui-audit/choices/modules-v3/
- **Closes 18:** NEW-04, RI-03, RI-04, RI-06, RI-08 to 10, RIG-04, RIG-06, RIG-07, RIG-13, RIG-18, RIG-21, RGF-05, RGF-06, RGF-08, RGF-11, RGF-12

## Phase 7. Story, Board, Notes, Team, Git Tracker

Needs phase 2 docks, menus and dialogs. The five can run side by side. 8 tasks, 76 findings.

### 7.1 Story: canvas

*Opus · medium · after 2.7, 2.24* · **other Claude** · **Merged (#308)**

Nodes stay closed on the canvas and are edited in a side panel. Text is readable at the opening zoom. Right-click menus on nodes. Add node is a small searchable card.

- **Done when:** Editing a node covers no other node.
- **Picture:** story.png in ui-audit/choices/modules-v3/
- **Closes 4:** STO-08, STO-09, STO-15, STO-16

### 7.2 Story: panels and play test

*Sonnet · medium · after 2.6, 7.1* · **other Claude** · **Merged (#308)**

Characters, Ink text and Play test each have one entry and dock like Paint's panels. Play test reads as a scene, with details folded. One main button on the empty screen.

- **Done when:** The canvas keeps 60% with two panels open.
- **Picture:** story.png in ui-audit/choices/modules-v3/
- **Closes 10:** STO-06, STO-10 to 13, STO-17, STO-24 to 27

### 7.3 Board: bars and menus

*Opus · medium · after 2.8* · **other Claude** · **Merged (#308)**

Three bars become one. Board actions live in one menu. Column headers line up. One add button per column. Calendar and list aligned.

- **Done when:** Cards start under 110 px from the top.
- **Picture:** board.png in ui-audit/choices/modules-v3/
- **Closes 11:** BRD-07 to 09, BRD-20 to 25, BRD-31, SX-30

### 7.4 Board: cards and card panel

*Sonnet · medium · after 2.3, 2.7* · **other Claude** · **Merged (#308)**

Cards show title, due date and owner first. The card panel is a dock that can float, with a real date picker, folded sections and searchable links. Filter is a small card.

- **Done when:** The panel fits at 900 px without scrolling for a plain card.
- **Picture:** board.png in ui-audit/choices/modules-v3/
- **Closes 11:** NEW-03, BRD-10 to 12, BRD-14, BRD-17 to 19, BRD-30, BRD-34, BRD-37

### 7.5 Notes

*Sonnet · medium · after 2.6, 2.8* · **other Claude** · **Merged (#308)**

Clear source, split and preview buttons, an icon format bar, the title once. Docks fold at 1024 px, where split says why it is off. Calm tags, clear links, clean search results.

- **Done when:** Each action has one entry point, and split works or explains itself.
- **Picture:** notes.png in ui-audit/choices/modules-v3/
- **Closes 15:** NOT-03, NOT-08 to 16, NOT-18, NOT-20 to 22, SX-31

### 7.6 Team

*Sonnet · small · after 0.1, 3.4* · **other Claude** · **Merged (#323)**

One Add person button, visible fields, a page that uses its space, one name for the list. This computer moves to Settings. Removing yourself does not move the top bar.

- **Done when:** One Add person on screen in every state.
- **Picture:** team.png in ui-audit/choices/modules-v3/
- **Closes 11:** TEA-02, TEA-03, TEA-05 to 07, TEA-10 to 13, SX-33, SH-24
- **From draft 147** (branch claude/project-thread-v26v27, conflicts with release): People and Roles dock with search, person page, GitHub dock that adds one person at a time, contacts dock, sample team in example().

### 7.7 Git Tracker: one way to commit and branch

*Opus · large · after 2.5, 3.4* · **other Claude** · **Merged (#323)**

One commit form and one branch page. The rare commands live in a dialog in Kiln's look. The headline is one row. The file list and diff are docks with sensible widths.

- **Done when:** Stage, commit, branch, merge and undo each have one place.
- **Picture:** git-tracker.png in ui-audit/choices/modules-v3/
- **Closes 9:** GIT-02 to 04, GIT-08, GIT-12, GIT-18, GIT-19, GIT-22, SH-25

### 7.8 Git Tracker: sign-in, clone and release

*Sonnet · medium · after 7.7* · **other Claude** · **Merged (#323)**

One sign-in window without expert terms. Clone has an example folder. Release is split into steps, and talks about Forge, not Godot. Right-click menu on projects.

- **Done when:** Sign-in starts from one place.
- **Picture:** git-tracker.png in ui-audit/choices/modules-v3/
- **Closes 5:** GIT-09, GIT-14, GIT-15, GIT-21, GIT-24

## Phase 8. Hidden modules

People cannot see these 20 today. Phase 2 already repairs much of them. Do 8.1 for all, then a module's own task only when you want to bring it back. Code comes first, because pull request 251 needs it. 19 tasks, 302 findings.

### 8.1 Shared frame for every hidden module

*Sonnet · large · after Phase 2*

Docks, bar, status bar, icon footer, property rows and scrolling for all of them, in three pull requests. Nothing is cut at the edge.

- **Done when:** No boxed panels and no cut text in any shot.
- **Closes 6:** HI-01, HI-03 to 05, SX-02, SX-06

### 8.2 Code

*Opus · large · after 0.1, 2.6* · **other Claude** · **Merged (#296)**

One bar, one search panel, a short right-click menu, one message for a missing language, and Run off until it can work. Title and buttons aligned. Panels float.

- **Done when:** Open, edit, run and debug a sample project.
- **Picture:** code.png in ui-audit/choices/modules-v3/
- **Closes 18:** NEW-05, COD-3D-01 to 03, COD-WT-02, COD-WT-03, COD-WT-05 to 11, COD-WT-13, COD-WT-16 to 18, SX-34

### 8.3 Photo and Pixel into Paint

*Opus · large · after 5.4 · both merge into Paint* · **other Claude** (its feature list and additions can start now; retiring Photo and Pixel after 5.4) · **Merged (#296)**

List what Paint lacks (crop frame, frames and onion skin, old hardware palettes), add that to Paint, and retire both.

- **Done when:** Every feature on the list works in Paint.
- **Closes 28:** HI-06, HI-07, SX-42, SX-43, PHO-01 to 13, PIX-01 to 09, PIX-11, PIX-12
- **Animation (user's choice, 23 December): keep it, out of the way.** Paint gets Pixel's frames and onion skin, but the panel stays hidden until the user opens it, with one way to open it.

### 8.4 Delete UI design

*Sonnet · small · after 0.1 · you chose to delete it*

Remove the module, its place in the module lists and its tests. Nothing moves into Forge. No other module needs its code. Three things mention it: a label in Assets, a test in Scenes that opens it, and the file format list. Its .kui files stay on disk, and opening one gives a plain message.

- **Done when:** Kiln builds and its tests pass without the module. A project with a .kui file still opens.
- **Closes 26:** GUI-01 to 09, UID-01 to 15, HI-11, SX-51

### 8.5 Particles

*Sonnet · medium · after 8.1*

Basic settings first, the rest folded. Steady preview, picture presets that show the effect, Undo after a preset. Bar readable at 1024 px.

- **Done when:** All presets show something at rest.
- **Closes 27:** PAR-3D-01 to 11, PAR-WT-01 to 13, HI-08, SML-01, SML-02

### 8.6 Tiles

*Sonnet · medium · after 8.1*

Icon tool column as in Paint, one way to make a tileset, tools off until there is one, labels on the choices.

- **Done when:** Make a tileset and paint a map with no dead buttons.
- **Closes 11:** NEW-15, TIL-01 to 08, HI-10, SX-44

### 8.7 Texture: Build and Generate

*Sonnet · medium · after 8.1*

Paint's layer list, sizes and blend modes in drop-downs, one Normal map button, Undo after presets, a still preview.

- **Done when:** No row is cut, and the picture stays put.
- **Closes 17:** TXB-01 to 10, TXG-01, TXG-02, TXG-06, HI-13, HI-15, SX-45, SML-07

### 8.8 Texture: Patterns, Nodes and Shaders

*Opus · large · after 2.24, 8.7*

Patterns use Paint's tools instead of their own. Nodes are on the shared canvas. Shader screens get pictures, grouped settings and one Export.

- **Done when:** The five tabs share one layout.
- **Closes 23:** TXP-01, TXP-03, TXP-05 to 09, TXN-01 to 03, TXS-01 to 08, TXM-01, TXM-02, SML-05, SML-06, SML-10

### 8.9 Audio: Record, Edit and Sounds

*Opus · large · after 2.23, 8.1*

One row of tabs, one bar, effects folded until there is a clip, a clear step when no microphone is found, one record button, same type as the rest.

- **Done when:** Record, trim and export a clip from one bar.
- **Closes 18:** NEW-13, NEW-14, AUR-01 to 04, AUR-06 to 10, AUE-01 to 04, SML-09, SX-49, SX-50

### 8.10 Audio: Compose, Arrange and Sound FX

*Opus · large · after 2.23, 8.1 · Compose and Arrange become one*

One song screen with Patterns, Tracks, Piano roll, Mixer and Instruments, and a way in from every tab. Songs made in Compose or Arrange still open. Sound FX groups its 25 sliders and folds the rare ones. Undo after deleting a sound.

- **Done when:** Load the demo song, change a note and export.
- **Closes 19:** NEW-11, NEW-12, AUC-01, AUC-03, AUC-05, AUC-06, AUC-08 to 11, AUF-01 to 03, AUF-05 to 07, AUF-09, AUF-10, SML-11

### 8.11 Cut

*Opus · large · after 2.23, 8.1*

Tools in a column, tabs in one row, true pictures on effects, the clip panel always there, each action once, and Export says what is missing before it opens.

- **Done when:** Cut a sample video and export it.
- **Closes 22:** CUT-3D-01 to 06, CUT-3D-08, CUT-3D-10, CUT-WT-01, CUT-WT-03 to 14, SX-41

### 8.12 Scenes

*Sonnet · medium · after 8.1*

One way to add a scene, visible fields, clear Step, Play off until there is something to play, readable step cards.

- **Done when:** Build a two-step scene with no dead buttons.
- **Closes 8:** SCN-01 to 03, SCN-06, SCN-08, SCN-10, HI-12, SX-46

### 8.13 Assets and Playtest

*Sonnet · medium · after 8.1*

The export window asks for a kind of game first and folds the switches. One filter column. Playtest has one way to report and one filter.

- **Done when:** Export and report each start from one button.
- **Closes 13:** AST-01 to 03, AST-05 to 07, PLT-01 to 05, PLT-07, SX-54

### 8.14 Jams

*Sonnet · small · after 8.1*

Filters appear after jams load. One deadline, full dates, clear switches, one empty state.

- **Done when:** A plain message when offline.
- **Closes 6:** JAM-02 to 05, ADD-03, SX-40

### 8.15 Scribe

*Opus · large · after 2.8, 8.1*

Five rows above the page become two. One menu. Page setup and links as cards. Spelling says when no dictionary is there. White paper with no shade over it.

- **Done when:** The page starts under 120 px from the top.
- **Closes 18:** SCR-01 to 03, SCR-05 to 13, SCR-15 to 19, SX-48

### 8.16 Mind

*Sonnet · medium · after 2.24, 8.1*

Straight tool column with drawn icons, right-click menus, readable notes and opening zoom, a first step on an empty board.

- **Done when:** Tools line up, and a new board says what to do.
- **Closes 14:** NEW-16, MIN-01 to 12, SX-39

### 8.17 Present

*Sonnet · medium · after 8.1*

One bar that changes with the selection, right icons for align and order, Export as the main button, menus once.

- **Done when:** One row at 1024 px, nothing cut.
- **Closes 13:** PRE-01 to 12, SX-47

### 8.18 Vector and Database

*Sonnet · medium · after 8.1*

Vector: grouped panel and right icons. Database: one place for sort and rows, visible fields, one chosen cell, a table that uses the width.

- **Done when:** Each action has one entry point.
- **Closes 12:** HI-09, SX-52, SX-53, DAT-01 to 09

### 8.19 Translate

*Sonnet · small · you chose to delete it*

An empty page that sends people to Forge. Remove the module. Forge's Translations tab stays.

- **Done when:** No empty module on the list.
- **Closes 3:** TRA-01, TRA-02, SX-55

## Phase 9. Close the door behind us

So the old habits do not come back. 3 tasks, 0 findings.

### 9.1 Turn the counters into rules

*Sonnet · small · after Phases 2 to 7*

Stock windows, own docks, own tabs, own key readers, font symbols and stock pickers are all at zero for visible modules. The tests now refuse the first one.

- **Done when:** Adding a stock window fails the tests.

### 9.2 Shoot and judge everything again

*Opus · large · after 9.1*

Run 0.2, compare every window with this list, and write down what is left or new.

- **Done when:** Every finding is marked fixed, dropped by you, or listed again.

### 9.3 Delete the screenshots

*Sonnet · small · after 9.2*

You asked that no screenshots are kept after the redesign. Delete every screenshot of the redesign, now that it is done: the shared project folder (ui-audit and every other folder of screenshots from this work), the screenshot artifacts of GitHub runs, the shots/<branch> branches in the kiln repository, and pictures left in target/shots or session folders.

- **Also:** delete the temporary handover branch `claude/project-thread-9p2t9z` in the kiln repository (it never merges).
- **Done when:** No screenshot of the redesign is left in any of those places.


### 9.4 Full test run

*Sonnet · medium · after every other task, before any beta*

Run the full tests once on GitHub, Linux, Windows and Forge, over everything merged untested (listed in the handover's status.md), and fix what fails. A Forge run may need a stored engine: ask before any engine build.

- **Done when:** All tests pass on release.

## Check in the running app first

These were judged from still pictures, or the click may have missed. The task checks them by hand before changing code.

- **Esc does not close a window:** SH-06, STO-04, BRD-02, LVL-03, MDL-16, AST-04, SCR-04
- **No right-click menu:** PHO-13, PRE-10, STO-16, GIT-24, SCR-17. For Paint, Brushes, Pixel, Scenes, UI design and Vector the code confirms there is none.
- **Grid in Tiles:** NEW-15
- **Things jump when a tool or tab changes:** ALL-17, RI-05, RIG-05, TXG-02, TXG-03, TXB-09, PHO-04, AUC-05, SCR-14
- **Hover colours:** POS-09, SHL-01
- **Deleting a card:** BRD-35. It may already come back with Ctrl+Z.
- **Text gap in a dialog:** HO-10. The test tool may have left the name out.
- **History text:** MLM-25. It may come from the test tool.
- **Clicks that did nothing:** COD-WT-18, SCR-16, DAT-08, MDL-10
- **Colours after Blur:** HI-07
- **Messages caused by the cloud machine's network:** JAM-01, COD-WT-12. The plain wording is still needed.
- **Camera lag in Forge's Stats:** FG-58. The cloud machine may cause it.

## Findings treated differently

No finding is dropped. These are not fixed quite as the review suggests:

- **SET-15 and SH-18** suggest removing or shrinking the Preferences preview. You approved that preview, so it stays. Only its link to a hidden module goes.
- **SH-21** suggests hiding things in the top bar. Your username and Git stay visible on Home.
- **ALL-07 and SH-08:** the background pattern stays, but only in Home’s empty areas, as in the accepted pictures.
- **PA-22** asks for a right-click menu on Paint's canvas. The right button already paints with the second colour, so that stays.
- **PA-15:** all of Paint's tools stay in the column, with no flyouts.
- **SX-03** is about blank screenshots, not about Kiln. Task 0.2 closes it.
- **The 302 findings in hidden modules** are planned in phase 8, but wait until you want a module back.
- **Never captured:** system file windows, Blender and download screens, Rig weights, curves and IK, Rig's Assets window, a live debug session, dragging with tools, and GIF export in Particles. Task 0.2 covers what it can, and 9.2 looks again.
- **Tasks with no finding ids** (0.1, 0.3, 2.13, 9.1, 9.2) come from the code audit or keep the result in place.

## The full map

The file finding-map.csv lists every finding with its review file, its task and its model. A script checked that each one belongs to exactly one task.
