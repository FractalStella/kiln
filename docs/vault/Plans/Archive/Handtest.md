# Hand-test checklist (for the user; I can only test windowless)
Tick what you tried; report anything odd. Newest steps last.

## Engine tab
- [ ] Start engine; scene tree shows Godot icons; folders in Files show colours; right-click folder > Set folder color (check the same colour in real Godot: .godot/editor/project_metadata.cfg)
- [ ] Kill the godot process (`pkill kiln-godot`): Kiln restarts it by itself up to 3 times and reopens the scene
- [ ] Kits & Hub: every tab (Kits, Cast, Moments, Ledger, Fire, Events, Gacha, Online, Text)
- [ ] Gacha tab: add a banner, edit rates, Simulate
- [ ] Online tab: Run a local server, Test connection
- [ ] Text tab: add a language, Fill blanks, Export CSV, edit one line, Save
- [ ] Fire: profile with Zip + changelog + version; run it on a real export preset

## R10 (so far)
- [ ] Engine tab opens and warms up by itself; switching the project in the picker restarts it
- [ ] W/E/R/Q tools, Y snap, T local axes in 2D and 3D; drag arrows/rings/squares; Ctrl-click several nodes and move them together; drag a box in Select mode
- [ ] Ctrl+C / Ctrl+V / Ctrl+D / Delete / Ctrl+G on selected nodes; filter box in the scene tree; drag a .tscn from Files onto a node

## R11 (part 1)
- [ ] Bottom panel Tiles: add a TileMapLayer, pick a sheet, Make tile set, tick Paint, drag in the view (Shift erases), Ctrl+Z
- [ ] Frames: add an AnimatedSprite2D, pick a sheet + columns/rows, Make animation, Play
- [ ] Audio: add a bus, slide volume, add an effect, Save layout
- [ ] Inspector: NodePath picker (⌖) and resource file picker (…) on a property that takes them

## R12 (part 1)
- [ ] Type errors show in Problems for a .gd/.kn file (`var x: int = "a"`)
- [ ] Typing inside `foo(` shows the parameter line above the editor
- [ ] `kiln-rs --lsp` works from another editor (VS Code generic LSP client)

## R13 (part 1)
- [ ] Play, plug a gamepad, check it drives the game
- [ ] Edit a script while playing: the change shows without restarting
- [ ] Hub > Fire > Add export preset, then Fire a Linux and a Web profile

## R14 (part 1)
- [ ] Install Achievements + Touch kits; Hub > Goals add a goal, play, watch it unlock
- [ ] KilnUI.open_settings() and open_slots('save') in a real game
- [ ] Any module's Save dialog now opens inside the project

## R15 (part 1)
- [ ] Pose tab: save a pose, key two poses at 0 s and 1 s, Export animation (.glb), open it in the Engine tab / another viewer
- [ ] Copy pose on one figure, Paste pose on another

## R16 (part 1)
- [ ] Hub > Fire > Store art and history; Upload to Steam with a real app
- [ ] Hub > Text shows cast names and moment titles to translate
- [ ] Event editor: new VN commands (Background, Show character, NVL, choice time limit)

## R17
- [ ] `./install.sh --kiln` then the Engine tab says it is not built
- [ ] Open an old project file, save, reopen (format 2)
- [ ] Run `tools/package.sh` and install from the archive on a clean account

## W1 Stage navigation (2026-11-23)
- [ ] Open a 3D scene in Stage: hold right mouse and drag to look around, hold W A S D Q E to fly, Shift for fast, scroll while holding to change speed (a speed toast shows)
- [ ] Alt + left drag orbits, middle drag pans, scroll zooms (and passes through the middle of the scene), F frames the selected part
- [ ] Q W E R pick Select / Move / Rotate / Scale; Y snap, Z local; hold Ctrl while dragging to flip snap
- [ ] Click the cube in the top right corner: standard views; Persp/Ortho pill; keys 1, 3, 7 (Ctrl for opposite) and 5
- [ ] View menu: grid, gizmos, shading modes, ortho, scene sky and light, look through the selected camera, save a view and recall it
- [ ] Selected part has an ember outline in 3D; lights, cameras and collision shapes show gizmos; Omni light range shows when selected
- [ ] 2D scene: grid, rulers, drag from a ruler to make a guide, drop it back on the ruler to delete, View > Clear guides; collision shapes show green
- [ ] Idle: leave the Stage alone for 10 seconds and watch CPU/GPU use (should be close to nothing); camera moves feel immediate

