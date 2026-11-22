# Level

- Tab ids: `level, world`
- Source: src/tabs/build.rs (level mode), src/tabs/world.rs
- Reference apps: TrenchBroom, Hammer, Godot environment
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Brush tools left, 3D/2D views, texture browser, entity/env inspector; primary: Export to Godot/Unity.

## Code map
- `level` = `BuildTab` with `Kind::Level` (see [[Model]] code map; `Kind::allows` hides the Model-only tools). Level defaults the shelf to Textures and the primary reads "Export to Godot/Unity" with the bundle first in its menu.
- `world` = `src/tabs/world.rs`: `WorldTab`, `top_bar` (Preset, Camera, View | Export), `env_panel` (Fog, Volumetric fog, Sky, Ambient + Sun, Post, All engine settings), `export` (bundle / env .tres), `select`, preview in `world/preview.rs`.

## Layout
- Level (TrenchBroom / Hammer): header [Object | Edit] + menus | Snap, grid, Import…, **Export to Godot**; brush tool column left (select/block/room, transform, extrude/knife/hole/merge, collider/fog/light/camera, texture faces/UV); outliner + Object / Texture / Scene tabs right; Textures / Shapes shelf under the view.
- World (Godot environment): top bar Preset, Camera, View | **Export to Godot** (bundle, environment-only .tres, include environment, show .tres window); game-lit view; inspector right.

## Status
- 2026-11-17: redesigned. World: preset/camera/view moved from the inspector to the top bar, Export section to the primary menu, .tres text to a window; empty state opens Level (was the dead id "build").
- Hand-test: World Export (bundle, .tres), preset combo, camera combo; Level Export menu.
- 2026-11-17 (TrenchBroom pass): build/level.rs: Door / window tool (Tool::Opening, D; door/window/opening presets, width/height/sill, cuts through the wall via a cutter + apply_cutters, adds a Door or Window glass box); brush face handles in Select/Object mode (coloured squares on each side of the selected brush in every view, drag moves that side along its axis snapped to grid; works on rooms too: moves both wall faces of that side). Level opens in 4 views; '1 view | 4 views' toggle in the header. Hand-test: doors on room walls, handles in top view, undo.
- 2026-11-18: Tool::Path (C) in level.rs: Corridor (mitred walls + floor + optional ceiling, open ends), Wall (along a polyline), Stairs (two clicks, rise/step); grid-straight by default, Alt bends; Enter / click last point / Build button builds one mesh. Level now allows Subdivide, Loop cut, Inset, Bevel, Mirror, Separate. Test corridor_wall_stairs_pieces.
- 2026-11-18: build/levelgen.rs 'Generate…' window (header button): Dungeon (rooms + MST corridors + loops), Cave (cellular automata, biggest region), Maze (backtracker + shortcuts), Arena (hall + mirrored cover); seed/reroll, 2D map preview you can paint (left adds, right removes, Blank map); builds '<kind> floor/walls/ceiling' meshes (merged wall runs) + a light per room + player spawn at the camera target. Test generators_make_connected_floor.
- 2026-11-18: Sprites (build/sprite.rs, Object.sprite): Add > Sprite from image… (Sprite3D) and Add > Rig sprite > asset > clip (AnimatedSprite3D from a Rig asset). Shown as a textured quad (first frame, unlit cutout); inspector: clip, autoplay, speed, pixel size, billboard, edges (blend/cutout/hash), tint, flip, reload. Godot bundle strips them from the .glb and writes the nodes (`sprite::godot_nodes`; sprites/*.png, rigs/<asset>/ SpriteFrames .tres). Unity bundle drops them. Viewport doesn't animate or billboard.
- 2026-11-20 (TrenchBroom / ProBuilder pass, 6 groups; code in build/texlevel.rs, play.rs, checker.rs, cliptool.rs, entities.rs, shapes.rs, terrain.rs; state in `BuildTab::lv: LevelExt`):
  - Texturing: `Tx.world` (mesh blob flag bit 4) = world-aligned box projection (`emesh::project_face_w`, render MeshKey.wxf rebuilds on moves); `BuildScene.tex_lock` + `texture_lock()` on every Level commit (pure moves shift offsets via `tx_shift`); UV panel extras (align, nudge, turn, x2 /2, snap to grid, Match neighbour across brushes, copy / paste); TexPaint Alt picks mapping, Ctrl stamps; browser search + All / Used / Recent / Starred (`Material.fav`), Replace everywhere.
  - Play: F5 first-person walk (capsule vs collider tris, grid hash, step-up, fly F, cursor locked; Esc / any Ctrl/Alt stops). Ctrl+F5 Run in Godot: bundle + `<base>_play.tscn` + kiln_player.gd (group "player", ladder meta), Godot exe from KILN_GODOT / data_dir/godot_path.txt / PATH.
  - Checker (F7): spawn missing / floating / in a wall, no colliders, missing textures, zero-area faces, uncut holes, coplanar overlaps between brushes, voxel flood leak from the spawn (red line; Outdoor skips).
  - Tools: Clip (S, csg with a half-space box; keep front / back / both), Hollow (csg with a shrunk copy), Subtract in the Object menu, Measure (Shift+R), Layers (`Object.layer`, `BuildScene.layers`, Scene tab).
  - Entities (`props["class"]`, table `entities::CLASSES`): Trigger, KillZone, Teleport, Ladder (volumes: stripped from the glb), Door, Platform, Button (the brush moves), EnemySpawn, Pickup, Checkpoint, Sound, TeleportTarget, Relay; `target` = comma separated names, drawn as links. Godot: KilnEntities node + kiln_entities.gd (data JSON on the node, kiln_event signal); Unity: kiln.json "entities" + Runtime/KilnEntity.cs.
  - Shapes: library (arch, column, ramp, stairs, curved, spiral, pipe, door frame) with `Object.shape` settings until Finish; Poly shape (Shift+N, ear clipping, solid or room).
  - Outdoors: Terrain (`Object.terrain`, grid mesh; raise / lower / smooth / flatten / roughen / paint, Make hills), Scatter (Shift+S, copies under a "Scatter X" empty, props scatter_of), Decal (shelf; Godot Decal node, Unity keeps the quad), Navigation (`BuildScene.nav`: NavigationRegion3D + kiln_nav.gd, Level in group kiln_nav) with walkable preview, Baked lighting (`bake_gi`: LightmapGI + light_baking=2 import; Unity static flags).
  - Verified: Godot 4.7 headless loads the exported level (test `level_extras_bundle`, ignored, KILN_LEVEL_OUT), entities build and a door opens; GDScripts parse. Not verified: Unity C# (no Unity here). Not done: sprites still don't billboard / animate in the viewport.
- 2026-11-21: Block / Room / Fog drawn in a flat view (Top/Front/Side) were 0.02 m thin (block_input committed in phase 1); now full depth, Room 3 m tall by default there. Custom buttons (theme::tool_button, icon_text_button, icon_btn) report their names to AccessKit; the `tutorial_shots` test (shell.rs, KILN_TUT script + KILN_TUT_OUT) drives the app windowless by button name and writes PNGs + marks.json. Used by ~/Projects/base/kiln-tutorial (Spanish tutorial site, tutorial.fractalstella.com).
