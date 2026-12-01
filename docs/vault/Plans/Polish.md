# Polish pass (ordered 2026-12-01): no new features. Stability and UX to the maximum before a game jam.

Order: 1 own recent changes, 2 git, 3 saves/overwrites/deletes, 4 crashes/freezes/lag, 5 Forge screens, 6 navigation, 7 colour, 8 full tests + install. No push or release unless asked.
Rule for each finding: write it here, fix it, add a test when it can lose work.

## Findings
- FIXED git: pull merged FETCH_HEAD's first entry (could be another branch); push ignored a server refusal; cancel-merge and discard destroyed work with no copy; non-ff pull/merge mixed staged work into the merge; failed commit left files staged, then "Discard all" deleted new ones; conflicts had no way out on the Changes page.
- FIXED linked game file: New/Open kept the link, so Ctrl+S could overwrite the game's art.
- OLD DAMAGE: repos pulled with Kiln <= 0.30.0 may hold "changes" that undo teammates' work (see report to owner).
- FIXED crash: capture_thumb cropped with last frame's rect (real crash log 29-11). Release keeps symbols.
- FIXED lag: Output per-frame work, per-frame git open, 2 s game walk.
- FIXED unsafe writes: game assets atomic; scene/plugin overwrite keeps a copy. Scripts already did.
- FIXED Forge: three view switchers -> one; one Play colour; Save yellow when unsaved; bigger work area; no pattern over Forge; 2D view framed on the game window.
- TEAM (ownership everywhere): "you" chip in the top bar (opens Team); Team shows every person's open cards and commits; empty Team offers GitHub; pull says whose commits arrived; Forge file hover says who last changed it; cards record creator/mover and auto-assign on start; history shows people's colours.
- FIXED: Ship/Settings windows covered the toolbar; build targets said which are chosen.

## Standing order (2026-12-01)
Owner: "dont stop until I tell you". Keep picking the next polish item; never end the turn. No push/release.
- FIXED team: conflict "keep one" now saves the other version too; game .kiln folder (crash logs, backups, recovery) kept out of git.
- FIXED team: saving a Kiln file (story, art, ...) after a pull changed it kept no copy (only boards were protected). Now every save keeps it in .kiln/overwritten.
- FIXED team: every open Kiln file (not only boards) reloads when changed outside; with unsaved edits it warns once.
- FIXED Forge: Create node hides editor-only types; one orange action per screen (Scene: + Node); export pill gone from the inspector.
- NOT REPRODUCED: Windows engine crash (opened, saved and played under Wine). Message now names the error and saves .kiln/engine-crash.log.
- Full suite passed 2026-12-01 ~20:30 after the git/team work; later changes compile and their area tests pass.
- FIXED team: pull merges, reverts, stashes and history rewrites used git config only (fail on a fresh PC) - now all use the Kiln identity.
- Suite 2026-12-01 ~21:40: all window and engine tests pass (one passed on retry: per-function timing); unit 1360/1360 when run alone. Installed.
- TEAM: teammates' new commits show in the top bar everywhere (fetch every 3 min), yellow "Get the team's work"; Board "My cards"; removing a plugin keeps edited scripts; every commit path uses the Kiln identity.
- FIXED: engine-stopped screen was one cut-off line; now a panel with reason, Try again, crash log, Copy details.
- Windows engine rebuilt 21:40 (dist tarball). Print traces on Windows not verified (game process needs Kiln to drive it).
- TEAM: board conflicts can be combined (every card kept; same card -> more history wins; clashing ids renumbered; renamed-on-both-sides cards kept twice).

## Owner rules (2026-12-01 evening)
- All heavy commands throttled (CPUQuota 400%, idle, -j 4). Compile only while working. ONE test run at the very end (screenshots included); a second only to check fixes for bugs it found.
- Later batch: Forge Changes tab = shared Changes page (+ who wrote each line); short-panel scrolling; offline errors plain; Git Tracker private to-dos labelled; two empty-screen hints; board conflict combine.
- Final single test run started ~22:20, throttled.
- FINAL RUN 2026-12-01 ~23:20: unit 1364/1364; all window and engine tests pass; screenshots checked; installed.
- TEAM: identity falls back to git config user.name/email (not saved) so teammates with git set up are recognised.
