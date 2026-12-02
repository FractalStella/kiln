# Bug hunt: how to find the bugs that make people leave Kiln

Owner, 2026-12-02: "all the bugs you found would've made people leave kiln. Find as many as you can and deal with them."
This note is the method. What was already fixed is in Brain/Log/2026-12.md (search "Forge (bug").

## Rules (owner, repeated many times)
- Compile only while working: `tools/check.sh`, and `tools/gdcheck.sh` after any edit to `assets/engine/*.gd`.
- No test runs, probes or screenshot renders while working. ONE full run when all the work is done: `tools/test.sh full`, not throttled (no systemd-run CPUQuota, no nice). A second run only to check fixes for failures from that run.
- Write a test for every fix (unit test in tests/unit/..., or an `e2e_` test in tests/unit/modules/engine/e2e/e2e.rs for engine behaviour). They run in the final run.
- Commit after each fix that compiles. Log line `>>` to Brain/Log/<YYYY-MM>.md. Keep Brain/Now.md current. No push.
- No agents.

## The method: play the user, then read the code path
Do not read modules top to bottom. Pick a thing a game maker does, list every file and state it touches, and read only that path. Ask the questions below at each step.

### 1. Walk a real workflow
Make a jam game in your head, step by step:
1. New project → scene → nodes → sprite → collision → script → input actions → play.
2. Rename, move, duplicate and delete things halfway through (people tidy up during a jam).
3. Change a script while its scene is open. Change a scene while another scene that uses it is open.
4. Undo everything once. Redo.
5. Export a build. Run the build, not the editor.
6. A teammate pulls and merges.

### 2. At each step, ask these questions
- **What else points at this?** NodePaths, animation tracks, signal connections, `$Path` in scripts, `res://` strings, uid:// references, project.godot (main scene, autoloads), export presets, open tabs, the engine's loaded resources, background scene tabs (the host's scene stash), Kiln's own caches. If one thing renames, do all of them follow?
- **Is there a second copy in memory?** The editor engine (kiln_host.gd) holds the open scene, its stash of background scenes, loaded resources and scripts. The Rust side holds open code tabs, scene tabs and the selection. A change on disk that the memory copy does not see gets written back on the next save. (Found: renamed connections, moved resources, edited instanced scenes, stale scripts.)
- **Does Godot's editor do something extra here?** Godot's editor runs code around many actions (rename updates paths, save branch makes an instance, change type keeps connections, class cache rewritten on save). Kiln runs a plain engine, so each of those must be redone by Kiln. Search godot-src/editor for the action (e.g. `perform_node_renames`, `_replace_node`, `update_script_class`) and compare.
- **What does the running game read that the editor never writes?** (Found: `.godot/global_script_class_cache.cfg`, export include filters. Still worth checking: `uid_cache.bin` for new files, `.import` files for files made by Kiln.)
- **Can it overwrite something?** Every "Save as", "New", "Duplicate", "Export", "Copy into project": does it check that the target exists?
- **Does it work for every file kind?** `.gd`, `.kn` (Ember, with a generated `.gd` next to it), `.cs` (class name must match file name), `.tscn`, `.tres`, pictures with `.import`, folders.
- **What only fails while the game runs?** Godot catches some mistakes when it parses, others only when the line runs. Those deserve a Kiln checker warning (engine_lint.rs `kiln_extra_diags`): unknown input action, missing `$Node`, missing `res://` file, missing `_on_` method, preload loop. Ideas not done yet: `get_node` paths inside instanced scenes, signals emitted with the wrong argument count, `change_scene_to_file` on a scene with errors, animation names in `play("walk")` that the AnimationPlayer lacks, group names in `get_nodes_in_group("enemys")` that no node has.
- **Undo:** is the whole action one undo step? Does undo also undo the side effects (paths fixed, connections moved)? Pattern in the host: snapshot, act, then fold the extra entries into one `{"k": "multi"}` record (see `_paths_follow`).

### 3. Where to look (cheap searches)
- Host actions: `grep -n '^func _api_' assets/engine/kiln_host.gd`. Each one is a user action. Read the ones that move, rename, replace or save.
- Rust file operations: `rename_with_refs`, `move_file`, `move_folder`, `delete_to_trash`, `duplicate`, `save_open_file`, `compile_kn`, `refs.rs`.
- Text rewriting of scene files: anything using `.replace(` on `.tscn` text. Check it is limited to the right lines (Found: method renames hit every script's connections).
- Writes without checks: `std::fs::write`, `save_file`, `ResourceSaver.save`.
- Places that only work while playing: `if self.playing` (Found: hot reload of scripts).

### 4. Fix pattern
- Fix the cause in one shared place (e.g. `follow_moved_path` for every move/rename path, `_move_refs` for every node swap).
- Refuse with a short plain reason rather than doing something half right ("Another node here is already called X").
- Never add hint subtitles to the UI while fixing (owner rule).

## Ideas not yet checked (start here)
- Instanced scenes: editing a node inside an editable instance, then saving: are the overrides right? Make local: references follow?
- Paste nodes into another scene: sub-resources are shared objects with the first scene, edits leak across scenes until reload.
- Delete a node that NodePaths/tracks point at: Godot warns nowhere either, but a checker warning would help.
- Ember: renaming a class in a C#-style `.kn`, autoloads written in Ember, `class_name` in C#-style Ember and the class cache.
- C#: renaming a C# file that other C# files use by class name (needs Roslyn rename), `[GlobalClass]` resources in the inspector's New list.
- Team: two people rename the same node; merge of `[connection]` lines after a rename on one side.
- Export: Web export with `.json` data, Android missing. Pictures added by other Kiln modules while Forge is open (import before play is handled; check the editor view updates).
- Autoload scripts edited while the game runs.
- The final test run itself: review renders for all nodes (`KILN_SHOTS=dir`, `e2e_inspector_review_every_node`, now one picture per side tab plus a props .txt), Gaps.md line.
