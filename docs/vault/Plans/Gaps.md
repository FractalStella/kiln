# Gaps: what is not done yet (open items only)

Rule (owner): when something is skipped, deferred, stubbed, untested or partly done, add a line here the same turn. When it is done, DELETE the line and say how in Brain/Log/<month>.md (no archive file). Everything about unifying the IDE, 2D canvas and 3D engine lives in Brain/Now.md, not here.
Checked against the code on 2026-12-03.

## Open
- Code module: (1) no inlay hints (egui TextEdit cannot hold virtual text without breaking caret positions); (2) the Godot GDScript debugger is not wrapped as a `DebugSession`, and C# breakpoints in Godot games only work from the Code module (F5 in a folder with project.godot + .csproj), not from Forge's Play; (3) no stdin file while debugging; (4) Python, TypeScript and Go language servers are only found on PATH, not downloaded (rust-analyzer is downloaded); (5) no shared open-file registry (Code reloads files changed on disk instead); (6) one key map for all modules; (7) a Home card picture for Code.
- KLN-362: no screen-by-screen density pass (only Compact / Comfortable / Large presets); do it from a screenshot run.
- Q35: exported games use the Kiln icon by default; the owner has to say whether the wish is the project icon or no Kiln icon.
- Model and Level toolbars still stack two rows with six similar dropdowns (design critique 2026-12-03): group snapping and pivot/orientation into popovers.
- Tests missing: an e2e test for retexture (reimport a sprite with unsaved node edits, nodes stay).
- PureRef import (Ref): drawings (strokes), note text colours, backgrounds and fonts, animated GIF playback state and PureRef 1.x boards are not imported (drawings and missing pictures are reported). Notes rotate as boxes but their text is drawn unrotated.
- Not hand-tested, only compiled and rendered headless: see Brain/Now.md "Not hand-tested".
- CI (`.github/workflows/ci.yml`, Linux program and engine jobs in `release.yml`, `tools/build_engine_linux.sh`, 2026-12-05): written, YAML and shell syntax checked, never run. First run will show missing system libraries or GPU tests failing on software Vulkan (mesa lavapipe).
- Godot API at build time (2026-12-05): `build.rs` output checked against the old files (6 of 7 lists identical or same lines, docs identical to Godot 4.7; `classes` now Godot 4.7's documented classes, 52 old entries from another Godot build gone). The unit test binary could not be built in the cloud sandbox (out of memory), so unit tests were not run there. The Trail kind (`Trail3D`, Godot 4.8 only) was removed from the Forge catalog; add it back when Kiln moves to 4.8.
- Examples on the fly (2026-12-05): compiled only. Not run: `shell::audit::every_example_opens_with_its_work` (now builds each module's example in place) and a look at the five newly shipped examples (Pose, Rooms, Rig, Model, Assets) in a real window.
- App icons generated from `assets/icons/kiln.svg` (2026-12-05): pixel-checked against the old PNG/ICO, but the Windows exe icon (ICO with PNG entries) not seen on real Windows.
- Release pipeline (2026-12-06): `tools/release.sh` dry-run tested in a throwaway clone; `release.yml` YAML-checked only, never run. Unknown until the first tag: `dist` (fat LTO) build time and memory on GitHub runners (fall back to `--release` if too slow), the native Windows build (shipped builds used to be llvm-mingw cross builds), and whether the `KILN_RELEASES_TOKEN` secret exists. Website deploy and the C# pack stay manual.
