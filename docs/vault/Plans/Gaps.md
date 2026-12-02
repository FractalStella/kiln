# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Old plans and audits: Plans/Archive.

Rule (owner): whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, move it to GapsDone with the date and how. Only work Claude can do here belongs in this list: hand tests, other computers, logins and owner decisions are closed as "NOT verified" (see GapsDone).

## Open
- [ ] Inspector review renders: only Sprite2D, CharacterBody2D, Button, MeshInstance3D pages checked on 2026-12-02; the other ~24 nodes in e2e_inspector_review_every_node not looked at yet. 2026-12-02 session 3: all 166 renders made (73 unique pages), review paused for the Code module; redo in the final run.
- [ ] Code module leftovers (2026-12-02): (1) Forge still uses its own editor loop in ide_ui::edit_file (shares src/ui/code helpers, gutter painting, line keys, caret keys) instead of CodeView, and there is no shared open-file registry (Code reloads files changed on disk instead). (2) No LanguageService trait / Ember service; Ember/.gd smarts exist only in Forge. (3) Inlay hints not shown: egui TextEdit cannot hold virtual text without breaking cursor positions. (4) Godot GDScript debugger not wrapped as a DebugSession; C# breakpoints in Godot games work from the Code module (F5 in a folder with project.godot + .csproj: build, start the C# engine, attach netcoredbg), not from Forge's Play button. (5) Sticky scroll, one key map for all modules (board 302), thread switching in the debugger (only a count), stdin file while debugging, Home card picture for Code. (6) Python/TS/Go servers are not downloaded, only found on PATH. (7) Everything above is untested until the final full run.
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets. (Do it from the final screenshot run.)
