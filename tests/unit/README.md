# Test code

All test modules live here, in the same folder layout as `src/`. `src/` is the app.

- Each file is hooked to its module in `src/` by two lines: `#[cfg(test)] #[path = "…"] mod name;`. So a test can still reach private code, and test names did not change.
- New tests go here, never as a `mod tests { … }` block inside `src/`.
- None of this is compiled into the installed app.
- Test data stays in the other `tests/` folders.
- Do not add a `main.rs` or loose `.rs` files directly under `tests/` for these: Cargo would build them as separate integration tests.
- Still in `src/`: small `#[cfg(test)]` helper methods on app types.
