# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]].

The user wants FULL coverage. Rule: whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, tick it and add the date. Never ship a step without listing what it left out. Status: `[ ]` open · `[x]` done · `[~]` partial. Step = the roadmap step that should close it ([[Engine]]).

## Untested by hand (built and compiled, never used with a real mouse/keyboard)

## Known Godot messages (Output)

## Lint parity with Godot

## End-to-end suite status (2026-11-26, laptop)
- 2026-11-26 last full run with the final engine: 127 passed, 4 failed (the four above); unit suite 830 passed

## Generated scripts and lint

## R1 Projects (ProjMan port): left out


## R2 Engine host: left out

## R3 Editor panels: left out


## R4 Language + IDE: left out

## R5 General kits: left out

## R6 3D: left out

## R7 Add-ons: left out

## Audit 2026-11-23: found missing ([[EngineAudit]], all closed by packages in [[Instructions]])

## Direction change: a general engine (owner, 2026-11-23 evening)

## Roadmap steps not started
Every item above is assigned to R8–R17 in [[Engine]] ("Roadmap 2"). Items below are not in a section above:

## Done (move finished items here with a date)


## Game in its own process (2026-11-24)


## Genre study 2026-11-25 (ten popular adult games checked against Kiln)




## 2026-11-27 Godot parity sweep (tracked on the Kiln board)

## 2026-11-27 Whole-board sweep (all cards, not released yet)
## 2026-11-28 Solidness pass (partial: engine saving and Play only, from reading code)
## 2026-11-28 Full audit

## 2026-11-28 QA sweep, batch 1
- No QA fix was tried by hand in the window.
- Cut playback: ffmpeg run not exercised end to end; heavy timelines may stutter.
- KLN-176: cause on the tester's PC not reproduced.
- KLN-110/123: cause found by reading code, not reproduced.
- Flaky: e2e_input_three_actions_by_keyboard_only in parallel runs.
- Drag and drop: not tried by hand (no GUI). Popped windows show a message instead of the chooser.
- QA batch 2 not tried in the window: presenter window on a second screen, transitions, tab overflow menu, Add a module cards, sprite card, jam calendar.
- Levels saved before the fix keep mirrored boxes.
- KLN-220 unclear: which pattern disappears inside modules?
- Database, Story and Projects changes not tried by hand in the window (Database grid and Story canvas have simulated-input tests). Godot/Unity once-only runtime not run in a game. Unity script not compiled.
- KLN-141/144/116 done for Story only.
- Known flaky: ember csharp_check round trip shares global name lists with parallel tests (failed once in about five parallel runs).
- Sound FX, Playtest fields, Brushes pad, Ref link paste, Animate end bar: not tried in the window.
- Projects UI (menus, windows, home strip) not seen on screen. Rig/engine instances in a project session reopen as one tab each.

## QA sweep, second half (2026-11-28)

## 0.27.0: patterns, examples, C#

## Saving into projects (0.28.0)







## Panel redesign (2026-11-29)

## Texture numbers (2026-11-29)

## Overnight audit (2026-11-29)

## Work stays in its project (2026-11-29)

## 0.29.0

## Pen and tests (2026-11-29)

## 0.29.2

## QA cards 238-290 (2026-11-29)

## AimCheck F1 to F21 (2026-11-29)

## Used-module marking and second hunt (2026-11-29)

## AimCheck2 G fixes and "In this project" row (2026-11-29)

## Blender bake and cleanup (2026-11-30)

## Gap pass (2026-11-30, compile only)

## Save to assets library (2026-11-30, compile only)

## Redesign audit (2026-11-30, offscreen renders at 1440 and 1280)

## From board cards KLN-345..392 (2026-12-01)
- [ ] KLN-356: one-button GitHub sign-in needs a Kiln OAuth app client ID (owner registers it with Device Flow on; build with KILN_GITHUB_CLIENT_ID). Without it the window offers the GitHub CLI sign-in or a pasted key.
- [ ] KLN-345: a project can't run an older Kiln beside the new one. It warns, backs up and links the old download.
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets.
- [ ] KLN-360/392: app-wide colour rule (red delete, yellow unsaved, green Play) is in the shared buttons; some right-click menus are not covered, and no screen was reviewed by picture.
- [ ] KLN-375: every plugin sample shows its setup and loads in the engine; only nine have "Try it", and four of those were run in a test.
- [ ] KLN-350: screenshot is a Windows engine crash (4 in a row). Cause unknown: needs .kiln/engine-crash.log from that PC (the message now names the error line and saves the log).
- [ ] KLN-381: research only (Plans/EditorResearch.md); owner decides.
- [ ] KLN-386: print stack traces need the rebuilt engine; Windows engine not rebuilt.

## Panels and automatic merging (2026-12-02)
- [ ] Panel window (Settings / Git Tracker / Team over the work) never seen on screen; only its content was checked by the audit test.
- [ ] Story merge: when both writers change the same node, the whole node is taken from "mine" (moving a node counts as a change, so their text edit can be lost; the old file is only in .git/kiln-rescue). Needs field-level merge and a notice.
- [ ] Story merge: a link to a node the other writer deleted is left pointing nowhere.
- [ ] Board merge has no common-ancestor (3-way) step: a card one person deleted comes back after a pull. Story merge already uses the ancestor.
- [ ] Art and other Kiln files in a conflict still need "Keep mine / Use theirs" by hand.
- [ ] Still manual buttons that could be automatic: Rig "Sync now" and "Refresh options", Pose "Rebuild the skeleton".
- [ ] Full suite (engine tests) not run after this batch; quick suite only.
