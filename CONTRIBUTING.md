# Contributing

## Set up
- A current stable Rust toolchain. Linux is the tested desktop.
- Engine work also needs the patched Godot binary. Set `KILN_GODOT=<path>` for the engine tests.

## Before you call a change done
1. `tools/check.sh` compiles with no errors.
2. Shared code also compiles without the engine: `cargo check --all-targets --no-default-features --features kiln`.
3. No new compiler warnings apart from known egui deprecations. Do not add a crate-wide `allow(dead_code)`.

## Rules
- Never open the app's window from a test or script.
- The code has no comments. Put reasons in `docs/vault/Brain/` (`Gotchas.md`, `Why.md`, `Decisions.md`).
- Tests go in `tests/unit/`, hooked up with `#[cfg(test)] #[path = "…"] mod name;`. See `tests/unit/README.md`.
- File pickers use `tabs::fd::Dialog`, not `rfd`.
- Writing over a file the user owns: use `util::save_file` or `project::write_bytes_atomic` (`src/project/mod.rs`), never `std::fs::write`.
- Exported files and exported names must stay byte-identical across refactors. Do not merge or change noise, hash or random functions: it changes generated art.
- Run `python3 tools/third_party.py` after changing dependencies.
- Text must never overlap in the interface.

## Licence
Kiln is closed source (owner, 2026-11-30): see `EULA.md`. Never add GPL, AGPL or LGPL code to Kiln itself; ask the owner before bringing in code from elsewhere. The one GPL part is `tools/blender/`: scripts that run inside Blender. Keep Kiln code out of that folder, and never embed those scripts in the program.
