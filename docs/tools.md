# Tools

One line per tool in tools/ (and release.sh at the root). Filled in as each tool is reviewed.

- `release.sh` (root): builds Linux, Windows and the Blender scripts (engines when changed), then commits, tags and publishes to kiln-releases.
- `install.sh` (root, run by hand): release build, installs `kiln-native` on Linux; `--kiln` for the edition without the engine. `install.ps1` is the Windows one.
- `s.sh PATTERN [path] [max-hits]`: search the sources; prints file, line and the text around each match, 40 hits at most.
- `check.sh`: quick `cargo check` of both editions (Kiln Studio and Kiln, tests included); prints errors only.
- `gdcheck.sh`: check that engine/host/*.gd and engine/tools/*.gd parse; run after editing them.
- `kitcheck.sh`: check that engine/kit/*.gd and the dialogue addon scripts parse; run after editing them.
- `build_windows.sh`: cross-build Kiln for Windows on Linux with llvm-mingw (release.sh uses it).
- `build_engine.sh linuxbsd|windows`: apply engine/patches to a Godot 4.7 checkout (`GODOT_SRC`, required) and build the engine there, incrementally; writes bin/kiln-patches.txt so Kiln can tell when the engine is out of date. Run it after pulling changes to engine/patches.
- `build_engine_linux.sh` / `build_engine_windows.sh`: clone Godot 4.7 if needed, build with build_engine.sh, and pack the engine as a download.
- `build_templates.sh`: build Kiln's export templates (Linux, optionally Windows) from the patched engine into dist/templates.
- `slim_templates.sh [2d|small]`: build a smaller Linux release template without 3D/VR (2d) or a few modules (small).
- `fetch_godot_docs.sh`: download Godot 4.7's class reference and editor icons for build.rs (not needed with ../godot-src).
- `build_icon_font.py`: rebuild Kiln's icon font from pinned Noto fonts.
- `test.sh`: run the tests (picks quick or full; full adds the engine tests); each window and engine test runs in its own sealed process, four at a time; logs in target/test-logs.
- `view_parity.py 2d|3d`: compare Forge's editor view with the running game, no window (needs KILN_GODOT).
- `engine_lint_conformance.py`: run Godot's own GDScript test suite through Kiln's engine checker and compare lines, codes and messages.
- `KILN_INPUT=script.json kiln-rs --tab <id> --auto-shot out.png`: play scripted mouse and keyboard input into a module, then screenshot it (script format: top of src/inject.rs). Opens a window: only when the user asks.
