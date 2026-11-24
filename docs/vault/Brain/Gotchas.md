# Gotchas

Build / install
- `./install.sh` after every change. A running Kiln keeps old code: the user must reopen it.
- Builds are niced via ~/.cargo/nice-rustc (parallel compiles lagged the PC).
- egui 0.37 API: `App::ui(&mut self, ui, frame)`, `egui::Panel::top/left/..show(ui, ..)`, `ctx.request_screenshot`.

Testing
- NEVER launch the GUI or `--auto-shot`: it moves the user's Hyprland windows. The user tests by hand.
- Safe, windowless: `cargo test --release panel_overflow -- --ignored --nocapture`; looks: `KILN_SHOTS=dir KILN_SHOT_TABS=a,b KILN_SHOT_SAMPLE=1 cargo test --release ui_shots -- --ignored`.
- Godot exports: tests/godot_export/run.sh (headless godot 4.7.2 at /usr/bin/godot). User project: ~/Projects/OOTDream.
- KILN_* hooks and --shot/--probe need cargo test or `--features dev`.

Shell
- zsh does not word-split `$VAR`: use `xargs -0`. `grep` is ugrep. `echo ==` fails in zsh.
- .claude/worktrees holds ~20 stale worktrees: exclude them from find/grep.

- If a window must open (Kiln or Godot), put it on the 1920 px monitor, never the big one: it kicks the user's fullscreen apps away. Check `hyprctl monitors` first.

- Engine test harness (no window): `tools/engine_harness.py` + `tools/kit_test.sh` (needs KILN_GODOT). Windowless screenshots of the Engine tab: see Modules/Engine (KILN_ENGINE_SHOT_* env, extra KILN_ENGINE_SHOT_FILE/HUB/BP/COMPLETE/PAUSED; the FILE var must be set for the later hooks to run).

- Identity rule (2026-11-23): never add UI text saying Godot or a Start-engine step; engine starts itself. Familiar conventions (icons, folder colours) yes, a Godot-style re-skin no.

- Laptop (2026-11-23): Rust via rustup in ~/.cargo, Godot built in ~/Projects/kiln-godot-src (4.7) and kiln-godot-src48 (4.8 beta 4), scons in ~/Projects/kiln-godot-venv (also has Pillow for tools/content_test.sh: run it with that venv first on PATH). `export KILN_GODOT=<engine bin>` for every tools/*_test.sh. Cargo release build is about 5 to 8 minutes.
- Host idle (2026-11-23): any API call wakes the host for 12 frames. Pollers (info, tile/frame/bus info, remote tree) must not count as activity or the host never idles (`Engine::call` skips them).
- `headless --import` aborted once with a core dump, then exited 0 on every retry; `host::import_project` now accepts a failed exit when the class cache exists.
- tools/kit_test.sh waited a fixed 6 and 8 seconds; on slower machines the online test reported FAILED while every check passed. It now polls up to 60 s for the DONE line.
- egui 0.37 tests: drive frames with `ctx.run_ui(RawInput, |ui| ...)`; modifiers only change through `Event::ModifiersChanged`, not through the modifiers inside `Event::Key`.

- Stale engine binary (2026-11-24): godot-src keeps its own copy of `platform/linuxbsd/kiln/*`. After pulling engine-patch changes, `cp engine-patch/kiln/* godot-src/platform/linuxbsd/kiln/`, then `~/Projects/base/godot-venv/bin/scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no -j12` (incremental 13 s) BEFORE `./install.sh`. Symptom of a stale binary: Game pane stuck on "Starting the game" (no `<shm>.game` file). No version check exists yet (ClunkAudit P0-1).

- Text overlap detector (theme::text_overlaps): compare per-row rects with `rect_without_leading_space()`, never `galley.rect` (a label inside a wrapped layout includes the space of the widgets before it: false positives). Toasts live on a higher layer but flatten into the same shape list, so tests clear `toasts` and `take_notes()` every frame. A left group + right_to_left group in one `ui.horizontal` overlaps when the row is narrower than both: use `theme::bar_row` (measures the natural widths, remembers them, wraps the right group to a second row and `request_discard`s the frame once).
- Painted text in a fixed box (cards, tiles, graph nodes) must go through `theme::text_fit` or a painter clipped to the box; `painter.text` happily draws past the edge.
