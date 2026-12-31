# Broken: known bugs

One line per bug: what happens, where, how to see it. Delete the line when fixed; the commit message says how.

- Linux (Wayland): a popped-out panel stops updating while the main window is on another workspace, and goes on when both are shown again (owner's PC, 2026-12-28). Such panels are painted inside the main window's frame (egui's immediate viewports, `src/ui/dock/host.rs`), and the compositor asks a hidden window for none.
- An exported Ember game can still close on two mistakes, as a GDScript one does (found reading the engine, 2026-12-27): giving a destroyed object to one of Godot's functions (`add_child(gone)`), and calling a function of the script's own object after its `free()`. The other mistakes stop only their function.
- On GitHub (no GPU, 2 engine tests at a time), one engine test failed once and passed on retry in beta dry runs 3 and 4 (2026-12-12): `e2e_running_game_tree_and_properties_can_be_inspected_and_edited`. tools/test.sh counts a pass on retry as a pass. Read 2026-12-26, no cause found: which of its waits ran out was not kept. When it fails again, keep the `until` text and the lines of `KILN_TRACE_REMOTE=1`.
- Unit tests can hang under load: once the texgen and embed GPU tests hung with 4 threads and passed on re-run. Re-run before assuming a real bug. Read 2026-12-26: they wait in `Gpu::read_buffer` and `Lab::sync` (`PollType::wait_indefinitely`), on one device that all threads share; no cause found.
- kitcheck.sh fails on achievements.gd:162/164 (`g.target` on null): the throwaway project's empty class cache leaves `KilnGoal` untyped. The kitcheck filter now ignores "on a null object"; not re-run with the engine yet (2026-12-11).
- Paint, linked layers (found in review, 2026-12-29, not seen): a project saved right after a stroke, before a closed canvas took the new picture over its wire, opens with the old picture there until the first canvas changes again.
- Paint, artboards: moving canvases has no undo, so Ctrl+Z after dragging canvases and nodes picked together puts back only the nodes (board_select.rs `move_picked`).
- 2026-12-31 (QA-0303): a page with panel folders is drawn by the CPU (`draw_plan` has no step for a masked folder), so painting on a big comic page may be slower.
