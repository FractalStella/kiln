# Pose

- Tab ids: `pose` (a tab in the Model workspace)
- Source: src/modules/model/tabs/pose.rs
- Reference apps: Magic Poser, DesignDoll, Clip Studio 3D
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Viewport fills; scene/figure list left; pose presets; joint inspector; primary Render.

## Code map
- `Pose` (`fresh()`), `Tab::ui`. `Doc` = scenes (`Scene`: set, props, view, sun, style, guides); `Prop` is a figure (`is_mann`) or a prop/mesh. Skeleton: `J`, `fk`, `aim`, `reach`, `PRESETS`/`preset()`; human bodies `human()`/`skin()`; imported figures `import_figure` (thread) into `figures`. `render()` = the preview and the PNG. `run()` handles render/dup/delete/turn/mirror/frame/home/undo/redo/scene ops.
- UI (UI plan 6.9): module bar (scene menu, picked thing, Mirror the pose; lens, Shaded / Line art, Show), tool column (`docks.rs`: Select, Move, Turn, Size, Keep in place, To floor), one Export (`export.rs`: picture, pose, animation, character). Panels on the dock host: Scene tree (`outline.rs`) over Properties / Shape / Shot (`panels.rs`) at the right; the shelf of picture tiles Poses / Figures / Props / Sets (`shelf.rs`) and Animation (`animation.rs`) below.
- Viewport: inline in `ui()` (gizmo, joint dots, fly, drag modes).

## Status
- 2026-11-17: redesigned. Scenes moved from the left list to a top-bar menu; left is now the scene outliner + add catalogue; inspector split into Pose/Body/Place tabs and shows the scene only when nothing is picked; size picker moved into the Render popover; fly speed into ⋯. Hand-test: scene menu ops, preset grid, joint combo, render popover, guides file only enabled with Guides on.
- 2026-11-17: Woman/Man (fitted bodies) weights are smoothed over the mesh (10 Laplacian passes, side-locked) after the distance weights; stylised figures (Quaternius, own rig + weights) labelled '(rigged)'. Hand-test shoulders/hips/elbows in presets.
- 2026-11-23 (R6, character creator): figures (Woman, Man, stylised, imported) got a **Look** tab: skin tone, hair (buzz, short, bob, long, ponytail, twin tails) with colour, optional eyes, tops/bottoms/shoes as body-hugging shells (the skin weights decide which triangles each garment covers) and a skirt, random look, Save/Load character (.kchar JSON). Source: src/modules/pose/look.rs (pieces in the rest pose, skinned like the body), src/modules/pose/glbfig.rs (exporter). **Export GLB** writes a skinned glTF (17-joint skeleton, body + clothes + hair as primitives, vertex colours, proportions baked, T-pose, standing on the floor); **Export VRM** adds a VRMC_vrm 1.0 humanoid map. Both verified by loading the files in the real engine and by `gltf` re-import (test `exports_a_valid_skinned_glb_and_vrm`). Imports: `.vrm` and `.fbx` accepted (FBX is converted by Kiln's own engine, see Model); VRM humanoid names drive bone detection (src/formats/import/vrm.rs). Hand-test: Look tab, exports opened in Blender/Godot/a VRM viewer, Save/Load character.

- 2026-11-28: Parallel renderer; plane, view-ring and size gizmos.
