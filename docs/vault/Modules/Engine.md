# Engine
- Tab id: `engine` · module `engine` (shelf GAME, no extension)
- Source: src/tabs/engine.rs (tab), src/tabs/engine/host.rs (child process + frames), assets/engine/kiln_host.gd (host script), engine-patch/ (our additions to Godot's source)
- See [[Engine]] (plan) · [[Projects]] · [[Workflow]]
## How it works (R2)
Godot 4.7 (MIT, Juan Linietsky and contributors: credit in About) is built from source (~/Projects/base/godot-src, tag 4.7-stable) as an EDITOR executable with `engine-patch/` applied: a windowless display server `kiln` (headless + real Vulkan RenderingDevice, no surface) and a host loop (`--kiln-shm <file>`) that: reads commands on stdin, runs one Godot frame, copies the `KilnView` SubViewport to a shared-memory file (header: magic KFRM, w, h, seq; then RGBA). Kiln starts it as a CHILD PROCESS (a Godot crash cannot take Kiln down; switching project = restart), reads frames with pread, draws them as an egui texture, forwards mouse/keys.
Protocol: Kiln -> host lines `eval <len>\n<gdscript>` (script has `func run()` returning a string), `mouse x y buttons changed pressed wheel`, `key code unicode pressed mods`, `quit`. Host -> Kiln stdout: `\x01KILN READY`, `\x01KILN R <len>\n<reply>`; any other line is Godot's own log.
Play = load the project's main scene under `KilnView` (a game that calls `change_scene` escapes the view: known limit).
## Build the engine (Linux)
`python3 -m venv ~/Projects/base/godot-venv && ~/Projects/base/godot-venv/bin/pip install scons`, copy `engine-patch/kiln` into godot-src/platform/linuxbsd/, apply linuxbsd.patch, then
`scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no -j10` (nice it). `./install.sh` copies bin/godot.linuxbsd.editor.x86_64 to data_dir/engine/kiln-godot.
## Gotchas
- `pkill -f scons` inside a Bash call kills the call itself: use `pgrep -f 'godot-venv/bin/sco[n]s'`.
- Windows/macOS hosts not built yet; GDScript host only (no C# build: module_mono_enabled=no).
- First start imports the project headless (`--import`), then starts the host.
