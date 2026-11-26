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
- Shell vs tab keys (2026-11-24): `consume_key` ignores an extra Shift/Alt (`matches_logically`), so check the Shift variant first or use `shell::take_key` (exact). The Shell must not consume a shortcut for a module that cannot use it (Engine has no files, so no Ctrl+S/N in the Shell). A canvas that wants every key registers with `tabs::raw_key_owner(id)`; the Shell then consumes nothing while that id has focus.
- A real keyboard sends `Event::Key` and, right after it, `Event::Text` for the same press (winit); kittest sends only what you give it. Test input must push both in one frame (`h.input_mut().events.extend(..)`), and anything that forwards keys has to fold the text into the key press (`game_view::translate_keys`).
- Game input state (Input singleton, pressed keys, actions, mouse mode) lives in the engine process and survives Stop/Play; `_api_stop` releases everything (`_release_pressed`). Key releases sent after Stop go to the Stage viewport, not to Input.
- Godot stretch with letterbox (canvas_items + keep): the captured texture excludes the bars, but `Input.parse_input_event` wants window coordinates; the pane adds `(sent size - frame size) / 2`.
- Embedded viewports (egui_kittest) do not behave like a real second window: `game_window` cannot be tested windowless.


## Engine host exit crash (2026-11-25)
Every host and game process dumped core (about 20 MB in /var/lib/systemd/coredump, 41 files / 1.2 GB by now) because the async frame readback callback writes into the shm map after `munmap` at shutdown. The map is no longer unmapped (the OS does it). Also: stdin hang-up (POLLHUP) now quits the host, so a dead Kiln no longer leaves engine processes running. Delete old dumps with `sudo rm /var/lib/systemd/coredump/core.kiln-godot.*`.

## The debugger costs about 12% on script-heavy games (2026-11-25)
The game always attaches the debugger (live inspector, breakpoints, profiler numbers). Measured on a 400k-iteration GDScript loop per frame: 10.17 ms with it, 9.09 ms without; plain headless Godot 9.63 ms. Same as running from the Godot editor. Debug menu > "Run without the debugger" (or env KILN_NO_DEBUGGER=1) turns it off for the next Play.

## Rebuilding the engine from scratch (2026-11-25)
Godot 4.7 source in ../godot-src with these changes (all kept in engine-patch/): `git apply engine-patch/linuxbsd.patch engine-patch/scene_tree.patch engine-patch/rd.patch engine-patch/object.patch`, then `cp engine-patch/kiln/* platform/linuxbsd/kiln/`. Build: `scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no -j12`, then `./install.sh`. object.patch: scripts get placeholder instances while scripting is disabled (otherwise saving a scene drops its scripts and exports). linuxbsd.patch: `--kiln-shm <path>` is removed from the arguments before Godot parses them (the path was read as a scene argument).
- Ember round trip (gd -> C#-like -> gd) is checked by running Godot's own parser on rewritten projects: `KILN_REWRITE=<project copy> cargo test --lib probe_rewrite -- --ignored --nocapture` rewrites every .gd in place, then `kiln-godot --headless --path <proj> --check-only -s res://file.gd` per file; compare against the same run on the originals (autoload and missing-resource errors exist in both). Found and fixed: lowercase of KEY_/PI/TYPE_ constants, `label`/`mesh`/`color` members turning into the types `Label`/`Mesh`/`Color`, `msaa_3d` losing its underscore, `Input.mouse_mode` vs `Input.MOUSE_MODE_CAPTURED` (now decided with assets/engine/constants.txt, built by tools/build_constants.py from the Godot docs), `$"../Node"` becoming a string, `out`/`base` as variable names, `x is T ? a : b` read as a nullable type, lambdas with if/for/var collapsing to `pass`.
- Property getters/setters are real now (`Accessor` in ast.rs): GDScript `get:`/`set(v):`/`get = f, set = g` and C#-like `{ get { } set { } }`.
- Multi-line lambdas inside call parentheses work because the lexer tracks a lambda block (`lam` stack in lex.rs) and emits Nl/Indent/Dedent for it; the closing `)` ends the block.

## Exit-time Godot reports in Output (2026-11-26)
Stopping a game from Kiln asks the engine to quit, so Godot's full shutdown runs and prints leak reports to stderr ("N resources still in use at exit (run with --verbose for details)." at core/io/resource.cpp:822, plus the RID and ObjectDB leak reports). Kiln reads that stderr into Output. Plain Godot never shows them: the editor's Stop sends SIGKILL (`EditorRun::stop` -> `OS_Unix::kill`, no cleanup runs), and when a game quits by itself the line goes to the terminal's stderr, not over the debugger channel. Reproduced with stock Arch Godot 4.7.2 headless on a project whose Music AudioStreamPlayer autoplays a looping .ogg: the mixer still holds the stream at exit; removing autoplay removes the report; `stop()` in `_exit_tree` does not (the mixer thread releases it later).
Handling: `engine/known_messages.rs` recognises the family ("resources still in use at exit", "leaked at exit", only on ERROR/WARNING lines) plus the `at:` lines under it. Every reader of the engine log goes through `Engine::visible_log` (Output, Debug panel errors, fix-errors-first count, Output panel visibility, stopped-engine tail), so the lines are hidden by default and never count as errors. Editor settings > Output > Show known Godot messages shows them as one muted "Known Godot issue: ..." line each. The raw log (e2e tests read it) is unchanged. New readers of `host.log` must use `visible_log`.

## Generated kiln_fx.gd must lint clean (2026-11-26)
Kiln's own script checker (`ember/types.rs`, `Expr::Member`) warns "Node has no member 'x'" when a value typed `Node` is used for a subclass member. It has no type narrowing after `if x is T:`, and `KILN_FX_SCRIPT` (src/export.rs, written next to every rig .glb with effects or sounds as `kiln_fx.gd`) did exactly that in 8 places (`active`, `mesh`, `transform`, `layers`, `get_instance`, `bus`), so every exported rig showed 8 warnings in Problems. The script was correct at runtime. Fix: explicit casts (`(n as VisualInstance3D).layers`), a typed `fx_mesh`/`base_material`, and `p.set("bus", ...)` for the audio player. Writing `var mm = ...` untyped hid warnings that appeared once `fx_mesh` was typed (`mm is BaseMaterial3D and mm.albedo_texture`), so type the chain end to end.
Guard: `src/fx_script_lint.rs` lints the constant against `tests/data/fx_script_classes.json` (real Godot 4.7 member lists of every class the script names). Regenerate after a Godot upgrade or when the script names new classes: `FX_SCRIPT=<kiln_fx.gd> FX_OUT=tests/data/fx_script_classes.json kiln-godot --headless --path <empty project> -s tools/dump_class_members.gd`. Behaviour was compared old against new in the real engine on two real rigs (scene structure identical) plus direct calls of the changed functions.
