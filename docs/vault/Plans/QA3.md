# QA3 (owner, 2026-12-02)

- [x] 1. "Warming up the kiln" shows in the middle of the screen with an animated loading icon (a kiln with a fire).
- [x] 2. Forge: Play and Play scene look different and sit left of the centre panel. Put both inside the centre panel: "Play" with a green icon, "Play scene" fainter green.
- [x] 3. Missing a "create scene" button somewhere in Forge.
- [x] 4. Scene view tool icons sit top-left and look odd: make them a rail on the left side of the scene view.
- [x] 5. Rename "Traits" to "Properties". No weird names.
- [x] 6. Remove the Animation tab in the top middle bar.
- [x] 7. "+ Scene" menu: call it "Add scene" with an icon.
- [x] 8. Exporting a story did not prompt to add a plugin: example dialogue_box.gd fails with `Identifier "KilnDialogue" not declared` (res://addons/kiln_dialogue/example/dialogue_box.gd:50, from _api_open).
- [x] 9. Enabling a plugin says "Restart the engine to apply" but there is no restart button: add one in the settings panel.
- [x] 10. Scene tabs are in the hierarchy: move them on top of the scene view.
- [x] 11. Addons must not be in git: the person enables them. Add to .gitignore.

Notes: not tested on purpose (owner: build only, keep QAing). 1 loader paints the animated kiln in the Forge centre panel; 2 play_cluster/play_chip in stage/view.rs (Transport queued in xf.x.tr_cmd); 3 plus menu after the scene tabs; 4 tool rail (stage_overlay.rs toolbar, wraps to columns); 8 example dialogue box preloads the runner and the Story modal offers "Turn the plugin on"; 9 restart button on every Project settings page; 10 scene tabs only in the centre panel; 11 `addons/` and `kiln_samples/` ignored and untracked.

## QA4 (owner, 2026-12-02)
- [x] 1 Play and Play scene replace the Game tab in the top bar (Game opens by itself when playing)
- [x] 2 View strip and tool rail are opaque, the rail sits right of the ruler
- [x] 3 Anchor stretch presets (L T R B V H Full) drawn as small pictures
- [x] 4 Kiln's own files hidden in Files behind "Show Kiln's own files" (kiln folder except kiln/editors, .kdlg, .kiln.json)
- [x] 5 + (new scene) sits right after the last scene tab
- [x] 6 UX audit from screenshots: Save, Outline, Check the whole game and Quick fix got icons; Flip H; Preview; crumbs clear of the rail

## QA5 (owner, 2026-12-02)
- [x] 1 Scene view resize jitter: the engine is told the new size only after the size settled for 140 ms; meanwhile the last picture is stretched to fill, so edges do not jump
- [x] 2 Line through the asset preview: the wallpaper art was drawn in pieces over the dock panels and a seam showed. Forge panels, centre and top bar now show the art at 30% (wallpaper::dim), not removed
- [x] 3 "Variables in this script" could not open: replaced the collapsing header with a disclosure whose open state is stored under a fixed id
- [x] 4 Game clicks sometimes lost: a press and release in the same frame reached the game in one go (missed by is_action_just_pressed); the release is now held to the next frame
- [x] 5 Contrast: panels show the wallpaper much fainter so they read darker; card border and shadow stronger

## QA6 scan (owner: find more issues like these, solve them)
- [x] 340 plain `ui.button(...)` call sites now go through `theme::btn_any`, so every plain text button gets its icon and colour from its label (Collapse, Deselect, Reset, Cut, Merge, Up, Down, None and more got icons)
- [x] Settings and other module sheets now dim the page behind them (scrim) so the window stands out
- [x] Forge panels keep the wallpaper at 30% (owner asked not to remove it)
- Done after review: icon words widened so about 300 more labels get an icon; stacked buttons on the Forge no-project page share one width. Left plain: symbol-only buttons and Cancel (by design)

## QA7 (owner, 2026-12-03)
- [x] 1 Folders colour themselves from their name (scenes orange, pictures pink, models blue, sounds green, scripts teal, ...) and pass it to subfolders; more generated folder names get icons (dialogue, portraits, kiln, kiln_samples, animated, layers, music, sfx...). Colour set by hand still wins
- [x] 2 Pattern now also draws inside Forge (it was switched off for the engine module)
- [x] 3 Module sheets (Settings, Git Tracker...) had a title bar narrower than the window: they now draw their own full-width title row with a Close button
- [x] 4 Right-click a folder in Forge Files: Open, Show in the file explorer, Copy res:// path, Copy full path, New folder inside, New scene inside. Code tree folders and files: Open in the file explorer, Open a terminal here
- [x] 5 Code Run keeps the program's stdin open like a console: a prompt written without a line end shows, an input line sends what you type, and the end line reads like Visual Studio ("<program> (process N) exited with code 0"). Visual Studio keeps its console open with that line plus "Press any key to close this window"; Kiln keeps the output in the Output panel instead

## QA8 (owner, 2026-12-03)
- [x] Code Run opens a real console: the program runs in the Terminal tab (a PTY) so Console.ReadLine/ReadKey work, then prints "<program> exited with code N." and waits for Enter (like Visual Studio's "Press any key to close this window"). With an Input file set it still runs in the Output panel. Fixed a bug found by the new test: the program's arguments were missing from the console command
- [x] Import settings pane: rows overflowed the narrow panel (cropped dropdowns, "Set as default" cut) and a stray vertical line ran through the preview. Label sits above its control, the buttons are full width, the panel is a little wider
- [x] Backups and leftovers (.bak, .tmp, .orig, .swp, ~, Thumbs.db) no longer appear in any file list
- Answer: kiln/stage.json is Forge's per-project saved view settings (dock layout and named layouts, camera bookmarks, ruler guides). Hidden in Files and kept out of git

## QA9 design critique (owner, 2026-12-03)
- [x] kiln/stage.json is written into .gitignore (and untracked) the first time Forge saves it, on top of when a project opens
- [x] theme::chip_toggle: on/off choices are outlined chips with a tick; filled orange stays for the one main action (Level: Texture lock, Snap)
- [x] Code: file tree toolbar is five coloured icon buttons; the C# download banner button is framed with an icon; Clear and Input file get icons
- [x] Forge: bottom panel starts shorter (30 to 34 percent) so the scene view is larger; inspector group headings are larger and brighter with an accent bar; BONE3 muted text a little lighter (passes 4.5:1 on every panel fill)
- Checked and left: the "+N" tab chip already opens a list of the hidden tabs; most muted text already passed contrast
- Not done: Model/Level toolbars still have two rows with six dropdowns (grouping them into popovers is a larger change)
