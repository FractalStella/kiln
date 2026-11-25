# Todo (2026-11-25): windowless fixes while the owner is away; hand verification later

Rules: no GUI, no multi-agent, no code comments, one line in Brain/Log/2026-11.md per change, keep [[Gaps]] true, push `engine` after each block. `[ ]` open · `[x]` done · `[-]` dropped (reason).

## A. Housekeeping
- [x] A1 Input-audit commit 712c0c9 is already in engine as 15de99c (duplicate, not merged); engine-patch and godot-src are identical, binary newer: no stale warning
- [x] A2 Baseline: release build ok, 626 unit tests pass, 0 fail (121 ignored)
- [x] A3 Stale Gaps lines fixed (Stage feedback item; W1 leftovers now list only guide move/delete and the corner camera preview)

## B. Viewport leftovers (W1)
- [x] B1 Saved views stored in the project (kiln/stage.json), not just in memory (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)
- [x] B2 Guide snapping + moving + saving in the 2D view (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)
- [x] B3 Vertex snap (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)
- [x] B4 T rect tool (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)

- [ ] B5 Move or delete a single guide in the 2D view
- [ ] B6 Corner camera preview of the selected camera

## C. Game view in process mode
- [ ] C1 Move/Rotate/Scale in the Game view through the Godot debugger (currently hidden)
- [ ] C2 Profiler watch expressions on running parts without a paused breakpoint

## D. Editor
- [x] D1 Bracket match highlight in the script editor (brackets.rs + 5 tests; shell editor tests pass)
- [-] D2 Code folding: egui TextEdit cannot hide a range without a custom text widget and breaks cursor mapping; untestable without a window, left in Gaps
- [ ] D3 Accessibility names (the audit test prints the list)

## E. Left from Now.md
- [ ] E1 Fonts to Library
- [ ] E2 Import for Notes/Board/Mind/Present

## F. Close out
- [ ] F1 Update Gaps.md, Now.md, Handtest.md with what the owner must hand-test, push `engine`
