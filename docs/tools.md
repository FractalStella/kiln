# Tools

One line per tool in tools/ (and release.sh at the root). Filled in as each tool is reviewed.

- `release.sh` (root): builds Linux, Windows and the Blender scripts (engines when changed), then commits, tags and publishes to kiln-releases.
- `install.sh` (root, owner runs it by hand): release build, installs `kiln-native` on Linux; `--kiln` for the edition without the engine. `install.ps1` is the Windows one.
- `s.sh PATTERN [path] [max-hits]`: search the sources; prints file, line and the text around each match, 40 hits at most.
- `check.sh`: quick `cargo check` of both editions (Kiln Studio and Kiln, tests included); prints errors only.
- `gdcheck.sh`: check that engine/host/*.gd and engine/tools/*.gd parse; run after editing them.
- `kitcheck.sh`: check that engine/kit/*.gd and the dialogue addon scripts parse; run after editing them.
- `build_windows.sh`: cross-build Kiln for Windows on Linux with llvm-mingw (release.sh uses it).
- `build_engine_linux.sh` / `build_engine_windows.sh`: build Kiln's patched Godot 4.7 engine and pack it as a download.
- `build_templates.sh`: build Kiln's export templates (Linux, optionally Windows) from the patched engine into dist/templates.
- `slim_templates.sh [2d|small]`: build a smaller Linux release template without 3D/VR (2d) or a few modules (small).
- `fetch_godot_docs.sh`: download Godot 4.7's class reference and editor icons for build.rs (not needed with ../godot-src).
- `build_icon_font.py`: rebuild Kiln's icon font from pinned Noto fonts.
