# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Old plans and audits: Plans/Archive.

Rule (owner): whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, move it to GapsDone with the date and how. Only work Claude can do here belongs in this list: hand tests, other computers, logins and owner decisions are closed as "NOT verified" (see GapsDone).

## Open
- [ ] QA round 1 (2026-12-02): 41 items in Plans/QA1.md.
- [ ] Code module leftovers (2026-12-02): (1) Forge still uses its own editor loop in ide_ui::edit_file (shares src/ui/code helpers, gutter painting, line keys, caret keys) instead of CodeView, and there is no shared open-file registry (Code reloads files changed on disk instead). (2) No LanguageService trait / Ember service; Ember/.gd smarts exist only in Forge. (3) Inlay hints not shown: egui TextEdit cannot hold virtual text without breaking cursor positions. (4) Godot GDScript debugger not wrapped as a DebugSession; C# breakpoints in Godot games work from the Code module (F5 in a folder with project.godot + .csproj: build, start the C# engine, attach netcoredbg), not from Forge's Play button. (5) Sticky scroll, one key map for all modules (board 302), thread switching in the debugger (only a count), stdin file while debugging, Home card picture for Code. (6) Python/TS/Go servers are not downloaded, only found on PATH. (7) Everything above is untested until the final full run.
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets. (Do it from the final screenshot run.)
- Q35 Exported games use the Kiln icon by default: unclear if the wish is project icon or no Kiln icon; needs owner decision (QA1 Q35).
- Not verified by hand (compile + headless renders only): toolbar buttons clicked, Layout menu, list-select popup, mesh_outline, force3d 3D screen on flat scenes (clicking/navigating), Files previews for real project media. The full suite runs next; fix what it finds.
- QA2 Q27/Q28: no e2e test yet for retexture (needs engine): reimport a sprite with unsaved node edits and check the nodes stay.
- QA2 Q12 (Code: overlapping text in the C# diagnostics): not reproduced; a headless render with CRLF text and three CS8618 marks drew the end-of-line messages correctly. Needs the owner's .cs file and the steps (hovering? horizontal scroll? split view?).
- QA2 Q24: Enter confirms in New project (Projects), New tileset, Forge and Code dialogs; "Add expression" (dialogue.rs), "Clone a repository", "Save as a reusable asset" (parts_ui.rs) still need Enter.
- QA2 Q26: icons everywhere is open-ended; done so far: top bar, buttons by label, empty states, toolbar, debug, pickers, attach list, version dialog. egui menu items (ui.button inside menus) still have no icons.
- QA2 Q20: Code and Forge use two separate editor views (ui/code/widget.rs code_view vs modules/engine/script/ide_ui.rs draw_file) built from the same primitives; unifying them is a session of its own (card proposed).
