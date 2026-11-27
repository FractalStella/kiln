# Kiln (native) — Rust + wgpu + egui

GPU-native rewrite of Kiln. `./install.sh` builds a release binary and installs `kiln-native` (also `kiln-native file.clip|psd|kiln`).

Workspaces: Build, World, Animate, Rig 2D, Paint, Generate, Patterns, Shaders, Anim nodes, Dialogue, Studio, Tracker, DAW, Library. For users: `docs/USER_GUIDE.md`.
Ctrl+O / Ctrl+S open and save a `.kiln` project (a zip holding every tab's data plus the shared texture library).

Dev hooks: every `KILN_*` variable (except `KILN_AUDIO` and `KILN_DATA_DIR`), `--shot`, `--probe` and `--auto-shot` only work under `cargo test` or in a `--features dev` build (`crate::dev_env`). Shipped builds ignore them.
Third-party notices: run `python3 tools/third_party.py` after changing dependencies (shown in File > About Kiln).
Windowless checks: `cargo test --release`, `KILN_AUDIO=off KILN_SHOTS=dir cargo test --release ui_shots -- --ignored` (screenshots), `monkey` crash test and `panel_overflow` in the same way. Never open the GUI while the user works.

Testing: `kiln-rs --tab <id> --auto-shot out.png` (add `KILN_SCENARIO=1` for the tab's scripted session; Rig 2D needs a file argument), `kiln-rs --probe file`, `kiln-rs --shot in out.png`, `cargo test --release`.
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
- **Manga / screentone ink** (group Stylize): inked edges, rotated screentone dots for mid tones, hatching / cross-hatching / solid ink shadows, paper grain, optional colour. Use it on a Rig 2D effect layer above the background layers.
Wallpaper-Engine-style post effects (god rays, bloom, lens flare, rain, snow, petals, fog, CRT, VHS, glitch, DoF, aurora, colour grade, outline/shadow/glow...). Each template is written once in a small GLSL-like dialect (`lang.rs`, catalogue in `lib.rs`) that is translated to WGSL (wgpu preview + Rig 2D compositor) and to Godot 4 `canvas_item` text (ColorRect + `hint_screen_texture`). `render.rs` runs a stack with cached pipelines and ping-pong targets; slider changes only rewrite a uniform block.
- SHADERS tab > "Screen FX": browse templates, build stacks, live preview on a demo scene or any library texture (drag the light handle), export `.gdshader` + `.tres` + `.tscn` per stack; stacks are saved in the project (`shaders/screenfx.json`) and published via `screenfx::published_stacks()`.
- RIG 2D: "+ Effect" adds an effect layer (adjustment layer: applies to everything below it in the scene; opacity = Alpha, blend mode, mask by alpha); any layer can get its own stack in the inspector ("Shader / FX"), from a Screen FX stack or a 3D ShaderDef converted to 2D (`fx_layers::shader_picker`). Effect parameters and light positions are keyframed with the `key` buttons (stored as `Anim::params`). Sprite sheet / PNG / GIF / APNG / video exports go through the compositor, so effects are included (effect layers render the whole document frame); the Godot export carries them live (see "Godot export" below).
- Validation: `cargo test --release screenfx` (every template through naga and as a real wgpu pipeline, compositor pixel tests). Godot check: `KILN_FX_DUMP=dir cargo test --release dump_godot -- --ignored`, then run `tests/godot_fx/check.gd` in a Godot 4 project with the dumped files (`godot --headless -s check.gd`; compile errors print as SHADER ERROR).
## Rig 2D: meshes, weights, physics, keys, curves
- **Mesh tool (M)**: select a layer, drag its vertex dots (soft radius + smooth/linear/sharp falloff drawn live). Inspector `Mesh & skin`: `Grid` (cell px) or `Tight` (contour-fitted triangles around the opaque pixels: detail / density / margin sliders, generated on the CPU with rayon, `src/rig/meshgen.rs`). Meshes are indexed triangle meshes (`Mesh.rest/tris`), skin, deform keys and glTF export work for both.
- **Weights tool (W)**: auto-skins the layer to all bones on first use, shows a heat-map, add/subtract/smooth brush, `bend preview` slider to see the deformation live in SETUP.
- **Bones**: drag a bone row onto another to re-parent (world position kept, cycles refused), or use the Parent dropdown. Bone inspector has Physics (jiggle spring, gravity, wind, chain, limits, pin) and presets; simulation in `src/rig/phys.rs`, baked into every export through `eval_pose`. Top-bar `phys` toggles the preview.
- **Timeline**: click / Shift-click / marquee / Ctrl+A (Ctrl+Shift+A = all targets) select keys; drag moves the group (frame snapped); Copy/Paste, `time x` scale, ease, `Loop keys (ping-pong)`, `Loop first`. `Curves` tab: Bezier handles (Auto/Linear/Step/Free), presets (ease, back, bounce, elastic), copy/paste curve, pan (middle/right drag), zoom (wheel, Ctrl+wheel for values), Fit (H). Pure key logic: `src/tabs/rig2d/keyops.rs`.
- **Liquid 2** (`rig2d/liquid2*.rs`, `gpu/liquid2.wgsl`, `gpu/liq2.rs`): Pour / Jet mode (Liquid tool options bar or inspector), presets (water, milk, honey, slime, blood, oil, glow-goo), gravity strength + direction + viscosity, jet SOURCE / TARGET handles (first / last path point, draggable in any tool), ballistic arc, pulses, impact splatter (droplets, puddle, drips, stains), ambient splatter, refraction of the layer below, look settings. `cargo test --release liquid2`.
- **Liquid styles** (inspector `Style` dropdown with thumbnails; distinct from the content presets Classic / Water / Milk / Honey / Slime / Blood / Oil / Glow-goo / Cartoon / Anime / Paint / Ink, which each pick a style plus colours): Realistic gel / gloss (thickness-based normals, fresnel, wrapped diffuse, tight specular + sheen, subsurface tint, sky reflection, meniscus rim, contact shadow, refraction), Water / clear, Milky / thick, Cartoon / cel (bands, outline, crisp shine blobs + streaks), Anime gloss, Ink / paint, Glow goo. Each style shows only its own controls. The Look section has an explicit Glow block: strength, radius, falloff, `glow follows liquid colour` or a custom colour, additive / screen blend (the halo is a separate emission target of the liquid pass, blended by the compositor, so it also glows over the layers below). Every colour is an egui colour picker. All parameters are sanitised (`liquid2::sanitize`) before rendering and after loading, the GPU pass runs inside a validation error scope and a caught panic leaves the previous image; old projects load (new fields have serde defaults).
- Liquid tests: `cargo test --release liquid` (state / solver fuzz across every preset, style and mode, extreme parameters) and `liq2` (headless GPU pass per style and mode, glow colour). Contact sheet through the real compositor, no window: `KILN_SHEET_DIR=dir [KILN_SHEET_NAMES=Water,Milk] cargo test --release contact_sheet -- --ignored` writes `sheet_Pour.png` / `sheet_Jet.png`.

- **Hole tool (J)**: select the thing that goes in, drag across the opening (or click). No path: the object keeps its own pose (move / rotate / animate it as usual) and when its tip comes within *reach* of the hole it bends toward it, enters along the hole's arrow, narrows to fit and what passes the rim folds away inside (vertex collapse, so it exports everywhere and never cuts anything else). The hole is pinned to the layer it was drawn on and follows it. Inspector: reach, fit, hidden inside, hole width, surface give. Old path holes get a "Switch to an attracting hole" button.
- **Smart canvas selection**: only visible pixels of visible layers are clickable; click the same spot again to dig to the layer below; hovering outlines and names what a click would select; handles label themselves; drags show a move / rotate / scale readout.
- **Canvas action bar**: a single selected layer / group gets a small bar above it (bind to bones, mesh, mask, hole, hide, lock, duplicate, delete). Rarely used inspector sections (Transform numbers, Hierarchy, Attach, Blending, Effects) start collapsed.
- **Deform groups follow the skeleton**: a bone drawn over a deform group's layers (or as a child of one of its bones) joins the group and re-skins it; deleting bones re-skins layers to the bones they still have instead of unbinding them.
- **Spline bend + Portal** (`rig2d/bend.rs`, `x2ui.rs`): inspector `Bend + portal template` on a layer / group; bend path with draggable control points, insertion depth (keyable), length / volume / twist / travelling swelling / pulse, portal opening with hide-beyond mask (a runtime mask kept in sync) and body push / dimple / ripple. Included in previews and all exporters (GLB bakes morph frames). Scripts `tests/input/rig2d_bend_*.json`, `rig2d_liquid2_*.json` (2540x1385 window).
- Blend modes are verified against the W3C formulas by a GPU test (`gpu/blend_test.rs`); masked effect layers by `gpu/mask_fx_test.rs`.
- Test scripts (window 1265x1385, fractions): `tests/input/rig2d_{mesh_tight,weights,keys_select,bones_physics,curves}.json`.
## Rig 2D: selection, locks, delete, toolbar
- **Selection**: click / Shift+click (add) / Ctrl+click (toggle) on the canvas and in the Layers and Bones lists (Shift = range); drag empty space with Select for a box (Alt = fully inside, Shift/Ctrl add); Ctrl+A selects all layers (timeline hover keeps Ctrl+A for keys). Move / rotate / scale gizmo works on the whole selection around the common pivot (rest values in SETUP, keys in ANIMATE). Ctrl+G groups, Ctrl+D duplicates, Del deletes (ANIMATE asks first; keys win while the timeline is hovered). Code: `tabs/rig2d/selection.rs`, `lists.rs`, `chrome.rs`.
- **Locks**: padlock per row; saved in `Ext.locked` / `locked_bones`, undoable; right-click menu has lock-all-others / unlock all.
- Scripts: `tests/input/rig2d_sel_{box,lock,delete,xform,ui}.json` (2540x1385, fractions).
## Rig 2D: attach, opacity, wind, bone chains, cameras
- **Attach vs Bind**: `Attach` (inspector "Attach to bone", right-click > Attach to bone, bone inspector "Attach selected layers", multi-selection "Rig the selection") pins a layer or group rigidly to one bone (no skinning); it keeps its on-screen position, optional Follow rotation / scale, keys are relative to the bone. `Bind` (Mesh & skin) is auto-weight skinning; "Bind selected to this chain" skins several layers to a bone + its children at once. Data: `Ext.scene.attach` (`rig/scene.rs`), applied in `eval_pose` (the bone frame replaces the parent's), so preview, picking, all exporters; GLB makes the node a child of the bone node (filtered follow is baked).
- **Opacity**: 0-100% slider in the Layer / Group inspector (sets every selected item; ANIMATE keys the `Alpha` channel), compact drag value on every layer row, right-click > Opacity. The .glb gets the rest opacity as material alpha (glTF cannot animate it).
- **Wind & gravity** (toolbar SCENE > Wind): global strength / direction dial / speed / turbulence / gusts / seed + global gravity (strength, direction, bone-gravity multiplier), added to every bone with simulate on (per-bone "global wind x" multiplier). Keyable in ANIMATE (rows "Scene: ..." in the dope sheet, `Anim::params` names `env:*`); loop-aware, baked in every export (`rig/phys.rs`, `rig/scene.rs`).
- **Bone chains**: with the Bone tool a new bone auto-parents to the selected bone (head snaps to its tail within 24 px, dotted anchor shown), each new bone becomes selected; Esc ends the chain; Alt+drag draws unparented; clicking a bone / empty space in the Bone tool selects / clears.
- **Cameras** (toolbar SCENE > Camera, Camera view button): a camera is a special group node (layer list, keys, curves, groups, Attach to bone) + `Cam` (resolution presets 16:9 / 9:16 / 1:1 / 4:3 / 21:9 / 720p, safe guides, shake / handheld, Follow with damping, push-in / pan presets). Frame on the canvas (dimmed outside, drag the border to move, round handle rolls, square corner zooms; zoom = 1 / ScaleX). Camera view renders the viewport through the camera. Sprite sheet, PNG frames, GIF, APNG and video render through the active camera at its resolution (render scale multiplies) using the camera transform at each frame; "Exports use the camera" switches back to auto bounds. GLB: orthographic camera node (+ animated translation / rotation, zoom via KHR_animation_pointer).
- Scripts (2540x1385, fractions, aniz.clip): `tests/input/rig2d_{opacity_row,opacity_fade,chain_draw,attach_multi,wind_panel,wind_keys,camera_add,camera_move}.json`; `KILN_SCENARIO=1 KILN_SCENE=1 KILN_EXPORT_DIR=dir` exports a document with a camera, attachment, opacity and wind.
## Build (3D): skins
- Skinning runs on the GPU (`build/shaders/skin.wgsl`, a compute pass that writes the mesh's vertex buffer from rest vertices + joints / weights + joint matrices); posing only re-uploads the matrices.
- Every commit repairs skins against the previous undo state (`BuildScene::fix_skins`): topology edits transfer weights by position (exact for untouched vertices, blended nearest neighbours for new ones); a deleted bone hands its vertices to the nearest surviving ancestor (or the mesh) with an inverse bind chosen so nothing moves. Duplicating a mesh with its bones points the copy at the copied bones.
- Click selection prefers bones / lights / markers over meshes even inside them (distance-scaled tolerance); click a selected bone again to reach the mesh behind it.
## Patterns: infinite canvas
DESIGN mode is one pannable, zoomable canvas showing the tile repeated forever (with the half-drop / brick layout); drawing anywhere edits the one tile. Wheel zooms, middle-drag / Space pans, F recentres, [ ] brush size, hold Alt to pick (loupe shows the colour). Cells up to 512 px, brushes up to 64 px. Brushes: Pencil, Airbrush (soft, flow), Eraser, Fill, Recolor (replace a colour everywhere), Line / Rect / Ellipse, Stamp, Spray, Dither (Bayer density), Hatch (spacing), Shade (lighten / right mouse darken, once per stroke), Smudge, Picker.
## View helpers, mini preview, Manga button
- Rig 2D: **H** (or the eye button in VIEW) hides every helper drawn over the picture (bones, meshes, handles, hole / mask gizmos, the action bar) while clicks and drags keep working; **P** opens a small floating Preview that plays the current clip clean on its own loop (paused = follows the playhead). SCENE > **FILTER** puts a whole-picture look (Manga, cel, pixel art, CRT, VHS, film, glow, glitch) on top of everything; it is a normal effect layer, so exports include it.
- Build / Animate / World: a "bones & helpers" toggle hides bones, lights, cameras, markers, selection outlines and the grid.
- Attract holes no longer deform anything but the object by default; "surface give" > 0 makes only the layer the hole is pinned to give.
## Text & bubbles, view filters, preview
- Rig 2D **Text tool (T)**: click to place Speech / Round / Thought / Shout / Whisper / Caption / SFX lettering, type in the box that appears (double-click a text to edit it again), drag the white dot to aim the tail. Inspector: font (bundled + every system / user font, searchable), size, colours, letter outline, slant, wrap, bubble fill / border / padding / spikes / tail width. Rasterised on the CPU (ab_glyph + SDF shapes) into the layer; the settings live in `Ext::texts` so it stays editable (`rig2d/text.rs`).
- **View filters** (`screenfx/filter.rs`): Manga, Manga + colour, Cel, Pixel art, CRT, VHS, Film, Dreamy glow, Glitch. Build / Animate / World: FILTER menu (run over the finished 3D frame). Rig 2D: SCENE > FILTER keeps one effect layer on top of everything.
- Mini preview (P) is resizable and shows the active camera's framing.
- Patterns: anti-aliased brushes and shapes (toggle off for hard pixels), cells up to 2048 px, brushes up to 256 px; undo is capped by memory.

## Releases and updates
- Source: private `FractalStella/kiln`. Builds: public `FractalStella/kiln-releases` (assets `kiln-linux-x86_64`, `kiln-windows-x86_64.exe`).
- `.github/workflows/release.yml` builds Linux (ubuntu-22.04) and Windows on every push to `master`; when `version` in `Cargo.toml` has no release
  yet it publishes `v<version>` to kiln-releases. So: bump the version, push, and the release appears. Actions > "Build and release" > Run workflow
  re-uploads the current version. Needs the `RELEASES_TOKEN` secret (fine-grained token, Contents read/write on kiln-releases).
- The app checks the latest release at start (not for builds run from `target/`), shows "Update to x.y.z" under the workspace rail, downloads the
  binary for this platform next to the running one, swaps it in and restarts on request (`src/update.rs`). Click the version label to check by hand.
- Windows keeps its settings in `%APPDATA%\Kiln`.

## Godot export (Rig 2D and 3D bundles)
- Rig 2D "Godot" export writes `rig2d.glb`, `rig2d.tscn` (drag it into a scene) and, when needed, `kiln_fx.gd` plus `rig2d_sfx/*.wav`.
- Screen effects travel as shader passes in the glTF extras of a `Kiln_FX` marker node; `kiln_fx.gd` renders a hidden copy of the model in
  per-slice SubViewports (layers between two effect layers are one slice, so an effect only changes what is below it), runs each effect as a
  pass and shows the result on a canvas-sized plane. Every frame the copy mirrors the original's bone poses, node transforms, visibility and
  material overrides, so animate and edit the ORIGINAL model as usual (AnimationPlayer blends, AnimationTree and scripts all show).
- Clip sounds travel as an event table on a `Kiln_SFX` node; the same script plays them when the AnimationPlayer passes their time
  (exports: `sfx_bus`, `sfx_3d`, `sfx_in_editor`). 3D bundles from BUILD / WORLD attach the script to the scene root when clips have sounds.
- Effects match Kiln in Compatibility and Forward+ / Mobile (the display plane decodes the passes from display to linear light there); in Forward+ translucent layers of the model itself blend in linear light, so they look slightly stronger.

## Engines (Godot / Unity)
The rail's EXPORT FOR dropdown (`prefs.engine`, per computer, not per project) picks what exports target: Godot, Unity (URP) or Unity (Built-in). See `src/unity/`.
- Unity exports are a plain `.glb` (needs the `com.unity.cloud.gltfast` package; the editor scripts offer to install it) plus `<name>.kiln.json`. `pkg/KilnBuilder.cs`, installed to `Assets/Kiln`, turns the JSON into prefabs, materials and clips through Unity's own API. Components live in files named after their class, or Unity loses them from prefabs.
- Shaders are written once in Godot's language: `unity/shader.rs` translates Kiln's `spatial` and Screen FX output to ShaderLab/HLSL per pipeline.
- Godot only: live Rig 2D screen effects in the model (bake to a sheet), tonemap and glow, real volumetric fog (Unity gets a ray-box fog shader), shadows received by Kiln custom shaders.
- Shader syntax check without Unity: `KILN_UNITY_DUMP=dir cargo test --release dump_unity -- --ignored`, then `python3 tests/unity/check_shaders.py dir` (glslangValidator with stand-ins for Unity's headers, so it cannot catch clashes with the real ones).

## Side panels
Every side panel's contents go through `theme::fixed_panel`, so content can never resize a panel (only dragging does). Rows inside panels use `horizontal_wrapped`. `cargo test --release panel_overflow -- --ignored --nocapture` draws every workspace with no window at 1600x900 and 1280x720 and lists panels and text that do not fit. Scrollable grids and timelines appear in its CUT lines by design.

## Godot export check
`KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`. Writes real exports with every feature, imports them in a real headless Godot, loads every script, shader, scene and resource, checks the nodes, runs the scenes, plays a clip's sound and plays a dialogue through. It opens no window. Run it after changing anything Kiln exports for Godot.

## Engine settings
`src/unity/godot_table.rs` (generated) and `unity_table.rs` list every plain setting of each engine. `props_ui` shows them; only changed values are stored and exported. URP Volume overrides are set by reflection so Kiln's scripts compile without URP.

## Kiln Studio and Kiln
`./install.sh` installs **Kiln Studio** (every module plus the game engine). `./install.sh --kiln` installs **Kiln** (modules only, no engine). The engine is a patched Godot 4.7; the patches are in `engine-patch/` and rebuilding it is described in `docs/vault/Brain/Gotchas.md`.

## Known gaps and caveats
Full list and handover: `docs/HANDOVER.md` (what works, how to verify, rebuild steps) and `docs/vault/Plans/Gaps.md` (line-by-line open items). In short:
- Games run in their own engine process. They always attach the debugger (about 12% slower on script-heavy games; Debug menu > Run without the debugger turns it off, which also turns off the live inspector, breakpoints and profiler numbers).
- Live reload while playing covers scripts and pictures. Sounds, models and scenes need Play again. Move/Rotate/Scale in the Game tab and profiler watch expressions only exist in the old in-process fallback (`KILN_GAME_INPROC=1`).
- Vulkan renderer only (GL Compatibility projects run on it; 2D matched Godot in a check). No C#/.NET. Windows and macOS are untested (the Windows engine port is written but has not been built yet). Linux/Hyprland is the tested desktop (refresh rate is read with `hyprctl`, else 60 or `KILN_GAME_HZ`).
- Games see one screen the size of the Game pane. Touch, IME, extra windows and OS dialogs from games are not supported.
- Not yet built: stacked tab docks, Library multi-select, multi-cursor/code folding, 3D mesh/shader-graph/skeleton editors, AnimationTree, several Ember language features, parts of the kits, character creator and release tooling. Many screens are covered by automated tests but have never been used by hand with a real mouse and keyboard.
- Verify with `cargo test --release --lib`, `tools/e2e.sh` (engine, about 10 minutes) and `tools/parity.sh 2d|3d` (pixel comparison with plain Godot).
