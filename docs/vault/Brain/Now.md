# Now (2026-11-23)

Goal: Kiln = free, closed-source, general-purpose game engine with Godot inside (route D). Plan + roadmap: [[Engine]] (plan), [[Modules/Engine]] (how R2 works).

Branch `engine` has R2 (not merged to master, not pushed). master = 0.21.0 released (Projects).
R2 done: Godot runs as a child process rendering into a Kiln tab; verified windowless by a Python harness. NOT hand-tested: mouse/keyboard in the view, Play button flow, Start from the tab. If a window is ever opened to test, use DP-2 (1920px), see [[Gotchas]].

Next: R3 (Kiln-made screens for every Godot panel: scene tree, inspector, viewports + gizmos, filesystem...), needs a scene-editing channel over the eval protocol; R4 language + IDE.
