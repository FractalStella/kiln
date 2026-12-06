# Tools

| Script | What it does |
|---|---|
| `build_engine_windows.sh` | Build the engine for Windows from a Godot 4.7 checkout. |
| `build_icon_font.py` | Rebuild `assets/fonts/KilnIcons.ttf` from pinned Noto fonts (downloaded and checksum-checked; needs `pip install fonttools`). |
| `build_windows.sh` | Cross-build Kiln for Windows on Linux (local; releases are built natively by CI). |
| `check.sh` | Compile everything, tests included; print errors only. |
| `content_test.sh` | Check the tile, sprite-frame and audio-bus engine APIs. |
| `dump_class_members.gd` | Dump engine class members. |
| `gdcheck.sh` | Parse-check `engine/host/*.gd and engine/tools/*.gd` (run after editing them). |
| `kitcheck.sh` | Parse-check `engine/kit/*.gd` and the dialogue addon scripts (run after editing them). |
| `e2e.sh` | Engine UI tests against a real engine process, no window. Needs `KILN_GODOT`. |
| `engine_harness.py` | Helper for talking to the engine from scripts. |
| `engine_lint_conformance.py` | Compare Kiln script checking with the engine. |
| `engine_lint_probe.gd` | Engine side of the script-check comparison. |
| `fetch_godot_docs.sh` | Fetch Godot 4.7's class reference XML and editor icons into `target/godot-docs` for `build.rs` (not needed with `../godot-src`). |
| `kit_test.sh` | Run the Kiln Kit runtime tests in the engine. |
| `package.sh` | Make the downloadable Linux archive. |
| `package_csharp.sh` | Make the optional C# download. |
| `release.sh` | Start a release: `tools/release.sh X.Y.Z "notes"` sets the version, commits, tags and pushes; CI does the rest. |
| `parity.sh` | Compare pixels: plain Godot against the Kiln game pane. |
| `roundtrip_compare.py` | Manual check: what Kiln saved against the original scenes. |
| `s.sh` | Search the sources, with long lines cut short. |
| `stage_view_test.sh` | Check the Stage viewport helpers in the engine. |
| `test.sh` | Run the tests (quick or full, chosen from what changed). |
| `test_windows.sh` | Run the Windows checks. |
| `view_parity.py` | Compare viewport pixels (data in `view_parity/`). |
| `xform_test.sh` | Check the transform tools in the engine. |
