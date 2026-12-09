# Scenes

- Tab ids: `scenes` · module `scenes` (shelf GAME, ext .kscenes)
- Source: src/modules/scenes.rs, src/formats/rigasset.rs
- Reference apps: storyboard / visual-novel tools (Ren'Py, Twine-ish)
- See [[Design system]] · [[Workflow]] · [[Kiln]] · [[Rig]]

## What
Scene-viewer orchestrator: main menu (one button per scene) → scene = Rig asset character + background + music, steps (clip, loop/auto, speaker + line, sounds at seconds). Next/Back/Menu, typewriter.

## Layout
Top bar: title, Edit | Play, ⟲ Step | **Export Godot project**. Left: Main menu, Scenes (▲▼), Rig assets. Centre: stage (live preview; Play mode fires sounds + auto-advance; Edit drags the character). Bottom: step cards (right-click: duplicate/move/delete). Right: menu/look, scene, step inspector.

## Export
Empty folder → full Godot 4 project (project.godot, main menu.tscn, canvas_items stretch, gl_compatibility). Folder with project.godot → `kiln_scenes/`. Files: scenes.tres (a KilnSceneBook resource: scenes, steps, sounds as sub-resources), menu.tscn (a KilnSceneMenu playing it), and the scenes package at addons/kiln_scenes (godot/addons/kiln_scenes: KilnSceneBook, KilnScene, KilnSceneStep, KilnSceneSound, KilnSceneMenu, KilnScenePlayer; usable in Godot without Kiln); rigs/<asset>/ SpriteFrames (all clips); images/, sounds/, music/ copied. Sounds/images are referenced by path on disk (not embedded in .kscenes).

## Status
- 2026-11-18: new. Godot 4.7 headless: menu + viewer + fake rig SpriteFrames load clean. Not hand tested.

- 2026-11-28: From Story… imports dialogue lines.

- 2026-12-01: Rig asset pictures reload when asset.json changes; Reload assets button removed.
