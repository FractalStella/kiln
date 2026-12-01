# Engine audit: why Kiln still reads as Godot (2026-11-23)

Written on the laptop from a static read: `engine.rs`, `engine/view.rs`, `engine/panels.rs`, `engine/forge.rs`, `assets/engine/kiln_host.gd`, [[Engine]], [[UX]], [[Gaps]], the old handoff (deleted 2026-12-01), `docs/archive/UX_VISION.md`, `docs/archive/AUDIT.md`. Nothing was built or run (this machine has no Rust and no engine binary). Tags: **[code]** read in source, **[gaps]** taken from Gaps.md, **[none]** grepped and not found. Follow-up work: [[Instructions]].

## Verdict
The owner's reading is right. The Stage is Godot's editor redrawn in egui: same panel anatomy, same object model, same property list, Godot's icon set, Godot's class names, Godot's settings keys, and a Godot-rendered frame with a thin gizmo overlay. The Kiln-only ideas (Cast, Moments, Flow, Ledger, Fire, Anvil, heat) exist, but as separate stations that the Stage does not know about. On top of that, many habits every Unity or Godot user has in their hands are missing or bound differently.

Two causes, not one:
1. **Identity.** Words were renamed (Parts, Traits, Library) but the structure, content and art underneath are Godot's.
2. **Habit.** Navigation, tools, shortcuts and editors that both engines share are absent, partial or remapped. A user comes in expecting them and is told, by every miss, that this is a lesser Godot.

## What has been built (R2 to R17 first pass)
| Area | What exists | State |
|---|---|---|
| Engine host | Godot 4.7 patched as a windowless child process, frames through shared memory, stdin protocol, crash restart (3 tries) | works windowless; [code] |
| Stage panels | scene tree, inspector, 2D/3D viewport, files, script tabs, output, animation list, debugger, project settings | built; never used by hand [gaps] |
| Editing | move/rotate/scale gizmos, snap, local axes, box + multi select, copy/paste/dup/group, scene tabs, tiles + frames panels, audio buses | xform tests pass (15 checks) [gaps] |
| Ember + IDE | two syntaxes to GDScript, lint, completion, refs, rename, debugger over Godot's protocol, LSP | tested by unit/live tests, not typed by hand [gaps] |
| Kits | saves, dialogue UI, events, maps, NPC/path, VN, i18n, gacha, online, achievements, touch (53 + 23 in-engine checks) | engine-tested; UI screens screenshot-only |
| Server, Projects, Git, Fire | `--serve`, GitHub, full git tools, store builds, steamcmd, itch | request building unit-tested, never sent for real |
| Forge shell | rail of 10 stations, heat from file mtimes, gauge, Ledger wall, Flow graph, Forge home, Anvil page | last commit, build unverified |
| Stage feedback batch | WASD fly, 2D layer of 3D scenes, tool overlay | edited, build was stopped, unverified |

Gaps.md currently counts **44 open, 35 partial, 19 done**. "Done" there means built and compiled, not used by a person. The Handtest list is entirely unticked, so none of the Engine tab has been confirmed to feel right with a real mouse.

