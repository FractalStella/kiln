# Kiln handoff: where the work stands

Read this first if you are picking the work up. Keep it current: update the "Status" list whenever a step lands.

## Rules from the owner
- After any Kiln edit run `./install.sh` yourself. Decide and report; do not ask for approval on ordinary choices.
- NEVER launch the Kiln GUI or `--auto-shot` (it moves their Hyprland windows). Only `cargo test --release --offline`.
- Windowless UI screenshots are fine: `KILN_SHOTS=dir KILN_SHOT_TABS=font KILN_SHOT_SAMPLE=1 cargo test --release ui_shots -- --ignored`.
- Short answers, save tokens. Commit / push / publish a release only when asked. Use they/them for the owner.

## What Kiln is
Rust + eframe/egui 0.37 + wgpu. One source crate (`kiln-rs`). Workspaces are `Tab` implementations in `src/tabs/` (trait in
`src/tabs/mod.rs`); the window, rail, project open/save, prefs and autosave are in `src/shell.rs`; look and widgets in `src/theme.rs`.

## The suite plan (current, decided 2026-11-14)
One program, one window. Home screen = the wall (a red-brick chimney lit by embers from below); each module the user has is a
glazed brick in it. Clicking a brick opens that module in the same window; a "Wall" button (and Alt+Left) goes back. Modules
the user does not have are not shown; the hole in the wall opens "Add modules". Each module keeps its own open file, save
type, recent list and unsaved state while you move between them.

Phase A (this session): all module code is inside the one program; "adding" a module puts it on the wall (no download yet).
Phase B (later): modules become real downloads loaded into the same window (shared engine as a Rust dylib + one small dylib
per module, built together in CI, version-locked). Phase A keeps the module table and per-module state so B only changes
where the code comes from. The owner explicitly wants B ("dont have them all downloaded").

Visual identity (owner's words: chimney, red bricks, glowing embers from below, cozy wood cabin, no gradients, 3D-like):
- `src/hearth.rs`: palette, ceramic glaze colour per module, module marks, baked textures: brick wall (`bake_wall`) and cedar
  beam (`bake_beam`), and `glazed_brick` for small bricks drawn in UI. Light comes from below: lower brick faces catch ember
  light, top faces fall into shadow, in discrete bevel faces and per-course steps, never a smooth screen gradient or gloss.
- The cedar beam is the header everywhere: across the top of the wall, and as every module's top bar.
- Surfaces: red-charcoal (soot) ramp, cream text, ember orange accent, brass for secondary. Not yellow-brown, not blue/grey.
- Nothing animates on its own (owner gets dizzy). Hover/press feedback only.

## Status (2026-11-14, evening)
- [x] One window. Home is the Wall tab; each opened module stays open as a tab in the strip across the top (`Shell::tab_strip`,
      `open`, `Act::CloseTab`, Ctrl+W, Ctrl+Tab, middle-click, tabs remembered in `Prefs.open_tabs`). Under a module's tab,
      `Shell::module_bar`: File, the open file, the module's workspaces, the export engine.
- [x] Per-module documents (`ModDoc`); unsaved only counts after the user clicked/typed in that module (`touched`) and the
      fingerprint covers only the module's own workspaces. Fixes the close prompt appearing on the wall with nothing changed.
- [x] Wall (`home.rs` + `hearth.rs`): dark chimney lit only from the ember bed, small bricks (150x46, real proportions) centred
      right of a "Recent files" panel (search, files across modules, Open...). Based on: home screens should lead back into
      recent work (Creative Cloud, Revit, CorelDRAW, Windows Start) and warm low-light dark themes (Warp).
- [x] Module downloads exist and work (Linux): engine = `src/lib.rs` built as rlib + dylib; `src/plugins.rs` loads module files
      (`kiln_module` entry, ABI = version); crates in `modules/<id>` reuse the engine's own source via `#[path]` (the `.keep`
      folders are needed for those paths). `./install.sh --split` builds and installs it; `kiln-rs --check-modules <dir>` loads
      files without a window (all nine pass). Adding a not-installed module downloads
      `kiln-<id>-<version>-linux-x86_64.so` from the release repo and loads it live; wall modules missing their file (fresh
      start, after an update) are fetched on start.
- [!] Measured: the split build is ~80 MB before any module (engine .so 78.5 MB + std 2.9 MB) vs 43 MB for the all-in-one
      program, because a shared library keeps all its code and cannot use LTO; opt-level "s" did not help. So the default
      install stays all-in-one. Downloads would only pay off if the heavy modules (Rig, Build/Animate, Paint, Texture, Audio,
      Assets) also moved out of the engine, which needs untangling `build`/`library`/`shaders`/`rig2d` first.
- [ ] Publishing (needs the owner's go): CI does not build module files yet; a release would need the split build job and the
      engine bundle (program + libkiln_rs.so + libstd) for self-update (`update.rs` swaps a single file today).
- [ ] Windows: plugins would hit the DLL export limit; Windows stays all-in-one.
- [ ] Nothing committed or pushed. Tests: `cargo test --release --offline` (355 pass).

## Added 2026-11-14 (late)
- Build split into two modules on one code base (`build::Kind`): Model (`build::scene_handle`, shared with Animate) and Level
  (`build::level_handle`, shared with World); tool palette filtered by `Kind::allows`. Old "build/" entries load into both;
  `.kbuild` opens in Level; prefs migrate build -> model + level. Shelves: ART, 3D, LEVELS, SOUND, WRITING, PLANNING.
- New modules (all compiled in, specs were in docs/modules and are now implemented): `tabs/particles.rs` (CPU sim, Godot
  CPUParticles2D export, sheet/GIF), `tabs/tiles.rs` (Godot TileMapLayer `tile_map_data` = u16 format + 12 bytes per cell,
  TileSet with physics polygons: written from memory of Godot 4.3+, not yet opened in Godot), `tabs/refboard.rs` (arboard
  clipboard images, AlwaysOnTop), `tabs/rooms.rs` (software rasterizer, near-plane clipping, id buffer for picking, 2x
  supersampled export), `tabs/foley.rs` (reuses sfx decode/play/bank and studio Recorder), `tabs/playtest.rs` (posts
  `mailbox("board","card")`, Board consumes it).

## Owner's design rules (learned the hard way, 2026-11-13/14)
- Keep Kiln's identity: kiln/chimney, red brick, ember light from below, cozy wood cabin. Colourful module glazes.
- Rejected: neutral grey restyle, brown "poop" palette with glows, navy blue, flat bootstrap card grids, stretched/huge
  bricks, showing modules that are not installed, Scratch-like vector scenes, intro/entrance animations (dizzy), gradients,
  glossy highlights. 3D-like means real depth (bevels, recessed mortar, lighting), not gradients.
- One window; modules open inside it with a way back. Plan first, check renders before installing, don't wing it.
- Pose human bodies: assets/humans/*.khm are Blender Studio Human Base Meshes v1.4.1 (CC0), base level, exported with Blender (quantised u16, zlib). Skeleton auto-fitted in pose.rs load_human.
- Pose stylised figures: assets/humans/stylized_*.rig = Quaternius Universal Base Characters (CC0, free Standard pack, Superhero bodies), imported through rig_from_scene and baked (zlib JSON Rig). Teen models deliberately not used.
