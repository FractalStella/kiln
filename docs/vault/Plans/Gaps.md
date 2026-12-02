# Gaps: everything not done yet (full coverage tracker)

> Open items only. Finished ones: [[GapsDone]].

The user wants FULL coverage. Rule: whenever something is skipped, deferred, stubbed, untested or only partly done, add a line here the same turn; when it is done, tick it and add the date. Never ship a step without listing what it left out. Status: `[ ]` open · `[x]` done · `[~]` partial. Step = the roadmap step that should close it ([[Engine]]).

## Untested by hand (built and compiled, never used with a real mouse/keyboard)

## Known Godot messages (Output)

## Lint parity with Godot

## End-to-end suite status (2026-11-26, laptop)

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
- Flaky: e2e_input_three_actions_by_keyboard_only in parallel runs.
- Levels saved before the fix keep mirrored boxes.
- KLN-141/144/116 done for Story only.
- Known flaky: ember csharp_check round trip shares global name lists with parallel tests (failed once in about five parallel runs).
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
- [ ] KLN-345: a project can't run an older Kiln beside the new one. It warns, backs up and links the old download.
- [ ] KLN-362: no screen-by-screen density pass. Only Compact / Comfortable / Large presets.
- [ ] KLN-360/392: app-wide colour rule (red delete, yellow unsaved, green Play) is in the shared buttons; some right-click menus are not covered, and no screen was reviewed by picture.
- [ ] KLN-375: every plugin sample shows its setup and loads in the engine; only nine have "Try it", and four of those were run in a test.
- [ ] KLN-386: print stack traces need the rebuilt engine; Windows engine not rebuilt.

## Panels and automatic merging (2026-12-02)
- [ ] Still manual buttons that could be automatic: Rig "Sync now" and "Refresh options", Pose "Rebuild the skeleton".
- [ ] Full suite (engine tests) not run after this batch; quick suite only.
