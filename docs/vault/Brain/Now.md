# Now (2026-11-23)

Goal: Kiln = free, closed-source, general-purpose game engine with Godot inside (route D). Plan + roadmap: [[Engine]] (plan), [[Modules/Engine]] (how R2/R3 work).

Branch `engine` has R2 + R3 (pushed after each R; not merged to master). master = 0.21.0 (Projects).
R3 done: Kiln-made scene tree, inspector, viewports + gizmos, files, scripts, output, animation, debugger, project settings. Not hand-tested with a real mouse; screenshots verified windowless.
Rule from the user: push after every R. If a window must open for tests use DP-2 (1920px), see [[Gotchas]].

Open items: see [[Gaps]] (user wants full coverage; keep it current).

Next: R4 language + IDE (two-style language -> GDScript, IntelliSense, lint, debugger, refactor, git), then R5 kits, R6 3D, R7 add-ons.
