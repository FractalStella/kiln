# Overnight run, 2026-11-30

Owner's order: work until the owner says "good morning". Then report. Do not stop before that.
No commit, push, publish or release (not asked for). No agents. Build low CPU (nice -n 19, -j 12).

Rules added ~02:45: NO test runs (only before a publish; compile with cargo check --tests). Call the 3D tool "Model", never after Blender. Cover EVERY missing Model feature (list in [[ModelParity]]), no short paths.

## Order of work
1. Model: every missing tool, with Kiln's own workflow ([[ModelParity]]).
2. Whole 3D journey: modelling, UV, materials, rigging, animation, render, export.
3. Every board card and every Gaps item.
4. Recheck for missed items.
5. Test coverage (was 69.1% of lines on 2026-11-30, 00:42).
6. Audits and experience improvements.

## Done in this run
- Shared Undo/Redo works in every module (Pixel, Tiles structural undo; Audio Studio history; Database, Music, UI, Wave, World, Patterns).
- Model, Level, World, Animate bundles written in the background.
- Layout test: six window sizes, no overlap, no text under 10 pt or over 110 letters.
- Pixel timeline overlap at 900 px fixed. Status colours unified. F2 renames in more lists. Rig on-save message fixed.
- Coverage measured: 1,248 tests passed, 69.1% of lines.
- Model: UV seams (Mark/Clear Seam, red in edit mode) and angle-based Unwrap (new unwrap.rs, 5 tests).

- Model: Ctrl 0-5 subdivision, Individual Origins in edit mode, Alt D linked duplicates + Make Single User, snap to vertex/edge/face. 121 Model tests pass.

- A. Weight paint mode (heat map, Draw/Add/Subtract/Blur, Alt+click bone, X mirror, Smooth, Clean, mirror copy).
- B. UV editor Blender keys: G R S (axis lock, typed values, Ctrl pixel snap), A, Alt A, L island; Pack islands; Average scale.
- C. Journey strip in Model: Shape, UVs, Material, Rig, Motion, Game, with one-click fixes. This is Kiln's own way through 3D.
- Bug fixed: a bound (rigged) mesh now follows when moved, scaled or Apply Scale (before: outline moved, mesh did not; apply scale doubled it).

- D. Materials: viewport now shows roughness and metal (before: ignored); normal maps in viewport, glTF in/out, "Bumps from the texture". Pixel test.
- Bug fixed (old): UV editor, saved layout PNG, From view, Faces in a grid (and new Unwrap) were upside down compared with the model. Kiln V points up. Pixel test.

- E. Animation: "auto curve" keys (Blender-style, never overshoot; default for new keys); Auto IK (drag a hand, the arm bends; exact two-bone).
- F. Modifiers added: Simple Deform (twist, bend, taper, stretch), Cast, Displace, Wireframe.
- G. Render Image (F12): any size, see-through background, 4/8/16 direction sprite sheet. Numpad 5 = ortho at any angle.
- 140 Model + 16 Animate tests pass (01:50 build installed does not have D-G yet).

## Next (3D journey, in order)
H. Q favourites. I. Loose edges / vertex extrude. J. More sculpt brushes. K. Bevel profile + clamp, collections.
Then: cards, every Gaps line, recheck, coverage, audits.

## Needs the owner (collect, do not block)
- G18: team per project or shared.
- Plan3D: Model+Level as one module or two; Pose/Rooms tiles; separate GPL Blender add-on; path-traced renders.
- Release 0.30.0 yes or no.
