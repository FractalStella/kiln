# Particles

- Tab ids: `particles`
- Source: src/modules/particles.rs
- Reference apps: Godot particles, Effekseer
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Big preview centre, emitter stack left, emitter properties right, presets gallery; primary Export.

## Code map
- `src/modules/particles.rs`: data `Emitter` / `Effect`, `preset()` + `PRESETS`, `Sim` (deterministic, `Clone`), `raster()` (CPU render for exports and gallery stills), `godot_scene()`. Tab `Particles` (`fresh()`), `run()` does the actions queued in `todo` (godot, sheet, gif, picture, add, dup, del, restart).
- `Tab::ui` layout: top bar = effect name, emitter count | ☰ (own picture, add emitter), **Export** (popup: Godot scene; Frames + Sprite sheet PNG / GIF). Left = EMITTERS stack (● show/hide, name + look, right-click duplicate / move / delete, + button) and the PRESETS gallery (`preset_thumbs()` renders one still per preset once; click = start from it, right-click = add its layers). Right = emitter inspector (Look, Where they start, How many, Movement, Over its life). Bottom of the preview = transport bar (Play/Pause, Restart, Speed, Loop, background segmented, particle count, zoom % — click for 100%). Centre = preview (scroll zooms, Space pauses).

## Status
- 2026-11-17: redesigned. "Start from…" menu became a thumbnail gallery; playback/background moved from the top bar to a transport bar under the preview; Export is the ember primary with all export options; emitters can be reordered and preset layers added to the current effect (new).
- Hand-test: gallery click / right-click add, emitter right-click menu (move up/down), Export popup (Godot folder, sheet, GIF), own picture from ⋯ and from Look > Picture…, zoom reset.

- 2026-11-28: Make one from scratch guide.
