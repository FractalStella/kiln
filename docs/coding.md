# Coding guideline

How Kiln's Rust code is written. Rules about the workflow are in CLAUDE.md; rules about the interface are in docs/design.md.

## Rust
- Errors: `anyhow::Result` with `.context("what we were doing")`. No `unwrap()` / `expect()` on anything that can fail at run time (files, network, user input); fine on invariants and in tests.
- Small pieces: a function does one job; split a file that grows past about 1,000 lines.
- Names say what something is or does; no abbreviations beyond common ones (`ui`, `ctx`, `id`).
- No `unsafe` unless there is no other way, with a comment saying why.
- Reuse before writing: for UI, find the piece in docs/architecture.md, "Shared pieces"; for anything else, search for an existing helper first. If it falls short, improve it there. Shared code goes in a shared engine, never copied into a module. `tests/unit/ui/pieces.rs` counts what the shared UI pieces replace; the counts only go down.
- The `Tab` trait (`src/modules/mod.rs`) changes only with the user's approval: ask before adding, removing, renaming or changing what a method means. Every method has a doc comment saying exactly what it expects and returns; keep it true. Methods marked OLD are being replaced (docs/refactor.md): new code uses their replacement.
- Comments are short and say why, not what.
- No magic numbers. Sizes, colours, spacing and timings come from named constants. A visual value (colour, text size, spacing) must be one already defined in docs/design.md; if you need a new one, ask the user to add it to docs/design.md first, then add its constant. A raw number is fine only when its meaning is obvious where it stands (0, 1, a loop bound). Colours are roles from `theme` (src/ui/theme/colours.rs), with `theme::a(ROLE, alpha)` for transparency; the `every_colour_is_a_role` test refuses any other written colour unless it carries `// not a role: <reason>` (only the exceptions docs/design.md lists).
- Format with rustfmt (`cargo fmt`, the repo's rustfmt.toml): CI refuses unformatted code.
- No warnings: CI refuses them. Never silence warnings for the whole crate (no crate-wide `allow(dead_code)`); if one item must stay unused, allow it on that item with a comment saying why.
- File pickers use `ui::files::Dialog`, not `rfd`.
- Writing over a file the user owns goes through `util::files::save_file` (or `save_with` to write as a stream), never `std::fs::write`: a crash must never leave a half-written file. To change part of a text file use `util::files::edit_text` (a game's settings: `project::godot::edit_settings`), never `read_to_string(..).unwrap_or_default()` and a save: a file that could not be read for a moment would be replaced by the change alone.
- Scanning a game's files goes through `util::files` (`source_files`, or `files_into` with `not_source`), never a hand-written `read_dir` recursion: `not_source` is the one list of folders a scan skips (hidden, builds, node_modules, target, __pycache__). A scan that skips more adds to it.
- New art or fonts: their licence text goes in `assets/licenses/` and an entry in `assets/licenses/credits.txt`.

## egui
- Every control comes from `theme::kit` (egui's builders mirrored method for method, one `finish` hook for all) or a kit helper; never egui's own controls (CLAUDE.md). Hand-drawn controls use `kit::hand_drawn` / `kit::name`.
- Feature usage counts a control under its name only when that name is Kiln's own wording (any string literal in src/, listed by build/labels.rs); a name from the user's things counts as "Row (your names)". Wrap a list whose rows do the same thing in `ui::usage::as_one("Layer row", || ...)` so they add up under one feature.
- Buttons use `theme::btn(ui, "Label")`, not `ui.button`: it adds the icon and colour the label asks for. In a menu use the rows of `ui::menu` instead, which name their icon. On/off uses `kit::switch`, and `icon_toggle` in a bar. The table from action to icon is `ACTIONS` in src/ui/theme/icons.rs: a new action goes there, never a second icon for one that has one, and never a font symbol. A new label start makes every button that begins so wider (it gains an icon): run the `panel_overflow` test after adding one.
- A window never resizes itself: `ui::window::Window` and `Modal`, never egui's own. A size you give (`default_size`, `default_height`) holds; a side you leave out is measured while it opens, then holds, and longer content scrolls. If its pages or lists change while it is open, give it a height, a `min_height`, or `room` for a late message. Its main buttons go in `ui::window::footer`, which stays at the bottom edge when the rest scrolls. In tests a window that changes size by itself panics.
- Panels with a size of their own are shown with `ui::window::StillPanel::show_still` (or `theme::fixed_panel`), so content never resizes a panel (only dragging does); rows inside panels use `horizontal_wrapped`.
- A text box that must keep focus needs an explicit id: automatic ids change when a widget above it is added.
- No `f32::clamp` on layout values: it panics when a narrow panel makes min > max. Use `.min(hi).max(lo)`.
- Never call `ctx` or `ui` methods inside a `ctx.input_mut` / `input` / `memory` / `data` closure: the lock is not re-entrant and Kiln freezes. Return a value and act after the closure.
- Keep `auto_shrink` off on scroll lists that can become empty: a scroll area under 12 px tall with a visible bar panics when the bar is used.
- Never call `ctx.request_discard` directly: use `ui::pointer::discard_pass`. egui gives a frame's input only to its first pass, so a thrown-away pass loses its clicks and keys (QA-0254); the helper keeps any pass that carries input.

## Godot exports
- After changing anything Kiln exports for Godot, run the Godot export check (docs/testing.md).