## Why it reads as Godot: seven tells
1. **Same anatomy.** Left: scene tree on top, file system below. Centre: viewport. Right: inspector with a second tab for signals and groups. Bottom: Output / Animation / Debugger. [code panels.rs:82-128, 217-239, 252-317]
2. **Godot's icons.** `assets/godot_icons/atlas.png` is Godot's editor icon set (1047 names). Tree rows and file rows draw from it (`icons::class_icon`, `icons::file_icon`), plus Godot's folder colours. The icons are the single loudest "this is Godot" signal. [code icons.rs, names.txt]
3. **Godot's object model on the surface.** Every tree row prints the raw class next to the name (`Sprite2D`). "Add node" is a search over Godot's class list in four buckets 2D / 3D / UI / Other. The inspector is Godot's property list in Godot's order under Godot's categories, the only change being `_` to a space. [code panels.rs tree_row, dialogs, draw_right; host `_api_props`]
4. **Godot wording still leaks** next to the renamed words: "Add node", "Search node types", "Select a node.", "Select an AnimationPlayer node in the scene tree", Project settings keys like `application/config/name`, "Value (Godot text)", `res://`, "Press Enter in a box to save it to project.godot". [code panels.rs, engine.rs SETTINGS, hub.rs, projset.rs]
5. **The viewport is Godot's frame with a thin overlay.** 3D background is one flat colour, no floor grid, no 2D grid or rulers, no selection outline in 3D (the host only uses the AABB to pick), no light/camera/collider gizmos, no ortho, no shading modes. 2D selection is an ember rectangle and a gizmo. [code host `_setup_cam`, `_api_pick`; view.rs; gaps]
6. **Kiln's own layer is detached from the Stage.** Heat is drawn on the rail, Forge cards and Ledger wall only. `panels.rs` and `view.rs` contain no heat reference: Parts rows, Library rows and Traits do not glow when changed. The Library lists files only, not Cast cards or Moments. Nothing in the Stage can be dragged from Cast or Moments. [code, grep]
7. **The designed vision never reached this tab.** `docs/archive/UX_VISION.md` specifies floating cards, an asset shelf (Ctrl+Space), scrub fields, contextual bar, radial tool menu, undo history, hover-to-preview, command palette. The Engine tab uses fixed docked panels (`Panel::left/right/bottom` with `theme::card()` / `fixed_panel`). The shell has a Ctrl+K palette; the engine stations register nothing in it. [code, grep]

Smaller tells: unconditional `request_repaint_after(16 ms)` in the view means a constant 60 fps repaint even when idle, which fights the "runs on a low-end laptop" requirement; the Animation panel is a combo box, a slider and rows of text (no dope sheet); Project settings is a dialog of Godot keys.

## State of the owner's latest Stage feedback
| Ask | State |
|---|---|
| WASD to move in 3D | `Engine::fly` written [code view.rs]. Deviates from both engines (see matrix), unverified, and it moved tool hotkeys from Q/W/E/R to 1-4, which breaks Unity and Godot muscle memory. |
| See the 2D layer of a 3D scene | host `view_mode` + 3D/2D pill written, unverified |
| Library panel painful to scroll | not started. `Xf` has `lib_tab`, `lib_q`, `new_menu` fields that nothing reads [code engine.rs:42-43]. Library is still the lower half of a 50/50 split with 18 px rows. |
| Fast "new scene" button | not started. "New scene…" exists only in a folder's context menu [code panels.rs:22]. No Ctrl+N. |
| UI ugly / like Godot | not started (cards for Stage panels, Traits cards) |

Direction clash worth knowing: bare WASD flying on hover and tools on 1-4 is the opposite of both engines. In Unity and Godot, WASD only flies while the right mouse button is held, which is exactly why Q/W/E/R can stay tool keys. [[Instructions]] fixes this.

## Parity matrix: what Unity and Godot users do daily
Legend: ✅ works as expected, 🟡 partial or different, ❌ missing. P0 = used every minute, P1 = used every session, P2 = used per project.

### Viewport and navigation (P0)
| Habit | Unity / Godot standard | Kiln now |
|---|---|---|
| Fly | hold RMB + WASD, Q/E down/up, Shift fast, wheel while RMB = speed | 🟡 bare WASD on hover moves the orbit pivot, no speed control, unverified |
| Freelook | RMB drag turns the camera in place | ❌ RMB drag orbits the pivot |
| Orbit | Alt+LMB (Unity), MMB (Godot) | 🟡 RMB drag (neither) |
| Pan | MMB (Unity), Shift+MMB (Godot) | 🟡 MMB, but Alt+LMB also pans, where Unity orbits |
| Zoom | wheel, to cursor | 🟡 2D to cursor; 3D dolly toward the pivot, floor 0.2, cannot pass through |
| Frame selected | F | ✅ |
| Tool keys | Q hand/select, W move, E rotate, R scale, T rect | ❌ moved to 1-4 |
| Perspective/ortho, view cube, numpad views | yes | ❌ host has no projection control |
| Shading modes | shaded, wireframe, unlit, normals, overdraw | ❌ |
| Grid and axes | floor grid, 2D grid, rulers, guides | ❌ [gaps] |
| Selection feedback in 3D | outline or bounds | ❌ |
| Editor gizmos | lights, cameras, colliders, audio, paths | ❌ [gaps] |
| Camera preview | look through the scene camera | ❌ [gaps] |
| Snapping | grid, rotate, vertex snap (V), drop to floor | 🟡 grid + rotate (Y toggles); no vertex snap, no surface snap, no hold-to-snap [none] |
| Pivot | pivot/center, shared multi pivot | 🟡 local/global ✅; shared pivot ❌ [gaps] |
| Multi-view, maximise viewport | yes | ❌ [gaps] |
| Bookmarks | saved camera views | ❌ [none] |

