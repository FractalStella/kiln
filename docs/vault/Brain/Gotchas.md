# Gotchas

Being emptied (2026-12-06): traps about one piece of code are now comments next to that code. What is left waits for a decision.

- The debugger costs about 12% on script-heavy games: measured on a 400k-iteration GDScript loop per frame, 10.17 ms with it, 9.09 ms without; plain headless Godot 9.63 ms (same as running from the Godot editor). Debug menu > "Run without the debugger" (or KILN_NO_DEBUGGER=1) turns it off.
- GDScript checking: the Rust checker (src/lang/ember/lint.rs, warnings.rs) is the instant first answer and the fallback; with an engine, problems come from Godot's own analyzer (KilnLint in the engine, the headless lint worker). It follows Godot's warning model (9 of Godot's 48 codes, Godot's default levels, project settings debug/gdscript/warnings/*, @warning_ignore). tools/engine_lint_conformance.py reached 496 of 496 of Godot's GDScript tests. To summarise in Architecture.md (Languages).
- egui rules (to add to the Rust style draft in docs/status/questions.md):
  - automatic egui ids change when a widget above is added: a text box that must keep focus needs an explicit id;
  - f32::clamp panics when a narrow panel makes min > max: use .min(hi).max(lo) for layout values;
  - never call ctx/ui methods inside a ctx.input_mut / input / memory / data closure: the lock is not re-entrant and Kiln freezes; return a value and act after the closure;
  - a scroll area under 12 px tall with a visible bar panics when the bar is used: keep auto_shrink off on lists that can empty out.
