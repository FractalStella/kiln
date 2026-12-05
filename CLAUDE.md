# Kiln

**Start: read docs/vault/Brain/Now.md (the only handover) and docs/vault/Brain/Tokens.md. Nothing else until the task needs it.** Index: docs/vault/Kiln.md.
- Do not rely on chat history. Update Now.md as you go, so a new session can continue. One task per session. No agents.
- Search with `tools/s.sh PATTERN [path]` (lines here are very long). Compile with `tools/check.sh`; after editing engine/host/*.gd and engine/tools/*.gd also run `tools/gdcheck.sh` (parse check); after editing engine/kit/*.gd or src/modules/dialogue/addon/*.gd run `tools/kitcheck.sh`.
- The code has no comments by design: reasons live in docs/vault/Brain (Gotchas.md, Why.md per file, Decisions.md). Search them, do not read them whole.
- Before editing a module, check docs/vault/Modules/<Name>.md.
- Tests live in tests/unit/, never inline in src/.
- One engine per kind of work (owner): one IDE core (src/lang/ide) for Code and Forge, one 2D canvas (src/ui/canvas2d), one 3D engine (src/gfx/gfx3d). Put new behaviour in the shared module, never in a per-module copy.
- After each change: one line appended (`>>`) to docs/vault/Brain/Log/<YYYY-MM>.md; update Now.md and the module note.
- Engine Stage work: read docs/vault/Plans/Design.md (habit test and identity test) and docs/vault/Modules/Engine.md before touching src/modules/engine*.
- Build + install: ./install.sh. Never launch the GUI.
- Full coverage: anything skipped, partial or untested goes into docs/vault/Plans/Gaps.md in the same turn; finished lines are deleted from it and logged in Brain/Log (no archive file).
- Master only. Make a local commit after each finished piece that compiles. **Push, publish or release only when the owner asks.**
- **Hard UI rule (owner, 2026-12-02): favour icons and colour over plain lists of text** (buttons, menus, toolbars, dropdowns, controls). Every action that can have an icon gets one; related things share a colour. Use theme::glyph / icon_text_button / infer_glyph; ordinary buttons are `crate::theme::btn(ui, "Label")` (not `ui.button`), which adds the icon and colour its label asks for.
