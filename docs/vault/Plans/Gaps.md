# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Old plans and audits: Plans/Archive.

Rule (owner): whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, move it to GapsDone with the date and how. Only work Claude can do here belongs in this list: hand tests, other computers, logins and owner decisions are closed as "NOT verified" (see GapsDone).

## Open
- [ ] Inspector review renders: only Sprite2D, CharacterBody2D, Button, MeshInstance3D pages checked on 2026-12-02; the other ~24 nodes in e2e_inspector_review_every_node not looked at yet. 2026-12-02 session 3: all 166 renders made (73 unique pages), review paused for the Code module; redo in the final run.
- [ ] Code module (2026-12-02, untested; nothing run yet): unit tests written (tests/unit/modules/code, tests/unit/ui/code), no e2e/screenshot yet. Missing vs plan: C# completion/signature/rename/format/quick fixes in Code (Forge has them), multi-caret/minimap/outline/bookmark keys in CodeView, LanguageService trait (Phase 2), debugger (Phase 4), Phases 5-8, AoC (Phase 6), command palette is only Tab::commands, Forge still uses its own edit_file loop (shares helpers/painting/keys from src/ui/code but not CodeView itself), no "Open in Code" from Forge, no unsaved-changes prompt on folder switch (dirty docs are kept open).
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets. (Do it from the final screenshot run.)
