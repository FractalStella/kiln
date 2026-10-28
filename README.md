# Kiln (native) — Rust + wgpu + egui

GPU-native rewrite of Kiln. `./install.sh` builds a release binary and installs `kiln-native` (also `kiln-native file.clip|psd|kiln`).

Tabs (all ported): RIG 2D, BUILD (3D), WORLD, ANIMATE (3D), PAINT, GENERATE, PATTERNS, SHADERS, ANIM NODES, DIALOGUE, MUSIC, LIBRARY.
Ctrl+O / Ctrl+S open and save a `.kiln` project (a zip holding every tab's data plus the shared texture library).

Testing: `kiln-rs --tab <id> --auto-shot out.png` (add `KILN_SCENARIO=1` for the tab's scripted session; Rig 2D needs a file argument), `kiln-rs --probe file`, `kiln-rs --shot in out.png`, `cargo test --release` (148 tests).
## Session handling
The window size/position, current tab and last project are remembered in `~/.local/share/kiln-native/prefs.json` (override the directory with `KILN_DATA_DIR`; headless runs with `--auto-shot` / `KILN_INPUT` persist nothing unless it is set). The project autosaves every 2 minutes to `autosave.kiln` in that directory when it changed; the next start offers to recover it. Closing with unsaved changes asks Save / Discard / Cancel. F1 opens a Help overlay (each tab's `Tab::help()`).

## Writing tabs against the shell (API notes)
- `tabs::request_tab("paint")` asks the shell to switch tab (the Library's `take_nav_request` keeps working). `tabs::mailbox::post("nodes", "graph", json)` / `mailbox::take("nodes")` pass data between tabs.
- `Tab::as_any_mut()` (default impl) + `tabs::tab_mut::<T>(&mut tabs)` reach a tab by type. `Tab::open_path_active` is offered only to the visible tab first (used by Dialogue to claim dropped images). Every dropped file is forwarded.
- Shared texture change notifications: keep a `cursor: u64` and call `cx.shared.poll(&mut cursor)` each frame; you get `SharedEvent::{Added, Removed, Renamed, Updated, Reset}(id)`. The shell diffs the library around each tab's `ui()`, so direct edits of `shared.textures` are reported too. `shared.request_focus(id)` / `take_focus()` asks Paint to select a texture.

## Interaction test harness (scripted input)
`KILN_INPUT=script.json ./target/release/kiln-rs --tab <id> --auto-shot out.png` injects events into egui's raw input (via `App::raw_input_hook`) and takes the screenshot after the script ends (default: last event frame + 6; override the absolute frame with `KILN_INPUT_END_FRAME=N`). The script clock starts when the current tab reports `ready()` (Rig 2D needs a file argument), frame 1 = first frame after that. `KILN_AUDIO=off` silences audio; `KILN_SCENARIO=1` still runs the tab's scripted session. The exit code is 2 if the shot never happens.

Script = JSON list of `{"frame": N, "event": {...}}` (or `{"coords": "fraction", "events": [...]}`). Coordinates are egui points in the window; the window size is whatever the compositor gives (on a tiling WM that is the full screen), so read a first screenshot to find positions, or add `"frac": true` to an event (or `"coords": "fraction"` at the top) to give x/y as 0..1 fractions of the window. Event `type`s:
- `pointer_move` `{x,y}`; `pointer_down` / `pointer_up` `{button?: primary|secondary|middle, x?, y?}` (omitted x/y reuse the last position; a move is inserted when it changes); `pointer_gone`
- `click` `{x,y,button?}` = move at frame, press at +1, release at +2
- `double_click` `{x,y,button?}` = two clicks, press at +1/+3, release at +2/+4 (egui counts it as a double click; two press+release pairs inside one frame are not)
- `drag` `{from:[x,y], to:[x,y], steps?: 10, button?}` = move, press, `steps` interpolated moves (one per frame), release
- `scroll` `{x?,y?,dx,dy,unit?: point|line}`; `zoom` `{factor}`
- `key_down` / `key_up` / `key` (down then up next frame) `{key: "Z"|"Enter"|"F1"|..., modifiers?: ["ctrl","shift","alt"]}` (egui key names; `ctrl` also sets `command`)
- `text` `{text}`; `shot` `{path}` saves a screenshot mid-script without exiting.
Examples: `tests/input/paint_stroke.json` (new texture, two strokes, undo/redo), `tests/input/dialogue_drag.json` (sample story, drag the START node), `tests/input/help_overlay.json`. Coordinates in the examples were taken on a 2540x1385 window.

## Music / Dialogue / Paint notes
Samples decode wav/ogg/mp3/flac (symphonia). Song files are web compatible: `.kmus.json` (`kilnMusic: 1`, sparse tracker channels, camelCase params) import and export; instruments (`.kinst.json`) and sounds (`.ksfx.json`) have native single-item files; a web project JSON with a `music` block opens too (embedded assets included). Songs and sounds appear in the Library (WAV + MIDI rendered lazily). Audio device and buffer size are chosen in MUSIC > EXPORT > Audio output. Dialogue imports `.kdlg` (drop it or Open) and takes dropped images as portraits when active. Paint pen pressure uses egui touch `force` (egui 0.37 has no tilt and no force for tablet-pen mouse events).

Source layout: `src/shell.rs` (window/rail/project IO), `src/tabs/*` (one module per tab), `src/texgen/` (shared GPU texture lab), `src/gpu/` + `src/doc.rs` + `src/rig.rs` (Rig 2D engine).

Theme: `src/theme.rs` ("Forge": charcoal + ember, Chakra Petch / JetBrains Mono under assets/fonts, OFL). It styles every egui widget globally; tabs should not hard-code colours — use the `theme::*` constants.

## Rig 2D: Liquid, Mask and Assets (tools L / K, Assets button)
- **Liquid (L)**: drag start -> end (or click a polyline, double-click / Enter to finish) to create a Liquid layer: a glossy translucent ribbon that grows along the path, sags and drips (amount, viscosity, drip count / speed, gravity, sag, wobble, grow time, loop length, colour, specular, edge darkening, thickness). Procedural and stateless (`tabs/rig2d/liquid.rs`), drawn by a GPU SDF pass into the layer texture (`gpu/liquid.wgsl`), so previews, GIF/APNG/video/sprite sheets are identical and cheap. glTF gets one developed still plus a warning.
- **Mask (K)**: polygon / freehand / ellipse / brush vector masks on a layer or group (`tabs/rig2d/masks.rs`, rasterised per layer on the GPU, `gpu/mask.wgsl`); show / hide / intersect, invert, feather, follow scene / node / bone (animate the followed group or bone to animate the mask). Inspector templates: Insertion mask, Reveal wipe, clip to layer silhouette. glTF bakes the rest-pose mask into the layer texture (warns when animated).
- **Assets**: the shared library textures with thumbnails and search: Add as layer (also by drag-and-drop onto the canvas), Fill selected (clipped tiled fill layer with scale / rotation / offset), Use as texture, Tiled background. A `Shaders` section stub in `assets.rs` is the extension point for shader assets.
- Scripts: `tests/input/rig2d_liquid.json`, `rig2d_mask.json`, `rig2d_wipe.json`, `rig2d_assets.json`; `KILN_SCENARIO=1 KILN_EXT=1 KILN_EXPORT_DIR=dir` exports a document with all three features.
## Screen FX (`src/screenfx/`)
Wallpaper-Engine-style post effects (god rays, bloom, lens flare, rain, snow, petals, fog, CRT, VHS, glitch, DoF, aurora, colour grade, outline/shadow/glow...). Each template is written once in a small GLSL-like dialect (`lang.rs`, catalogue in `lib.rs`) that is translated to WGSL (wgpu preview + Rig 2D compositor) and to Godot 4 `canvas_item` text (ColorRect + `hint_screen_texture`). `render.rs` runs a stack with cached pipelines and ping-pong targets; slider changes only rewrite a uniform block.
- SHADERS tab > "Screen FX": browse templates, build stacks, live preview on a demo scene or any library texture (drag the light handle), export `.gdshader` + `.tres` + `.tscn` per stack; stacks are saved in the project (`shaders/screenfx.json`) and published via `screenfx::published_stacks()`.
- RIG 2D: "+ Effect" adds an effect layer (adjustment layer: applies to everything below it in the scene; opacity = Alpha, blend mode, mask by alpha); any layer can get its own stack in the inspector ("Shader / FX"), from a Screen FX stack or a 3D ShaderDef converted to 2D (`fx_layers::shader_picker`). Effect parameters and light positions are keyframed with the `key` buttons (stored as `Anim::params`). Sprite sheet / PNG / GIF / APNG / video exports go through the compositor, so effects are included (effect layers render the whole document frame); .glb cannot hold them and offers to bake instead.
- Validation: `cargo test --release screenfx` (every template through naga and as a real wgpu pipeline, compositor pixel tests). Godot check: `KILN_FX_DUMP=dir cargo test --release dump_godot -- --ignored`, then run `tests/godot_fx/check.gd` in a Godot 4 project with the dumped files (`godot --headless -s check.gd`; compile errors print as SHADER ERROR).
## Rig 2D: meshes, weights, physics, keys, curves
- **Mesh tool (M)**: select a layer, drag its vertex dots (soft radius + smooth/linear/sharp falloff drawn live). Inspector `Mesh & skin`: `Grid` (cell px) or `Tight` (contour-fitted triangles around the opaque pixels: detail / density / margin sliders, generated on the CPU with rayon, `src/rig/meshgen.rs`). Meshes are indexed triangle meshes (`Mesh.rest/tris`), skin, deform keys and glTF export work for both.
- **Weights tool (W)**: auto-skins the layer to all bones on first use, shows a heat-map, add/subtract/smooth brush, `bend preview` slider to see the deformation live in SETUP.
- **Bones**: drag a bone row onto another to re-parent (world position kept, cycles refused), or use the Parent dropdown. Bone inspector has Physics (jiggle spring, gravity, wind, chain, limits, pin) and presets; simulation in `src/rig/phys.rs`, baked into every export through `eval_pose`. Top-bar `phys` toggles the preview.
- **Timeline**: click / Shift-click / marquee / Ctrl+A (Ctrl+Shift+A = all targets) select keys; drag moves the group (frame snapped); Copy/Paste, `time x` scale, ease, `Loop keys (ping-pong)`, `Loop first`. `Curves` tab: Bezier handles (Auto/Linear/Step/Free), presets (ease, back, bounce, elastic), copy/paste curve, pan (middle/right drag), zoom (wheel, Ctrl+wheel for values), Fit (H). Pure key logic: `src/tabs/rig2d/keyops.rs`.
- Test scripts (window 1265x1385, fractions): `tests/input/rig2d_{mesh_tight,weights,keys_select,bones_physics,curves}.json`.
## Rig 2D: selection, locks, delete, toolbar
- **Selection**: click / Shift+click (add) / Ctrl+click (toggle) on the canvas and in the Layers and Bones lists (Shift = range); drag empty space with Select for a box (Alt = fully inside, Shift/Ctrl add); Ctrl+A selects all layers (timeline hover keeps Ctrl+A for keys). Move / rotate / scale gizmo works on the whole selection around the common pivot (rest values in SETUP, keys in ANIMATE). Ctrl+G groups, Ctrl+D duplicates, Del deletes (ANIMATE asks first; keys win while the timeline is hovered). Code: `tabs/rig2d/selection.rs`, `lists.rs`, `chrome.rs`.
- **Locks**: padlock per row; saved in `Ext.locked` / `locked_bones`, undoable; right-click menu has lock-all-others / unlock all.
- Scripts: `tests/input/rig2d_sel_{box,lock,delete,xform,ui}.json` (2540x1385, fractions).
