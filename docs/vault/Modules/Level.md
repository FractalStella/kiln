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