### Scene and hierarchy (P0/P1)
| Habit | Standard | Kiln now |
|---|---|---|
| Create menu with primitives | right-click Create > Cube, Light, Camera, Empty | ❌ only a class search dialog [none] |
| New scene one click, Ctrl+N | yes | ❌ |
| Drop asset into the viewport at the cursor | yes | ❌ [gaps]; drop onto a tree row ✅ |
| Prefab workflow | instance, edit instance children in place, overrides marked, apply/revert, variants | 🟡 instance ✅; editable children, inherited scenes ❌ [gaps] |
| Lock / hide / solo | lock picking, hide, isolate | 🟡 eye only [none] |
| Rename F2, multi-edit in inspector | yes | 🟡 double-click rename; inspector edits the primary only [gaps] |
| Undo history list, named steps | yes | ❌ [none] (undo/redo coalesce) |
| Make root, reparent by drag in viewport | Godot | ❌ [gaps] |

### Inspector (P0/P1)
| Habit | Standard | Kiln now |
|---|---|---|
| Per-kind designed cards | Unity components, Godot grouped | ❌ one generic list for every class |
| Reset to default per property | revert arrow | ❌ [none] |
| Drag-scrub numbers | yes | 🟡 egui DragValue, no Shift/Ctrl modifiers, no units |
| Curve and gradient editors | yes | ❌ [gaps] |
| Array/dict/resource editors | structured | 🟡 text and file pickers [gaps] |
| Copy/paste component or values, lock inspector | yes | ❌ [none] |
| Object references by drag from tree/library | yes | 🟡 NodePath picker, file picker; drag-assign ❌ [none] |

### Library (project panel) (P0/P1)
| Habit | Standard | Kiln now |
|---|---|---|
| Thumbnails, grid view, size slider | yes | ❌ 18 px icon rows only [code] |
| Preview audio/model/scene on click | yes | ❌ [none] |
| Filter by type, labels, favourites | yes | ❌ search only for text [none] |
| Where is this used / dependencies | yes | ❌ |
| Import settings per asset | yes | ❌ [gaps] |
| Drag file to viewport or inspector field | yes | 🟡 tree only |
| Create menu (scene, script, material, folder) | yes | 🟡 folder context menu |

### Play and debug (P0/P1)
| Habit | Standard | Kiln now |
|---|---|---|
| Play, Pause, Step | yes | 🟡 Play/Stop; pause and step ❌ [gaps] |
| Scene view and Game view side by side | Unity | ❌ Play replaces the same pane |
| Game view resolution/aspect, stats overlay, maximise on play | Unity | ❌ |
| Play in separate window | Godot | ❌ [gaps] |
| Edit while playing, remote tree | yes | 🟡 remote tree read-only; live edit ❌ [gaps]; script hot reload ✅ |
| Console with filters, clear, collapse | yes | 🟡 Output and Problems [code] |
| Profiler, monitors | yes | ❌ [gaps] |

### Animation (P1)
| Habit | Standard | Kiln now |
|---|---|---|
| Dope sheet with keys you can drag | yes | ❌ list rows + slider [code] |
| Curve editor, easing | yes | ❌ [gaps] |
| Record / auto-key | yes | ❌ [none]; Insert key button only |
| State machine / blend tree | Animator, AnimationTree | ❌ [gaps] |
| Events (method/audio tracks) | yes | ❌ [gaps] |
| Onion skin | 2D | ❌ [gaps] |

