# Kiln

**Start: read docs/status/tasks.md and docs/vault/Brain/Tokens.md. Nothing else until the task needs it.** Index: docs/vault/Kiln.md.

Status files in docs/status/, kept current in the same turn (finished lines are deleted and logged in Brain/Log, no archive):
- `tasks.md`: what to do next, in order. Update it as you go, so a new session can continue.
- `broken.md`: known bugs.
- `untested.md`: anything skipped, partial, only compiled or only tested headless. Never claim those work.
- `questions.md`: decisions waiting for the owner. Ask, do not guess.

Rules:
- Do not rely on chat history. No agents.
- Search with `tools/s.sh PATTERN [path] [max-hits]` instead of plain grep. It searches whole lines but prints only the file, the line number and the text around each match, and stops after 40 hits (it says how many there were). Open the line itself when you need more.
- Compile with `tools/check.sh`: it builds everything, tests included, and prints only the errors. The Rust compiler does not see Godot scripts, so also run:
  - `tools/gdcheck.sh` after editing engine/host/*.gd or engine/tools/*.gd;
  - `tools/kitcheck.sh` after editing engine/kit/*.gd or src/modules/dialogue/addon/*.gd.
  Both only check that the scripts parse. Every tool is described in tools/README.md.
- The code has no comments by design: reasons live in docs/vault/Brain (Gotchas.md, Why.md per file, Decisions.md). Search them, do not read them whole.
- Before editing a module, check docs/vault/Modules/<Name>.md.
- Tests live in tests/unit/, never inline in src/.
- One engine per kind of work (owner): one IDE core (src/lang/ide) for Code and Forge, one 2D canvas (src/ui/canvas2d), one 3D engine (src/gfx/gfx3d). Put new behaviour in the shared module, never in a per-module copy.
- After each change: one line appended (`>>`) to docs/vault/Brain/Log/<YYYY-MM>.md; update the status files and the module note.
- Tests: compile only while working. One `tools/test.sh full` when all feature work is done (screenshots count as test runs), then re-run only fixed tests. Commands for a single test: docs/vault/Workflow.md.
- Engine Stage work: read docs/vault/Plans/Design.md (habit test and identity test) and docs/vault/Modules/Engine.md before touching src/modules/engine*.
- Build + install: ./install.sh. Never launch the GUI.
- Master only. Make a local commit after each finished piece that compiles. **Push, publish or release only when the owner asks.** Never git checkout/reset/stash/clean without asking.
- Never call the 3D module "Blender". Features the owner dropped for good: docs/vault/Brain/Decisions.md (2026-12 list).
- **Hard UI rule (owner, 2026-12-02): favour icons and colour over plain lists of text** (buttons, menus, toolbars, dropdowns, controls). Every action that can have an icon gets one; related things share a colour. Use theme::glyph / icon_text_button / infer_glyph; ordinary buttons are `crate::theme::btn(ui, "Label")` (not `ui.button`), which adds the icon and colour its label asks for. `chip_toggle` for on/off, one filled orange action per screen. Type scale 11/12/13/22/28 only (a unit test enforces it). The wallpaper dims behind panels (`wallpaper::dim`), never removed.
