# Status (22 December 2026)

## This side

**Merged:** 0.2, 0.3, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7 (not yet shot with the engine), 1.8, 1.10, 1.11, 5.6, 8.4, 8.19. 0.1: pull requests 213, 251 and 255 are in.

**Open pull requests:** 1.1 (#268), 1.9 (#262), 2.1 (#272), 4.13 (#275), 6.1 (#277), #273 (keeps copies of removed modules' files).

**In progress:** 2.2, 2.3, 2.4.

**Everything else not marked "other Claude" in the plan** is this side's.

## Other Claude

- 8.3 first half, part 1 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes): PR #283, ready, compiles, tests running.
- 8.3 first half, part 2 (frames, onion skin, GIF, sprite sheets): written and reviewed, PR follows once #283 is merged.
- For whoever works in Forge: `write_back` in `src/modules/forge/tabs/forge/host/embed.rs` takes a PNG from `tab.assets()` before `asset_bytes`. It must be the other way round before Paint can give its animations to the Library (needed before Pixel is removed, 8.3 second half).
