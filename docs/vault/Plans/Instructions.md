# Instructions: make the Stage a Kiln engine (2026-11-23)

Supersedes the "C. Still TO DO" part of [[Handoff]]. Evidence and the full parity list: [[EngineAudit]]. Owner standing orders in [[Handoff]], CLAUDE.md and [[Gaps]] still apply (own engine, Kiln UX, no Godot wording, whole tasks, no multi-agent, windowless tests, `./install.sh` after edits, track every gap).

## The goal in one line
Someone who has never seen Godot must not recognise Godot. Someone who lives in Unity or Godot must find every habit still works, under Kiln's names.

## Two tests for every screen and feature
1. **Habit test.** Does the muscle memory from Unity and Godot work (keys, mouse, menus, drag and drop)? If a habit is missing, it is a bug, not a feature request.
2. **Identity test.** Crop the logo off a screenshot. Does it still look like Kiln and not like Godot's editor? No Godot icons, no raw class names, no Godot property lists, no tree + filesystem + inspector triptych.
The older rule stays too: would this screen exist if Godot did not?

## Decisions made (owner can overrule; log in [[Decisions]])
- **D1 Controls follow the Unity/Godot shared standard.** Tools on Q W E R (Q select/hand, W move, E rotate, R scale, T rect). WASD flies only while the right mouse button is held. This reverses the unverified 1-4 remap and bare-WASD flying.
- **D2 Kiln Kinds over Godot classes.** The surface shows a curated catalog of about 40 Kinds (Sprite, Body, Light, Camera, Zone, Sound, Character, Moment player, Map, Anchor, UI Panel, ...). Each maps to a Godot class plus defaults in one table. Raw Godot classes live behind "All kinds" (advanced). No class name is printed in the tree by default.
- **D3 Own icon set.** Replace `assets/godot_icons` use in the Stage with a Kiln stroke family grown from `forge::glyph`. Keep Godot's icons only inside the advanced "All kinds" list if at all, and keep the credit in About.
- **D4 Canvas first, floating cards.** Apply `docs/UX_VISION.md` to the Stage: viewport fills the tab, Parts / Traits / Library / Timeline are floating or docked cards the user can hide, workspaces switch layouts.
- **D5 One world.** Cast, Moments, Ledger state and heat appear inside the Stage (Library shelves, tree rows, Traits), not only on separate stations.

## Standing method for each work package
1. Re-read [[Engine]] (original plan), [[UX]] and this file's package. Write the plan in two or three lines in the log.
2. Build the whole package, not a slice. Add tests that drive input windowless (egui events through the existing `KILN_ENGINE_*` hooks, the host API harness, `tools/*_test.sh`). If something can only be judged by a human, write it into [[Handtest]] with exact steps.
3. Screenshot check with `ui_shots` at 1280x720 and 1920x1080, look at them, fix what is ugly.
4. `./install.sh`, update the module note ([[Modules/Engine]]), [[Now]], the Log line, and tick or add lines in [[Gaps]] the same turn. Push `engine` when the owner has asked for pushes (standing order says after each step).
5. "Done" means a person could use it. A built-but-untested thing is `[~]`, never `[x]`.

## Work packages, in order

### W0 Make it build and prove it
- Install Rust (`rustup`, stable). Copy `kiln-godot` from the main PC (`<data dir>/engine/kiln-godot`) instead of rebuilding Godot; otherwise follow [[Modules/Engine]] "Build the engine". Set `KILN_GODOT` for engine tests.
- `cargo build --release`, fix the unverified Stage edits (`view.rs` imports, `fly`, `view_overlay`, `engine.rs` Xf fields). Run `cargo test --release --lib -- hub_tabs forge:: icons:: studio::`, then `tools/xform_test.sh`, `tools/kit_test.sh`, `tools/content_test.sh`.
- Done when: clean build, tests green except the two known unrelated failures (shaders golden_plain, texgen GPU), a Stage screenshot taken.

### W1 Viewport habits (P0)
Implement exactly, in `view.rs` and the host:
- RMB held: freelook (turn in place) + W/A/S/D move, Q/E down/up, Shift fast, wheel changes fly speed (show speed toast). RMB released: back to normal.
- Alt+LMB orbit around the pivot, MMB pan, Shift+MMB pan, wheel dolly to cursor (can pass through the pivot, no floor at 0.2), F frame selected, Shift+F frame all.
- Tool keys Q W E R T (T = rect). Y toggles snap, Z toggles local/global (was T), Ctrl held = temporary snap, V = vertex snap, End = drop to floor.
- Perspective/ortho toggle, view cube, numpad front/top/right/back and Ctrl variants, camera bookmarks (Ctrl+1-9 save, 1-9 recall).
- Shading modes (shaded, unlit, wireframe, normals), toggles for lights, gizmos, grid.
- Grid: 3D floor grid with axis lines and fade, 2D grid with rulers and draggable guides. Heat-coloured selection outline in 3D (host draws it, not AABB only) and keep the 2D rectangle.
- Gizmos for lights, cameras, colliders, audio sources, paths. Camera preview window for the selected camera.
- Fix feel: repaint only when something changed (frame arrived, input, animation), not every 16 ms. Measure and log camera latency (input to new pixels). Client-side prediction for orbit and zoom by reprojecting the last frame until the new one arrives, if the loop is slower than 50 ms.
- Done when: a script drives each binding through egui events and checks the camera state, screenshots show grid, outline and gizmos, and Handtest lists a 5-minute "fly around a scene" check.

