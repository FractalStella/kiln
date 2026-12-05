# Gotchas

## One setting, one place (2026-11-29)
Preferences set the background pattern every frame and so overrode Settings > Look > Show the pattern. Do not add the same setting in two places. Top bar: lay out the right side first and measure it; never guess its width.

## Windows tests under Wine (2026-11-29)
`tools/test_windows.sh` cross-builds the tests and runs them headless in `target/wineprefix`. Wine reuses process ids, so a test temp folder named by pid must be removed before use. Windows ignores letter case in folder names and shows backslashes: compare with the real spelling and print `/`. It is not a substitute for a real Windows PC.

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

- Stale engine binary (2026-11-24): godot-src keeps its own copy of `platform/linuxbsd/kiln/*`. After pulling engine/patches changes, `cp engine/patches/kiln/* godot-src/platform/linuxbsd/kiln/`, then `~/Projects/base/godot-venv/bin/scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no -j12` (incremental 13 s) BEFORE `./install.sh`. Symptom of a stale binary: Game pane stuck on "Starting the game" (no `<shm>.game` file). No version check exists yet (ClunkAudit P0-1).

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
Godot 4.7 source in ../godot-src with these changes (all kept in engine/patches/): `git apply engine/patches/linuxbsd.patch engine/patches/scene_tree.patch engine/patches/rd.patch engine/patches/object.patch engine/patches/editor_guard.patch engine/patches/lightmap.patch`, then `cp engine/patches/kiln/* platform/linuxbsd/kiln/`. Build: `scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no -j12`, then `./install.sh`. object.patch: scripts get placeholder instances while scripting is disabled (otherwise saving a scene drops its scripts and exports). linuxbsd.patch: `--kiln-shm <path>` is removed from the arguments before Godot parses them (the path was read as a scene argument).
- Ember round trip (gd -> C#-like -> gd) is checked by running Godot's own parser on rewritten projects: `KILN_REWRITE=<project copy> cargo test --lib probe_rewrite -- --ignored --nocapture` rewrites every .gd in place, then `kiln-godot --headless --path <proj> --check-only -s res://file.gd` per file; compare against the same run on the originals (autoload and missing-resource errors exist in both). Found and fixed: lowercase of KEY_/PI/TYPE_ constants, `label`/`mesh`/`color` members turning into the types `Label`/`Mesh`/`Color`, `msaa_3d` losing its underscore, `Input.mouse_mode` vs `Input.MOUSE_MODE_CAPTURED` (now decided with `constants.txt` (generated by `build.rs` from Godot's doc XML), built by tools/build_constants.py from the Godot docs), `$"../Node"` becoming a string, `out`/`base` as variable names, `x is T ? a : b` read as a nullable type, lambdas with if/for/var collapsing to `pass`.
- Property getters/setters are real now (`Accessor` in ast.rs): GDScript `get:`/`set(v):`/`get = f, set = g` and C#-like `{ get { } set { } }`.
- Multi-line lambdas inside call parentheses work because the lexer tracks a lambda block (`lam` stack in lex.rs) and emits Nl/Indent/Dedent for it; the closing `)` ends the block.

## Exit-time Godot reports in Output (2026-11-26)
Stopping a game from Kiln asks the engine to quit, so Godot's full shutdown runs and prints leak reports to stderr ("N resources still in use at exit (run with --verbose for details)." at core/io/resource.cpp:822, plus the RID and ObjectDB leak reports). Kiln reads that stderr into Output. Plain Godot never shows them: the editor's Stop sends SIGKILL (`EditorRun::stop` -> `OS_Unix::kill`, no cleanup runs), and when a game quits by itself the line goes to the terminal's stderr, not over the debugger channel. Reproduced with stock Arch Godot 4.7.2 headless on a project whose Music AudioStreamPlayer autoplays a looping .ogg: the mixer still holds the stream at exit; removing autoplay removes the report; `stop()` in `_exit_tree` does not (the mixer thread releases it later).
Handling: `engine/script/known_messages.rs` recognises the family ("resources still in use at exit", "leaked at exit", only on ERROR/WARNING lines) plus the `at:` lines under it. Every reader of the engine log goes through `Engine::visible_log` (Output, Debug panel errors, fix-errors-first count, Output panel visibility, stopped-engine tail), so the lines are hidden by default and never count as errors. Editor settings > Output > Show known Godot messages shows them as one muted "Known Godot issue: ..." line each. The raw log (e2e tests read it) is unchanged. New readers of `host.log` must use `visible_log`.

## Generated kiln_fx.gd must lint clean (2026-11-26)
Kiln's own script checker (`ember/types.rs`, `Expr::Member`) warns "Node has no member 'x'" when a value typed `Node` is used for a subclass member. It has no type narrowing after `if x is T:`, and `KILN_FX_SCRIPT` (src/formats/export.rs, written next to every rig .glb with effects or sounds as `kiln_fx.gd`) did exactly that in 8 places (`active`, `mesh`, `transform`, `layers`, `get_instance`, `bus`), so every exported rig showed 8 warnings in Problems. The script was correct at runtime. Fix: explicit casts (`(n as VisualInstance3D).layers`), a typed `fx_mesh`/`base_material`, and `p.set("bus", ...)` for the audio player. Writing `var mm = ...` untyped hid warnings that appeared once `fx_mesh` was typed (`mm is BaseMaterial3D and mm.albedo_texture`), so type the chain end to end.
Guard: `tests/unit/fx_script_lint.rs` lints the constant against `tests/data/fx_script_classes.json` (real Godot 4.7 member lists of every class the script names). Regenerate after a Godot upgrade or when the script names new classes: `FX_SCRIPT=<kiln_fx.gd> FX_OUT=tests/data/fx_script_classes.json kiln-godot --headless --path <empty project> -s tools/dump_class_members.gd`. Behaviour was compared old against new in the real engine on two real rigs (scene structure identical) plus direct calls of the changed functions.

## Kiln lint follows Godot's warning model (2026-11-26)
This is the Rust checker, used as the fallback; with an engine running the problems come from Godot itself, see "Script problems come from Godot's own analyzer".
Godot does not narrow a type after `is`: its own analyzer reports `n.transform` inside `if n is Node3D:` as an unsafe property access too. The real difference was policy. UNSAFE_PROPERTY_ACCESS and UNSAFE_METHOD_ACCESS are IGNORE by default in Godot ("too common in untyped scenarios"), while Kiln always showed them as "Node has no member 'x'". Kiln now follows Godot's model:
- `ember/warnings.rs`: the codes Kiln implements (9 of Godot's 48), Godot's default levels, the project settings `debug/gdscript/warnings/*` (`enable`, one level per code 0/1/2, `directory_rules`, the older `exclude_addons`) and `@warning_ignore` / `_start` / `_restore`. An annotation covers the head of its target only (the statement, a variable's initializer, an if/for/while/match condition, a function signature), never a body; Godot's own test `warning_ignore_targets` shows it. Level Error appends "(Warning treated as error.)".
- `ember/lint.rs` produces coded diagnostics; `lint_with(LintOptions { levels, resource_path, style_hints })` applies the levels. The IDE reads project.godot through `modules/engine/inspect/lint_settings.rs` (cached by file time) and shows the code, for example `(UNUSED_VARIABLE)`, so it can be used in `@warning_ignore("unused_variable")`. The Kiln-only snake_case function name hint is off unless `style_hints` is set.
- Wording is Godot's (gdscript_warning.cpp). Shadowing follows `GDScriptAnalyzer::is_shadowing` (global identifier, then the current class, then native base classes). Unused covers local variables, constants, parameters (lambdas too) and `match` binds. Unreachable code is only reported after `return`, not after `break` or `continue`.
- `ember/conversions.rs` is generated from `Variant::can_convert_strict` (so `var x: int = 1.5` and `var c: Color = "red"` are not errors); a function name used as a value is a Callable, and `return f()` in a `void` function is allowed.
- Match patterns have a real grammar (`var` binds, array and dictionary patterns, `..`); duplicate declarations are checked per class, so an inner class may reuse an outer name.
Measuring: `tests/unit/lang/ember/conformance.rs` compares Kiln with Godot's own GDScript tests. 15 scripts with their expected outputs are copied to tests/data/godot_lint (MIT, see NOTICE.md) and run in the normal suite. The whole suite needs a Godot source checkout (default ~/Projects/kiln-godot-src): `cargo test --release --lib kiln_against_the_whole_godot -- --ignored --nocapture`. Result on 2026-11-26: valid scripts where Kiln reports an error 23 of 337 (was 77), warning differences 2 of 18 (was 10), scripts where Godot reports an error and Kiln reports one on that line 6 of 66. Regenerate tests/data/godot_lint/classes.json with tools/dump_class_members.gd when the corpus changes.

## Script problems come from Godot's own analyzer (2026-11-26)
Porting Godot's analyzer into Rust can only ever be close, so Kiln asks Godot. `engine/patches/scene_tree.patch` adds `SceneTree.kiln_validate_script(source, path)`, which calls `GDScriptLanguage::validate`, the same call Godot's script editor makes. It returns errors (path, line, column, message) and warnings (line, code, message) already filtered by the project's own settings, directory rules and `@warning_ignore`. The host exposes it as `_api_lint`; `modules/engine/host/engine_lint.rs` sends the request, converts the answer and applies it.
- Used for: the open script while typing (same debounce as before), saving, the Problems tab "Check whole project" and the home page check. Ember (`.kn`) is compiled first and the engine's lines are mapped back through the source map (whole-line marks, since columns do not survive the compile).
- Warnings show with their code, for example `(UNUSED_VARIABLE)`. Errors that belong to another script (dependency path differs) are not shown, as in Godot's editor, which lists them separately.
- The Rust checker (`ember/lint.rs`) is still the instant first answer, the answer when no engine is running, and the check for Ember syntax errors. An engine build without the method answers with an error that is ignored silently (`Rk::Lint` is quiet), so the Rust diagnostics stay. After pulling, rebuild the engine and run `./install.sh`, because `scene_tree.patch` changed.
- `lint` is excluded from the host's redraw marking and from the activity touch (`call`), like the other pollers.
Verification: `tools/engine_lint_conformance.py` copies Godot's GDScript test suite into a project, applies the test runner's warning settings (all on except UNTYPED_DECLARATION and INFERRED_DECLARATION), registers global classes the way the runner does, sends every script through `kiln_validate_script` and compares line, code and message with Godot's expected output. Result on 2026-11-26: 495 of 496 scripts identical. The one difference, analyzer/errors/cyclic_reference.gd, comes from a script that depends on itself: the runner prints only the main parser's errors while `validate` (and so the editor) also returns the dependency copy's errors under the same path. End to end: `e2e_script_problems_come_from_godots_own_analyzer` (real engine, real project, editor and project check). Needs `KILN_GODOT=<engine built from engine/patches>`; the installed one qualifies after `./install.sh`.

## KilnLint, the worker and the editor features (2026-11-26, part 2)
`engine/patches/kiln/kiln_lint.h` defines the engine class `KilnLint` (registered by `kiln_register_lint()`, which linuxbsd.patch calls between `Main::setup` and `Main::start`, so it exists in the editor host, games and a headless worker). It runs `GDScriptParser` and `GDScriptAnalyzer` itself: `validate(source, path)` returns errors (line, column, end, message), warnings (line, column, end, code, message) and, separately, `dependency_error` entries, so a script that depends on itself no longer shows its copy's errors; `complete`, `hint` (call hint, the active parameter sits between two U+FFFF markers) and `lookup` use `GDScriptLanguage::complete_code` / `lookup_code` with the cursor marker U+FFFF inserted. Engine error printing is switched off inside these calls (completion prints editor-settings errors otherwise). Columns are 1-based with an exclusive end, and warnings span the whole statement, as in Godot's editor.
The host script looks the class up dynamically (`ClassDB.class_exists`), never by name in code, so a new app with an older engine still starts; it falls back to `SceneTree.kiln_validate_script` and then to Kiln's own checker. `tools/engine_lint_conformance.py` now reaches 496 of 496 of Godot's own test scripts.
Editor behaviour (`modules/engine/host/engine_lint.rs`, `engine_complete.rs`): once the engine has answered, its answer stays until the next one replaces it (no flicker through Kiln's quick check; `EngineLintMode::Works`); a failed reply sets `Missing` and Kiln's own checker takes over until the engine restarts. The Problems tab says who checked ("Checked by Godot" or "Quick check") and offers Ignore on warnings (`ember/warning_ignore_edit.rs` inserts or extends `@warning_ignore` above the statement). Changes to the project's `debug/gdscript/warnings/*` settings reach the running engine: `sync_warning_settings` watches project.godot, sends `warning_settings` (host `_api_warning_settings` sets the settings and emits `settings_changed`, which the parser listens to) and relints. The project check compares a signature (open text, other files' size and time, settings) and does not resend an unchanged project; the explicit button always asks. Completion, call hints, hover information and go to definition come from the engine when it works (`complete`, `hint`, `lookup`); Ember in the GDScript style is sent as it is, C#-style Ember is compiled first and marks are placed by looking for the symbol's name in the Ember line (whole line otherwise).
Everywhere else: `lint_worker.rs` starts a headless engine (`engine/tools/kiln_lint_server.gd`, JSON lines on stdin, answers prefixed \u0001LINT on stdout; Godot returns numbers as floats, so ids are compared as floats; an empty stdin read means end of input) and `lsp_engine.rs` lets Kiln's language server use it for diagnostics, completion, hover, definition and call hints for files inside a project, falling back to the Rust checker otherwise. `KILN_VERIFY_LINT=1 ./install.sh` runs the conformance tool against the installed engine and fails on any difference.
The Rust checker (fallback) also got: variadic `...args`, `when` guards, `extends "path".Inner`, `%"Name"`, raw and multi-line strings, unicode identifiers, `3---2` (the lexer no longer makes `++`/`--` operators in GDScript), stray `;`, class-level strings, and `var x = literal` is no longer typed (only `:=` infers).

Windows engine (2026-11-27): shared host code lives in `engine/patches/kiln/` and is copied to `platform/linuxbsd/kiln/` or `platform/windows/kiln/`; everything OS specific is in `kiln_platform.cpp` (stdin is read by a thread because PeekNamedPipe fails on Wine pipes). Ship the plain `godot.windows.editor.x86_64*.exe` as `kiln-godot.exe`; the `.console.exe` is only a launcher. Kiln starts it with CREATE_NO_WINDOW (`src/platform/engine_command.rs`). Include the kiln headers before `os_windows.h` (windows.h defines IGNORE and breaks gdscript_warning.h). Local cross build: toolchain in ~/Projects/win-toolchain (llvm-mingw, Wine, run `wine-godot.sh` as KILN_GODOT to run the e2e tests), scons args `use_mingw=yes use_llvm=yes mingw_prefix=<llvm-mingw> cxxflags=-includecstdlib` (xatlas needs cstdlib), `d3d12=no` is set by the script; app: `cargo build --release --target x86_64-pc-windows-gnullvm` with `CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang`. Under Wine pass Z:-style paths (the wrapper does it).

- Scene saves dropped every uid (2026-11-27): ResourceSaver's `get_resource_id_for_path` callback is only set by the editor, so the headless host wrote scenes without `uid=` in the header and ext_resources (27 of 28 OOTDream scenes changed on open+save). scene_tree.patch now binds `SceneTree.kiln_load_uid_cache()` (sets the callback, loads uid_cache.bin) and kiln_host.gd calls it in `_initialize`. Check: copy a project, open+save every scene through tools/engine_harness.py, diff. Remaining diffs are Godot's own (uid for scenes that had none, unique_id on nodes). Also: harness PNGs have alpha 0 for sky pixels and show white in viewers; sample raw pixels. The same alpha 0 made the sky black in Kiln until view.rs/game_view.rs forced alpha 255.
- Builds are low priority (2026-11-27): install.sh runs cargo with nice -n 19, ionice -c3 and half the cores (override with KILN_BUILD_JOBS); run scons the same way (nice, -j half the cores), so a game running meanwhile does not lag.

## Editor flag without the editor (2026-11-27)
- kiln_set_editor_hint(true) makes engine code believe the full editor exists. Calls to EditorNode, EditorSettings, EditorHelp or EditorUndoRedoManager then crash. engine/patches/editor_guard.patch guards the known ones; after an engine update run `rg 'EditorNode::get_singleton|EditorSettings::get_singleton' scene` again.
- The editor flag also needs ResourceLoader::set_create_missing_resources_if_class_unavailable (kiln_keep_missing_classes), or saving a scene with an unknown class deletes its data.
- Do not call Object.property_can_revert on scene nodes from the host: it crashed the engine.
- Debugger live edit: scene:live_set_root takes "/root", not the scene's own node.
- The engine binary is stripped; for a readable crash trace relink with SConstruct's "-s" line removed and run it under gdb.

## Windowless checks (2026-11-27)
- tools/view_parity.py 2d|3d compares the editor view with the running game, no window.
- Ignored tests that need KILN_GODOT: live_edits_reach_a_running_game, preset_files_survive_the_engine_both_ways.
- egui 0.37 panics in debug when a test drops a FullOutput with texture updates. Draw test frames with theme::run_headless; screenshot helpers must apply the updates, then call textures_delta.clear().
- The engine keeps no .kiln project data, so the shell cannot see its changes by fingerprint: it asks Tab::unsaved_work and saves with save_work (scene saving is async, so closing waits for it).
- Never write open scripts with fs::write; go through save_open_file, which saves atomically and copies outside edits to .kiln/conflicts.
- Windows builds on Linux: tools/build_windows.sh and tools/build_engine_windows.sh with MINGW_PREFIX set, SCONS_ARGS="use_mingw=yes use_llvm=yes accesskit=no" (llvm-mingw; xatlas needs stdlib.h, the script adds it).
- Engine scene recovery copies live in <project>/.kiln/recovery; one is offered when it is newer than the saved scene.

- Auto egui ids change when widgets above are added: a text box that must keep focus needs an explicit id (Board quick add lost typing).
- f32::clamp panics when a narrow panel makes min > max: use .min(hi).max(lo) for layout values.
- Godot prints a false 'Parse Error: .' when saving a text scene to a new path; recovery save mutes printing.

## QA sweep (2026-11-28)
- Mind: before the board is first drawn there is no screen size; centre() must return zero, or NaN positions get saved and the file reads as damaged.
- Database: the cell editor appears in the same frame as the first key, so it must take that frame's text events or the letter is typed twice.
- Tests that listen for injected controller input share one queue; they take the INPUT lock. e2e_input_three_actions_by_keyboard_only has still failed once under load.
- Ember's project name lists are global, so csharp_check tests retry when another test swaps them.
- Animate: while the end bar is dragged the timeline scale must stay fixed, or the clip shrinks under the pointer.
- ink import: Kiln's own export writes a closing "+ -> END", conversation names in comments, Random as a shuffle and "x = x + 5" for "+="; the reader undoes each.
- A Cut FX-row effect is applied with split + overlay enable=between(...), because not every ffmpeg filter has timeline support (crop does not).
- projects::release::build_dir must never be relative: the engine resolves a relative export path against the game folder.
- Engine-view checks need real export templates under the fake HOME (link ~/.local/share/godot/export_templates).
- The Inspector's picture card replaces the Texture row for ordinary pictures; showing both pushed Transform off a 900 px window.
- A stroked egui Frame adds its border to set_width: subtract 2 px (the shared empty-state box overflowed every narrow panel).
- Paint layers live beside the shared texture. If another module changes the texture, saved layers no longer match it and are dropped (the flat picture wins).

## Patterns, examples, C# (0.27.0)
- A new drawing canvas must call `wallpaper::exclude(rect)` or the module pattern is painted over it. At most 16 holes per frame.
- Example files are generated, not hand made: `KILN_EXAMPLE=<module> KILN_EXAMPLE_OUT=<dir> <test binary> shell::audit::write_example --exact --ignored`, one module per run, then copy into assets/examples. Never ship dev_env paths or names in them.
- Erasing examples only deletes files whose bytes still match the shipped ones.
- C# engine: build in ../godot-mono-src (a copy of godot-src with the same patches; recopy after engine/patches changes) with `module_mono_enabled=yes`, then glue with `--headless --rendering-driver dummy --generate-mono-glue modules/mono/glue`, then modules/mono/build_scripts/build_assemblies.py with `--push-nupkgs-local`. Export template: same tree, `target=template_release`. Then tools/package_csharp.sh.
- Kiln runs C# games through a generated launcher script (csharp/engine/kiln-godot-cs) that sets DOTNET_ROOT and KILN_NUPKGS. The project's nuget.config reads %KILN_NUPKGS%.
- Godot refuses to export a C# game without a .sln file.
- Roslyn ignores a didChange without a range: send the whole old range.
- Engine swap (GDScript to C# engine) waits until the scene is saved and nothing is in flight; never stop the host before that.
- .NET leaves VBCSCompiler running unless UseSharedCompilation=false is set; Setup::env sets it.
- While the owner is gaming: one heavy build at idle priority (`chrt -i 0 nice -n 19`), few jobs. Two builds at once made the game lag.
- C# on Windows has no launcher script: `write_launcher` sets DOTNET_ROOT, PATH, KILN_NUPKGS and NUGET_PACKAGES on Kiln's own process (a .cmd wrapper would leave the engine running when killed).
- Windows engine build: same scons line as the Windows engine plus module_mono_enabled=yes, in ../godot-mono-windows-src; GodotSharp and the nupkgs are copied from the Linux build (they are portable). Packs: tools/package_csharp.sh linux|windows.
- Testing Windows C# on Linux: cross-compile the test binary (target x86_64-pc-windows-gnullvm) and run it with wine in a throwaway WINEPREFIX. Do not set WINEDLLOVERRIDES mscoree off: .NET then fails to load System.Runtime.dll.

## Saving into projects

- Never use rfd::FileDialog directly: use tabs::fd::Dialog (same builder). Only it knows the project rule. winsetup.rs message boxes are the exception.

- Folder choices that create files use fd::export_folder; choosing an input folder uses fd::pick_folder. Pickers about places add .outside_projects().

- Linux file portals often ignore set_directory, which is why the project case uses a Kiln window.

- save_file and export_folder block the calling thread while the window is open: call them from a worker thread. On the screen thread they fall back to the system dialog.

- Forge builds: <project>/builds/<preset>. Kiln only empties folders carrying .kiln-build.
- New export or file type: add it to layout::candidates (and a test), or it opens on the documents or project folder.
- Kiln adds .gdignore only to a source/ or docs/ folder it has just created inside a Godot game.
- The last chosen folder per project, module and file type is kept in save_folders.json (as a kind, so editing project folders still applies).

## Engine panels (2026-11-29 redesign)
- Asking the host for node-type data must use sel_class() from the scene tree; props_cls is still the previously selected node's class at that moment.
- A button one or two pixels wider than its slot widens the whole egui scroll page, and everything drawn after it runs past the panel edge. The inspector value area allocates exactly its width and the reset button has small padding.
- Shortcuts run before the panels are drawn, so a panel that owns Delete sets xf.x.dope.owns_delete and keymap takes it on the next frame.
- anim_for is the animator the timeline shows. It is no longer the selection: use anim_for in every animation call, and set xf.x.anim_stale to reload.

## Shared textures are numbered per session (2026-11-29)
- Every module file stores all shared textures by number, counted from 1 in the session that made them. load_shared skips a number it already holds, so opening a second file could show the first file's pictures and save them over it. open_project now checks textures_clash: with no other module open the file's textures replace the session's; otherwise project_path is cleared so Save asks for a new name.
- theme::small must not wrap the button in ui.scope: a scope takes the rest of the row, so horizontal_wrapped rows stop wrapping.
- Window-less module checks: shell::shots::ui_shots (KILN_SHOT_SAMPLE for filled), shell::audit::{monkey, hostile_files, project_round_trip, small_click_targets, opening_a_second_file_keeps_its_own_pictures}, tabs::panel_check::panel_overflow. The monkey needs about 25 minutes for 18 modules at 1600 frames; use KILN_SHOT_TABS to split it.

- A saved shared texture number appears in many module formats. If a module starts saving one, add it to shell/renumber.rs, or opening a clashing file breaks that reference.
- The engine can freeze during its own start, before kiln_host.gd runs, and never exits. watch_boot restarts it after 60 s of silence.

- Pictures, sounds, animation graphs, the 3D scenes, shaders and effect stacks are process-wide. A project switch must call start_clean. A new global store of project work has to be emptied there; nothing_follows_you_into_another_project checks it.
- Tab indices past n_tabs() belong to second copies of a module; make_tab(i) panics for them.

- Run shell checks (monkey above all) sealed: no WAYLAND_DISPLAY/DISPLAY/DBUS and a throwaway HOME. With the real desktop the monkey stalled in Board and could reach the clipboard.

- Never call ctx/ui methods inside a ctx.input_mut / input / memory / data closure: the context lock is not re-entrant and Kiln freezes. Return a value and act after the closure.

- egui panics (clamp min > max) when a scroll area with a visible bar is under 12 px tall and the bar is used. Keep auto_shrink off on lists that can empty out, and hide the bar when there is no room.
- Tests: tools/test.sh (auto picks quick or full; full adds the engine tests). It uses the quick build profile and runs each window and engine test in its own sealed process, four at a time. Logs: target/test-logs. The sealed runtime folder links the sound sockets, or engine tests fail with ERR_CANT_OPEN.

- Lightmap bake crashed the engine (2026-11-30): `ResourceLoader::import` is a function pointer only the editor sets, so calling it outside the editor jumps to null. `engine/patches/lightmap.patch` saves the baked layers as a `.atlas.res` Texture2DArray when there is no importer. To find an engine crash: copy godot-src without bin and *.o, build with `debug_symbols=yes optimize=none` (about 3 min on 24 cores), then gdb the core from `coredumpctl dump`.

## Git fast-forward order (2026-12-01)
Check out the target tree first, move the branch after (net::forward). The other order leaves old files on disk that look like the user's own changes.

## Scene save without safe-save (2026-12-01)
The text saver opens the .tscn for writing, then reads it for its uid. kiln_host turns on OS.set_use_file_access_save_and_swap so the old file is still there.

## Godot games read class_name only from the class cache (2026-12-02)
A running game (and the engine checker) knows global classes only from .godot/global_script_class_cache.cfg, which only the Godot editor or --import rewrites. Kiln keeps it in sync itself (project/class_cache.rs, called from scan_project_classes and Play) and starts a fresh engine for Play when it changed. Do not refresh the live editor engine with load_resource_pack: mounting a pack switches res:// directory access to the read-only pack mode.
