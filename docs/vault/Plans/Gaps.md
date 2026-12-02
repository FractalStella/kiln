# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Old plans and audits: Plans/Archive.

Rule (owner): whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, move it to GapsDone with the date and how. Only work Claude can do here belongs in this list: hand tests, other computers, logins and owner decisions are closed as "NOT verified" (see GapsDone).

## Open
- [ ] QA round 1 (2026-12-02): 41 items in Plans/QA1.md.
- [ ] Code module leftovers (2026-12-02): (1) Forge still uses its own editor loop in ide_ui::edit_file (shares src/ui/code helpers, gutter painting, line keys, caret keys) instead of CodeView, and there is no shared open-file registry (Code reloads files changed on disk instead). (2) No LanguageService trait / Ember service; Ember/.gd smarts exist only in Forge. (3) Inlay hints not shown: egui TextEdit cannot hold virtual text without breaking cursor positions. (4) Godot GDScript debugger not wrapped as a DebugSession; C# breakpoints in Godot games work from the Code module (F5 in a folder with project.godot + .csproj: build, start the C# engine, attach netcoredbg), not from Forge's Play button. (5) Sticky scroll, one key map for all modules (board 302), thread switching in the debugger (only a count), stdin file while debugging, Home card picture for Code. (6) Python/TS/Go servers are not downloaded, only found on PATH. (7) Everything above is untested until the final full run.
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets. (Do it from the final screenshot run.)
- Q27 .gd generated from .kn: Files already lists it as its own entry (library.rs has no nesting); Scripts list hides it by design (scripts.rs script_entries). Owner to say where it appears as a child (QA1 Q27).
- Q34 Export: "a template that is already selected cannot be selected again": no matching control found in presets_ed.rs (preset list, template status). Needs owner repro steps (QA1 Q34).
- Q35 Exported games use the Kiln icon by default: unclear if the wish is project icon or no Kiln icon; needs owner decision (QA1 Q35).
- Q28 2D and 3D together: 2D/3D screens switch per scene (main_screen.rs); a flat scene still cannot show the 3D screen (notify only). Needs host support for a 3D view over a 2D-root scene; not started.
- Q33 More icons/colour across Kiln: open-ended; partial work this session (signal dots/colours, Files badge fix). Needs the owner's list of screens.
- Q40 Asset previews: Files already has picture thumbs, scene thumbs, text-head previews, details panel with aspect-correct preview (Q5); no new preview types added.
- Toolbar (stage_overlay.rs toolbar()): still missing vs Godot: a Pan tool button, list-select tool, skeleton/bones buttons, nothing else known. Layout menu (anchor presets) shows only for a selected Control in 2D; not yet seen in a render.
- Toolbar: on a narrow view the context menus (Mesh/Sprite/Bones) run past the right edge; needs an overflow menu. 3D toolbar and list-select popup not rendered or clicked yet; mesh_outline host call untested.
