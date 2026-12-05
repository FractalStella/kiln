# Ember (Kiln's game language) and the IDE
- Source: src/lang/ember/ (lex.rs, parse.rs both styles, ast.rs, names.rs, emit.rs, ide.rs analysis, mod.rs), src/modules/engine/script/ide_ui.rs (editor), engine/debug/dbg.rs (debugger protocol), assets/godot_api/classes.txt (Godot class list), kiln_host.gd `class_info`/`check_script`.
- See [[Modules/Engine]] · [[Gaps]]

## What it is
One language, two surface syntaxes, chosen per file and convertible with one button. Ember compiles to **GDScript** (so it runs wherever Godot does: desktop, web, Android) and keeps projects openable in plain Godot.
- `.kn` = Ember. Style is detected (braces + `;` = C#-like, indentation = GDScript-like). `.gd` = plain GDScript (also fully supported by the IDE).
- Saving a `.kn` writes `<name>.gd` next to it, ending with `# kiln-generated-from: <name>.kn`. Scenes attach the `.gd`. Kiln refuses to overwrite a `.gd` that does not carry that marker. Play compiles every `.kn` first.
- Convert: `ember::convert` (GD <-> C#-like), via the shared AST. Format: parse + re-emit (comments and blank lines kept). C#-style modifiers are kept (`VarDecl.mods`, `Func.mods`; `emit::cs_head` writes `public` only when no access word was written). `new X()` becomes `X.new()` for classes and stays a call for built-in value types (`names::BUILTIN_TYPES`); the C# writer prints it back as `new X()`.
- Errors: Forge's Output shows `res://X.kn:line` for Ember-generated scripts (`known_messages.rs` `kn_locations`, line map from `compile`). A generated `.gd` opens read-only (Files double-click or the GDScript button on a `.kn`).

## C#-like style (what the parser accepts)
`using` (ignored), `[Tool]`, `[GlobalClass]` (-> class_name), `public partial class Name : Base { ... }`, fields (`[Export]`, `[Export(PropertyHint.Range, "0,10")]`, `[Onready]`, `const`, `static`), `signal Died(int amount);` or `[Signal] delegate void DiedEventHandler(..)`, methods (`public override void _Process(float delta)`), `enum`, nested `class`, `var`, `if/else if/else`, `while`, `foreach`, counting `for (int i = a; i < b; i++)`, `switch/case/default`, `return/break/continue`, lambdas `(x) => expr`, `new T(args)`, `x as T`, `x is T`, `(float)x`, `$"text {x}"` (-> `"text %s" % [x]`), `GetNode<T>("p")` (-> `get_node("p") as T`), `i++`, ternary `?:`, `await`, `this`, `base`.
Names: Godot's C# API names map to GDScript (`MoveAndSlide` -> `move_and_slide`, `Position` -> `position`, `Vector2.Zero` -> `Vector2.ZERO`, `Mathf.Lerp` -> `lerp`, `GD.Print` -> `print`, `Key.Space` -> `KEY_SPACE`, `EmitSignal(SignalName.X, ..)` -> `x.emit(..)`, `Died += h` -> `died.connect(h)`, `.Length/.Count` -> `.size()`); your own members become snake_case, consts UPPER_SNAKE. Types, enums and inner classes keep their names. Locals/params keep their spelling.
Not supported (reported as errors): `ref/out`, events/delegates beyond signals. (2026-12-02: get/set accessors (parse.rs cs_accessors/gd_accessors), general `for` loops (cs_general_for) and block lambdas in both styles are parsed; the older list was stale.)

## IDE (Forge, script tabs)
- Highlighting, line numbers, current line, error/warning squiggles with hover text, auto-indent, Tab/Shift+Tab, comment toggle (Ctrl+/), duplicate line (Ctrl+D), move line (Alt+Up/Down), delete line (Ctrl+Shift+K), Find/Replace (Ctrl+F/H), Go to line (Ctrl+G), Find in files (Files > Search), outline.
- Completion stays quiet where a new name is being written (`ide_ui.rs` `naming_spot`); Esc closes it for good (`OpenFile.comp_shut` drops late replies); in the C#-like style your own members are offered as you wrote them (`ide::written_names`, `engine_complete::own_names`); Godot API names (methods, properties, override snippets) are offered C#-style (owner choice 2026-12-05).
- IntelliSense: members of the receiver's type (live Godot class database fetched from the engine on demand), locals/params, script members, inherited members, built-in functions, types, project `class_name`s, autoloads, virtual-method snippets (`_ready`, `_process`...). Ctrl+Space forces it; Enter/Tab accepts. Hover shows signatures and diagnostics.
- Lint (src/lang/ember/lint.rs `lint_with`, warning model in warnings.rs): all syntax errors (lenient parser keeps going), unknown identifiers (warning), Godot's unused / shadowing / unreachable / unsafe-access warnings with their levels, duplicates, assignment to constants, wrong argument count for your own functions, missing returns, GDScript naming. After saving, Godot itself checks the generated script (`check_script`).
- Navigation/refactor: F12 / Ctrl+click go to definition, Shift+F12 find references (script or project), F2 rename (local = that function only; member = this file, optionally the rest of the project by text match).
- Debugger (dbg.rs): Kiln runs a TCP server speaking Godot's remote-debugger protocol; the engine is started with `--remote-debug`. Gutter click / F9 = breakpoint (mapped through the Ember source map to the generated `.gd`); stops show the line, call stack and variables (Locals/Members/Globals); Continue F5, Step into F11, Step over F10, Step out Shift+F11. Verified live by `cargo test --release breakpoint_roundtrip -- --ignored` (needs KILN_GODOT + KILN_TEST_PROJECT).
- Changes tab (bottom panel): changes, commit (with suggested message), recent history, reusing the Projects module's git.
- Problems (Output panel): open scripts live + "Check the whole game".

## Lint (2026-11-26)
With an engine running, problems are Godot's own (`modules/engine/host/engine_lint.rs`, Brain/Gotchas.md "Script problems come from Godot's own analyzer"); the Rust checker below is the instant first answer and the fallback.
`ember/lint.rs` (checks), `ember/warnings.rs` (Godot's warning codes, default levels, project settings, `@warning_ignore`), `ember/types.rs` (type checks and unsafe access), `ember/conversions.rs` (implicit conversions from Godot). Behaviour and measurements: Brain/Gotchas.md "Kiln lint follows Godot's warning model". Tests: `tests/unit/lang/ember/conformance.rs` against Godot's own GDScript tests.
- 2026-11-30 conversion rules: `var x := 1;` and `(a := 1)` keep inference. Return type `void` = `-> void`; `var` = no declared type (an old `void` method that returns a value stays untyped). A script's own constants keep their exact names both ways (old `[KeepName]` lines are ignored). A comment on an opening line stays on that line (`SK::Head`). `names.rs`, `parse.rs`, `emit.rs`.

## Changes from the 2026-11-29 sweeps

- Card 248: Creating a C# script no longer opens a blank terminal.
- Card 249: C# checker on Windows (cause inferred, not reproduced).
- Card 250: Namespace warning in new C# scripts.
- Card 251: Why new C# scripts use a partial class.
- Card 259: Completion after Vector2. and similar.
- Card 260: Running a game no longer opens terminal windows.
- Source: the owner's board cards of 2026-11-30. Searched 2026-12-05: code found for 250 (namespace), 251 (partial class), 260 (no console window flag in platform/engine_command.rs) and member completion after a dot (lang/ide); 248, 249 and 259 are behaviour and were not run.
