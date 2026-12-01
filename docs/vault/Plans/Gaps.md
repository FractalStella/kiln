# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Line numbers in [[GapTriage]] refer to the old file: match by the item text.

The user wants FULL coverage. Rule: whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, tick it and add the date. Never ship a step without listing what it left out. Status: `[ ]` open · `[x]` done · `[~]` partial. Step = the roadmap step that should close it ([[Engine]]).

## Untested by hand (built and compiled, never used with a real mouse/keyboard)

## Known Godot messages (Output)

## Lint parity with Godot
- [~] 2026-11-27 Windows engine: built with llvm-mingw (cross build, tools/build_engine_windows.sh, see Gotchas for the flags) and run under Wine 11.22: the host starts on Vulkan, answers commands, and the lint (8), script problems and play (4) end-to-end tests pass against it; the app builds as a Windows exe (`x86_64-pc-windows-gnullvm`, 66 MB). Not yet run on real Windows: the app window, the engine inside it, the engine-windows CI job (MSVC build) and install.ps1. macOS still has no engine patch.

## End-to-end suite status (2026-11-26, laptop)
- 2026-11-26 last full run with the final engine: 127 passed, 4 failed (the four above); unit suite 830 passed

## Generated scripts and lint

## R1 Projects (ProjMan port): left out
- [~] 2026-11-23 Template status + Download templates in Fire (never run: 1 GB); builds still use `godot` on PATH. Left: bundling


