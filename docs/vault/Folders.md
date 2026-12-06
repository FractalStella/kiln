# Folders

What each folder is for and who uses it. One short entry per folder, added once the folder has been reviewed (owner review, started 2026-12-05). Code layout inside `src/`: root `ARCHITECTURE.md`. Planned changes: [[Architecture]].

## `.github/`
CI on GitHub Actions. `ci.yml`: every push to master, Linux compile (with and without the engine) and unit tests. `release.yml`: on `v*` tags, Windows and Linux programs and engines, uploaded to the `build-<version>` pre-release. Details: [[Workflow]].

## `engine/`
Everything that runs inside Godot (Forge's engine), shipped with Kiln.
- `patches/`: Kiln's changes to Godot 4.7 (`*.patch`) and the C++ host (`kiln/`). Applied by `tools/build_engine_linux.sh` / `build_engine_windows.sh`.
- `host/kiln_host.gd`: the GDScript half of Forge's host; runs in the engine process and answers Forge's JSON commands (scene view, play, animation, tiles, resources...). Built into Kiln (`src/modules/engine.rs`), written to disk per session. 6,939 lines, to be split.
- `tools/`: one-shot headless scripts. `convert_model.gd` (model to glTF, `formats/import/convert.rs`), `kiln_webp.gd` (WebP, Forge pictures), `kiln_mod_sign.gd` (mod keys and signing, Forge mod tools), `kiln_lint_server.gd` (Godot's GDScript check, `lang/lint_worker.rs`).
- `export/`: scripts Kiln writes into exported Godot projects: Scenes title menu and viewer (`kiln_scene_*.gd`, `src/modules/scenes.rs`), Level entities and test player (`scene3d/entities.rs`, `play.rs`), Rig import fix and effect runner (`kiln_rig_import.gd`, `kiln_fx.gd`, `formats/export/godot_out.rs`).
- `kit/`: the Kiln Kit, GDScript game systems (save, events, maps, quests, VN, battle...) copied into games as an addon (`src/modules/engine/core/hub.rs`). See [[Modules/Kit]].
Parse checks: `tools/gdcheck.sh` (host, tools), `tools/kitcheck.sh` (kit).

## `assets/` (in review)
- `icons/kiln.svg`: the Kiln logo, the only source. `build.rs` draws `OUT_DIR/icons/kiln-256.png` (window icon, `main.rs`) and `kiln.ico` (Windows exe, 7 sizes, PNG entries). Also the Linux desktop icon (`install.sh`, `package.sh`) and the default icon of new Forge projects (`newgame.rs`).
- `modules/`: hand-drawn pictures for the home screen module cards, `<module id>.png|jpg|webp`, 16:10 (README inside). None drawn yet; `build.rs` turns whatever is there into `picture_of` (`OUT_DIR/module_pictures.rs`, used by `src/app/home.rs`).
- `licenses/`: licence texts for bundled art and fonts (`OFL.txt`, `Inter-LICENSE.txt`, `KilnIcons-OFL.txt`, `NOTICE.txt`) and the fixed text of the credits list (`credits.txt`, `c_libraries.txt`). `build.rs` builds the About credits from them plus every crate's licence.
