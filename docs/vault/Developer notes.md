# Kiln (native) — Rust + wgpu + egui

GPU-native rewrite of Kiln. `./install.sh` builds a release binary and installs `kiln-native` (also `kiln-native file.clip|psd|kiln`).

Modules and their notes: docs/vault/Kiln.md "Shelves". For users: `docs/user/` (USER_GUIDE.md, ember.txt).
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

(Per-module notes that used to live here, for Rig 2D, Paint, Patterns, Build skins, text and bubbles, Screen FX, Music and Dialogue, are in docs/vault/Modules/ and in git history before 2026-12-03.)

## Releases and updates
(The 0.31.x releases were made by hand with the recipe in Brain/Now.md; the CI description below is the older route.)
- Source: private `FractalStella/kiln`. Builds: public `FractalStella/kiln-releases` (assets `kiln-linux-x86_64`, `kiln-windows-x86_64.exe`).
- `.github/workflows/release.yml` builds Linux (ubuntu-22.04) and Windows on every push to `master`; when `version` in `Cargo.toml` has no release
  yet it publishes `v<version>` to kiln-releases. So: bump the version, push, and the release appears. Actions > "Build and release" > Run workflow
  re-uploads the current version. Needs the `RELEASES_TOKEN` secret (fine-grained token, Contents read/write on kiln-releases).
- The app checks the latest release at start (not for builds run from `target/`), shows "Update to x.y.z" under the workspace rail, downloads the
  binary for this platform next to the running one, swaps it in and restarts on request (`src/platform/update.rs`). Click the version label to check by hand.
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
The rail's EXPORT FOR dropdown (`prefs.engine`, per computer, not per project) picks what exports target: Godot, Unity (URP) or Unity (Built-in). See `src/services/unity/`.
- Unity exports are a plain `.glb` (needs the `com.unity.cloud.gltfast` package; the editor scripts offer to install it) plus `<name>.kiln.json`. `pkg/KilnBuilder.cs`, installed to `Assets/Kiln`, turns the JSON into prefabs, materials and clips through Unity's own API. Components live in files named after their class, or Unity loses them from prefabs.
- Shaders are written once in Godot's language: `unity/shader.rs` translates Kiln's `spatial` and Screen FX output to ShaderLab/HLSL per pipeline.
- Godot only: live Rig 2D screen effects in the model (bake to a sheet), tonemap and glow, real volumetric fog (Unity gets a ray-box fog shader), shadows received by Kiln custom shaders.
- Shader syntax check without Unity: `KILN_UNITY_DUMP=dir cargo test --release dump_unity -- --ignored`, then `python3 tests/unity/check_shaders.py dir` (glslangValidator with stand-ins for Unity's headers, so it cannot catch clashes with the real ones).

## Side panels
Every side panel's contents go through `theme::fixed_panel`, so content can never resize a panel (only dragging does). Rows inside panels use `horizontal_wrapped`. `cargo test --release panel_overflow -- --ignored --nocapture` draws every workspace with no window at 1600x900 and 1280x720 and lists panels and text that do not fit. Scrollable grids and timelines appear in its CUT lines by design.

## Godot export check
`KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`. Writes real exports with every feature, imports them in a real headless Godot, loads every script, shader, scene and resource, checks the nodes, runs the scenes, plays a clip's sound and plays a dialogue through. It opens no window. Run it after changing anything Kiln exports for Godot.

## Engine settings
`src/services/unity/godot_table.rs` (generated) and `unity_table.rs` list every plain setting of each engine. `props_ui` shows them; only changed values are stored and exported. URP Volume overrides are set by reflection so Kiln's scripts compile without URP.

## Kiln Studio and Kiln
`./install.sh` installs **Kiln Studio** (every module plus the game engine). `./install.sh --kiln` installs **Kiln** (modules only, no engine). The engine is a patched Godot 4.7; the patches are in `engine/patches/` and rebuilding it is described in `docs/vault/Brain/Gotchas.md`.

## Known gaps and caveats
Full list: `docs/vault/Plans/Gaps.md` (line-by-line open items). In short:
- Games run in their own engine process. They always attach the debugger (about 12% slower on script-heavy games; Debug menu > Run without the debugger turns it off, which also turns off the live inspector, breakpoints and profiler numbers).
- Live reload while playing covers scripts and pictures. Sounds, models and scenes need Play again. Move/Rotate/Scale in the Game tab and profiler watch expressions only exist in the old in-process fallback (`KILN_GAME_INPROC=1`).
- Vulkan renderer only (GL Compatibility projects run on it; 2D matched Godot in a check). Scripts are GDScript, Ember or C# (C# needs the separate C# pack and runs in Forge and the Code module on one IDE core, see Modules/Ide). Windows and macOS are untested (the Windows engine port is written but has not been built yet). Linux/Hyprland is the tested desktop (refresh rate is read with `hyprctl`, else 60 or `KILN_GAME_HZ`).
- Games see one screen the size of the Game pane. Touch, IME, extra windows and OS dialogs from games are not supported.
- Not yet built: 3D mesh/shader-graph/skeleton editors in Forge, AnimationTree, several Ember language features, parts of the kits, character creator and release tooling. Many screens are covered by automated tests but have never been used by hand with a real mouse and keyboard.
- Verify with `cargo test --release --lib`, `tools/e2e.sh` (engine, about 10 minutes) and `tools/parity.sh 2d|3d` (pixel comparison with plain Godot).
