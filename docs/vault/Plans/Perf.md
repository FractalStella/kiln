# Performance audit (2026-11-25)

Measured on this machine with `perf_report` (src/tabs/engine/perf.rs, `cargo test --release --lib perf_report -- --ignored --nocapture`, a 20,000-file project) and `e2e_timings_report_for_open_play_and_stop` (needs the engine). Godot/Unity rows are general knowledge, not measured here.

## Numbers
| What | Kiln now | Notes |
|---|---|---|
| New project to engine ready | 2.6 s | includes first import and host start |
| Play to first game frame | 0.54 s | Stop 0.15 s |
| Idle editor frame | 0.8 ms avg, 3 ms worst | |
| Kiln binary | 74 MB | whole suite of modules in one exe |
| Project walk, 20k files | 14-30 ms | now on a background thread |

Godot refreshes nothing by itself when files change outside the editor (you reload the project); Unity re-imports on focus but stalls the UI while it does and needs 10+ GB of installs. Kiln now behaves like neither: a watcher thread notices changes within a second and the UI never waits for it.

## Weak points found and fixed
1. The UI thread walked the whole project every 4 s (file list), every 6 s (Home "heat"), every 4 s (variables panel), every 8 s (export report) and every 1.5 s while playing (assets). With 20k files that is 15-105 ms per walk, each one a visible hitch. Now one background watcher (watch.rs, 1 s while focused, 4 s unfocused, backs off when slow) and a generic background cache (bg.rs) feed all of them.
2. The file list silently stopped at 4,000 rows: in a big project the Library and Files list were incomplete. Cap is now 150,000 and the scan is asynchronous.
3. Library thumbnails were decoded on the UI thread (a 4k picture is 50-100 ms) and cached forever: edit a picture elsewhere and the thumbnail stayed old. Now decoded on a 2-thread pool and refreshed when the file changes.
4. External changes needed a manual reload (the Godot problem): changed pictures, sounds and models are re-imported by themselves after the file settles (0.9 s), the open scene reloads when a changed asset is used in it or the scene file itself changed (if you have unsaved edits you get a warning instead), open script tabs pick up outside edits (or warn when you have unsaved edits), and new `class_name` scripts appear in Add node without a restart.

## Found, not fixed (next)
- Play walks the project twice (`compile_all`, `check_scripts`) and runs one engine process per changed script on the UI thread: a hitch on the first Play after editing scripts. Move to the watcher: check scripts in the background when they change.
- `scan_project_classes` reads every .gd synchronously (debounced now, still a hitch on huge projects).
- Engine start serialises `--import` and the host start (about 1.5 s of the 2.6 s on a new project).
- Binary size 74 MB: split rarely used modules (Build, Pixel, Paint) behind lazy loading or feature flags.
- Exported games: the engine template is the full Godot web/desktop template (about 10 MB downloaded for web); a slim template needs its own engine build.