## W2 to W5 Stage chrome (2026-11-23)
- [ ] Parts panel: `+ Part` menu by group, `Search every kind...` dialog (cards, search), a Cube/Lamp/Collision part appears where the camera looks and Ctrl+Z removes it
- [ ] `+ Scene` and Ctrl+N: make a flat scene, a 3D scene and a screen scene; they open ready to use
- [ ] Library tab (Ctrl+Space): search `*.png`, chips, Grid/List, size slider and Ctrl+scroll, thumbnails appear, right-click Play this scene, drag a picture into the view (lands under the cursor), drag a scene onto a Parts row
- [ ] Library > Cast and Moments: drag a card into the view
- [ ] Tree: drag down the eye column to hide several parts, Shift+Space maximises the view and back
- [ ] Traits: Place / Look / Behaviour cards, the reset arrow appears after changing a value and puts it back, All traits opens the full list and the filter searches it
- [ ] Play, then Pause (F7), Step (F8), Resume; View > Statistics shows fps and memory
- [ ] Ctrl+K: type `Stage` to see the Stage commands; Fire button and the bar next to Play

## Start page and new projects (2026-11-23, redone for a general engine)
- [ ] Engine tab opens on the start page; your projects are listed; click one to open it (Home shows scenes, recent scenes and what changed)
- [ ] New project: pick 2D, 3D or Empty, name it, Choose... a folder, Create the project; it opens on Home with one scene and nothing installed; Stage opens it; Play runs it
- [ ] Project > Packages: add one (for example the Content package) and watch Cast, Moments, Flow and Ledger appear on the rail; remove it and they leave
- [ ] Open a folder... for a game that lives elsewhere; "Switch game" on the Forge and the game button in the top bar return to the start page

## Batch 3 (2026-11-23, late)
- [ ] 3D: hold V while moving a part near another (corners snap); T rect tool resizes a screen part; right-click in the view: Add here, Frame, Paste, Delete
- [ ] 2D: drag a guide from a ruler, move a part near it (snaps); Traits > Outline > Edit the points (or P) on a Polygon2D, Line2D, collision polygon and rect/circle collision shape
- [ ] Tree: lock icon on hover; a locked part is not picked in the view; select two parts and edit Traits (both change)
- [ ] Layout menu: float the Library, hide Traits, workspaces Animate/Focus, save a named layout, reopen the game (layout and saved views come back)
- [ ] Animation tab: add keys, drag a key in time, right-click for easing, Del removes, Curves, Record (move a part and it keys itself)
- [ ] AnimationTree: States tab, + State, drag, Shift+drag to link, click an arrow dot to unlink
- [ ] Play: Scene and Game side by side, aspect picker, Select/Move/Rotate/Scale a running part, Undo edit, edit a value in the Debugger, Maximise, Pop out
- [ ] Stage settings (Layout menu): switch navigation style, rebind a key, tick an engine feature; Ctrl+K "Stage: help"
- [ ] Find in files with Replace with; rename a file in the Library and check scenes that use it; Systems: clear the project cache

## Scripts, variants, assets, profiler (2026-11-23, night)
- [ ] Stage: select a part, Traits > Script > + New script: pick Ember C#-style, a template, Create; it opens in the editor and the Script card shows the file with Edit, Attach existing and Detach
- [ ] Traits > + Add > Script...; Library > + New > Script...; right-click a part > Add a script
- [ ] Code station: the Scripts list, + New, right-click a script (Attach to the selected part, Rename, Find where it is used); with nothing open the page offers the three languages
- [ ] Library: right-click a scene > New variant of this scene, open it, change something, save; the base scene is untouched; right-click a variant's instance in Parts > Open the scene this comes from
- [ ] Library: click a picture, change Compression or Mipmaps, Apply; drag a picture file from your file manager into the Library; right-click > Find where it is used
- [ ] Play, then Profiler tab (charts fill); pick a running part and add a watch like position or velocity.length()

