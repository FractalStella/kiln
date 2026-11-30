# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Line numbers in [[GapTriage]] refer to the old file: match by the item text.

The user wants FULL coverage. Rule: whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, tick it and add the date. Never ship a step without listing what it left out. Status: `[ ]` open · `[x]` done · `[~]` partial. Step = the roadmap step that should close it ([[Engine]]).

## Untested by hand (built and compiled, never used with a real mouse/keyboard)
- [ ] 2026-11-30 Blender: setup window, dimmed menu items, download, cancel, checksum failure, unpack and first start of 5.2.5, Remove in Settings > Storage; never run on Windows
- [ ] 2026-11-30 refactor: Undo/Redo in UI, Vector, Scenes (undo only), Pose, Texture mix, Mind, Present, Database, Cut, Rooms (Rooms: switching view mode adds no undo step)
- [ ] 2026-11-30 refactor: zoom at the cursor in Vector, Photo, Paint, Tiles, Ref, Mind; pictures still show in modules that load images
- [ ] 2026-11-30 refactor: no tests run (new ones: History, zoom_about, tab table)
- [ ] 2026-11-30 split build and old start page removed: `./install.sh` not run since (script only syntax-checked); Home "+ Add" on a module not clicked; engine e2e tests (changed to use a temp Kiln project) not run
- [ ] R1 Projects: every button (commit, history, clone, pull, push, publish, branches, issues, tasks, build, itch, zip, Steam, new project)
- [ ] R2/R3 Engine tab: mouse/keyboard in the view, gizmo drags, Play, tree drag-drop, dialogs, typing in the inspector
- [~] Engine audio in Play: the game process uses the same PulseAudio driver, device list and mix rate as plain Godot (checked 2026-11-25); never listened to by a person
- [ ] Automated tests: Hub tabs draw-smoke, studio/hub/icon/crash unit tests exist (R8); still none for projects/* buttons, Engine panels with a live host, IDE editor typing

## Known Godot messages (Output)
- [~] 2026-11-26 Hidden by default with a settings toggle: built and unit-tested (filter, labelled lines, setting persistence, reset); never seen in the real Output panel or settings window with a mouse. Left out: only the exit-time leak family is recognised (resources, RIDs, ObjectDB); other noisy engine lines are not classified; no count of hidden lines is shown; the cause (audio playing at exit) is not fixed in the engine, only hidden

## Lint parity with Godot
- [ ] The Rust checker (fallback, first answer while the engine starts, no-engine case, C#-style Ember syntax errors) still differs from Godot: 9 of 48 warning codes, no real type analysis (reports 5 of 66 Godot errors), and 11 of 337 valid Godot scripts get a false error: multi-line array and dictionary `match` patterns, `func ()` lambdas written with a space or inside a condition, backslash-only continuation lines, `@export_enum(` with arguments over several lines, a class written on one line with a function body, comments between `match` arms, `super` in a nested lambda; measured by `kiln_against_the_whole_godot_gdscript_test_suite` (was 77)
- [ ] Without a running engine and outside a project (a loose script, the engine still starting) only the Rust checker answers; the language server needs an installed engine (KILN_GODOT or the one `./install.sh` installs) and a project.godot above the file, and the project must have been imported once for `class_name` references to resolve
- [ ] Lookup, go to definition and hover read the script from disk, as Godot does, so a new unsaved script falls back to Kiln's own answer; node-path and `$` completion are not offered by the engine (no scene owner is passed); the editor list is capped at 300 items and the language server's at 500; language server columns are counted in characters, not UTF-16 units
- [ ] C#-style Ember: marks are placed by the symbol's name or on the whole line, completion and definition use Kiln's own code, syntax errors come from the Rust parser; no conformance corpus for that style 2026-11-27: round trip of Godot's 337 valid test scripts GDScript to C# and back, checked by the engine: 277 fine (`csharp_style_round_trips`, ignored test); the other 60 are exotic syntax (match patterns, abstract with body, variadics, annotations, inner-class constants, `Variant.TYPE`).
- [~] 2026-11-27 Windows engine: built with llvm-mingw (cross build, tools/build_engine_windows.sh, see Gotchas for the flags) and run under Wine 11.22: the host starts on Vulkan, answers commands, and the lint (8), script problems and play (4) end-to-end tests pass against it; the app builds as a Windows exe (`x86_64-pc-windows-gnullvm`, 66 MB). Not yet run on real Windows: the app window, the engine inside it, the engine-windows CI job (MSVC build) and install.ps1. macOS still has no engine patch.
- [ ] The home page check still re-sends the whole project whenever one file changes (a changed file can change a dependent's problems)

## End-to-end suite status (2026-11-26, laptop)
- [ ] `e2e_content_package_cast_moments_ledger` fails on the commit before the lint work as well (checked with the old installed engine): after installing the Content package the Cast station shows no "+ Character" button; needs a look at what the Content package install does now
- [ ] `web::tests::e2e_web_export_makes_a_page_a_site_and_a_zip` needs Godot's Web export templates (`~/.local/share/godot/export_templates/4.7.stable/web_nothreads_*.zip`), which this laptop does not have
- [ ] `e2e_one_undo_walks_back_through_scene_edits_scripts_and_files` (engine still "Starting…" when the test clicked) and `e2e_play_and_stop_many_times_leaves_no_engine_processes_behind` (2 child processes counted after the cycles) failed once in the long full run and passed alone twice in a row; they are timing-sensitive (engine start time, child processes not yet reaped)
- 2026-11-26 last full run with the final engine: 127 passed, 4 failed (the four above); unit suite 830 passed

## Generated scripts and lint
- [ ] Other generated scripts (kiln_rig_import.gd, kit and dialogue addons) are not linted against real class data by a test; only kiln_fx.gd is

## R1 Projects (ProjMan port): left out
- [~] 2026-11-26 Not cloned list (GitHub repos missing on this PC): built and unit-tested (matching, search, drawing every state), never run against the real GitHub API or used with a mouse. Left out: no project kind for remote repos (kind filters hide them), no archived/fork markers, repos cloned outside the projects folder under a different folder name show as not cloned, list capped at 1000 repos, no clone into a folder other than the projects folder
- [~] 2026-11-23 Device-flow login built (needs your own OAuth app client id; parsing unit-tested, never run against GitHub); token file is chmod 600 but not in an OS keyring
- [~] 2026-11-23 Template status + Download templates in Fire (never run: 1 GB); builds still use `godot` on PATH. Left: bundling
- [ ] DLsite/Fanza packaging beyond a zip (no mosaic/censor builds, no store metadata)
- [ ] Patreon posting through its API (only copy-to-clipboard draft)
- [~] 2026-11-23 Per-project editor command saved (Git tools > Setup, Open now); the main Open button does not use it yet
- [ ] Windows/macOS: builds untested (Open uses xdg-open/explorer/open; butler download URLs for mac/windows untested)

- [ ] R9 leftovers: Patreon posting (needs a creator OAuth app: not possible without your credentials), cherry-pick, interactive rebase, submodules, LFS, blame, side-by-side diff, passphrase ssh keys, OS keyring, ProjMan retirement (your call), Windows/macOS untested

## R2 Engine host: left out
- [~] 2026-11-23 .github/workflows/release.yml builds the app on Linux/Windows/macOS (never run); engine job is a placeholder until the Godot patch is committed as a patch series. Left: Windows/macOS engine builds
- [~] 2026-11-23 install.sh copies Godot's LICENSE/COPYRIGHT/AUTHORS next to the engine. Left: engine not bundled in public downloads (170 MB), About screen credit list
- [~] 2026-11-23 Dialogs start inside the project; the Files panel rescans so assets appear. Left: one-click send, importers
- [ ] Multiple windows, popups, OS dialogs from the game
- [~] 2026-11-23 Gamepad forwarded (gilrs -> host joy; button and trigger reach the game in the engine test). Touch already arrives as pointer. Left: IME/clipboard, mouse capture, rumble
- [~] 2026-11-23 Hot reload of .gd/.kn on save while playing (tested in the engine). Left: scenes and assets, the real project autoload order check
- [ ] Vulkan-only (no GL fallback) on machines without Vulkan; headless test on other GPUs untested
- [~] 2026-11-23 Fire: Add export preset (Windows, Linux, macOS, Web, Android; Linux + Web verified by a real export), template status + Download templates (never run for real: 1 GB). Left: Android keystore/signing, macOS notarisation, icons per platform, preset options editor

## R3 Editor panels: left out
- [~] 2026-11-23 Done: rotate/scale gizmos 2D+3D, snapping, local/global axes, box select, multi-select (Ctrl-click, move/rotate/scale together), group (xform_test.sh, 15 checks). Left: grid drawing/guides/rulers, shared pivot for multi rotate/scale, multi-select in the Inspector (edits only the primary)
- [~] 2026-11-23 Done: copy/paste (Ctrl+C/V), duplicate (Ctrl+D), delete, group (Ctrl+G, several undo steps), tree filter. Left: make root, editable children, inherited scenes (done: tabs strip, switching saves)
- [~] 2026-11-23 Files drag onto tree rows (scenes/models instance, images add sprites). Left: drop into the viewport at the cursor, drag nodes in the viewport to reparent
- [~] 2026-11-25 Control layout tools: anchor presets exist (Layout card, host `anchors`, undoable). Left: container sizing flags helper, theme editor
- [~] 2026-11-23 Done: Tiles panel (make a tile set from a sheet, palette, paint/erase in the view with undo) and Frames panel (sprite sheet to animation, fps/loop/play). Left: terrains/autotiles, multiple atlas sources, tile collision/physics layers, scene tiles, SpriteFrames from separate images, frame reorder, polygon/collision shape editing, Skeleton2D/bones, particles editor, navigation
- [~] 2026-11-23 Done: NodePath picker (relative paths), file picker for resources, Array/Dictionary/Packed arrays as editable text. Left: structured array/dict editors, resource save/load as file, flags/layers editors, unit sliders, undo for sub-resource edits
- [~] 2026-11-25 Node tab (Wiring): target node is a dropdown of the scene's nodes and the method has a picker of the target script's methods (host `node_methods`, test e2e_wiring_offers_the_methods_of_the_target_node); groups list with add/remove existed. Left: argument binds and flags in the dialog, a group manager across the whole scene
- [~] 2026-11-23 Hub > Project tab: Input actions (keys; verified loading in the engine), Autoloads, Layer names (tests). Left (R11): full settings tree, plugins, export presets editor, import dock; pad/mouse input events can be kept but not edited
- [~] 2026-11-23 Debugger: breakpoints, stack, variables, stepping done (R4). Left: profiler, monitors, network profiler, live edit of the running scene, remote scene editing
- [~] 2026-11-23 Version control: Source control tab + Projects > Git tools (full git). Left: undo for file operations
- [~] 2026-11-23 Audio panel (buses, volume, mute/solo, effects, save layout; tested in engine). Translation editing = Hub > Text. Left: sound preview, bus routing UI, per-effect parameters
- [~] 2026-11-25 Editor gizmos: 3D lights, cameras, colliders, audio, markers, paths and rays and 2D colliders, markers, cameras, point lights, ray casts, paths and visibility notifiers are drawn. Left: particles/emission shapes, navigation, 2D joints, skeleton bones in the view, gizmo handles to edit them (only through Traits)

- [~] Identity (user 2026-11-23): Kiln keeps its own forge look; Godot is hidden. Done: engine starts by itself (no Start button), Engine-tab wording has no Godot, familiar icons + folder colours kept. Still to do (R10): Kiln-styled toolbar polish, fire gauge/heat states, rename remaining engine-log Godot banner in Output, project picker without project.godot wording, Play/Pause/Stop icons

## R4 Language + IDE: left out
- [~] 2026-11-25 Script editor typing is now covered by shell tests (auto-indent, completion with Ctrl+Space + Enter, bracket auto-close, Ctrl+S). Never used by hand: gutter clicks, breakpoints with a real play session in Kiln, rename/refs dialogs, find in files, Source control tab, Convert/Format buttons (compiled and screenshot-checked only; the language, lint/complete/refs and the debugger protocol have unit/live tests)
- [ ] Language: properties with get/set, generics beyond collections, general `for` loops, block lambdas in GDScript-like files, string formats other than `%s`, operator overloading, `async` methods, events/delegates beyond signals, `ref/out`, attributes beyond Export/Tool/GlobalClass/Signal/Onready, `Key.*`/`MouseButton.*` are the only enum prefixes translated (others become UPPER_SNAKE guesses), name mapping is heuristic (a user member named like an API member can clash)
- [ ] The "two syntaxes interchangeably" promise: converting still loses trailing multi-line expression layout and some comments inside expressions (`:=`, `-> void`, header comments fixed 2026-11-30, tests written, not run)
- [~] 2026-11-23 Ember type checker (ember/types.rs): wrong types in `var x: T = ...`, assignments, returns, arguments to your own functions, string/number operators, unknown members of known classes (warning); 3 tests incl. no false positives on all kit scripts. Left: arguments to engine methods, generics beyond the base type, flow typing (is/as narrowing), unions, inference through lambdas
- [~] 2026-11-23 Signature help done (line above the editor with the active parameter; also in the LSP). Left: no snippets beyond virtual methods, no fuzzy auto-import, scene-aware `$Node` types, enum members, inner-class members, `preload`ed class members, generic Array element methods beyond a short list
- [~] 2026-11-25 Editor: auto-close of brackets and quotes with type-over now works (test e2e_shell_code_editor_closes_brackets_and_quotes_and_types_over_them); comment toggle, duplicate/delete/move line and block indent already existed. Bracket match highlight done 2026-11-25 (brackets.rs; never seen by a person). Still missing: multi-cursor, code folding (egui TextEdit cannot hide a line range; needs a custom text widget), minimap, word wrap option, split editors, diff/merge view, blame, spell check, tab/space settings, themes, font size, drag text, undo grouping controls (uses the text box's own undo), code actions/quick fixes, organize imports, rename file updating references, move/extract method, call hierarchy, find implementations, rename updating signal connections in .tscn files
- [~] 2026-11-25 Debugger: conditional breakpoints work (right-click the gutter dot, amber when conditional; evaluated by the game at the stop; test e2e_conditional_breakpoint_stops_only_when_the_condition_is_true). Still missing: data/function breakpoints, hover values while paused (hover a variable in the editor; not covered by a test), watches while the game runs (evaluate while paused exists: type an expression in the Debugger), editing variables, expanding objects/arrays in the Variables list, break on errors toggle (breaks on all errors), pause button while running, hot reload of scripts while playing, step into engine code, multi-thread, remote debugging of exported builds, a profiler, performance monitors
- [~] 2026-11-23 `kiln-rs --lsp` stdio language server (diagnostics, completion, hover, definition, signature help, document symbols; tested with a scripted session; completion knows engine classes only by inheritance, not members, because the engine is not attached). Left: DAP server, test runner, task runner, code metrics, snippets manager, extensions, live share, AI assistant

## R5 General kits: left out
- [ ] Never used by hand: the Kits & Hub window (every tab), installing kits into a real project, Fire on a real export preset, KilnUI with a real mouse/keyboard/gamepad, gallery, KilnPlayer movement and warps (the runtime logic has 23 in-engine checks; UI/screens were screenshot-checked only for Events)
- [~] 2026-11-23 Done: KilnPath (A* grid pathfinding, blocks from tile collisions) and KilnNPC (route, wander, walk-to; engine-tested). Left: Y-sort/layers helpers, animated player sprites, side-view mode, the map editor/importer: no map editor or importer inside the Engine (use the Tiles module's "Godot scene" export, then add KilnSpawn/KilnWarp/KilnEvent nodes by hand); no Y-sort/layers helpers, no pathfinding/NPC movement, no animated player sprites, no top-down vs side-view switch, no tile-based collision authoring beyond the Tiles "solid" flag
- [ ] Events: no editor preview/run-in-place, no undo inside the event editor, no copy/paste of commands between events, no variables list/autocomplete of known switches/items, no move-route/NPC movement commands, no battle/shop/inventory UI commands, no parallel-process scheduling beyond a per-frame loop, no timers, no screen tint/weather/picture commands, no choice conditions editor beyond one condition, no Expression/script command (use "Call a method")
- [ ] Dialogue UI: voice playback/rollback/translation were R7; settings screen done (KilnUI.open_settings: speeds, volumes, skip unread, fullscreen, language). Left: voice blips, ruby/furigana, text-box skins/themes editor (language) switching of lines
- [~] 2026-11-23 Saves: encryption (key), checksum with corrupt signal, profiles, slot screen (KilnUI.open_slots) done and tested; cloud sync was R7. Left: per-slot screenshot override from Kiln, autosave triggers other than the Autosave command
- [ ] Hub: gallery is basic (grid, tag filter, replay) - no music room, voice room, scene replay with outfit choice, locked silhouettes from thumbnails, or unlock-all for patrons; no character creator, no relationship/stat tracking, no schedules, no wardrobe; cast portraits are static images (no Rig/Model integration, no lip-sync)
- [~] 2026-11-23 Achievements (KilnAchievements + Hub > Goals: variable/switch/item/gallery count/completion conditions, all/any, toast, tested). Left: Steam achievements export, completion % per tag, unlock rules beyond events
- [~] 2026-11-23 Hot reload of scripts while playing (R13). Left: Anvil for module saves (scenes, art, audio) into the running game
- [~] 2026-11-23 Every module Save/Folder dialog now starts inside the open game project (fd.rs). Left: true one-click Send to project buttons per module
- [~] 2026-11-23 KilnTouch (virtual stick + buttons that press input actions, safe-area helper; simulated-touch tests). Left: never tried on a real phone, safe area only reads margins

## R6 3D: left out
- [ ] Never used by hand: the Look tab UI, Save/Load character, the Sculpt mesh tool with a real mouse, Extrude individually and Cylinder/Sphere UV buttons in the real windows, FBX import from the Model/Pose dialogs (conversion itself is tested with a Blender-made FBX), exported GLB/VRM opened in Blender and a real VRM viewer (only Godot and the gltf crate loaded them)
- [ ] Character creator: no face morphs/shape keys (eyes, nose, mouth, jaw), no skin textures/makeup/tattoos, no body hair, no teeth/tongue/inner mouth, no nails, no fingers (hands are one block), no breast/body physics, no clothing that follows pose better than a shell (shells clip when posed hard), no clothing layers (one top, one bottom, one pair of shoes), no accessories (glasses, hats, jewellery, bags), no hairstyles beyond 6 blocky ones (no hair cards/strands/physics), clothing is flat-coloured (no patterns/textures), eyes are basic spheres, no expression/blendshape system, no outfit presets library, no age/race presets, no random-by-seed button for body shape, no character thumbnails in a library
- [~] 2026-11-23 Export: animated GLB/VRM from pose keyframes (one rotation channel per bone + hips translation, linear; loads in the engine; Pose tab > Animation). Left: current-pose export, easing curves, baked per-frame sampling, no , single material colours (no textures), no LODs, no collision, no VRM expressions/lookAt/spring bones/first-person meta, VRM licence fields are fixed placeholders, 17 bones only (no fingers/toes/jaw/eyes), no FBX export, no bake-to-Model button (open the GLB in Model)
- [ ] Import: VRM expressions (blendshapes) are listed but not usable in Pose; VRM materials (MToon) are not read; FBX needs the Kiln engine installed; .blend/.dae still need Blender; FBX animation clips are converted but untested; no retargeting of animations between characters, no humanoid auto-rig for arbitrary meshes beyond the existing fit
- [ ] Posing: pose library (save/apply/delete), copy/paste pose between figures, keyframe list + clips (saved in the data folder) are done (Pose tab; never used by hand). Left: poses are not stored inside .kchar, no timeline scrubber/preview playback, no hands/fingers, no face poses, no IK targets beyond the reach drag, no pose copy between characters, no pose-to-animation export to Animate
- [ ] Model: sculpt has no dynamic topology/remesh, no masks, no layers/stamps, no multires, no undo of a single stroke inside a drag (one undo per stroke), no pressure support, no crease/clay/snake-hook/cloth brushes, no vertex-colour sculpt paint; no proportional editing, vertex snapping or edge slide yet; no retopology tools; no auto-UV by angle/seam (existing Packed/grid/view only); no weight-paint upgrades; no VRM export from Model
- [ ] Engine: exported characters are plain GLB (Godot import settings, animation retargeting and VRM add-on not handled)

## R7 Add-ons: left out
- [ ] Never used by hand: Hub tabs Gacha / Online / Text and the new Fire fields (version, patch, itch, Steam, zip, per-language, changelog) in the real window; no real itch push, no real Godot export through the new ship step
- [~] 2026-11-23 VN: NVL mode, choice timers and .ogv/.webm video backgrounds done (engine-tested) and in the event editor (VN commands were missing there too, now added). Left: sprite animation presets beyond move/fade/shake, no Live2D/Spine, text speed per character, save thumbnails of the VN layer stack in the hub UI
- [ ] Scene player: layered animation + timed lines + voice only; no lip-sync, no pose-timeline from Pose (scenes are data you write), no interactive "touch" scenes, no per-body-part regions UI (regions are JSON)
- [ ] Censor: regions are drawn from JSON/event data; no in-editor region painter, no automatic detection, patch is a file diff (needs the base profile fired first)
- [ ] Gacha: simulate tab is a Rust mirror of gacha.gd (statistically tested, not the same RNG stream); no banner schedule/dates, no multi-banner shared pity, no store/shop UI, no purchase flow, no ad rewards
- [~] 2026-11-23 Online: leaderboards, friends, password change, admin password reset + stats (KILN_ADMIN_TOKEN), data export and account delete added (server test + client checks against the real server). Left: websockets (polling relay), email password reset, anti-cheat, TLS (reverse proxy), in-memory rooms lost on restart, basic rate limiting, admin UI (API only)
- [~] 2026-11-23 Localisation: extraction now also covers cast names/expressions, moment titles, goals, gacha names; plural rules (CLDR for en/fr/ja/ru/pl/cs/ar...) with tn(), RTL via locale, per-language fallback fonts (_fonts.json), pseudo-language (all engine-tested). Left: UI strings of your own scenes, .kdlg, scenes' Label text, gender rules, machine translation (needs an outside service), a font picker UI
- [~] 2026-11-23 Store builds: store art checks (Steam capsule/hero/logo and itch cover sizes), build history viewer, Upload to Steam via steamcmd (never run against Steam). Left: code signing, notarisation, installers, DRM
- [ ] Kits: `censor` and `scene_player` register no autoload (classes used by other kits); kit_test runs on the desktop host only

## Audit 2026-11-23: found missing ([[EngineAudit]], all closed by packages in [[Instructions]])
- [~] 2026-11-23 W2 done: Library tab with globs/chips/thumbnails/zoom/metadata tooltip/Play this scene/Cast, Moments and Maps shelves, + Scene and + Part menus, Ctrl+N, drag assets into the view or tree, Shift+Space maximise, Stage commands in Ctrl+K, drag-toggle visibility, per-part lock, multi-select editing in Traits, reset-to-default arrows, undo history menu, viewport right-click create menu, floating/dockable panels with Docked/Floating/Hidden per panel, workspaces (Build, Animate, Review, Focus) and named layouts saved per project (kiln/stage.json), console with filters/fold/clear/click-to-open, welcome page for empty scenes, rename a file updates every reference, method rename updates scene connections, Find in files with replace preview, Clear project cache. Left: panel tear-off into a separate OS window (floating windows live inside the Kiln window), nothing hand-tested
- [~] 2026-11-23 W3 done: kinds.rs (55 kinds, Trail added), Kiln glyphs everywhere in the tree/Library/dialogs, Kind names, Traits cards (Place, Look, Behaviour plus Light, Lens, Physics, Zone, Sound, Text, Button, Picture, Frames, Animator, Timer, Trail, Tiles, Layout), special editors (Surface material with presets, Mood sky presets, Anchor presets, Bones, Navigation bake, Outline points, States), default resources on every add, new parts appear where the camera looks. Left: material texture slots, bone positions (rotations only), the debugger/remote tree still uses the Godot icon atlas, Wiring tab words
- [~] 2026-11-23 W4 done: Cast/Moments/Maps shelves; dropping a Cast card adds its picture, names the part after the card and tags it with the card id (meta kiln_cast); heat dots on Library items and the scene root; Fire button + gauge in the top bar; the Forge home says what to do next. Left: Cast cards making a full Character scene from a kit, heat on Traits cards, Ledger lights reacting to Stage edits
- [~] 2026-11-23 W5 done: Scene view and Game view side by side while playing (second shared-memory frame, verified in the real engine), aspect/size picker, Play/Select/Move/Rotate/Scale modes in the game view with undo, editable properties of running parts in the Debugger, Maximise, Pop out into its own OS window (builds, never opened), Pause/Step/Resume, stats overlay with camera lag. Left: play in a separate Godot-style window (the engine build has no window system), profiler
- [~] 2026-11-23 W6 done: dope sheet (drag keys, delete, easing menu, curves, record mode, zoom), polygon/line/collision point editing and collision shape handles in 2D, autotile painting (host code, no test), material editor, anchors, state machine editor, bones, sky mood presets, navigation bake. Dropped with reasons: terrain editor (Godot has none), VisualShader/shader graph (Kiln's Shaders module covers shader authoring; node groups from 4.8 can come with it later). Left: tile terrains beyond the 16-tile autotile strip, Skeleton2D bones, light/probe baking UI, GridMap/CSG editors, collision editing in 3D
- [~] 2026-11-23 W7 done: Stage settings (navigation style Unity/Godot/Blender, fly speed, inertia, game gets the whole window on play, rebindable keys for tools/views/snap/frame/pause/step, project engine features: texture streaming, contact shadows, softer ambient shadows), help browser (controls from your bindings, parts, the guide), welcome page. Left: themes and UI scale beyond Ctrl +/-, docs browser for every class, notification progress chips
- [~] 2026-11-23 W1 done and tested windowless (stage_view_test 7 checks, nav/grid2d/stage_keys unit tests, Stage screenshot): RMB freelook + WASD fly + speed wheel, Alt orbit, MMB pan, dolly through pivot, Q/W/E/R/Y/Z keys, Ctrl flips snap, view cube + Persp/Ortho + digit views, View menu (grid, gizmos, 5 shading modes, scene sky, look through camera, saved views), 3D grid + outline + gizmos, 2D grid + rulers + guides + gizmos, drop to floor, idle host throttle. Checked 2026-11-25: vertex snap (hold V), T rect tool, guide snapping, guides + saved views saved in kiln/stage.json, freelook inertia, stats overlay with camera lag all exist. Gizmo lag while moving the camera fixed 2026-11-25 (live projection, gizmo_live.rs); the picture itself still arrives 1 to 2 frames after the camera input (async readback), so a fast move can show the gizmo a hair ahead of the image. Guides can now be moved/deleted (grab near the line). Left: corner camera preview of the selected camera (only Look through), nothing hand-tested (Handtest W1 block)
- [~] 2026-11-23 W9 Godot 4.8: base done (4.8 beta 4, all engine scripts pass). Built: texture streaming, contact shadows, multi-bounce AO as project features (names verified in the 4.8 binary), Label/RichText `resize_font_to_fit` in the Text card and the kit dialogue box, Trail kind, pseudo-language preview, game view docked, runtime part manipulation with undo, find replace preview, scene-aware method rename, Play scene from the Library, glob search, Ctrl+scroll thumbnail zoom, drag-toggle visibility, freelook inertia, enum value tooltips, default resources on add, texture metadata tooltip, stats overlay. Left (API not exposed or low value): deprecated-property warnings, inspector auto-expand of resources, project upgrade tool, exported-variable rename inside scenes, VisualShader groups, typed physics queries inside kits, touch long_press, Android SDK setup, web HTTPS serve

## Direction change: a general engine (owner, 2026-11-23 evening)
- [ ] Never used by hand: new project wizard, Open a folder, Switch project, installing and removing a package and watching the rail change. Left: project thumbnails, Git clone on the start page, a first-run editor tour, renaming the remaining Fire/Anvil words inside the Build page and package pages, Library Maps chip removed (maps are just scenes), the Stage's Cast-card drag still exists for the Content package only
- [ ] Never used by hand: all of the above in the real window. Left: per-function script profiler, typed script variables shown in the Script card, editing an inherited scene's base from the variant, import presets, texture atlas packing, prefab overrides list
- [ ] Rethink (owner direction): what makes Kiln a better Godot/Unity alternative rather than a re-skin. Candidates already built: habit-correct viewport, Kind catalog with Kiln icons, Traits cards, Scene and Game side by side with runtime editing, docking layouts, dope sheet, state machine and shape editors. Next: component-style authoring, prefab variants, a real asset pipeline, a profiler, a play-mode debugger, built-in 2D/3D physics tools, scripting UX (Ember) as the headline.

## Roadmap steps not started
Every item above is assigned to R8–R17 in [[Engine]] ("Roadmap 2"). Items below are not in a section above:
- [~] 2026-11-23 EULA.md draft (needs a lawyer), third-party notices regenerated (Godot icons credited), USER_GUIDE Engine section, `tools/package.sh` Linux archive with install script, crash logs already existed. Left: Windows/macOS installers (CI placeholder), website Engine page + release, legal review
- [~] 2026-11-23 Linux and Web exports verified with generated presets; Windows, macOS, Android presets exist but never exported. Left: Android keystore/signing, mac notarisation
- [ ] Low-end laptop performance pass (8 GB, integrated GPU) for Kiln and the host (R17)

## Done (move finished items here with a date)
- [ ] Level (2026-11-23): Room join (`carve_room`) untested in the GUI; `room_in` goes stale when a room is moved/scaled; Poly shape "Room" still single-sided; Quake-tutorial lesson has no dedicated screenshots/videos yet.
- [ ] 2026-11-24 ClunkAudit (Plans/ClunkAudit.md): engine/Kiln version lock, visible failure toasts, command latency (one call = one frame), async frame readback, idle redraw flag, constant 16 ms repaint, request ids in the host protocol; hand-test pass still not done. Game pane out-of-date hint added but not seen by hand.
- [ ] 2026-11-24 Redesign (Plans/Redesign.md): not started by owner request. Edition flags renamed (2026-11-25: feature `kiln`, `install.sh --kiln`, `tools/package.sh kiln`; default install is Kiln Studio). Dogfood game (Plans/Dogfood.md) not started: needs ydotool.
- [~] 2026-11-24 Night dogfood + E2E (owner asleep): Plans/Dogfood.md (26 hiccups, 23 fixed). Still open: (1) [done] Fonts offers its font to the Library (checked 2026-11-25, dogfood asserts it); (2) close-template reuse links on Linux/macOS only, Windows still downloads 1 GB; (3) [done] accessibility audit of every tab reports 0 unnamed widgets (2026-11-25); (4) modules not exercised by code or E2E: Animate, Rig, Pose, Cut, Scenes, Fonts, Rooms, Playtest, Board, Notes, Mind, Database, Scribe, Present, Jams, Projects; (5) ClunkAudit still open: P1-6 resize stretch, P1-7 idle flag, P1-9 request ids (needs a kiln_host.cpp change and a godot-src rebuild), P1-5b/c buffer reuse and shared image; P0-2 failure toasts are done; (6) the big UI redesign (Plans/Redesign.md) is the owner's call; (7) Game pane is small beside the Scene view while playing (Maximise on play is off by default); (8) [done] the station Save is now "Save changes".
- [ ] 2026-11-24 Docks: panels cannot be stacked as tabs inside one dock (two docks dropped on the same side sit side by side), no split-resize between docks beyond the panel edges, the Code station only has the Library dock, dock handles are mouse only (Layout menu has Side buttons as the keyboard route). Not hand-tested with a real mouse (kittest drag only).
- [ ] 2026-11-24 Library: dragging a folder onto another folder now moves it with every reference fixed (test e2e_a_whole_folder_can_be_moved_into_another_and_references_follow). Edit > Undo last file move puts the last dragged file or folder back. Left: multi-select move, (folder colours and icons follow a moved folder), the Project root has no colour/icon (only sub folders), Godot ignores `[kiln_folder_icons]` (icons are Kiln only).
- [ ] 2026-11-24 Text overlap detector: popups, menus, tooltips and floating windows share one shape list with the page, so states with them open are not checked; the Engine Stage is only checked through the dock test (no engine process in the Shell-wide test); graph editors (Nodes) can overlap nodes when the user drags them on top of each other.
- [~] 2026-11-24 Input audit (Plans/Dogfood.md rows 43-54). Open: (1) popped-out game window (real second viewport: Esc, focus, keys, mouse) and the cursor lock for captured-mouse games cannot be tested windowless; (2) pause/step keys (F7/F8, rebindable) stay Kiln's while the game has the keyboard, so a game cannot use them: design decision; (3) clipboard keys (Ctrl+C/X/V become egui Copy/Cut/Paste events, not key events) and IME composition do not reach the game; (4) physical key position is correct for every layout only with the rebuilt engine (old engines treat it as the typed key); (5) the runtime Select/Move/Rotate/Scale tools (`play_pick`, `play_xdrag`) ignore the stretch scale and the letterbox margin, so they are inexact in stretched games; (6) Stage viewport keys (Q/W/E/R, F) are hover-based, not focus-based: fine, but no test drives them inside the Shell; (7) returning to the Stage while a game runs gives the keyboard back to the pane (reset in `game_input_guard`): no test.
- [ ] 2026-11-24 Scene ops gaps (agent): one open scene at a time so "close others" n/a; no inline sub-resource expansion; slot menu has no "New"; Delete and Ctrl+C/V shortcuts unchanged (Ctrl+X new); editing a .tres marks the scene dirty; editable children / make local untested against real packing.


## Game in its own process (2026-11-24)
- [ ] Scene view lag on real low-end hardware only simulated (adaptive resolution while flying, view quality setting); needs a hand test.

- [~] 2026-11-25 Profiler watches on a running part now work in process mode for properties of the picked part (`position`, `position.x`, `velocity.length()`; runtime_xform::watch_value reads the inspected properties, refreshed every 0.7 s; test e2e_profiler_watches_a_property_of_a_running_part_without_a_pause). Left: arbitrary expressions (`a + b`, method calls other than length()) still need a paused breakpoint or the in-process fallback.

## Genre study 2026-11-25 ([[GenreStudy]]: ten popular adult games checked against Kiln)
- [~] 2026-11-25 G5 Battle kit: KilnBattle done (actors, enemies, skills, status effects with damage over time/skip/stat changes/wake on hit/confuse, element weakness, troops, exp/levels/gold/drops, win/lose/escape event lists, battle command, a battle window with menus; 36 engine checks). Left: a battle database editor in the Hub (JSON only today), animated battlers, side-view, party formation, summon/combo skills, boss phases beyond `hp_below`, battle backgrounds and music, sound per skill
- [~] 2026-11-25 G11 Gallery: silhouettes for locked cards, unlock-all switch, scene options (outfit/version picker before replay), image viewer with pages, music room (KilnMusicRoom, kiln/music.json, unlock by moment or event), mods can add moments/tracks. Left: voice room, per-character gallery pages, replay with a camera/free-look, a Hub editor for options and tracks (JSON only), thumbnails from the Pictures tool need an image moment
- [~] 2026-11-25 G6 Inventory/shop: KilnItems kit done (item list, money, buy/sell, equipment and stats, usable items, shop and bag windows, shop/inventory event commands; 24 engine checks). Left: crafting, item editor in the Hub, icons and descriptions in the windows, item categories and sorting, gamepad focus tuning, per-item rarity and tags, party/multiple owners UI, never seen in a real window
- [~] 2026-11-25 G7 Time and people: KilnTime (clock, weekdays, months, phases, holidays, NPC schedules; KilnNPC schedule_id/schedule_map), KilnQuests (steps, rewards, journal window, quest command), KilnRelations (points, levels, gifts with tastes, once-a-day talk); all mirror into variables so conditions work; 66 engine checks. Left: Hub editors for time/quests/relations (JSON only), a clock HUD, time-of-day lighting, calendar window, quest markers on maps, relationship window, schedule entries that walk the NPC between maps instead of teleporting
- [~] 2026-11-25 G8 Text engine: KilnText kit done (variables, pronouns and agreeing verbs, nested if/elif/else with and/or/not, plurals, random picks, lint; events text and choices fill it in; 20 engine checks). Left: an editor for it (syntax colouring, preview with sample values, lint in the Problems panel), flag explorer, scene coverage, dead-branch finder, search by text, gender-aware translation tables, Story (.kdlg) lines
- [~] 2026-11-25 G9 Narrative: Story (.kdlg) variables are shared with the save (same name = same value, changes written back, `share_vars:false` opts out); Events tab has Variables and search (every switch/variable/item with where it is set and read, dead and unused names, find a line of text across events and Story); the Story map already linked maps/events/moments/dialogues. Left: edges for battle/shop/quest/cutscene commands, a graph of branches inside one Story file across files, coverage of which branches a playthrough reached
- [~] 2026-11-25 G4 Lip sync: KilnLipSync (texture swap or blend shape, driven by the voice bus loudness, written text, or an envelope from a WAV) and the VN kit switches speaking portraits to `<face>_half` / `<face>_open`. Left: viseme (A E I O U) shapes from audio, the Characters/Rig export has no mouth blend shapes yet, a Hub field to pick mouth pictures per cast member, scene player (KilnScenePlayer) does not call it
- [~] 2026-11-25 G16 Cutscene timeline: KilnCutscene (property/camera tracks with easing, animation, line (subtitle+voice, localised), audio, event and call tracks, skip to the end state, cutscene command; 12 engine checks). AnimationPlayer plus the dope sheet already cover node animation. Left: a visual timeline editor (JSON only), camera shake/cut helpers, a Pose track that blends two saved poses, scrubbing in the editor
- [ ] G1 Character creator depth (face morphs, fingers, layered clothing, accessories, textures, presets)
- [~] 2026-11-25 G2 Secondary motion: KilnJiggle (wobble node for 2D/3D parts with presets, and `chain()` that configures Godot spring bones on a skeleton; 11 engine checks). Left: the Characters/Rig export has no hair/chest/tail bones to put chains on (exports 17 bones), cloth simulation, collision spheres for the spring bones, jiggle in the Pose preview
- [ ] G3 Live2D and Spine runtimes
- [ ] G14 Gacha live-ops: banner schedules, shared pity, shop and purchase flow, websockets, TLS, admin UI
- [ ] G15 Mobile: Android export presets exist (Export > presets) and touch controls kit; signing/export/low-end performance still never tried on a real phone, and iOS needs a Mac. Nothing new this pass
- [ ] G10 Puzzle/board kit (grid, swaps, cascades, scoring)
- [~] 2026-11-25 G12 Mod loading: KilnMods (zip/pck packs from a mods folder, manifest with requires/order/script, data merged into items, battle, quests, relations, music, moments, cast and i18n, file replacement, manager window, disabled list; 19 engine checks). Left: Workshop (needs Steam), mod signing and a sandbox for mod scripts, a Fire option to build a mod template, hot enabling without restart
- [ ] G13 Platform: Steamworks, Patreon posting, store packaging beyond a zip, code signing
- [~] 2026-11-25 G17 Localisation at scale: PO/POT export and import next to CSV, extraction now includes kit data (items, quests, battle names, music, relations, time names) and Story (.kdlg) lines and names, per-language coverage line, kits and Story lines look up translations at run time (7 unit tests). Left: machine translation, XLIFF, per-line translator notes, a text-length check against the dialogue box, plural forms in PO, voice-over per language
- [~] 2026-11-25 G18 Picture pipeline: Moments tab > Pictures (optimise a copy with size/JPEG quality/opaque PNG to JPEG, gallery thumbnails for image moments, atlas packing with AtlasTexture .tres, batch import setting for a folder; 5 unit tests). Left: texture streaming and async loading in the kit, lossy WebP (the encoder here is lossless), a progress bar for big folders, atlas padding/extrusion, Basis/ASTC choices per platform
- [ ] Test notes 2026-11-25: in the full single-threaded ignored run, e2e_running_game_tree_and_properties_can_be_inspected_and_edited, e2e_saving_a_scene_keeps_script_exports_including_node_paths and e2e_library_send_to_game_button_writes_every_module_asset_into_the_game failed once and passed alone (order or load dependent, cause not found). panel_overflow still reports the Customize left panel 12 px too wide; monkey still has its harness-only popped-window crash; dump_presets and dump_sample_project are generators that need an environment variable, not tests.
- [~] 2026-11-25 Web export rebuilt (src/tabs/engine/web.rs, assets/web/): Fire tab > "Web export: page, website, hosting". Five intents (game page, framed page, full website, itch.io zip, embed), fit modes (fit window, fill, pixel perfect, fixed, width of the page) done by Kiln's own page code instead of Godot's adaptive resize (canvas resize policy forced to None, Kiln sizes the canvas with the device pixel ratio capped by the Sharpness setting), loading screen (bar/spinner, percent and MB), optional Play gate, fullscreen button, phone orientation hint, readable error panel (WebGL, threads/headers, network), background colour/gradient/picture, accent, light/dark text, site templates (landing page with hero/about/features/screenshots/links, framed page) that show the game in an iframe next to `play.html`, embed snippet, hosting files (itch zip, Netlify/Cloudflare _headers, GitHub .nojekyll, Vercel, Apache, nginx) and README-deploy.txt, estimated download size, a local test server with the right types and headers. Threads are off by default so the export works on any static host. Verified with a real export and headless Firefox screenshots at 1000x700 and 500x900 (the game keeps its shape, bars show the page background; landing page and gate screen render). Left: click-through testing of the Play gate/fullscreen/orientation on real phones, Safari/iOS quirks, service-worker (PWA) with the site templates (PWA only on the game page template), service-worker cache busting, compressed (.br/.gz) files, brotli, a live preview inside Kiln, WebGL1 fallback, a bundled font option
- [~] 2026-11-25 Reusable assets (src/tabs/engine/parts.rs core, parts_ui.rs dialogs; the engine already calls scene nodes "Parts", so this feature is named "saved assets" in the UI): save a scene or a script as a reusable asset (Scene menu, Library right-click on scenes and .gd files), choosing what is generic: untick nodes (an empty placeholder with the same name and position stays so scripts keep working, or the node is removed) and untick files (what points at them is cleared); warnings when a kept script uses a left-out node ($Model, %Model, "Model") or file; plugins the scripts use are recorded and switched on when another game adds it. Stored in the data folder (`engine/parts/<id>`), shown under Library > Saved, dragged into the scene tree or viewport (or "Add to this game"), copied to `shared/<name>/` with res:// paths rewritten and uids dropped. Update both ways: "Update the saved asset…" sends this game's changes back (version +1, previous version kept as a zip, history with the game's name and a note, left-out nodes stay placeholders) and "Update this game's copy…" pulls the library's version (files you did not touch update; files changed in both are kept unless you pick the library's, yours is saved as .mine). Tests: 17 unit tests, `e2e_a_scene_saved_as_an_asset_shows_in_the_library_and_comes_back_into_another_game`, `parts_dialog_screenshot`. Merging (src/tabs/engine/merge.rs): when a file changed in both the game and the library, Update this game's copy combines the three versions (the one the game got, the game's own, the library's): scenes node by node (properties, new and removed nodes, sub-resources, connections; the same setting changed on both sides keeps the game's and says so; placeholders you filled keep their children), other text line by line (clashing lines leave it as a conflict to pick); your old file is saved as .mine; the base version comes from the library history; sending improvements back is refused while the library is newer (update first). Left: dialog for a branch of a scene (whole scenes and scripts only), merging two edits of the very same setting or line, binary files and .tres sub-resource internals (taken whole), restoring an older version from the history zips, tags/search/preview picture in the Saved tab, sharing assets between machines (export/import a .kasset file), assets that depend on other saved assets, folders of scripts, C# and Ember (.kn) sources, never hand-tested


- [ ] Test note 2026-11-25: e2e_games_can_save_and_load_user_data_and_use_threads_timers_and_tweens timed out once in the full e2e run and passed alone (same kind of timing flake as the three listed above)
- [~] 2026-11-25 Performance pass ([[Perf]]): project walks moved off the UI thread (watch.rs watcher, bg.rs cache), file list no longer cut at 4,000 rows, thumbnails decoded in the background and refreshed on change, outside changes to assets/scenes/scripts picked up by themselves (the "reload the project" problem), new class_name scripts seen without a restart. Left: script checks before Play still block, engine start serialises import and host, 74 MB binary, slim export templates. Tests: watch.rs (3), bg.rs, e2e_files_changed_outside_kiln_show_up_by_themselves_without_a_hitch
- [~] 2026-11-25 Reference and docs (src/ember/docs.rs, src/tabs/engine/docs_ui.rs, assets/docs/): F1 / Help > Reference opens a searchable window with the Ember guide and language pages (assets/docs/ember.txt), event commands (generated from the editor table), every Kiln plugin function (read from `##` comments in assets/kit/*.gd; run tools/add_kit_docs.py to add more) and the whole Godot class reference (1,100 classes, packed from godot-src by tools/gen_godot_docs.py, CC BY 3.0). Hover on a name in the code editor shows signature plus a short description; Ctrl+click or F12 goes to your own definition or opens the reference page for engine and plugin names; `##` comments in your own scripts show on hover. Left: `##` comments for kits not yet covered (hub, ui, events, vn, scene_player, gacha, online, i18n, achievements, maps, npc, touch...), `///` comments in the C# style, hover for Ember-style names inside .kn before conversion is checked only for common cases, member search inside a class, a docs viewer test with clicks
- [~] 2026-11-25 Developer-experience audit ([[DevExperience]]): a real 3D game (OOTDream) opens, plays at 144 fps, walks with W, plays music and 3D sound and loads every asset; colours reach the screen unchanged; captured-mouse look works. Added KilnReport (crash and error reports for shipped games) and /report on the Kiln server. Open: Android/iOS on a real device, real gamepad/IME/clipboard checks, pipeline-compilation monitor, graphics presets, global undo, slim export template
- [~] 2026-11-25 Profiler shows shader pipeline compilations (chart, totals, a list of compiles after the first 3 s with frame time; counters from Godot's PIPELINE_COMPILATIONS monitors, also added to the host `stats`) and no longer mixes the editor host's numbers into a running game's charts. Project > Graphics: seven presets (Low, Medium, High, Ultra, Mobile, Web, Pixel art) over 30 settings with a diff table, detection of the current preset, apply, kiln/graphics.json. Plugin KilnGraphics: in-game quality choice that is remembered, warm_up/warm_up_scenes. Tests: profiler (3), graphics.rs (5), kit checks (7), e2e page test, OOTDream profiler assertion. Left: the debugger sends game monitors once a second (charts are 1 Hz in process mode), no per-scene cost estimate, no editor-side preview of a preset, WorldEnvironment settings (SSAO on/off, glow, tonemap) are not touched, presets are tuned by reading Godot's docs not by measuring on hardware

- [~] 2026-11-26 Restyle (forge_ui kit): Engine panels (Graphics, Web export, Reference, Hub plugins, Profiler, Stage settings/help, Pictures, Gacha/Online intros, Output, empty states everywhere, Customize) use the kit; the other 36 modules share the theme and got empty states, note callouts, switches in place of loose checkboxes, hover edge and section ticks, but their dense tool panels (Build, Rig2D, DAW, Dialogue, Rooms, ...) keep their layouts. Library bottom tab and the Code station list were not rebuilt. Needs a per-module hand pass if the owner wants slabs/bricks inside inspectors.
- [ ] 2026-11-26 Slimmer export templates (still open).
- [ ] Test note 2026-11-26: full single-threaded e2e run 104 pass, 1 fail: e2e_play_and_stop_many_times_leaves_no_engine_processes_behind counted 2 leftover engine children after the preceding tests; passes alone (28 s). Same family as the earlier ordering flakes. Library chips are now forge_ui::tab_chip (e2e library tests pass).
- [~] 2026-11-26 Site screenshots regenerated from the current build (`KILN_SHOT_SIZE=1600x900 KILN_SHOTS=dir cargo test --release --lib screenshot_every_module -- --ignored`, `KILN_SHOT_TABS=wall` for the home wall; webp via PIL into kiln-site/img). Still the old pictures: rig2d.webp and rig_stage.webp (no sample layered file ships with Kiln to rig for the shot).
- [ ] 2026-11-26 macOS: release.yml builds the app for macOS (kiln-macos-arm64), never run before today; no engine, no signing or notarisation.
- [~] 2026-11-26 Floating pages: Home/Ship/Settings/Story open as one resizable window over the last workspace (Stage, Code or Game); Esc or the close button returns. Not hand-tested; text_overlaps reports false overlaps between the window and the panels under it (the detector ignores layers), so the overlap tests call hub_ui/project_home directly.
- [~] 2026-11-26 Controller: Linux only (gilrs), tested with a simulated press through the game process and with the Xbox 360 pad listed by gilrs; no test with a human pressing a button.
- [ ] 2026-11-26 Floating Ship/Settings pages are excluded from the overlap and click-target checks in e2e_ui_meets_basic_usability_rules_on_every_screen (the detector also sees the Stage text under the window; the window's own close button is 14 px).
- [ ] 2026-11-30 lossless conversion: tests written, not run; a comment on a header line moves to its own line; a hand-written C#-like `const MaxHp` still becomes `MAX_HP` (only converted files carry `[KeepName]`)
- [~] 2026-11-26 Class database for the lint (`kiln_host.gd _api_class_info`) now lists every non-group property, not only editor ones (velocity, global_position, transform were reported as missing). Needs a hand check with the engine running once the GPU driver works again.

## 2026-11-27 Godot parity sweep (tracked on the Kiln board)

## 2026-11-27 Whole-board sweep (all cards, not released yet)
- [ ] None of the new screens has been used in the real window. QA is the owner's, from the board's Review column.
- [ ] Compatibility renderer is drawn with the Mobile renderer (no OpenGL in Kiln's display). An exported build can look different.
- [ ] Lightmap bake only tested up to its "needs a second UV set" error. No successful bake seen.
- [ ] GDExtension tested with a tiny test extension only, no third-party one (physics, Steam, audio).
- [ ] Export presets: file round trip tested byte for byte; a real export per platform was not run.
- [ ] Editor view parity (tools/view_parity.py) covers UI, shapes, materials, sky, glow, shadows. Not pixel-filtered sprites or LOD.
- [ ] Not tried with a running game: free camera, 2D/3D pick override, network, video memory, audio meters, clicked control pages.
- [ ] Not tried in the window: asset library download and install (API format checked, install paths unit-tested).
- [ ] Tile set changes on a .tres tile set saved as its own file are not undoable. Remote live sync does not push duplicate or sub-resource edits.
- [ ] Surface snap uses mesh faces only (not CSG or terrain) and can be slow on very dense meshes.
- [ ] KLN-1: H3 checked 2026-11-28 by headless screenshot (docs/designs/h3-built.png), click test and overlap check. Still untried in a real window: drag to pin, right-click pin/unpin.
- [ ] ember::csharp_check a_call_on_a_project_class_survives_the_round_trip... failed once in a full run, then passed alone 3 times and in the next full run: flaky.
## 2026-11-28 Solidness pass (partial: engine saving and Play only, from reading code)
- [ ] Not tried in the window: close warning with unsaved scene or script (Save, Don't save, Cancel), × on a script tab, Ctrl+S, Play after adding assets.
## 2026-11-28 Full audit
- [ ] Scene recovery tested on the real engine without a window; the Restore popup was not tried by hand.
- [ ] Engine logs "Parse Error: ." when opening a freshly made scene, also before this change (board card).

## 2026-11-28 QA sweep, batch 1
- No QA fix was tried by hand in the window.
- Cut playback: ffmpeg run not exercised end to end; heavy timelines may stutter.
- KLN-176: cause on the tester's PC not reproduced.
- KLN-110/123: cause found by reading code, not reproduced.
- Flaky: e2e_input_three_actions_by_keyboard_only in parallel runs.
- Drag and drop: not tried by hand (no GUI). Popped windows show a message instead of the chooser.
- QA batch 2 not tried in the window: presenter window on a second screen, transitions, tab overflow menu, Add a module cards, sprite card, jam calendar.
- Levels saved before the fix keep mirrored boxes.
- KLN-220 unclear: which pattern disappears inside modules?
- Database, Story and Projects changes not tried by hand in the window (Database grid and Story canvas have simulated-input tests). Godot/Unity once-only runtime not run in a game. Unity script not compiled.
- KLN-141/144/116 done for Story only.
- Known flaky: ember csharp_check round trip shares global name lists with parallel tests (failed once in about five parallel runs).
- Sound FX, Playtest fields, Brushes pad, Ref link paste, Animate end bar: not tried in the window.
- Projects UI (menus, windows, home strip) not seen on screen. Rig/engine instances in a project session reopen as one tab each.

## QA sweep, second half (2026-11-28)
- [ ] Nothing from the sweep was tried by hand in a real window; checks are unit tests, simulated input, headless layout checks and the windowless engine.
- [ ] Windows setup mode: logic tested on Linux; never run on a real Windows PC.
- [ ] Photo and Vector clipboard, recording in the Audio editor, and Scribe's font list and ruler were not exercised on a real screen.
- [ ] No spelling dictionary is installed on this laptop; Hunspell loading is tested with a made-up dictionary only.
- [ ] Vector: no boolean shape operations, gradients or text on a path. Paint: no lasso, transform or text. Audio Edit: mono, one track.
- [ ] Four older panel overflows remain in sample content (Story left, Jams right, Scenes both).
- [ ] e2e_input_three_actions_by_keyboard_only failed once in a full run, then passed 6 times.
- [ ] KLN-220 and KLN-221 are unclear and were not done. KLN-222/224 (C#) wait for the owner: [[CSharpResearch]]. KLN-225 is marked tentative.
- [ ] Full windowless engine run (2026-11-28): 129 pass; e2e_2d_gizmos_for_lights_rays_paths_and_notifiers and e2e_play_and_stop_many_times failed in the long run and passed 3/3 alone. Cause not found.

## 0.27.0: patterns, examples, C#
- [ ] Patterns inside modules not seen by eye; strength and canvas holes are untested by a person.
- [ ] First-start examples question not tried by hand.
- [ ] C#: nothing tried by hand; never run on a real Windows PC (Wine only). The in-app download of the SDK and checker was not run on Windows.
- [ ] C#: no breakpoints or step debugging.
- [ ] C#: exports are release only (no debug export, never web, no macOS).
- [ ] C#: new [Export] fields show in the Inspector only after Play builds the scripts and the scene is reopened.
- [ ] C#: the editor's find-in-project, outline and minimap symbols are not C#-aware; typing speed with a big project untested.
- [ ] Windows setup program never run on a Windows PC by us (a friend tested the Windows build).
- [ ] Forge/projects: not tried by hand. Forge's old start page (search, git pull/push per game, play from list) is gone from the app; git stays in the Projects module.
- [ ] Forge/projects: old start-page code remains for tests; move those tests to the gate and delete it.

## Saving into projects (0.28.0)

- [ ] Not tried by hand in any module; checked by tests of the shared save window.

- [~] The save window opens in the main window, also for a popped-out module. (2026-11-30: now opens in the popped-out window; compiles, not tried by hand)


- [ ] Kiln libraries (sound bank, studio takes, saved parts, rig assets, pose figures, brushes) still live in the Kiln data folder, shared between projects.


- [ ] Folder layout and the Folders list in Project settings not seen or tried by hand; the settings list has no layout check.

## Panel redesign (2026-11-29)
- [ ] Nothing in the redesign has been tried by hand: dragging keys and curve dots, bezier handles, the frame strip menus, drag and drop onto the new tree rows and Library, the narrow-window picked-key window.

## Texture numbers (2026-11-29)
- [ ] Renumbering is tested on hand-built data for each save format, not tried by hand. A module that later saves a texture number in a new place must be added there.

## Overnight audit (2026-11-29)
- [ ] Not tried by hand: every change from the audit. Checked by screenshots, random input and automated checks only.
- [ ] panel_overflow still reports Story (left, 6 px) and Jams (right, 4 px) with sample content; nothing visibly cut in screenshots.
- [ ] hostile_files prints many SILENT lines because the test keeps one session; damaged sound-bank entries inside a project may not warn. Check with a fresh session per case.
- [ ] Not audited by hand-like flows: dragging in Cut, Paint strokes, Model editing, rig setup.
- [ ] Why the engine sometimes freezes during its own start is unknown. Not reproduced in 800 plain starts (four at once for 600 of them). In the one capture the main thread was running, with only the version line printed.
- [ ] A slow but healthy first start that prints nothing for 60 s would be restarted. Not seen; raise boot_limit in engine.rs if it happens.

## Work stays in its project (2026-11-29)
- [ ] Not tried by hand: switching, reopening and recovery are covered by shell tests.
- [~] Second copies of a module are restored as copies after a switch (2026-11-30, compiles, not tried by hand)

## 0.29.0
- [ ] Not tried by hand before release. The Windows build was compiled but not run (not even under Wine) for this release.

## Pen and tests (2026-11-29)
- [ ] Paint pen pressure fix not tried with a real pen. Covered by tests of the event order and of a stroke that eases off.
- [ ] The monkey test is not repeatable for a given seed (it depends on timing and what ran before).
- [ ] 0.29.1: Windows build compiled but not run.

## 0.29.2
- [ ] The Ctrl+K crash was seen twice in random runs and could not be reproduced on demand; the fix removes the too-short scrollbar the error pointed to.
- [ ] Other lists that shrink to their results could hit the same egui crash; only the command search was seen doing it.
- [ ] Pen changes in Fonts and the Brushes pad not tried with a real pen.
- [ ] 0.29.2: Windows build compiled but not run.
- [ ] Unit tests stalled once at the 3D drag tests (each opens a graphics device) and were cut off after 5 minutes; 3 later runs passed in 5 s. Cause unknown.

## QA cards 238-290 (2026-11-29)
- [ ] Nothing tried by hand. Tests: unit, window and engine tests pass; four screens looked at in headless screenshots (home, add window, tab groups, Story node).
- [ ] Windows never run. The blank C# terminal and "checker stopped" (248, 249) are fixed by hiding console windows; that cause is inferred from the code, not reproduced.
- [ ] Attaching a new C# script to a node not tried with a C# build (258).
- [ ] GitHub sign-in window, import from a Git address, fetch and Update project not tried against a real remote (286, 287, 289). Code sign-in needs an OAuth app client id.
- [ ] One-button Windows/Linux export not run, including the template download (279).
- [ ] Auto-export on save covers Story, Paint, Pixel, Photo, Vector, Sound FX, Fonts, Shaders, Database, Texture mix, Wave, UI, Particles, Tiles, Model and Level. Not Rig, Rooms, Pose, Music, Audio Studio, Foley, Cut, Scenes, World, Generate, Patterns, Nodes (247). The six added last were compiled but never run inside a real game.
- [ ] Option C tried with the real engine only for one picture (headless import). Not tried with scenes, the Forge editor, or two computers.
- [ ] Module vault notes not updated for this sweep.

## AimCheck F1 to F21 (2026-11-29)
- [ ] Nothing tried by hand. Linux full run and Wine run pass. Headless screenshots looked at: arrange mode, Preferences, Rename window.
- [ ] F4: Windows tests run under Wine only. Never on a real Windows PC; the window was never opened there.
- [ ] F8: Model and Level bundles are still built on the screen thread.
- [ ] F6: Rig, Pose and Cut do not export on save (a one-time message says so).
- [ ] F17: only fixed font sizes under 10 raised. Computed sizes not checked.
- [ ] F18: only some long hints trimmed.
- [ ] F7: sign-in button not tried against real GitHub.
- [ ] F20: Windows DPAPI never run on real Windows. Without a password store (and on macOS) the key stays in the plain file.
- [ ] F5, F14, F19: Rename, volume/mute and moving groups not tried by hand.
- [ ] Module vault notes not updated for the F1 to F21 changes.

## Used-module marking and second hunt (2026-11-29)
- [ ] The second hunt did not look at: Forge, popups, screens with real work, anything by hand.

## AimCheck2 G fixes and "In this project" row (2026-11-29)
- [ ] Nothing tried by hand. Linux full run (1015) and Wine run (1014) pass. Headless screenshots checked: Home, top bar at 900/1100/1366, Paint, Model, Level, Assets, Particles, Scenes, Scribe, Rig, Sound FX, Notes, Audio editor, Settings.
- [ ] No automatic top bar overlap test was added.
- [ ] G14: module Undo buttons not moved; the File menu Undo/Redo sends the keys and was not tried in the real window.
- [ ] G15: background FBX and video reading not tried with real files. G16, G17 not tried on real Windows or with a locked keyring.
- [ ] G19: Rig toolbar still has its own style.
- [ ] G21: 179 greyed buttons still give no reason.
- [ ] Module vault notes not updated.

## Blender bake and cleanup (2026-11-30)
- [ ] Bake window not hand-tried or screenshot-checked; Cancel untested.
- [ ] Bake untested on Windows, on GPU (script uses CPU), and on Blender 5.2 LTS. No version check.
- [ ] No in-app Blender download with hash check; the button opens the official page.
- [ ] Cleanup: full test suite not run after dead-code removal and cargo fix; the test that creates `./\\` junk is not fixed.
- [ ] Housekeeping pass 2 (2026-11-30) is compile-checked only: no tests run, including the new tests/unit/util/tests.rs. (Split-build module crates all compile again.)

## Gap pass (2026-11-30, compile only)
- [ ] Blender scripts zip: updater and Windows setup download never run; each kiln-releases release must carry kiln-blender-scripts.zip ([[Release]]). The Linux release zip comes from tools/build_windows.sh.
- [ ] Not tried by hand, no tests run: own file kinds, open/import starting in the project, arrow keys on the Home wall.
- [ ] C# debug export: still needs debug export templates built into the C# download (tools/package_csharp.sh ships release only).
- [ ] Pose does not export on save (Rig and Cut do).

## Save to assets library (2026-11-30, compile only)
- [ ] Not tried by hand: export > Save to assets library (one file, sprite frames folder, Cut video render, Rig export), then check the Assets file in kiln/assets/.
- [ ] With no project open, exports use the system dialog, which has no library button.
- [ ] A file that pauses over 3 s while being written is added early, then replaced when it finishes.

## Redesign audit (2026-11-30, offscreen renders at 1440 and 1280)
- [ ] Ragged button grids: Vector align row, Particles look row.
- [ ] Rig empty screen: the drop hint, "No animation yet" and "Nothing open" boxes do not line up with their neighbours.
- [ ] The background pattern runs behind dense panels and empty screens and lowers contrast (it is a setting; decide the default).
- [ ] Story at 1280: the "starts at" value of a bool variable is cut off ("fal").
- [ ] Not looked at: engine screens with a project open, windows and popups, empty states at 1280, after-change renders of most modules.
- [ ] Button centring and even tab rows: run tools/test.sh full before publishing (layout tests may need new numbers).

