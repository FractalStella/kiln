# Owner list 2026-11-26 (work through top to bottom, tick when done, test each)

Screenshots referred to as #27 to #35 were pasted in the chat; their meaning is written here.

- [x] 1. Middle click on an open tab (scene tab, script tab, embedded module tab) closes it.  DONE: middle click closes scene, script and module tabs (test e2e_middle_click_closes_scene_tabs).
- [x] 2. Rename "Part" to "Node" everywhere in the Engine UI (Parts panel, + Part, Add a part, tooltips, docs). Keep "Part" nowhere in user-visible text.  DONE: Nodes everywhere in the Engine UI.
- [ ] 3. (#27) Text overlaps in some cards of the "Add a part" menu ("Sky and fog / World Environment" runs into the next card's name). Fix and keep the overlap detector covering this dialog.
- [ ] 4. Rebuild the add-node dialog like Godot's "Create New Node": search box, class tree (Node, Node2D, Node3D, Control, ...), description of the selected class, Create button, Favorites/Recent. Keep Kiln's look.
- [ ] 5. Every shortcut Godot has in the editor (scene, script editor, view, debug, 2D/3D editor). List them, implement what is missing, show them in menus and the shortcut list.
- [ ] 6. (#29) "To C#-like" on scripts/controllers/alec.kn produces a parse error on a line that is fine in the GDScript-like version ("Godot rejected the generated script (parse error)", plus warnings: Unknown identifier 'global_position', Animation has no member 'size', Unknown identifier 'sounds'...). The two syntaxes must give the same result.
- [ ] 7. (#28) The splash/loading screen logo shows only a vertical orange line going up from the arch. Fix the animation so the full Kiln logo (arch with flame) is shown.
- [x] 8. (#30/#31 context) Place card in the inspector: the reset arrow next to Size is cut off at the right edge; icons and widgets going off screen anywhere (see 13).  DONE: Size row and reset arrow fit (test e2e_inspector_widgets_never_run_past_the_window_edge).
- [x] 9. If the project has errors (script errors / problems), Play must not start: show a popup "Fix errors first" (with a way to open Problems).  DONE: Fix errors first popup (test e2e_play_is_blocked_with_a_fix_errors_popup_when_a_script_has_a_syntax_error).
- [x] 10. Switching to the Code station sets the bottom panel to Problems automatically; switching to the Scene station sets the bottom panel to Library.  DONE: Code shows Problems, Scene shows Library (test).
- [x] 11. (#30) The floating Ship window is full width; it should be a centred window of sensible width, not scaled across the whole screen.  DONE: Ship window centred, max 1280 px (test).
- [x] 12. Ship and Settings become buttons on the right side of the top bar (not in the centre station selector). Add an Animation view/station like the Scene view but with animation tools (timeline, tracks, player picker) instead of only the bottom Animation panel.  DONE: Ship and Settings are buttons on the right; Animation workspace (scene view + tall timeline) (test).
- [x] 13. (#31) Some icons are off screen (Place card Size row reset arrow cut off). Find and fix every case of widgets running past their panel edge (inspector rows, top bar, tab strips).  DONE: inspector rows fit; right dock min 300 px; anchor row wraps.
- [x] 14. (#32) "Kiln Engine" at the top left is plain text: make it clearly a button that goes back to the menu/projects view, with a house icon.  DONE: house button with the module name in the logo font.
- [ ] 15. Show problems (script errors and warnings) on the Engine Home page.
- [x] 16. (#33) The File / Edit / Project / Debug / Editor / Help buttons look unprofessional and newbie-like. Restyle as a proper menu bar.  DONE: flat text menu bar.
- [ ] 17. (#34) The default project icon (Godot robot in Project Settings > Icon) must always be the Kiln logo. Create a logo file (assets/kiln-logo.svg) the owner can replace later; new projects get it as icon.svg.
- [x] 18. The "Kiln Engine" button returns to the projects view. More than one project can be open at the same time (multiple project tabs/engines).  DONE: project view from the Forge button; 'Open in a new tab' on a project opens another Engine tab (no automated test yet).
- [x] 19. The Engine brick/icon on the main menu (Home wall) looks bad: redraw it and give the module a more creative name than "Engine".  DONE: module renamed Forge, anvil brick mark.
- [ ] 20. Opening a file Kiln has a module for (for example .krig) must not open it inside the Engine: open a new tab with the right module. Saving in the module updates the file in the Engine (picture, dialogue...).
- [ ] 21. (#35) Review the Engine Scene screenshot against Unity and Godot and list/implement improvements (findings go at the bottom of this file).

## Findings for 21 (filled in while working)
