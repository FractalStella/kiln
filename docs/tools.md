# Tools

One line per tool in tools/.

- `release.sh`: builds Linux, Windows and the Blender scripts (engines and export templates when godot/patches changed; web and Android templates only when the change can reach those games), then commits, tags and publishes to kiln-releases.
- `release_preview.sh` (run through `release.sh X.Y.Z-alpha.N` or `X.Y.Z-beta.N`): a test build. Runs `test.sh all`, builds Linux and Windows (and both engines when godot/patches changed; `--engine` / `--no-engine`) with that version (Cargo.toml unchanged), uploads to kiln.genofrac.com/downloads/preview with `preview_deploy.sh`, checks the SHA256 of each file as served, then writes channels.json, which alpha and beta installs read for updates. Keeps the newest 8 and tags locally. `KILN_PREVIEW_DEST=folder` is a dry run into a folder. Betas are normally built by CI instead: docs/releasing.md.
- `preview_manifest.py`: reads and writes that channels.json, and picks the next beta version (base: the bump from the newest build; next: the beta number) (release_preview.sh and the beta workflow use it).
- `preview_deploy.sh`: puts a built test build on the site with rsync only (upload, check each file as served, then channels.json, then prune); release_preview.sh and the beta workflow use it.
- `ember_notify.py`: tells Ember a build is live (announce now, "Shipped in" comments on QA cards); used by the beta workflow, never fails it.
- `install.sh` (run by hand): release build, installs `kiln-native` on Linux; `--kiln` for the edition without the engine.
- `s.sh PATTERN [path] [max-hits]`: search the sources; prints file, line and the text around each match, 40 hits at most.
- `pieces.sh [lower]`: counts, in seconds and without building Kiln, what the shared UI pieces replace (docs/architecture.md, Shared pieces); fails when a file has more than its line in tests/unit/ui/pieces_baseline.txt. `lower` writes the new counts after you removed or moved some, and refuses if a job's total went up. check.yml runs it on every push.
- `check.sh`: quick `cargo check` of both editions (Kiln Studio and Kiln, tests included); prints errors only. Uses one compile job per ~2 GB of free memory (KILN_JOBS overrides it). Cloud sessions do not run it: compiles run on CI (CLAUDE.md).
- `gdcheck.sh`: check that godot/host/*.gd and godot/tools/*.gd parse; run after editing them.
- `ink_check.sh`: plays, saves and loads the stories in tests/ink with the engine's Ink player, without building the engine; run after editing godot/patches/module/ink.
- `engine_module.sh`, `fetch_inkcpp.sh`: put Kiln's game-side module, and the Ink player library it uses, into a Godot checkout; the engine and template builds run them.
- `kitcheck.sh`: check that every game package in godot/addons/ parses; run after editing them.
- `eframe.sh update VERSION | save | diff`: Kiln's patched eframe (vendor/eframe = crates.io release + vendor/eframe.patch). `update` fetches a release, re-applies the patch and moves the egui family in Cargo.toml and Cargo.lock; `save` rewrites the patch after a hand edit; see docs/dependencies.md.
- `build_windows.sh`: cross-build Kiln for Windows on Linux with llvm-mingw (release.sh uses it).
- `build_engine.sh linuxbsd|windows|patches` (`patches`: apply them and stop, for a checkout that only builds templates): apply godot/patches to a Godot checkout (version in godot/patches/VERSION) (`GODOT_SRC`, required) and build the engine there (`KILN_MONO=yes`: the C# engine), incrementally; writes bin/kiln-patches.txt (an id of every patch file but README.md); Kiln refuses an engine whose id differs from its own. Run it after pulling changes to godot/patches.
- `build_engine_linux.sh` / `build_engine_windows.sh`: clone Godot (godot/patches/VERSION) if needed, build with build_engine.sh, and pack the engine as a download.
- `build_templates.sh`: build Kiln's export templates (Linux, Windows, web, Android and the slim 2D players; KILN_TEMPLATES_PLATFORMS picks some) from the patched engine into dist/templates; fetches Emscripten and the Android SDK into ../toolchains the first time (Android also needs Java 17).
- `pack_templates.sh desktop [web] [android]`: zip dist/templates into the downloads Forge finds by name, each with the id of the engine patches (`patches_id.sh`); Kiln downloads a pack again when its id is not Kiln's own.
- `slim_templates.sh [2d|small] [linux|windows]`: build a smaller release template without 3D/VR (2d) or a few modules (small).
- `shots.sh`: pictures of every window, before and after your branch, built and taken on GitHub (docs/testing.md).
- `setup.sh`: run once on a new machine before `check.sh` (not in cloud sessions, which use CI): installs the system libraries CI uses (apt), fetches Godot's docs when there is no ../godot-src, and says when the engine for kitcheck/gdcheck is missing.
- `fetch_godot_docs.sh`: download the class reference of the Godot in godot/patches/VERSION and editor icons for the build script (build/) (not needed with ../godot-src).
- `build_icon_font.py`: rebuild Kiln's icon font from pinned Noto fonts.
- `test.sh [--changed|<module>|engine|shared|window|all|<path>]`: run the tests for one part (docs/testing.md); each window and engine test runs in its own sealed process, four at a time; logs in target/test-logs. `KILN_TEST_PLAN=1` prints what would run.
- `view_parity.py 2d|3d`: compare Forge's editor view with the running game, no window (needs KILN_GODOT).
- `engine_lint_conformance.py`: run Godot's own GDScript test suite through Kiln's engine checker and compare lines, codes and messages.
- `KILN_INPUT=script.json kiln-rs --tab <id> --auto-shot out.png`: play scripted mouse and keyboard input into a module, then screenshot it (script format: top of src/inject.rs). Opens a window: only when the user asks.
- `e2e.sh`: Forge's UI tests against a real engine process, no window (needs KILN_GODOT; about 10 minutes).
- `parity.sh 2d|3d`: compare pixels between plain Godot and Forge's game pane.
- `content_test.sh`, `stage_view_test.sh`, `xform_test.sh`, `undo_test.sh`, `open_save_test.sh`, `kit_test.sh`: engine-side checks of the tile, sprite-frame and audio-bus APIs, the Stage viewport helpers, the transform tools, undo of what Forge's panels change, scenes that wait for pictures not imported yet (also `undo_test.sh`), scenes that open and save without losing anything, and the Kiln Kit runtime.
- `engine_harness.py`: shared helper those engine checks use to talk to the engine (`call`) and to check (`check`); one failed check makes the script end with an error.
- `engine_lint_probe.gd`: the engine side of `engine_lint_conformance.py`.
- `dump_class_members.gd`: prints an engine class's members (used by the fx_script_lint test).
- `build_csharp.sh`: build the optional C# download from the patched engine (C# engine for Linux and Windows, GodotSharp assemblies, NuGet packages, C# templates) and pack it with `package_csharp.sh`; release.sh runs it with the engines. Needs LLVM_MINGW and the .NET SDK.
- `package_csharp.sh linux|windows`: pack built C# engines into the download (build_csharp.sh calls it).
