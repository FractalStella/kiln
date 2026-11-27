# Now (2026-11-23)

Goal: Kiln = free, closed-source, general-purpose game engine with Godot inside (route D). Plan + roadmap: [[Engine]] (plan), [[Modules/Engine]] (R2/R3/R4), [[Ember]] (language + IDE), [[Modules/Kit]] (R5 game systems), [[Modules/Characters]] (R6).

Branch `engine` has R2 + R3 + R4 + R5 + R6 + R7 (pushed after each R; not merged to master). master = 0.21.0 (Projects).
Open items: see [[Gaps]] (user wants full coverage; keep it current). Nothing in the Engine tab, Pose Look tab or Model Sculpt tool has been hand-tested with a real mouse/keyboard yet.
Rule from the user: push after every R. If a window must open for tests use DP-2 (1920px), see [[Gotchas]].

R7 done (pushed). Roadmap 2 (R8–R17) in [[Engine]] covers every Gaps item; R8 and R9 done; next is R10 (editor core). Then merge `engine` to master and release at R17.

Level Quake pass 2026-11-23 (rooms solid + join, tutorial lesson "Su nivel estilo Quake").

R10 closed 2026-11-23 (leftovers folded into R11). Working through R11 to R17 in a row at the user's request.

**2026-11-23 HANDOFF:** continue from [[Handoff]] (Plans/Handoff.md). Stage UX overhaul in progress and the last edit is unverified.

**2026-11-23 AUDIT (laptop):** the owner says the Stage is "just Godot re-skinned" and wants a whole new engine feel plus every Unity/Godot habit (WASD etc.). Audit in [[EngineAudit]], work plan in [[Instructions]] (W0 build and prove, W1 viewport habits, W2 chrome, W3 Parts catalog + Traits cards, W4 Cast/Moments/heat inside the Stage, W5 play loop, W6 editors, W7 settings, W8 gaps). Nothing built on the laptop yet: no Rust, no engine binary.

**2026-11-23 (late):** W0 to W9 done as far as the audit plan went (see [[Gaps]] for what is left per package). Owner correction: the Engine is NOT "Godot inside Kiln"; it is Kiln's own way of making games (see [[Instructions]] "The point"). The Engine tab now opens on a start page with game templates, and the Forge says what to do next. Installed on the laptop with the Godot 4.8 beta 4 engine.

**2026-11-23 (night): DIRECTION CHANGE.** Owner: build a general-purpose engine, an alternative to Godot and Unity, blank by default; no genre templates or pre-built systems as identity. Done: start page with 2D/3D/Empty only, Home generic, rail Home/Stage/Code/Play/Build/Project, Cast/Moments/Flow/Ledger only with the Content package, kits are Packages. See [[Instructions]] "The point" and [[Gaps]] "Direction change".

**2026-11-23 (night 2):** owner: do all the candidates and fix scripting (could not add scripts, Ember not an option). Done: Script card + Add menu + Code station list with Ember C#-style default, scene variants, asset import settings/drops/find uses, profiler + watches. See [[Gaps]].

**2026-11-24:** pulled engine @ 7dcb9fa, installed. Fixed Game pane hang (stale engine binary, see [[Gotchas]]). Clunk audit with ordered fixes in [[ClunkAudit]]; next: P0-1/2 version lock + visible errors, then P1 latency items (4,5,7,8).
**2026-11-24 (plan):** owner wants a big-bang UI redesign later: [[Redesign]] (two shells: Kiln = modules, Kiln Studio = engine-first; asset-bound module editors; Rewind/heat/Ledger/share). Naming now: Kiln = no engine, Kiln Studio = with engine. First do the dogfood game ([[Dogfood]]) through the real UI; needs ydotool installed by the owner.

