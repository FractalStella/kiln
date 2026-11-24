# Kiln design principles (owner brief 2026-11-25: Apple-like, obvious, not AI-looking)
Sources: owner brief, design-taste-frontend app-screen rules (quiet borders, no icon-in-tinted-square cards, no invented stats, no glow soup), Apple HIG ideas (clarity, deference, depth).
1. One focus per screen. The thing being made (scene, game, document) gets the room; tools recede. No permanent side panel for everything: inspector, library and output are summoned (docks can float, hide, move) and default to the smallest useful size.
2. Content before chrome. Fewer boxes: separate with space and a tone step, not outlines. At most one border style; no nested cards.
3. Real hierarchy: three text sizes do the work (title, body, caption); labels sentence case, at least 11 px; section labels are not tiny tracked caps.
4. Every control says what it does by its name; no duplicate paths to one action (top bar tabs = whole screens only; Play/Stop always visible).
5. Alignment is law: one grid per screen, left-aligned columns, no ragged mixes (Home wall is a plain left-aligned grid; rows in settings use column grids).
6. Personality comes from the forge world (warm ink, ember, moving heat lines, user wallpapers on top), not from decoration: wallpaper is translucent and sits over the moving background.
7. Quiet motion, never blocking; every screen resizes from 800x560 to 2560x1440 without overlap (tested).
8. Honest states: loading shows the Kiln boot screen, errors say what failed and where (click to open), empty states say what to do next.
Todo to apply: summoned inspector card instead of a fixed right panel in Scene; slimmer dock handles; one border style in theme::card(); settings pages as a single column with sections.