### 2D, 3D, UI content editors (P1/P2) [gaps]
- 2D: tile terrains/autotiles, collision and polygon editing, Skeleton2D, 2D lights, parallax helpers, navigation: ❌. Tiles panel and Frames panel: 🟡.
- 3D: material editor, shader graph, skeleton/bones, light and probe baking, GridMap, CSG, navmesh, terrain, environment/sky editor with preview: ❌. The Model, Level, Rooms and Pose modules exist but are separate from the Stage.
- UI: anchors, containers, theme editor, 9-slice: ❌.
- Audio: bus layout 🟡; sound preview ❌.

### Editor chrome (P1)
| Habit | Standard | Kiln now |
|---|---|---|
| Dockable, tearable, saved layouts, workspaces | yes | ❌ fixed docks, resizable only [gaps] |
| Maximise a panel (Shift+Space) | Godot | ❌ [none] |
| Command palette / search everything | Unity Ctrl+K style | 🟡 shell has Ctrl+K; engine stations register nothing |
| Editor settings, shortcut editor, theme | yes | ❌ [gaps] |
| Docs / help browser | yes | ❌ [gaps] |
| Welcome hub with recent projects, templates | yes | 🟡 combo box; Projects module has templates |
| Notifications and progress chips | yes | 🟡 toasts |

### Scripting (P1)
Code station covers highlighting, completion, lint, rename, refs, breakpoints, stepping. Missing [gaps]: multi-cursor, folding, minimap, split editors, diff/blame, conditional breakpoints, watches, hover values, profiler, C#.

### Feel and performance (P0, measure first)
- Constant repaint at 60 fps while the Stage is open [code view.rs:41].
- Camera input takes a round trip: egui to stdin to host, host renders, shared-memory copy, `pread` of the full RGBA frame, texture upload. No client-side prediction, so orbiting is as laggy as that loop. Never measured.
- Resize is debounced 250 ms, so the picture stretches while dragging a panel edge. [code view.rs:28-30]
- Frame scale is capped at 1.0 so a smaller render letterboxes. [code view.rs:49]
- Low-end laptop target (8 GB, integrated GPU) has no pass yet [gaps].

## Godot 4.8 additions (owner asked for these too, 2026-11-23)
Editor changes in 4.8 that a user of the newest Godot will expect, with Kiln state: Game view docked beside the Scene view ❌; main screens as floatable docks ❌; new Game/2D/3D toolbars ❌; drag-toggle visibility in the tree ❌; runtime CanvasItem manipulation in the running game ❌ [gaps: live edit]; project-wide symbol renaming 🟡 (Ember rename, not scenes/resources); Find in Files replace preview ❌; inspector auto-expand resources and default resources ❌; Play Scene from the file context menu ❌; Library zoom and glob search ❌; pseudolocalisation toggle 🟡 (kit has it); Clear project cache and upgrade tool ❌; freelook inertia ❌; 2D Information and Frame time panels ❌. Engine features (texture streaming, multi-bounce AO, contact shadows, lightmap specular, animated decals, Trail3D, VisualShader groups, typed physics queries, auto font size, touch text editing, Android SDK setup) arrive by rebasing the engine; they still need Kiln UI. Full mapping: [[Instructions]] W9.

## What is already good and must not be thrown away
- Heat as state, the Fire gauge, the Ledger wall and Flow map are genuinely unlike Godot or Unity. They need to move inside the Stage, not stay beside it.
- The stroke glyph family in `forge::glyph` is the right seed for a Kiln icon set.
- Host crash recovery, hot reload, the Ember language, kits and the LSP are real engine features, not skin.
- UX_VISION.md is a strong spec. Reuse it instead of designing a second vision.

## Biggest risks
1. Nothing in the Stage has been used by a human. Calling steps "done" without a hand check is how this drift happened.
2. The unverified Stage edit may not compile; it also encodes the wrong key model.
3. The host sends everything through Godot's class and property model. A Kiln "Part" layer needs a mapping table, not a rewrite, but it must be designed before more panels are built on raw classes.