## Unattended pass (2026-11-25)
- [ ] Script editor: put the caret next to a bracket; the pair is outlined in ember. Check it ignores brackets inside strings and comments
- [ ] 2D Stage with Rulers on: drag a guide out of a ruler, then press on it again (resize cursor on hover) and drag it to a new place; drag it onto a ruler or outside the view to delete it; Clear guides still works; selecting parts near a guide still works
- [ ] Play a 2D game, Select a part in the Game view, switch to Move, Rotate, Scale and drag; the part moves in the game; Undo edit puts it back. Try a game with a Camera2D (known: drag is in game pixels, camera zoom is ignored)
- [ ] Profiler with a picked running part: add watches position, position.x, velocity.length(); values update about every 0.7 s without pausing; a made-up name shows the not-a-property note
- [ ] 3D scene: select a part, then fly with RMB+WASD, orbit with Alt+drag, pan with the middle mouse. The gizmo should stay glued to the part with no trail and no blinking when you stop. Same in the 2D view with the middle mouse pan and the wheel zoom. Check Move, Rotate and Scale gizmos, and a part behind you (gizmo disappears)
- [ ] Start screen: with projects (list, search, side panel, double-click, Enter, arrows, Play the main scene, Show in file manager, Remove from the list), + New project and Ctrl+N (dialog, tiles, Create and open), first-run look (hide all projects with Remove)
- [ ] Home (after opening a game): shows at once while the engine warms up; Play turns on when ready; Continue and the scene/script rows open the Stage/Code; + New scene and + New script open their dialogs; Export goes to Build; Switch project goes back to the start screen; Getting started ticks off as you add a script, press Play and export, and Hide works. Resize the window narrow and the columns stack
- [ ] Kits & Hub: install the Text templates kit in a project, write a dialogue line like {They:hero} wave{s:hero}. with a variable hero set to she/he/they, and check the in-game text. Then try {if gold >= 10}rich{else}poor{end} and a plural
- [ ] Items kit: install it, make kiln/items.json with a potion, a sword (slot hand) and a key, add a {"c":"shop"} event, and try buying, selling (Sell tab), Wear/Take off in the bag and a potion's Use. Check Esc closes and the buttons work with a gamepad
- [ ] Battle kit: install it, make kiln/battle.json from assets/kit/README.md (one actor, a slime troop, a fire skill, a poison state), add {"c":"battle","troop":"slimes"} to an event and play: menus (Attack, Skills, Items, Guard, Run), targets, status tags on the bars, the log, win rewards and level-up lines, a lost fight raising game_over or running your lose list
- [ ] Time, Quests, Relations kits: advance time with the event command and watch time.* variables in conditions; put a KilnNPC with schedule_id/schedule_map on a map and check it appears only at its hours; quest start/step/complete and the journal window (Active/Done/Failed tabs); relation add/talk/gift and level names
- [ ] Gallery: unlocked and locked cards (silhouette from thumb), the Unlock all switch (show_unlock_all), a moment with options asks which version, an image moment opens the viewer (click/arrow/Esc), KilnMusicRoom with a couple of tracks
- [ ] Hub > Text: Export PO and Export POT, edit the PO in a translator tool, Import PO; the language line shows coverage; rescan shows kit and Story text
- [ ] Events tab: the new Variables and search header (names, problems, Find); the new commands (Start a battle, Quest, Relationship, Pass time, Play a cutscene) are in the Add command list
- [ ] KilnMods: put a .zip with kiln_mods/<id>/mod.json and items.json in the user mods folder, start the game, see the items; open_manager() window toggles; a mod that requires a missing one is reported
- [ ] KilnJiggle on a sprite part and a skeleton chain, KilnLipSync on a mouth with a voice line, KilnCutscene with a camera move and a subtitle line; Escape skips
- [ ] Hub > Moments > Pictures: optimise a copy of a folder, make thumbnails for an image moment, pack an atlas and drop one .tres into a Sprite2D; set an import value on a folder
- [ ] Web export: Fire tab > Web export. Pick each intent, press Build the web export, then Test in the browser. Resize the browser window (the game must keep its shape and the background show at the sides), try Fill/Pixel perfect/Fixed, the Play gate, the fullscreen button, phone rotation hint (on a real phone), the error screen (open the exported index.html straight from disk), the website template (Play button loads the game, Fullscreen, screenshots lightbox), and upload the folder to a free static host (Netlify drop, GitHub Pages) and the zip to itch.io
- [ ] Reusable assets: build a character controller scene with a model, Scene menu > Save as a reusable asset…, untick the model (placeholder stays), Save. Open another game: Library > Saved, drag the asset into the viewport and the scene tree, check shared/<name>/ and that the scripts still run with the placeholder filled by that game's own model. Improve a script in the second game, right-click the asset > Send this game's improvements back, then in the first game Update this game's copy; try a file changed in both (conflict, .mine backup); remove the asset from the library and confirm games keep their copy
- [ ] Outside changes: with a game open, replace a PNG from another program (picture updates in the Library and the scene), edit a .gd in another editor (open tab updates, or warns if you have unsaved edits), add a file and a new class_name script (they appear by themselves, no restart), edit the open .tscn outside (reloads, or warns when dirty); big project (10k+ files) stays smooth
- [ ] Play OOTDream (or another real 3D game) by hand: walk, mouse look, focus lock, ladders, audio through speakers, a gamepad, pause menu, quitting; compare the feel with the exported build
- [ ] Reference window: F1, hover docs, Ctrl+click on a Godot function and on a Kiln plugin function, search, Back/Forward, copy buttons


## Clarity pass 2026-11-25
- Engine > Pictures tools: do the four numbered tools make sense without reading anything else?
- Hub: Cast, Moments, Fire, Events, Gacha and Online each open with a plain intro; empty states tell you what to press.
- Stage settings (nav bricks, switches), Stage help, Profiler tiles and watches, Project settings plugin cards.
- Reference: links underline only on hover.
