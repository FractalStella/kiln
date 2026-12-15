# Opus review of first-pass boards (2026-12-14), verdict: fix first
Cross-module: one level file name (forest_level.tscn / .kscene / .klevel mixed); one team cast and state set (Board vs Team differ); sentence-case section headers (Rig, Brushes, Fonts use capitals).
Real product names to remove: GDScript tab (Forge-Code), Push to itch / On GitHub (Git), Blender (Settings), Ink (Story).
Board: lower half of columns empty; ticks use t2 not orange. Brushes: export menu covers .sut header, empty middle below y700, drop "Export untested" status. Fonts: hole in Glyph panel y580-770. Forge-Code: autocomplete and tip overlap lines 22-30, ruler label cut. Forge: drop Search tab. Git: two filled orange buttons (keep Push), Changes list empty. Level: Side/Front views empty. Model: title wraps, Shapes strip gap. Notes: empty below y470. Ref: selection bar hides label, duplicate Picked palette. Rig: all keys orange (only selected + playhead), flat thumbnails, "Look at: carrot". Settings: Look panel empty, nav duplicates tabs. Story: wires cross nodes, empty lower-left. Team: orange "This is me" chip, empty below y820.
Close to ready: Forge, Model, Level.
Second pass applied (Sonnet). Popover over content and the completion list over lines below the cursor are normal behaviour; list cut to 3 items.

## Feature parity (Sonnet, from generators + code, images not viewed)
Unplaced: Git stash, merge conflicts; Rig onion skin, bone groups, export window; Model/Level Environment panel (.tres), tool-options strip, coach hints; Story custom functions; Settings Look controls (heat lines, pattern strength/motion, rising sparks, per-module background, random pool, adult toggle, strength, reset); Ref right-click menu and shortcuts, Picked pill; Fonts ligatures, font info window.
Background: set in settings/tabs/customize.rs, drawn by app/wallpaper.rs as an overlay over the whole window at strength alpha (not behind panels); canvases are cut out. Opaque chrome => faint wash only; decide before dropping the options.
Third pass: missing features placed (see feature parity list); background rule in docs/design.md and Settings board.
Fourth pass: shell, adaptive, states, access boards + expanded Environment; Opus reviewed, fixes applied. Open: Model Env panel clips Ground and Export rows; Shell/States/Access/Level not re-viewed after fixes.
Shell: templates and module switcher removed; Home shows module tiles; open modules are top-bar tabs. Selected-row contrast fixed (Access board not re-viewed).
Home redone to match today's structure: pinned row, recent files, compact grouped module columns, no scroll; no big tiles, no switcher.
