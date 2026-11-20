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
