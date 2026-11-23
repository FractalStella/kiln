# Gaps: everything not done yet (full coverage tracker)

The user wants FULL coverage. Rule: whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, tick it and add the date. Never ship a step without listing what it left out. Status: `[ ]` open · `[x]` done · `[~]` partial. Step = the roadmap step that should close it ([[Engine]]).

## Untested by hand (built and compiled, never used with a real mouse/keyboard)
- [ ] R1 Projects: every button (commit, history, clone, pull, push, publish, branches, issues, tasks, build, itch, zip, Steam, new project)
- [ ] R2/R3 Engine tab: mouse/keyboard in the view, gizmo drags, Play, tree drag-drop, dialogs, typing in the inspector
- [ ] Engine audio in Play (sound output never listened to; the Audio panel edits buses but plays nothing)
- [ ] Automated tests: Hub tabs draw-smoke, studio/hub/icon/crash unit tests exist (R8); still none for projects/* buttons, Engine panels with a live host, IDE editor typing

## R1 Projects (ProjMan port): left out
- [x] 2026-11-23 Merge / rebase / conflict UI (Git tools > Merge; pull now merges and reports conflicts) [untested by hand]
- [x] 2026-11-23 SSH remotes (ssh-agent, then ~/.ssh ed25519/ecdsa/rsa keys without passphrase) [untested against a real server; passphrase-protected keys not supported]
- [~] 2026-11-23 Device-flow login built (needs your own OAuth app client id; parsing unit-tested, never run against GitHub); token file is chmod 600 but not in an OS keyring
- [x] 2026-11-23 Per-file staging, diff viewer, discard, stash, amend, revert, tags, branch delete/rename (vcs.rs, tested on temp repos)
- [x] 2026-11-23 Create issue/PR, comment, review, close (request building unit-tested; never sent to GitHub)
- [x] 2026-11-23 .gitignore (Godot, Rust, Python, Node, Unity, Web) and licence (MIT, CC0, Proprietary) templates; not offered in the New project form yet
- [x] 2026-11-23 steamcmd download button (Git tools > Setup); the Release page upload still looks for steamcmd on PATH [untested]
- [~] 2026-11-23 Template status + Download templates in Fire (never run: 1 GB); builds still use `godot` on PATH. Left: bundling
- [ ] DLsite/Fanza packaging beyond a zip (no mosaic/censor builds, no store metadata)
- [ ] Patreon posting through its API (only copy-to-clipboard draft)
- [~] 2026-11-23 Per-project editor command saved (Git tools > Setup, Open now); the main Open button does not use it yet
- [ ] Windows/macOS: builds untested (Open uses xdg-open/explorer/open; butler download URLs for mac/windows untested)
- [ ] The old Python ProjMan is still installed (retire after hand-testing)

- [ ] R9 leftovers: Patreon posting (needs a creator OAuth app: not possible without your credentials), cherry-pick, interactive rebase, submodules, LFS, blame, side-by-side diff, passphrase ssh keys, OS keyring, ProjMan retirement (your call), Windows/macOS untested

## R2 Engine host: left out
- [~] 2026-11-23 .github/workflows/release.yml builds the app on Linux/Windows/macOS (never run); engine job is a placeholder until the Godot patch is committed as a patch series. Left: Windows/macOS engine builds
- [ ] C# (.NET) build (module_mono_enabled=no); web export of C# is not in Godot yet
- [~] 2026-11-23 install.sh copies Godot's LICENSE/COPYRIGHT/AUTHORS next to the engine. Left: engine not bundled in public downloads (170 MB), About screen credit list
- [~] 2026-11-23 Dialogs start inside the project; the Files panel rescans so assets appear. Left: one-click send, importers
- [x] 2026-11-23 A game that calls change_scene no longer escapes the Play view (Play uses the real root scene, autoloads reload per Play)
- [ ] Multiple windows, popups, OS dialogs from the game
- [~] 2026-11-23 Gamepad forwarded (gilrs -> host joy; button and trigger reach the game in the engine test). Touch already arrives as pointer. Left: IME/clipboard, mouse capture, rumble
- [~] 2026-11-23 Hot reload of .gd/.kn on save while playing (tested in the engine). Left: scenes and assets, the real project autoload order check
- [ ] Switching project needs an engine restart (by design)
- [x] 2026-11-23 Crash recovery: host auto-restarts up to 3 times with backoff and reopens the scene (R8)
- [ ] Vulkan-only (no GL fallback) on machines without Vulkan; headless test on other GPUs untested
- [~] 2026-11-23 Fire: Add export preset (Windows, Linux, macOS, Web, Android; Linux + Web verified by a real export), template status + Download templates (never run for real: 1 GB). Left: Android keystore/signing, macOS notarisation, icons per platform, preset options editor

## R3 Editor panels: left out
- [~] 2026-11-23 Done: rotate/scale gizmos 2D+3D, snapping, local/global axes, box select, multi-select (Ctrl-click, move/rotate/scale together), group (xform_test.sh, 15 checks). Left: grid drawing/guides/rulers, shared pivot for multi rotate/scale, multi-select in the Inspector (edits only the primary)
- [~] 2026-11-23 Done: copy/paste (Ctrl+C/V), duplicate (Ctrl+D), delete, group (Ctrl+G, several undo steps), tree filter. Left: make root, editable children, inherited scenes (done: tabs strip, switching saves)
- [~] 2026-11-23 Files drag onto tree rows (scenes/models instance, images add sprites). Left: drop into the viewport at the cursor, drag nodes in the viewport to reparent
- [ ] Control layout tools: anchor presets, container sizing flags, theme editor
- [~] 2026-11-23 Done: Tiles panel (make a tile set from a sheet, palette, paint/erase in the view with undo) and Frames panel (sprite sheet to animation, fps/loop/play). Left: terrains/autotiles, multiple atlas sources, tile collision/physics layers, scene tiles, SpriteFrames from separate images, frame reorder, polygon/collision shape editing, Skeleton2D/bones, particles editor, navigation
- [ ] 3D: mesh/material editor, VisualShader and shader graph editors, skeleton/bones, light/probe baking, preview lights/sun toggles, camera preview, multi-view, GridMap, CSG, navigation
- [ ] Animation: AnimationTree/state machine, easing/curve editor, method/audio/bezier tracks, onion skin, copy keys (only value-track keys)
- [~] 2026-11-23 Done: NodePath picker (relative paths), file picker for resources, Array/Dictionary/Packed arrays as editable text. Left: structured array/dict editors, resource save/load as file, flags/layers editors, unit sliders, undo for sub-resource edits
- [ ] Node tab: signal connect dialog with method picker/arguments, group manager
- [~] 2026-11-23 Hub > Project tab: Input actions (keys; verified loading in the engine), Autoloads, Layer names (tests). Left (R11): full settings tree, plugins, export presets editor, import dock; pad/mouse input events can be kept but not edited
- [x] 2026-11-23 Script editor: syntax highlighting, autocomplete, lint, go-to-definition, find/replace, breakpoints, stepping done in R4. Left: documentation browser/help
- [~] 2026-11-23 Debugger: breakpoints, stack, variables, stepping done (R4). Left: profiler, monitors, network profiler, live edit of the running scene, remote scene editing
- [ ] Editor settings, themes, shortcut editor, layouts, command palette inside the engine
- [~] 2026-11-23 Version control: Source control tab + Projects > Git tools (full git). Left: undo for file operations
- [~] 2026-11-23 Audio panel (buses, volume, mute/solo, effects, save layout; tested in engine). Translation editing = Hub > Text. Left: sound preview, bus routing UI, per-effect parameters
- [ ] 2D/3D editors do not draw Godot's own gizmos (lights, cameras, colliders, paths)
- [ ] Look: heat = state, Fire gauge, sci-fi HUD (design direction) not applied to the Engine tab yet

- [~] Identity (user 2026-11-23): Kiln keeps its own forge look; Godot is hidden. Done: engine starts by itself (no Start button), Engine-tab wording has no Godot, familiar icons + folder colours kept. Still to do (R10): Kiln-styled toolbar polish, fire gauge/heat states, rename remaining engine-log Godot banner in Output, project picker without project.godot wording, Play/Pause/Stop icons

## R4 Language + IDE: left out
- [ ] Never used by hand: typing in the editor (completion popup, auto-indent, key shortcuts), gutter clicks, breakpoints with a real play session in Kiln, rename/refs dialogs, find in files, Source control tab, Convert/Format buttons (compiled and screenshot-checked only; the language, lint/complete/refs and the debugger protocol have unit/live tests)
- [ ] Language: properties with get/set, generics beyond collections, general `for` loops, block lambdas in GDScript-like files, string formats other than `%s`, operator overloading, `async` methods, events/delegates beyond signals, `ref/out`, attributes beyond Export/Tool/GlobalClass/Signal/Onready, `Key.*`/`MouseButton.*` are the only enum prefixes translated (others become UPPER_SNAKE guesses), name mapping is heuristic (a user member named like an API member can clash)
- [ ] The "two syntaxes interchangeably" promise: converting loses `:=` inference and `-> void` on round trips, trailing multi-line expression layout, and some comments inside expressions
- [~] 2026-11-23 Ember type checker (ember/types.rs): wrong types in `var x: T = ...`, assignments, returns, arguments to your own functions, string/number operators, unknown members of known classes (warning); 3 tests incl. no false positives on all kit scripts. Left: arguments to engine methods, generics beyond the base type, flow typing (is/as narrowing), unions, inference through lambdas
- [~] 2026-11-23 Signature help done (line above the editor with the active parameter; also in the LSP). Left: no snippets beyond virtual methods, no fuzzy auto-import, scene-aware `$Node` types, enum members, inner-class members, `preload`ed class members, generic Array element methods beyond a short list
- [ ] Editor: multi-cursor, bracket matching and auto-close, code folding, minimap, word wrap option, split editors, diff/merge view, blame, spell check, tab/space settings, themes, font size, drag text, undo grouping controls (uses the text box's own undo), code actions/quick fixes, organize imports, rename file updating references, move/extract method, call hierarchy, find implementations, rename updating signal connections in .tscn files
- [ ] Debugger: conditional/data/function breakpoints, watch expressions and evaluate, hover values, editing variables, expanding objects/arrays in the Variables list, break on errors toggle (breaks on all errors), pause button while running, hot reload of scripts while playing, step into engine code, multi-thread, remote debugging of exported builds, a profiler, performance monitors
- [x] 2026-11-23 Per-file staging, diff, discard, branches, merge: Projects > Git tools (R9)
- [~] 2026-11-23 `kiln-rs --lsp` stdio language server (diagnostics, completion, hover, definition, signature help, document symbols; tested with a scripted session; completion knows engine classes only by inheritance, not members, because the engine is not attached). Left: DAP server, test runner, task runner, code metrics, snippets manager, extensions, live share, AI assistant
- [ ] Ember for C# runtime users: Kiln compiles to GDScript only; real C# (.NET) projects are not supported

## R5 General kits: left out
- [ ] Never used by hand: the Kits & Hub window (every tab), installing kits into a real project, Fire on a real export preset, KilnUI with a real mouse/keyboard/gamepad, gallery, KilnPlayer movement and warps (the runtime logic has 23 in-engine checks; UI/screens were screenshot-checked only for Events)
- [~] 2026-11-23 Done: KilnPath (A* grid pathfinding, blocks from tile collisions) and KilnNPC (route, wander, walk-to; engine-tested). Left: Y-sort/layers helpers, animated player sprites, side-view mode, the map editor/importer: no map editor or importer inside the Engine (use the Tiles module's "Godot scene" export, then add KilnSpawn/KilnWarp/KilnEvent nodes by hand); no Y-sort/layers helpers, no pathfinding/NPC movement, no animated player sprites, no top-down vs side-view switch, no tile-based collision authoring beyond the Tiles "solid" flag
- [ ] Events: no editor preview/run-in-place, no undo inside the event editor, no copy/paste of commands between events, no variables list/autocomplete of known switches/items, no move-route/NPC movement commands, no battle/shop/inventory UI commands, no parallel-process scheduling beyond a per-frame loop, no timers, no screen tint/weather/picture commands, no choice conditions editor beyond one condition, no Expression/script command (use "Call a method")
- [ ] Dialogue UI: voice playback/rollback/translation were R7; settings screen done (KilnUI.open_settings: speeds, volumes, skip unread, fullscreen, language). Left: voice blips, ruby/furigana, text-box skins/themes editor (language) switching of lines
- [~] 2026-11-23 Saves: encryption (key), checksum with corrupt signal, profiles, slot screen (KilnUI.open_slots) done and tested; cloud sync was R7. Left: per-slot screenshot override from Kiln, autosave triggers other than the Autosave command
- [ ] Hub: gallery is basic (grid, tag filter, replay) - no music room, voice room, scene replay with outfit choice, locked silhouettes from thumbnails, or unlock-all for patrons; no character creator, no relationship/stat tracking, no schedules, no wardrobe; cast portraits are static images (no Rig/Model integration, no lip-sync)
- [x] 2026-11-23 Fire store packaging (zip, itch, Steam files + upload, uncensored patch, per-language builds, changelog, history) done in R7/R16. Left: tier gating at run time, references to removed files are not rewritten
- [~] 2026-11-23 Achievements (KilnAchievements + Hub > Goals: variable/switch/item/gallery count/completion conditions, all/any, toast, tested). Left: Steam achievements export, completion % per tag, unlock rules beyond events
- [ ] Flow: Story (.kdlg) integration is a one-way "play this dialogue" command; no shared variables between Story and KilnSave except through function callbacks; no flow graph overview of events/moments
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
- [ ] W1 Viewport habits: RMB-held freelook + WASD fly, Alt+LMB orbit, MMB pan, Q/W/E/R/T tool keys (1-4 remap must be reverted), ortho toggle + view cube + numpad views, shading modes, 3D floor grid + 2D grid/rulers/guides, 3D selection outline, vertex snap, drop to floor, camera bookmarks, camera latency measurement and idle repaint (currently a constant 16 ms repaint)
- [ ] W2 Stage chrome: Library redesign (full height, thumbnails, grid, preview, type chips), New scene button + Ctrl+N, Create menu with primitives, floating cards + workspaces + maximise panel, Stage actions in the Ctrl+K palette, undo history, reset to default per property, leftover Godot words in UI text
- [ ] W3 Parts catalog (Kinds table), per-Kind Traits cards, Kiln icon set replacing the Godot atlas, tree rows without class names, lock/solo, multi-select inspector edit
- [ ] W4 Cast/Moments/Maps as Library shelves with drag into scenes, heat on tree/Library/Traits rows, Fire gauge in the Stage header
- [ ] W5 Scene view + Game view, pause/step/frame advance, resolution picker, stats overlay, play in window, live edit of the running scene, console filters
- [ ] W6 Editors by daily use: dope sheet + curves + record mode, collision/polygon editing, terrains, material editor, anchors/containers, state machines (see R11 lines above)
- [ ] W7 Editor settings, shortcut editor, themes, docs browser, welcome hub
- [~] 2026-11-23 W1 done and tested windowless (stage_view_test 7 checks, nav/grid2d/stage_keys unit tests, Stage screenshot): RMB freelook + WASD fly + speed wheel, Alt orbit, MMB pan, dolly through pivot, Q/W/E/R/Y/Z keys, Ctrl flips snap, view cube + Persp/Ortho + digit views, View menu (grid, gizmos, 5 shading modes, scene sky, look through camera, saved views), 3D grid + outline + gizmos, 2D grid + rulers + guides + gizmos, drop to floor, idle host throttle. Left: vertex snap, T rect tool, guide snapping/moving/saving, saved views not stored in the project, freelook inertia, corner camera preview, stats overlay, camera latency never measured, nothing hand-tested (Handtest W1 block)
- [~] 2026-11-23 W9 Godot 4.8 (owner request): base done, 4.8 beta 4 built from commit b070e63b1 with the Kiln patches and passes all four harness scripts; shipping base stays 4.7 until 4.8 stable. Left: every feature listed in [[Instructions]] W9, then every engine feature and editor feature listed in [[Instructions]] W9; switch the shipping base at 4.8 stable
- [ ] Stage feedback items from the handoff: unverified WASD fly + 2D layer of 3D scenes (`fly`, `view_mode`), unstarted Library/New scene/cards work (`Xf.lib_tab`, `lib_q`, `new_menu` are unused fields)

## Roadmap steps not started
Every item above is assigned to R8–R17 in [[Engine]] ("Roadmap 2"). Items below are not in a section above:
- [x] 2026-11-23 Editions: Cargo feature `studio` (no engine, 28 MB vs 43 MB; `./install.sh --studio`, `tools/package.sh studio`), project format 2 (manifest.json, older files load, newer ones warn). Left: Studio users cannot yet download the engine as an add-on from inside Kiln
- [~] 2026-11-23 EULA.md draft (needs a lawyer), third-party notices regenerated (Godot icons credited), USER_GUIDE Engine section, `tools/package.sh` Linux archive with install script, crash logs already existed. Left: Windows/macOS installers (CI placeholder), website Engine page + release, legal review
- [~] 2026-11-23 Linux and Web exports verified with generated presets; Windows, macOS, Android presets exist but never exported. Left: Android keystore/signing, mac notarisation
- [ ] Low-end laptop performance pass (8 GB, integrated GPU) for Kiln and the host (R17)

## Done (move finished items here with a date)
- [x] 2026-11-23 R7 core: KilnVN, KilnI18n, KilnCensor, KilnScenePlayer, KilnGacha, KilnOnline kits (53 in-engine checks + online client against the real server), Kiln server (--serve: accounts, cloud saves, rooms), Hub tabs Gacha/Online/Text, Fire ship step (zip, itch, Steam files, patch, changelog, per-language, history)
- [x] 2026-11-23 R6 core: character creator in Pose (Look tab, outfits, hair, save/load .kchar), skinned GLB + VRM 1.0 export (engine-verified), FBX import through the engine (no Blender), VRM reading, Model sculpt mesh tool + extrude individually + cylinder/sphere UV (see R6 left out)
- [x] 2026-11-23 R5 core: Kiln Kit (saves/settings/state, dialogue UI, events interpreter + event node, maps/player/warp/spawn, hub/gallery), Kits & Hub window (kit installer, cast, moments, ledger, fire profiles, event editor), Play runs the real current scene (see R5 left out)
- [x] 2026-11-23 R4 core: Ember language (two syntaxes, compile to GDScript, convert, format), lint, IntelliSense, hover, go to definition/references/rename, Problems, outline, find/replace/in files, breakpoints + call stack + variables + stepping over the real Godot debugger protocol, source control tab (see R4 left out)
- [x] 2026-11-23 R1 core: list, git, GitHub token, clone/pull/push, branches, issues, tasks, builds, itch, zip, Steam files, changelog, templates (untested by hand)
- [x] 2026-11-23 R2 core: windowless Godot host, frames in Kiln, input, play
- [x] 2026-11-23 R3 core: scene tree, inspector, viewports + move gizmo, files, scripts, output, animation, debugger, settings
- [ ] Level (2026-11-23): Room join (`carve_room`) untested in the GUI; `room_in` goes stale when a room is moved/scaled; Poly shape "Room" still single-sided; Quake-tutorial lesson has no dedicated screenshots/videos yet.
