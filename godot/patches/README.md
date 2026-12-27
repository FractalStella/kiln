# Godot patches

Kiln's engine is Godot built as an editor binary with these changes. `tools/build_engine.sh` copies `kiln/` into `platform/<linuxbsd|windows>/kiln/` and applies the patches in this order: the platform patch, then `scene_tree rd object editor_guard lightmap perf project ember reload evaluate`.

Kiln only runs an engine built from the same patches: tools/build_engine.sh writes bin/kiln-patches.txt, an id of every file here except this README, and `platform::engine` compares it with the id Kiln was built with.

`VERSION` holds the Godot version (`4.8`, or `4.8.1` for a patch release; the tag is `<VERSION>-stable`). It is the only place to change it: the build scripts clone and check that tag, tools/fetch_godot_docs.sh fetches its docs, and Kiln reads it at build time (`crate::project::godot::VERSION`, for game settings, export template folders, the C# SDK and the asset library). Being inside this folder, it is part of the patches id, so a version change also makes older engines out of date.

Since 4.8, Godot's build needs Python's zstd: Python 3.14's own `compression.zstd`, or the `zstandard` package on older Pythons (`pip install zstandard` in the scons venv, `python3-zstandard` on Ubuntu).

When moving to a new Godot version, change `VERSION`, then check each line below: drop a patch Godot no longer needs, port the rest. Keep changes to Godot's own files as small as possible; new engine-side code goes in `kiln/`.

## kiln/ (Kiln's own C++, added to Godot's build)

| File | What it is |
|---|---|
| `display_server_kiln.*` | A display server with no window: frames go to Kiln, which draws them in its own window. |
| `kiln_host.*` | The link with Kiln: frames out, input and commands in; keeps the host alive when a played game quits. Frames go through shared memory with a seqlock (count odd while writing). Its `KILN READY <n>` protocol number matches `HOST_PROTO` in host.rs. |
| `kiln_platform.*` | Platform glue shared by the two `godot_<platform>.cpp` entry points. |

## module/ (Kiln's game-side C++, a Godot module)

Copied to `modules/kiln/` by tools/engine_module.sh (tools/build_engine.sh and tools/build_templates.sh run it), so it is in the editor and in every export template (all platforms, web and Android included), unlike `kiln/`, which only the desktop editor builds have. Every Kiln class is registered here (register_types.cpp); editor-only ones sit behind `TOOLS_ENABLED`, so templates compile them out.

| File | What it is |
|---|---|
| `kiln_quality.*` | `KilnQuality` (singleton) and `KilnGraphicsPresets`: the graphics presets players pick in a game (res://kiln/graphics.tres, written by Forge's Project > Graphics), the choice kept in user://kiln_graphics.cfg. Was the graphics package. |
| `kiln_ink.*`, `ink/` | `KilnInk`: plays compiled Ink stories (lines with tags, choices, variables, functions, jumps, saves that survive a changed story). `ink/ink_player.*` does the work with inkcpp and knows no Godot, so `tools/ink_check.sh` tests it alone; `ink/ink_compile.cpp` turns the JSON of any Ink compiler into what inkcpp reads when a story opens, about 100 KB of a game. inkcpp itself is not in the repository: `ink/INKCPP` names the release and its checksum, `ink/inkcpp.patch` is Kiln's fixes (a stitch lost the name of its knot; a story that goes in circles stops with an error; an empty text stays empty; errors when the web build has no exceptions), and `tools/engine_module.sh` fetches it. |
| `kiln_debug.*` | `KilnDebug` (singleton): debug lines from game code, `KilnDebug.line(from, to, color, seconds)` and `line_2d`, drawn by an internal `KilnDebugDraw` node under the root while the `debug/kiln/debug_draw` project setting is on (Forge's Visible debug lines switch sets it). Empty in release exports (`DEBUG_ENABLED`). |
| `kiln_lint.h` | `KilnLint`: Godot's own GDScript parser and analyzer for errors, completion, lookup and hints. Editor-only (`TOOLS_ENABLED`): not in export templates. |
| `kiln_gltf.h` | `KilnRigImport`: Rig 2D characters go out as .glb, their layers as 3D meshes, and stay so (owner, 2026-12-25: no native 2D nodes, which have no morph shapes); it fixes them on import: plain transparency, Kiln's layer order, blend modes (from material extras), opacity tracks under the skeleton and the camera zoom (two Godot importer bugs), show/hide keys, clips that play once. `KilnSounds`: sounds placed on Rig 2D and Model clips become Godot audio tracks. `KilnGltfMark`: the glTF document extension that marks Kiln's .glb files. All three are compiled only under `TOOLS_ENABLED`; KilnRigImport and KilnSounds are registered at the editor level, KilnGltfMark at the scene level so the headless --script converter (.dae and .fbx) has it. Replaced godot/export/kiln_rig_import.gd and the sound half of kiln_fx.gd. |
| `kiln_tools.h` | `KilnTools`: engine internals the host script needs but GDScript cannot reach (scripting off, editor mode, uid cache, missing classes, configuration warnings, shader node info, light and occlusion baking, and the host's heavy loops: scene tree listing, surface snap, particle surface points, 3D gizmo and outline lines). Editor-only (`TOOLS_ENABLED`): not in export templates. |

## Patches to Godot's files

| Patch | What it changes | Why |
|---|---|---|
| `linuxbsd.patch`, `windows.patch` | Build `kiln/` and start through it (`kiln_host_args` takes `--kiln-shm` out of the arguments, `kiln_host_loop` runs the host); in the editor build only, export templates start as stock Godot does. Kiln's classes are registered by the module, not here. | The host has to own the main loop. |
| `scene_tree.patch` | Adds `SceneTree::kiln_cancel_quit()`, and makes `KilnTools` a friend of `Node`. | When a game played inside Forge calls `quit()`, `kiln_host.cpp` cancels it and stops the game, instead of closing the whole host. The flag is private, so it needs this one line. The friend is for `KilnTools.put_name`: Forge's undo gives a node back a name that a scene file can hold but `set_name` changes ("100%"). |
| `rd.patch` | `RenderingDevice` returns "unavailable" when there is no screen to present to. | With no window, presenting a frame would fail. |
| `object.patch` | When scripts are off, a node's script gets a placeholder instance, as in the editor. | Scenes are opened for editing with scripts off; the placeholder keeps the script's exported values so they are not lost on save. |
| `editor_guard.patch` | Guards 7 places that call editor singletons (`EditorNode`, `EditorSettings`, `EditorUndoRedoManager`). | Kiln turns the editor flag on without loading the editor; those calls would crash. After a Godot update, search for new ones. |
| `lightmap.patch` | After a bake, builds the lightmap texture directly and saves it as `.atlas.res`. | Godot normally imports the baked pictures through the editor's import system, which Kiln's engine does not have. |
| `project.patch` | The project settings file is `game.kgame` instead of `project.godot` (load, save, the upward search, a path given on the command line, nested games skipped by the file scan). Exported games still read `project.binary`. | A Kiln game is not a stock Godot project (QA-0105). Import from Godot renames the file. `save_custom` no longer writes a `.godot` file, so the project manager and the 3-to-4 converter would fail (Kiln uses neither). |
| `ember.patch` | The GDScript module runs `.ember` scripts: it reads what the Ember compiler wrote to `.godot/ember` in place of the source, exports it, and the debugger stops only on lines of the script. Release players check Ember's mistakes (a list read past its end, something destroyed, dividing by zero) in the script engine itself: the function stops, the log names the line, the game goes on. GDScript there stays as Godot has it. A copy of `engine/ember.patch` in FractalStella/ember-lang, which the pinned compiler was tested with: change it there first. | Ember games run on Godot's own script engine, in Forge and in every export template. |
| `reload.patch` | After a live reload, functions that wait at `await` and lambdas that are still connected go on in their old form (the script keeps the functions it had). They end, with a warning, only when a variable was removed, changed its type or moved, because compiled code finds variables by number: a new variable at the end is fine. `tests/reload` checks it. | Saving a script while the game ran stopped every waiting function, such as a scene that plays out, and made connected lambdas do nothing. |
| `evaluate.patch` | An expression the debugger can't work out comes back as its message, with the type 4 instead of 3. | It came back as null, which looks like an answer. |
| `perf.patch` | The debugger sends performance numbers every 0.2 s instead of every 1 s. | Forge's performance graphs update smoothly. |

## Pictures

Both build scripts run `kiln-rs --brand-godot <checkout>` (src/modules/forge/branding.rs) before compiling: Godot's loading splash, fallback window icon, Windows .ico and Android launcher icons are redrawn from assets/icons/kiln.svg at their own sizes, so the Godot logo never shows in Kiln's engine or in an exported game. It stops if `main/app_icon.png` or `main/splash.png` is gone (Godot moved them). bin/kiln-patches.txt does not cover the logo: after changing kiln.svg, rebuild the engine and templates by hand.
