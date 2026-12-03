# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]]. Old plans and audits: Plans/Archive.

Rule (owner): whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, move it to GapsDone with the date and how. Only work Claude can do here belongs in this list: hand tests, other computers, logins and owner decisions are closed as "NOT verified" (see GapsDone).

## Open
- [ ] QA round 1 (2026-12-02): 41 items in Plans/QA1.md.
- [ ] Code module leftovers (2026-12-02): (1) DONE 2026-12-02: Forge draws the shared ui::code::widget::code_view (ForgeAround in ide_ui.rs). Still no shared open-file registry (Code reloads files changed on disk instead). (2) No LanguageService trait / Ember service; Ember/.gd smarts exist only in Forge. (3) Inlay hints not shown: egui TextEdit cannot hold virtual text without breaking cursor positions. (4) Godot GDScript debugger not wrapped as a DebugSession; C# breakpoints in Godot games work from the Code module (F5 in a folder with project.godot + .csproj: build, start the C# engine, attach netcoredbg), not from Forge's Play button. (5) Sticky scroll (DONE 2026-12-02 in the shared widget), one key map for all modules (board 302), thread switching in the debugger (DONE 2026-12-02: threads are clickable, Session.select_thread), stdin file while debugging, Home card picture for Code. (6) Python/TS/Go servers are not downloaded, only found on PATH. (7) Everything above is untested until the final full run.
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets. (Do it from the final screenshot run.)
- Q35 Exported games use the Kiln icon by default: unclear if the wish is project icon or no Kiln icon; needs owner decision (QA1 Q35).
- Not verified by hand (compile + headless renders only): toolbar buttons clicked, Layout menu, list-select popup, mesh_outline, force3d 3D screen on flat scenes (clicking/navigating), Files previews for real project media. The full suite runs next; fix what it finds.
- QA2 Q27/Q28: no e2e test yet for retexture (needs engine): reimport a sprite with unsaved node edits and check the nodes stay.
- Bug hunt: e2e_a_duplicated_node_gets_its_own_built_in_shape written (not run).
- Next full run: expect overlap/text-fit failures from the wider icon buttons (theme::btn, quiet_button, primary_button inference, tab chips); fix by widening or shortening labels.
- 2026-12-02 PureRef import: drawings (strokes), note text colours/background/fonts, animated GIF playback state and PureRef 1.x boards are not imported (drawings and missing pictures are reported to the user). Notes are rotated as boxes but their text is drawn unrotated.
- gfx3d leftovers (2026-12-03): move grid, view cube (scene3d + Forge viewcube.rs), picking (picker.rs/bvh) and mesh upload into gfx3d; Pose/Rooms orbit/pan/zoom input still inline (should call Cam); Pose/Rooms painter grid+gizmo drawing; shader preview and texgen cube still own pipelines (only camera and target shared); tests not run (build blocked by another session's lang/ide edits); screenshots and ./install.sh not run.

## canvas2d leftovers (2026-12-03)
- Paint (`modules/paint.rs`, own wgpu canvas, `paint/canvas.rs`), Refboard and desk/mind still keep their own pan/zoom fields and call `canvas2d::zoom_about` only; move them onto `View2D`.
- Brushes, TexMix and Animate have no 2D pan/zoom (swatches, stroke pad, time-axis zoom): nothing to migrate; Rig2d/Animate timeline zoom is a time axis, left alone.
- GPU layer-stack compositing (`gfx/gpu/layer.wgsl`, Paint's `GpuDoc`) is not lifted into canvas2d yet; `Tool` and `UndoHook` traits exist but no module implements them yet.
- Rulers/guides (`ruler_h`, `ruler_v`, `guides`, `marquee`) have no client yet; Vector's snap grid and Tiles' pen grid could use `unit_grid`.
- Not run: `tools/test.sh quick`, `screenshot_every_module` (owner rule: compile only until all work is done), `./install.sh`. Space+primary now pans in all migrated modules; check tools that use Space.
- [ ] KLN-IDE1 (2026-12-03): GDScript/Ember/LSP-engine checks not behind lang::ide provider interface; Forge format-on-save setting; shared completion/signature popup drawing; hand test of Forge IDE keys. See Brain/Now.md 'IDE core handoff'.
