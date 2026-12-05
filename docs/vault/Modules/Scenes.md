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
Empty folder → full Godot 4 project (project.godot, main menu.tscn, canvas_items stretch, gl_compatibility). Folder with project.godot → `kiln_scenes/`. Files: scenes.json (data), kiln_scenes.gd (class KilnScenes: data, music across scenes, styled buttons), menu.gd/viewer.gd build their UI in code; rigs/<asset>/ SpriteFrames (all clips); images/, sounds/, music/ copied. Sounds/images are referenced by path on disk (not embedded in .kscenes).

## Status
- 2026-11-18: new. Godot 4.7 headless: menu + viewer + fake rig SpriteFrames load clean. Not hand tested.

- 2026-11-28: From Story… imports dialogue lines.

- 2026-12-01: Rig asset pictures reload when asset.json changes; Reload assets button removed.
