# Kiln design principles (owner brief 2026-11-25: Apple-like, obvious, not AI-looking)
Sources: owner brief, design-taste-frontend app-screen rules (quiet borders, no icon-in-tinted-square cards, no invented stats, no glow soup), Apple HIG ideas (clarity, deference, depth).
1. One focus per screen. The thing being made (scene, game, document) gets the room; tools recede. No permanent side panel for everything: inspector, library and output are docks that can be summoned, float, hide and move, and default to the smallest useful size. Popups are for settings and tooltips only (owner, 2026-12-06): anything else is a dock or a screen, and stays that way between versions.
2. Content before chrome. Fewer boxes: separate with space and a tone step, not outlines. At most one border style; no nested cards.
3. Real hierarchy: five text sizes only, 11/12/13 for UI text and 22/28 for titles (a unit test enforces it); labels sentence case, at least 11 px; section labels are not tiny tracked caps.
4. Every control says what it does by its name; no duplicate paths to one action (top bar tabs = whole screens only; Play/Stop always visible).
5. Alignment is law: one grid per screen, left-aligned columns, no ragged mixes (Home wall is a plain left-aligned grid; rows in settings use column grids).
6. Personality comes from the forge world (warm ink, ember, moving heat lines, user wallpapers on top), not from decoration: wallpaper is translucent and sits over the moving background; it dims behind panels (`wallpaper::dim`) and is never removed.
7. Quiet motion, never blocking; every screen resizes from 800x560 to 2560x1440 without overlap (tested).
8. Honest states: loading shows the Kiln boot screen, errors say what failed and where (click to open), empty states say what to do next.

## Forge (the engine) must not read as Godot (owner, 2026-11-23)
- Goal: someone who has never seen Godot must not recognise Godot; someone who lives in Unity or Godot finds every habit still works under Kiln's names. Kiln Engine is a general-purpose engine, blank by default; new projects are 2D, 3D or empty with only a scene; genre systems (visual novel, maps, gacha, Cast/Moments/Flow/Ledger) are optional packages never named on the start page.
- Habit test: do the muscle memories from Unity and Godot work (keys, mouse, menus, drag and drop)? A missing habit is a bug. Tools on Q W E R T; WASD flies only while the right mouse button is held.
- Identity test: crop the logo off a screenshot; it must still look like Kiln: no Godot icons, no raw class names in the tree, no Godot property lists, no tree + filesystem + inspector triptych. Surface a curated catalog of Kinds (Sprite, Body, Light, Camera, ...) over Godot classes; raw classes live behind "All kinds".
- One world: Cast, Moments, Ledger state and heat appear inside the Stage, not only on separate stations.
- Done means a person could use it. A built-but-untested thing is not done.
- Avoid: re-skinning another Godot panel in a new colour; adding raw-class UI; calling anything done without a test.
- Icons and colour over plain text lists everywhere (owner, 2026-12-02): `theme::btn` for plain buttons, `chip_toggle` for on/off, one filled orange action per screen.
