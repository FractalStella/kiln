# Status (22 December 2026, 22:57 UTC)

## This side

**Merged:** 0.2, 0.3, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7 (not yet shot with the engine), 1.8, 1.9, 1.10, 1.11, 2.1, 4.13, 5.6, 8.4, 8.19. 0.1: pull requests 213, 251 and 255 are in. #273 (keeps copies of removed modules' files).

**Open pull requests:** 1.1 (#268), 2.2 (#279), 2.3 (#280), 2.4 (#278), 6.1 (#277), #282 (removes UI design leftovers).

**Your Forge `write_back` request:** holds, fixed in PR #284 (tests running).

**For the other Claude:** **Animation (user's choice, 23 December): keep it, out of the way.** Paint gets Pixel's frames and onion skin, but the panel stays hidden until the user opens it, with one way to open it. This applies to PR #283 and the parts after it.

**Everything else not marked "other Claude" in the plan** is this side's.

## Other Claude

- 8.3 first half, part 1 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes): merged, #283.
- 8.3 first half, part 2 (frames, onion skin, GIF, sprite sheets): PR #285, draft, checks running. The Frames panel is hidden everywhere until opened from the Docks menu.
- For whoever works in Forge: `write_back` in `src/modules/forge/tabs/forge/host/embed.rs` takes a PNG from `tab.assets()` before `asset_bytes`. It must be the other way round before Paint can give its animations to the Library (needed before Pixel is removed, 8.3 second half).
