# Kiln

**Start: read docs/status/tasks.md and docs/vault/Brain/Tokens.md. Nothing else until the task needs it.** Index: docs/vault/Kiln.md.

Status files in docs/status/, kept current in the same turn (finished lines are deleted; the commit message says how):
- `tasks.md`: what to do next, in order. Update it as you go, so a new session can continue.
- `broken.md`: known bugs.
- `untested.md`: anything skipped, partial, only compiled or only tested headless. Never claim those work.
- `questions.md`: decisions waiting for the owner. Ask, do not guess.

Rules:
- Do not rely on chat history. No agents.
- Search with `tools/s.sh`, compile with `tools/check.sh`; after editing .gd files also run `tools/gdcheck.sh` (engine/host, engine/tools) or `tools/kitcheck.sh` (engine/kit, dialogue addon). What each tool does: docs/tools.md.
- Reasons for odd code are in docs/vault/Brain (Gotchas.md, Why.md per file, Decisions.md): search them, do not read them whole.
- Before editing a module, check docs/vault/Modules/<Name>.md. If a doc contradicts the code, the code is right: fix the doc.
- Tests live in tests/unit/, never inline in src/.
- After each change: a commit message that says what changed and why; update the status files and the module note.
- Tests: run only the tests for what you changed (tests/unit/ mirrors src/); CI runs the whole suite on every pull request to master. Until the test split in docs/status/tasks.md is done, compile only. Commands for a single test: docs/vault/Workflow.md.
- Engine Stage work: read docs/vault/Plans/Design.md (habit test and identity test) and docs/vault/Modules/Engine.md before touching src/modules/engine*.
- Build + install: ./install.sh. Never launch the GUI.
- Master only. Make a local commit after each finished piece that compiles. **Push, publish or release only when the owner asks.** Never git checkout/reset/stash/clean without asking.
- Never call the 3D module "Blender". Features the owner dropped for good: docs/vault/Brain/Decisions.md (2026-12 list).
- **Hard UI rule (owner, 2026-12-02): favour icons and colour over plain lists of text** (buttons, menus, toolbars, dropdowns, controls). Every action that can have an icon gets one; related things share a colour. Use theme::glyph / icon_text_button / infer_glyph; ordinary buttons are `crate::theme::btn(ui, "Label")` (not `ui.button`), which adds the icon and colour its label asks for. `chip_toggle` for on/off, one filled orange action per screen. Type scale 11/12/13/22/28 only (a unit test enforces it). The wallpaper dims behind panels (`wallpaper::dim`), never removed.