## R2 Engine host: left out
- [~] 2026-11-23 .github/workflows/release.yml builds the app on Linux/Windows/macOS (never run); engine job is a placeholder until the Godot patch is committed as a patch series. Left: Windows/macOS engine builds
- [~] 2026-11-23 install.sh copies Godot's LICENSE/COPYRIGHT/AUTHORS next to the engine. Left: engine not bundled in public downloads (170 MB), About screen credit list
- [~] 2026-11-23 Dialogs start inside the project; the Files panel rescans so assets appear. Left: one-click send, importers
- [~] 2026-11-23 Gamepad forwarded (gilrs -> host joy; button and trigger reach the game in the engine test). Touch already arrives as pointer. Left: IME/clipboard, mouse capture, rumble
- [~] 2026-11-23 Hot reload of .gd/.kn on save while playing (tested in the engine). Left: scenes and assets, the real project autoload order check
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
- [~] 2026-11-23 Ember type checker (ember/types.rs): wrong types in `var x: T = ...`, assignments, returns, arguments to your own functions, string/number operators, unknown members of known classes (warning); 3 tests incl. no false positives on all kit scripts. Left: arguments to engine methods, generics beyond the base type, flow typing (is/as narrowing), unions, inference through lambdas
- [~] 2026-11-23 Signature help done (line above the editor with the active parameter; also in the LSP). Left: no snippets beyond virtual methods, no fuzzy auto-import, scene-aware `$Node` types, enum members, inner-class members, `preload`ed class members, generic Array element methods beyond a short list
- [~] 2026-11-25 Editor: auto-close of brackets and quotes with type-over now works (test e2e_shell_code_editor_closes_brackets_and_quotes_and_types_over_them); comment toggle, duplicate/delete/move line and block indent already existed. Bracket match highlight done 2026-11-25 (brackets.rs; never seen by a person). Still missing: multi-cursor, code folding (egui TextEdit cannot hide a line range; needs a custom text widget), minimap, word wrap option, split editors, diff/merge view, blame, spell check, tab/space settings, themes, font size, drag text, undo grouping controls (uses the text box's own undo), code actions/quick fixes, organize imports, rename file updating references, move/extract method, call hierarchy, find implementations, rename updating signal connections in .tscn files
- [~] 2026-11-25 Debugger: conditional breakpoints work (right-click the gutter dot, amber when conditional; evaluated by the game at the stop; test e2e_conditional_breakpoint_stops_only_when_the_condition_is_true). Still missing: data/function breakpoints, hover values while paused (hover a variable in the editor; not covered by a test), watches while the game runs (evaluate while paused exists: type an expression in the Debugger), editing variables, expanding objects/arrays in the Variables list, break on errors toggle (breaks on all errors), pause button while running, hot reload of scripts while playing, step into engine code, multi-thread, remote debugging of exported builds, a profiler, performance monitors
- [~] 2026-11-23 `kiln-rs --lsp` stdio language server (diagnostics, completion, hover, definition, signature help, document symbols; tested with a scripted session; completion knows engine classes only by inheritance, not members, because the engine is not attached). Left: DAP server, test runner, task runner, code metrics, snippets manager, extensions, live share, AI assistant

## R5 General kits: left out
- [~] 2026-11-23 Done: KilnPath (A* grid pathfinding, blocks from tile collisions) and KilnNPC (route, wander, walk-to; engine-tested). Left: Y-sort/layers helpers, animated player sprites, side-view mode, the map editor/importer: no map editor or importer inside the Engine (use the Tiles module's "Godot scene" export, then add KilnSpawn/KilnWarp/KilnEvent nodes by hand); no Y-sort/layers helpers, no pathfinding/NPC movement, no animated player sprites, no top-down vs side-view switch, no tile-based collision authoring beyond the Tiles "solid" flag
- [~] 2026-11-23 Saves: encryption (key), checksum with corrupt signal, profiles, slot screen (KilnUI.open_slots) done and tested; cloud sync was R7. Left: per-slot screenshot override from Kiln, autosave triggers other than the Autosave command
- [~] 2026-11-23 Achievements (KilnAchievements + Hub > Goals: variable/switch/item/gallery count/completion conditions, all/any, toast, tested). Left: Steam achievements export, completion % per tag, unlock rules beyond events
- [~] 2026-11-23 Hot reload of scripts while playing (R13). Left: Anvil for module saves (scenes, art, audio) into the running game
- [~] 2026-11-23 Every module Save/Folder dialog now starts inside the open game project (fd.rs). Left: true one-click Send to project buttons per module
- [~] 2026-11-23 KilnTouch (virtual stick + buttons that press input actions, safe-area helper; simulated-touch tests). Left: never tried on a real phone, safe area only reads margins

## R6 3D: left out
- [~] 2026-11-23 Export: animated GLB/VRM from pose keyframes (one rotation channel per bone + hips translation, linear; loads in the engine; Pose tab > Animation). Left: current-pose export, easing curves, baked per-frame sampling, no , single material colours (no textures), no LODs, no collision, no VRM expressions/lookAt/spring bones/first-person meta, VRM licence fields are fixed placeholders, 17 bones only (no fingers/toes/jaw/eyes), no FBX export, no bake-to-Model button (open the GLB in Model)

## R7 Add-ons: left out
- [~] 2026-11-23 VN: NVL mode, choice timers and .ogv/.webm video backgrounds done (engine-tested) and in the event editor (VN commands were missing there too, now added). Left: sprite animation presets beyond move/fade/shake, no Live2D/Spine, text speed per character, save thumbnails of the VN layer stack in the hub UI
- [~] 2026-11-23 Online: leaderboards, friends, password change, admin password reset + stats (KILN_ADMIN_TOKEN), data export and account delete added (server test + client checks against the real server). Left: websockets (polling relay), email password reset, anti-cheat, TLS (reverse proxy), in-memory rooms lost on restart, basic rate limiting, admin UI (API only)
- [~] 2026-11-23 Localisation: extraction now also covers cast names/expressions, moment titles, goals, gacha names; plural rules (CLDR for en/fr/ja/ru/pl/cs/ar...) with tn(), RTL via locale, per-language fallback fonts (_fonts.json), pseudo-language (all engine-tested). Left: UI strings of your own scenes, .kdlg, scenes' Label text, gender rules, machine translation (needs an outside service), a font picker UI
- [~] 2026-11-23 Store builds: store art checks (Steam capsule/hero/logo and itch cover sizes), build history viewer, Upload to Steam via steamcmd (never run against Steam). Left: code signing, notarisation, installers, DRM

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

## Roadmap steps not started
Every item above is assigned to R8–R17 in [[Engine]] ("Roadmap 2"). Items below are not in a section above:
- [~] 2026-11-23 EULA.md draft (needs a lawyer), third-party notices regenerated (Godot icons credited), USER_GUIDE Engine section, `tools/package.sh` Linux archive with install script, crash logs already existed. Left: Windows/macOS installers (CI placeholder), website Engine page + release, legal review
- [~] 2026-11-23 Linux and Web exports verified with generated presets; Windows, macOS, Android presets exist but never exported. Left: Android keystore/signing, mac notarisation

## Done (move finished items here with a date)
- [~] 2026-11-24 Night dogfood + E2E (owner asleep): Plans/Dogfood.md (26 hiccups, 23 fixed). Still open: (1) [done] Fonts offers its font to the Library (checked 2026-11-25, dogfood asserts it); (2) close-template reuse links on Linux/macOS only, Windows still downloads 1 GB; (3) [done] accessibility audit of every tab reports 0 unnamed widgets (2026-11-25); (4) modules not exercised by code or E2E: Animate, Rig, Pose, Cut, Scenes, Fonts, Rooms, Playtest, Board, Notes, Mind, Database, Scribe, Present, Jams, Projects; (5) ClunkAudit still open: P1-6 resize stretch, P1-7 idle flag, P1-9 request ids (needs a kiln_host.cpp change and a godot-src rebuild), P1-5b/c buffer reuse and shared image; P0-2 failure toasts are done; (6) the big UI redesign (Plans/Redesign.md) is the owner's call; (7) Game pane is small beside the Scene view while playing (Maximise on play is off by default); (8) [done] the station Save is now "Save changes".
- [~] 2026-11-24 Input audit (Plans/Dogfood.md rows 43-54). Open: (1) popped-out game window (real second viewport: Esc, focus, keys, mouse) and the cursor lock for captured-mouse games cannot be tested windowless; (2) pause/step keys (F7/F8, rebindable) stay Kiln's while the game has the keyboard, so a game cannot use them: design decision; (3) clipboard keys (Ctrl+C/X/V become egui Copy/Cut/Paste events, not key events) and IME composition do not reach the game; (4) physical key position is correct for every layout only with the rebuilt engine (old engines treat it as the typed key); (5) the runtime Select/Move/Rotate/Scale tools (`play_pick`, `play_xdrag`) ignore the stretch scale and the letterbox margin, so they are inexact in stretched games; (6) Stage viewport keys (Q/W/E/R, F) are hover-based, not focus-based: fine, but no test drives them inside the Shell; (7) returning to the Stage while a game runs gives the keyboard back to the pane (reset in `game_input_guard`): no test.


## Game in its own process (2026-11-24)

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
- [~] 2026-11-25 G2 Secondary motion: KilnJiggle (wobble node for 2D/3D parts with presets, and `chain()` that configures Godot spring bones on a skeleton; 11 engine checks). Left: the Characters/Rig export has no hair/chest/tail bones to put chains on (exports 17 bones), cloth simulation, collision spheres for the spring bones, jiggle in the Pose preview
- [~] 2026-11-25 G12 Mod loading: KilnMods (zip/pck packs from a mods folder, manifest with requires/order/script, data merged into items, battle, quests, relations, music, moments, cast and i18n, file replacement, manager window, disabled list; 19 engine checks). Left: Workshop (needs Steam), mod signing and a sandbox for mod scripts, a Fire option to build a mod template, hot enabling without restart
- [~] 2026-11-25 G17 Localisation at scale: PO/POT export and import next to CSV, extraction now includes kit data (items, quests, battle names, music, relations, time names) and Story (.kdlg) lines and names, per-language coverage line, kits and Story lines look up translations at run time (7 unit tests). Left: machine translation, XLIFF, per-line translator notes, a text-length check against the dialogue box, plural forms in PO, voice-over per language
- [~] 2026-11-25 G18 Picture pipeline: Moments tab > Pictures (optimise a copy with size/JPEG quality/opaque PNG to JPEG, gallery thumbnails for image moments, atlas packing with AtlasTexture .tres, batch import setting for a folder; 5 unit tests). Left: texture streaming and async loading in the kit, lossy WebP (the encoder here is lossless), a progress bar for big folders, atlas padding/extrusion, Basis/ASTC choices per platform
- [~] 2026-11-25 Web export rebuilt (src/tabs/engine/web.rs, assets/web/): Fire tab > "Web export: page, website, hosting". Five intents (game page, framed page, full website, itch.io zip, embed), fit modes (fit window, fill, pixel perfect, fixed, width of the page) done by Kiln's own page code instead of Godot's adaptive resize (canvas resize policy forced to None, Kiln sizes the canvas with the device pixel ratio capped by the Sharpness setting), loading screen (bar/spinner, percent and MB), optional Play gate, fullscreen button, phone orientation hint, readable error panel (WebGL, threads/headers, network), background colour/gradient/picture, accent, light/dark text, site templates (landing page with hero/about/features/screenshots/links, framed page) that show the game in an iframe next to `play.html`, embed snippet, hosting files (itch zip, Netlify/Cloudflare _headers, GitHub .nojekyll, Vercel, Apache, nginx) and README-deploy.txt, estimated download size, a local test server with the right types and headers. Threads are off by default so the export works on any static host. Verified with a real export and headless Firefox screenshots at 1000x700 and 500x900 (the game keeps its shape, bars show the page background; landing page and gate screen render). Left: click-through testing of the Play gate/fullscreen/orientation on real phones, Safari/iOS quirks, service-worker (PWA) with the site templates (PWA only on the game page template), service-worker cache busting, compressed (.br/.gz) files, brotli, a live preview inside Kiln, WebGL1 fallback, a bundled font option
- [~] 2026-11-25 Reusable assets (src/tabs/engine/parts.rs core, parts_ui.rs dialogs; the engine already calls scene nodes "Parts", so this feature is named "saved assets" in the UI): save a scene or a script as a reusable asset (Scene menu, Library right-click on scenes and .gd files), choosing what is generic: untick nodes (an empty placeholder with the same name and position stays so scripts keep working, or the node is removed) and untick files (what points at them is cleared); warnings when a kept script uses a left-out node ($Model, %Model, "Model") or file; plugins the scripts use are recorded and switched on when another game adds it. Stored in the data folder (`engine/parts/<id>`), shown under Library > Saved, dragged into the scene tree or viewport (or "Add to this game"), copied to `shared/<name>/` with res:// paths rewritten and uids dropped. Update both ways: "Update the saved asset…" sends this game's changes back (version +1, previous version kept as a zip, history with the game's name and a note, left-out nodes stay placeholders) and "Update this game's copy…" pulls the library's version (files you did not touch update; files changed in both are kept unless you pick the library's, yours is saved as .mine). Tests: 17 unit tests, `e2e_a_scene_saved_as_an_asset_shows_in_the_library_and_comes_back_into_another_game`, `parts_dialog_screenshot`. Merging (src/tabs/engine/merge.rs): when a file changed in both the game and the library, Update this game's copy combines the three versions (the one the game got, the game's own, the library's): scenes node by node (properties, new and removed nodes, sub-resources, connections; the same setting changed on both sides keeps the game's and says so; placeholders you filled keep their children), other text line by line (clashing lines leave it as a conflict to pick); your old file is saved as .mine; the base version comes from the library history; sending improvements back is refused while the library is newer (update first). Left: dialog for a branch of a scene (whole scenes and scripts only), merging two edits of the very same setting or line, binary files and .tres sub-resource internals (taken whole), restoring an older version from the history zips, tags/search/preview picture in the Saved tab, sharing assets between machines (export/import a .kasset file), assets that depend on other saved assets, folders of scripts, C# and Ember (.kn) sources, never hand-tested


- [~] 2026-11-25 Performance pass ([[Perf]]): project walks moved off the UI thread (watch.rs watcher, bg.rs cache), file list no longer cut at 4,000 rows, thumbnails decoded in the background and refreshed on change, outside changes to assets/scenes/scripts picked up by themselves (the "reload the project" problem), new class_name scripts seen without a restart. Left: script checks before Play still block, engine start serialises import and host, 74 MB binary, slim export templates. Tests: watch.rs (3), bg.rs, e2e_files_changed_outside_kiln_show_up_by_themselves_without_a_hitch
- [~] 2026-11-25 Reference and docs (src/ember/docs.rs, src/tabs/engine/docs_ui.rs, assets/docs/): F1 / Help > Reference opens a searchable window with the Ember guide and language pages (assets/docs/ember.txt), event commands (generated from the editor table), every Kiln plugin function (read from `##` comments in assets/kit/*.gd; run tools/add_kit_docs.py to add more) and the whole Godot class reference (1,100 classes, packed from godot-src by tools/gen_godot_docs.py, CC BY 3.0). Hover on a name in the code editor shows signature plus a short description; Ctrl+click or F12 goes to your own definition or opens the reference page for engine and plugin names; `##` comments in your own scripts show on hover. Left: `##` comments for kits not yet covered (hub, ui, events, vn, scene_player, gacha, online, i18n, achievements, maps, npc, touch...), `///` comments in the C# style, hover for Ember-style names inside .kn before conversion is checked only for common cases, member search inside a class, a docs viewer test with clicks
- [~] 2026-11-25 Developer-experience audit ([[DevExperience]]): a real 3D game (OOTDream) opens, plays at 144 fps, walks with W, plays music and 3D sound and loads every asset; colours reach the screen unchanged; captured-mouse look works. Added KilnReport (crash and error reports for shipped games) and /report on the Kiln server. Open: Android/iOS on a real device, real gamepad/IME/clipboard checks, pipeline-compilation monitor, graphics presets, global undo, slim export template
- [~] 2026-11-25 Profiler shows shader pipeline compilations (chart, totals, a list of compiles after the first 3 s with frame time; counters from Godot's PIPELINE_COMPILATIONS monitors, also added to the host `stats`) and no longer mixes the editor host's numbers into a running game's charts. Project > Graphics: seven presets (Low, Medium, High, Ultra, Mobile, Web, Pixel art) over 30 settings with a diff table, detection of the current preset, apply, kiln/graphics.json. Plugin KilnGraphics: in-game quality choice that is remembered, warm_up/warm_up_scenes. Tests: profiler (3), graphics.rs (5), kit checks (7), e2e page test, OOTDream profiler assertion. Left: the debugger sends game monitors once a second (charts are 1 Hz in process mode), no per-scene cost estimate, no editor-side preview of a preset, WorldEnvironment settings (SSAO on/off, glow, tonemap) are not touched, presets are tuned by reading Godot's docs not by measuring on hardware

- [~] 2026-11-26 Restyle (forge_ui kit): Engine panels (Graphics, Web export, Reference, Hub plugins, Profiler, Stage settings/help, Pictures, Gacha/Online intros, Output, empty states everywhere, Customize) use the kit; the other 36 modules share the theme and got empty states, note callouts, switches in place of loose checkboxes, hover edge and section ticks, but their dense tool panels (Build, Rig2D, DAW, Dialogue, Rooms, ...) keep their layouts. Library bottom tab and the Code station list were not rebuilt. Needs a per-module hand pass if the owner wants slabs/bricks inside inspectors.
- [~] 2026-11-26 Site screenshots regenerated from the current build (`KILN_SHOT_SIZE=1600x900 KILN_SHOTS=dir cargo test --release --lib screenshot_every_module -- --ignored`, `KILN_SHOT_TABS=wall` for the home wall; webp via PIL into kiln-site/img). Still the old pictures: rig2d.webp and rig_stage.webp (no sample layered file ships with Kiln to rig for the shot).
- [~] 2026-11-26 Floating pages: Home/Ship/Settings/Story open as one resizable window over the last workspace (Stage, Code or Game); Esc or the close button returns. Not hand-tested; text_overlaps reports false overlaps between the window and the panels under it (the detector ignores layers), so the overlap tests call hub_ui/project_home directly.

## 2026-11-27 Godot parity sweep (tracked on the Kiln board)

## 2026-11-27 Whole-board sweep (all cards, not released yet)
## 2026-11-28 Solidness pass (partial: engine saving and Play only, from reading code)
## 2026-11-28 Full audit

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

## 0.27.0: patterns, examples, C#

## Saving into projects (0.28.0)







## Panel redesign (2026-11-29)

## Texture numbers (2026-11-29)

## Overnight audit (2026-11-29)

## Work stays in its project (2026-11-29)

## 0.29.0

## Pen and tests (2026-11-29)

## 0.29.2

## QA cards 238-290 (2026-11-29)

## AimCheck F1 to F21 (2026-11-29)

## Used-module marking and second hunt (2026-11-29)

## AimCheck2 G fixes and "In this project" row (2026-11-29)

## Blender bake and cleanup (2026-11-30)

## Gap pass (2026-11-30, compile only)

## Save to assets library (2026-11-30, compile only)

## Redesign audit (2026-11-30, offscreen renders at 1440 and 1280)