**2026-11-24 (night, owner asleep):** E2E suite + dogfood games done; see [[Dogfood]] (24 hiccups, nearly all fixed) and [[ClunkAudit]] status. Everything committed on `engine`, installed, NOT pushed or released. Open: [[Redesign]] (owner's call), Fonts assets, idle flag/resize debounce/request ids, 4.7 templates reuse on Windows (copy instead of symlink).

**2026-11-24 (morning, owner still asleep):** verified against the installed build: 564 unit tests, 29 E2E tests (`tools/e2e.sh`, 3 min), xform/stage/kit/content scripts all pass. [[Dogfood]] has 38 rows (31 fixed). New: `docs/ENGINE_GUIDE.md`, Library Send to game, Pixel SpriteFrames, scripts no longer run while editing, quit() safe, input/Play/scripts/import/export fixes, async frames. Engine source patches now: linuxbsd.patch, rd.patch, scene_tree.patch (+ `kiln/` files); rebuild with scons then `./install.sh`. Open: accessibility names (audit test prints the list), Notes/Board/Mind/Present import, Fonts to Library, Redesign (owner's call).


**2026-11-24 (Home redesign):** Home wall is now searchable and filterable (chips per group), bricks bigger and grouped under readable headers; sparse and empty walls have their own states. Details in the Log. Side audit agent still running in its own worktree (engine host input changes already in godot-src; merge its branch to clear the install.sh stale-engine warning).

**2026-11-24 (Library + docks + overlaps):** Library has folders/colours/icons, docks drag, text-overlap detector in the suite. To do: merge the stopped audit agent's commit 712c0c9 (branch worktree-agent-a40b1a34b12d26ad4 in .claude/worktrees; the engine-patch/kiln files in godot-src already have its host changes).
**2026-11-24 (input audit, worktree branch):** Shell-vs-game input audit done (Plans/Dogfood.md rows 43-54, Gaps.md "Input audit"). Engine patch changed (relative motion, echo, physical key, mouse mode): rebuild godot-src and ./install.sh before using the new Kiln, otherwise key repeat and look controls fall back to the old behaviour. New tests: `tools/e2e.sh e2e_shell_`.


**2026-11-25 (owner away, working all day):** the game runs in its OWN process (Godot semantics). Matches plain Godot: pixels (tools/parity.sh 2d|3d = 0 px), frame rate, physics ticks, audio driver, display server (window mode, screen, refresh, clipboard, cursor shape/image, focus, mouse enter/exit, fullscreen). Live: script hot reload, picture live reload, remote tree/inspector/edit and Select through the Godot debugger, conditional breakpoints, evaluate, profiler numbers from the game. Output shows under the Game tab. All six real projects (OOTDream, KilnKeeper, LowEffortJam26, StickAndBees, EmberRun, YfeUsriMciaE, Ashers) play every scene with frames and survive random input. Suites: 626 unit, 84 engine e2e (tools/e2e.sh), 24 shell dogfood. Details: [[Overnight]] and Brain/Log/2026-11.md. Engine patch lives in engine-patch/ (kiln/*, linuxbsd.patch, scene_tree.patch, rd.patch); rebuild: cp engine-patch/kiln/* ../godot-src/platform/linuxbsd/kiln/ and scons (see top of Gotchas), then ./install.sh.

**2026-11-25 (unattended todo pass, owner will hand-verify):** list in [[Todo]]. Built: bracket match highlight, move/delete single guides, Move/Rotate/Scale and Undo edit in the Game view in process mode, profiler watches on running parts (runtime_xform.rs). Found already done (Gaps was stale): saved views/guides/vertex snap/rect tool, accessibility names (audit = 0), Fonts to Library, Notes/Board/Mind/Present import, failure toasts. Dropped: code folding (egui TextEdit), corner camera preview, ClunkAudit P1-9 (engine rebuild). 626 + new unit tests, 92 e2e (full suite passed before the watch test was added). New hand tests in Handtest.md "Unattended pass".

**2026-11-26 (Projects):** GitHub repos that are not cloned now show in the Projects list (under All and the Not cloned filter) with Clone and Open on GitHub. See [[Modules/Projects]] and [[Gaps]] (R1 Projects).

**2026-11-26 (Output):** Godot's harmless exit-time leak reports are hidden in Output unless Editor settings > Output > Show known Godot messages is on. See [[Gotchas]] (Exit-time Godot reports) and [[Modules/Engine]].

**2026-11-26 (kiln_fx.gd):** the generated rig script lints clean against real class data; see [[Gotchas]] (Generated kiln_fx.gd must lint clean).

**2026-11-26 (lint parity):** Kiln's code checker now follows Godot's warning model and is measured against Godot's own GDScript tests; see [[Gotchas]] (Kiln lint follows Godot's warning model) and [[Gaps]] (Lint parity with Godot).

**2026-11-26 (exact lint):** Kiln asks the engine to analyze scripts, so problems match Godot exactly (495 of 496 of Godot's own tests identical); the Rust checker is the fallback. Rebuild the engine and run ./install.sh after pulling. See [[Gotchas]] (Script problems come from Godot's own analyzer) and [[Gaps]].

**2026-11-26 (lint, all gaps):** exact script problems, completion, hover and definition from the engine; worker + language server; see [[Gotchas]] (KilnLint, the worker and the editor features) and [[Gaps]] (Lint parity with Godot). Rebuild the engine and run ./install.sh after pulling.

**2026-11-27 (end of the 0.25 sweep, 0.25.8):** handover in `docs/HANDOVER_2026-11-27.md`. Nothing from 0.25.x has been used in the real GUI; the owner QAs from the board QA card. Open work lives on the board (~/Documents/Kiln/KilnBoard.kboard). C# is tentative, do not start.
