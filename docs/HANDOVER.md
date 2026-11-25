# Kiln handover (2026-11-25)

Branch `engine` (never merged to master; no release made). Start with `docs/vault/Brain/Now.md`, then `docs/vault/Plans/Overnight.md` (what changed on 2026-11-25) and `docs/vault/Plans/Gaps.md` (the full, authoritative open list: 51 open, 52 partial at the time of writing). Rules for working in the repo are in `CLAUDE.md`.

## How the engine works now
- **Kiln Studio** = Kiln modules + the engine. **Kiln** = modules only (`./install.sh --kiln`, Cargo feature `kiln`). Default `./install.sh` builds Kiln Studio.
- The engine is a patched Godot 4.7 (`../godot-src`), installed as `~/.local/share/kiln-native/engine/kiln-godot`. All changes live in `engine-patch/` (`kiln/*` display server + host loop, `linuxbsd.patch`, `scene_tree.patch`, `rd.patch`, `object.patch`). Rebuild recipe: `docs/vault/Brain/Gotchas.md` ("Rebuilding the engine from scratch"). After changing `engine-patch/kiln/*`: copy to `../godot-src/platform/linuxbsd/kiln/`, run scons, then `./install.sh`.
- **The scene editor** is one long-running engine process (`assets/engine/kiln_host.gd` + `kiln_host.cpp`), frames over shared memory.
- **Play** starts the game in its OWN process (Godot semantics: real autoloads, main scene, stretch). Frames come back over shared memory; input is forwarded; the game always attaches Godot's remote debugger (live inspector, breakpoints, profiler numbers, Select mode). `KILN_GAME_INPROC=1` keeps the old in-process play as a fallback.
- Live while playing: script hot reload (`greload`), picture reload (file change, reimport, `greload`), remote tree/properties/edit, conditional breakpoints, evaluate while paused.

## How to verify
- `cargo test --release --lib` (626 unit tests). `cargo test --release --no-default-features --features kiln --lib` (459, modules-only edition).
- `tools/e2e.sh` (about 90 engine tests against a real engine process, about 10 minutes; always through this script, tests must run one at a time).
- `cargo test --release --lib -- --ignored --test-threads=1 shell::dogfood` (26 shell tests).
- `KILN_GODOT=$HOME/.local/share/kiln-native/engine/kiln-godot tools/xform_test.sh stage_view_test.sh kit_test.sh content_test.sh`.
- `tools/parity.sh 2d|3d` compares a plain Godot window with the Kiln Game pane pixel by pixel (opens a Godot window briefly). Expected: 0 differing pixels.
- Real projects: `KILN_PIXEL_PROJECT=<dir> tools/e2e.sh e2e_every_scene_of_a_real_project_plays --nocapture` (plays every scene), `..._opens_without_errors`, `e2e_a_real_project_survives_random_keys_and_mouse`, and `tools/roundtrip_compare.py` with `e2e_dump_saved_copies` (save fidelity). Dev env hooks are listed in `src/tabs/engine/e2e.rs` (`KILN_GAME_PX`, `KILN_DUMP_GAME`, `KILN_TRACE_PLAY`, `KILN_NO_DEBUGGER`, `KILN_GAME_HZ`).
- Never open the real Kiln GUI on the owner's screen; screenshots come from the windowless `ui_shots` test.

## Known caveats (things that behave differently from plain Godot or from what you might expect)
1. **Debugger cost:** the game always runs with the debugger attached, about 12% slower on script-heavy games (same as launching from the Godot editor). Debug menu > "Run without the debugger" or `KILN_NO_DEBUGGER=1` turns it off, and then the live inspector, breakpoints and profiler numbers are unavailable.
2. **Move/Rotate/Scale in the Game tab** and **profiler watch expressions** on a running part only exist in the in-process fallback. In process mode the Game tab has Play and Select only.
3. **Live reload covers scripts and pictures only.** Sounds, models and scenes need Play again (or "Synchronize scene changes", which restarts the game).
4. **Display refresh** is read with `hyprctl` (Hyprland) or `KILN_GAME_HZ`; other desktops fall back to 60.
5. **The game sees one screen the size of the Game pane,** not the monitor. Custom cursor shapes/images work; touch, IME, multiple windows and OS dialogs from games do not.
6. **Rendering:** only the Vulkan (Forward+/Mobile) renderer exists. GL Compatibility projects run on it and matched in a 2D check; 3D Compatibility look is untested.
7. **No C#/.NET** (`module_mono_enabled=no`).
8. **Windows and macOS are untested** (build, engine, exports).
9. **Conditional breakpoints** cost a few round trips per hit, so a condition that is false in a hot loop slows the game a lot. A conditional breakpoint can miss lines that run before the debugger connects, in the first moments after Play.
10. **Saved scenes** drop properties equal to their defaults (as Godot does). Scenes are opened with Godot's main edit state and placeholder scripts so scripts, exports and editable instances survive a save.
11. The dock grip is the minimum click size (18 px); docks cannot be stacked as tabs.
12. A few test-only limits: the monkey test panics in "Window did not show" for popped-out modules because kittest has no real viewports; combined e2e runs can still show timing flakes under load.
13. Old crash dumps from before the exit-crash fix are in `/var/lib/systemd/coredump` (`sudo rm /var/lib/systemd/coredump/core.kiln-godot.*`).

## Open work (summary; the line-by-line list is `docs/vault/Plans/Gaps.md`)
- **Never used by hand with a real mouse and keyboard:** most of the Engine tab, Projects buttons (commit, push, release, itch, Steam), Kits & Hub tabs, Character/Pose/Model tools, gutter clicks, module tabs. Automated tests cover a lot, a person has not.
- **Editor:** stacked tab docks, split-resize between docks, Library multi-select, multi-cursor, bracket match highlight, code folding, minimap, split editors, diff/blame, themes, shortcut editor, command palette inside the engine, 3D mesh/material/VisualShader/skeleton/GridMap/CSG editors, AnimationTree, easing/curve/bezier/method/audio tracks, onion skin, structured array/dict editors, theme editor.
- **Debugger:** data and function breakpoints, hover-value test, editing variables, expanding objects in Variables, network profiler, multi-thread, remote debug of exports.
- **Ember language:** properties with get/set, generics beyond collections, general `for`, block lambdas, string formats other than `%s`, operator overloading, `async` methods, `ref/out`, more attributes, enum prefixes, lossy round trips between the two syntaxes, argument types of engine methods, flow typing.
- **Kits and content:** event editor previews/undo/copy, dialogue UI voice and ruby, gallery rooms, Story/KilnSave sharing, gacha schedules and shop, censor region painter, scene player lip-sync, online features beyond what is built.
- **3D characters:** face morphs, skin textures, hair, teeth, nails, fingers, VRM expressions and MToon, sculpt features (dyntopo, masks, layers, multires, pressure), retargeting.
- **Projects and release:** Patreon posting, DLsite packaging, cherry-pick/interactive rebase/submodules/LFS/blame, Android signing and macOS notarisation, Windows/macOS export, bundling the engine in downloads (170 MB), EULA review by a lawyer, retiring the old Python ProjMan, release workflow never run.
- **Performance:** real low-end laptop pass (only simulated here), idle engine host is about 3% CPU.
- **UI redesign (Plans/Redesign.md):** summoned inspector, stacked docks, deeper personality pass; the Rewind and share-link features were declined by the owner.
- **Tests:** more coverage for Projects buttons, Engine panels with a live host, module tabs; the text overlap detector does not see popups, menus or floating windows.