### W2 Stage chrome (P0)
- Library redesign: full-height, Parts and Library as tabs, search box, type chips, grid and list view with a size slider, thumbnails, preview on click, drag to the viewport at the cursor and to inspector fields, "where used".
- Quick create: "+ Scene" button in Stage and Library (2D, 3D, UI, empty, from template) and Ctrl+N; Create menu with primitives (Empty, Cube, Sphere, Plane, Light, Camera, Sprite, Label, ...); right-click in viewport opens it at the click.
- Floating cards and docking per D4: Parts, Traits, Library, Timeline, Output as cards with collapse to icon strip, maximise (Shift+Space), saved layouts and named workspaces (Build, Animate, Code, Polish). Remove the 50/50 split.
- Register every Stage action in the shell Ctrl+K palette (create part, open scene, toggle gizmos, run, Fire).
- Undo history popover with named steps; per-property reset-to-default.
- Replace leftover Godot words: "Add node" to "Add part", "node" to "part" everywhere in UI text; hide `res://`, `project.godot` and key paths from default views (keep in an advanced pane).
- Done when: screenshots at both sizes pass the identity test, every action reachable from Ctrl+K, no `grep -i "node\b"` or `godot` hits in user-facing strings except advanced and file-level text.

### W3 Parts catalog and Traits cards (P0)
- One table `kinds.rs`: Kind name, icon, Godot class, default properties, which Traits cards to show, friendly property labels, units, ranges, grouping. Start with the 40 most used Kinds.
- Traits (inspector): per-Kind designed cards (Transform with scrub fields and unit hints, Look, Physics, Behaviour, Wiring, Cast/Moment binding), chips that collapse to one line, "More" shows the remaining generic Godot properties. Multi-select edits all selected parts.
- Tree rows: Kind icon + name, no class text, badges for script, instance, heat, lock, hidden. Lock and solo.
- Replace the Godot atlas in tree, Library and dialogs with the Kiln icon set (D3).
- Done when: adding every Kind works through the table, a test builds each Kind in the host and loads it, and Traits for 10 common Kinds are screenshotted.

### W4 One world: Cast, Moments, heat inside the Stage (P1)
- Library shelves: Files, Cast, Moments, Maps, Kits. Drag a Cast card into a scene to create a bound Character part; a Moment onto a Moment player; a Map onto a Map part.
- Heat on tree rows, Library rows and Traits cards (files changed since last Fire glow). Fire button and gauge in the Stage header.
- Ledger lights update when a part that unlocks a Moment is added or removed.
- Done when: a script creates a scene by dragging Cast and Moments, and heat appears and cools after Fire.

### W5 Play and debug loop (P1)
- Scene view and Game view as two tabs that can sit side by side; Play runs in Game view; Pause, Step, Frame advance; resolution and aspect picker; stats overlay (fps, draw calls, memory); play in a separate window; maximise on play.
- Remote tree with live edit of properties; keep script hot reload, add scene and asset hot reload (Anvil for module saves).
- Console with filters, clear, collapse repeats, click to jump to source.
- Done when: pause/step/frame advance verified in the host harness, Handtest has a "play a game and poke it" check.

### W6 Content editors by daily use (P1, then P2)
Order: animation dope sheet and curve editor with record mode; collision and polygon editing; tilemap terrains; material editor; UI anchors/containers; state machines; shader graph; skeleton; lighting and environment preview; navigation; terrain. Each as a Kiln-designed editor, not a Godot panel. Pull the Rig, Model, Level, Rooms and Pose modules into the Stage where they overlap (open them as Stage tools on the selected part).

### W7 Editor chrome and settings (P1/P2)
Editor settings, shortcut editor (defaults = D1), themes and UI scale, docs/help browser, welcome hub with recent projects and templates, notifications and progress chips.

### W8 Gaps sweep (P2)
Everything still open in [[Gaps]] R11 to R17, plus a low-end laptop pass (8 GB, integrated GPU): memory, idle CPU, startup time, host frame cost.

## Hand-test gate
After W1, W2 and W3 stop and ask the owner to run the matching [[Handtest]] block before starting the next package. The agent cannot judge feel, and the owner's feedback is what steers it. Report the result in [[Now]].

## Things to avoid
- Re-skinning another Godot panel. If a panel is Godot's list in a new colour, redo it as a Kiln idea.
- Adding more raw-class UI before D2 exists.
- Calling anything done without a windowless test or a Handtest line.
- Em dashes and full stops in code comments (code has no comments by design; reasons go to [[Why]] / [[Gotchas]]).
