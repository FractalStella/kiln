# QA3 (owner, 2026-12-02)

- [x] 1. "Warming up the kiln" shows in the middle of the screen with an animated loading icon (a kiln with a fire).
- [x] 2. Forge: Play and Play scene look different and sit left of the centre panel. Put both inside the centre panel: "Play" with a green icon, "Play scene" fainter green.
- [x] 3. Missing a "create scene" button somewhere in Forge.
- [x] 4. Scene view tool icons sit top-left and look odd: make them a rail on the left side of the scene view.
- [x] 5. Rename "Traits" to "Properties". No weird names.
- [x] 6. Remove the Animation tab in the top middle bar.
- [x] 7. "+ Scene" menu: call it "Add scene" with an icon.
- [x] 8. Exporting a story did not prompt to add a plugin: example dialogue_box.gd fails with `Identifier "KilnDialogue" not declared` (res://addons/kiln_dialogue/example/dialogue_box.gd:50, from _api_open).
- [x] 9. Enabling a plugin says "Restart the engine to apply" but there is no restart button: add one in the settings panel.
- [x] 10. Scene tabs are in the hierarchy: move them on top of the scene view.
- [x] 11. Addons must not be in git: the person enables them. Add to .gitignore.

Notes: not tested on purpose (owner: build only, keep QAing). 1 loader paints the animated kiln in the Forge centre panel; 2 play_cluster/play_chip in stage/view.rs (Transport queued in xf.x.tr_cmd); 3 plus menu after the scene tabs; 4 tool rail (stage_overlay.rs toolbar, wraps to columns); 8 example dialogue box preloads the runner and the Story modal offers "Turn the plugin on"; 9 restart button on every Project settings page; 10 scene tabs only in the centre panel; 11 `addons/` and `kiln_samples/` ignored and untracked.
