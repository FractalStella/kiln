# Where Kiln falls short of the aim

Second round: [[AimCheck2]].

Checked 2026-11-29 against [[Aim]], on the build with KLN-238 to 290 (not committed).

**The biggest gaps, in order**
1. **Work can be lost.** Several modules have no undo, and some delete on one click.
2. **Windows is never tested.** Three QA cards were Windows-only, and nothing would have caught them.
3. **"Save once, it is in the game" is only true for some modules.**
4. **The same habit works in one module and not the next.**

## How much to trust this
- **Code** = I read it in the source. **Likely** = the code points that way, not proven. **Check** = a search flagged it, needs a person.
- Nothing here was tried by hand. Searches match words in the code, so they can miss things.

## Scorecard
| # | Principle | Now | Why |
|---|---|---|---|
| 1 | No needless steps | Mostly | Saving no longer asks. Naming has no easy follow-up (no rename). |
| 2 | Work flows by itself | Partly | Needs Ctrl+S, and several modules do not export on save. |
| 3 | Nothing lost or surprising | **Short** | No undo in many modules. Instant deletes. A sign-in window can pop up unasked. |
| 4 | Kiln says what is happening | Partly | Desktop export is good now. Some errors give no reason. Some work freezes the screen. |
| 5 | Familiar habits | **Short** | Ctrl+Z, Delete and F2 differ from module to module. |
| 6 | Project is the world | Mostly | Files and git are scoped. Some stores are still shared, which may be right. |
| 7 | Readable at a glance | Partly | Fixed where reported. No systematic check of popups or text size. |
| 8 | Windows equals Linux | **Short** | The Windows build has never been run. |
| 9 | Made for a team | Partly | The pieces exist. Never tried with two people or a real server. |
| 10 | Own character | Good | One program, warm look kept. |

## Fix candidates
Hurts: **A** loses work, **B** blocks or misleads, **C** annoys. Size: S, M, L.

### Do first
| ID | Fix | Hurts | Size | How I know | Like card |
|---|---|---|---|---|---|
| F1 | Notes: "Delete note" removes it at once. No question, no undo. | A | S | Code | 254 |
| F2 | Same one-click removal for a person in Team, a sound in Sound FX (also clears its history) and an emitter in Particles. | A | S | Code | 254 |
| F3 | No undo for Board, Playtest, Jams, Ref, Audio Studio, Foley, Particles, Team, Sound FX's list and Notes (beyond typing). Kiln already has a shared undo that only Generate, Nodes and Shaders use. Try it on the others. | A | M | Code (search), each needs a try | 254 |
| F4 | Windows pass: run the six-step journey on a real Windows PC before each release. | B | M | Code: never run | 248, 249, 260 |
| F5 | Rename a saved file from the File menu (and move its game files with it). Kiln now picks names, and the only way out is "Save as", which leaves the old file. | B | M | Code | 246 |
| F6 | Auto-export is missing for Rig, Rooms, Pose, Music, Audio Studio, Foley, Cut, Scenes, World, Generate, Patterns and Nodes. Where it cannot be automatic, say so on screen. | B | L | Code | 247 |

### Next
| ID | Fix | Hurts | Size | How I know | Like card |
|---|---|---|---|---|---|
| F7 | Opening a project with a server fetches at once, and a failed sign-in opens a window by itself. Show a "Sign in to check for changes" button instead; open the window only after a click. | C | S | Code | 255, 286 |
| F8 | Auto-export runs while saving, on the screen's own thread. A large level or many sounds may freeze Kiln. Move it to the background with a progress line. | B | M | Likely | 279 |
| F9 | Git history and branches (Git Tracker, Forge's Changes) and Team's "your work" list are read on the screen's thread. Large projects may stutter. | C | S | Code | 279 |
| F10 | Errors with no reason or next step, such as "Could not rename", "The engine will not start", "That size is not possible". Review every error message. | B | M | Code | 271 |
| F11 | One key map for all modules: Delete removes the selection, F2 renames, Esc backs out. F2 works in only a few places. List items in several modules ignore Delete. | C | M | Check | 278 |
| F12 | Ctrl+Z is skipped while any control has focus in some modules, such as after using a slider or button. Photo had this. Check Cut, Mind, Pixel, Tiles, Wave, Database, Present. | B | S | Check | 254 |
| F13 | About 25 scrolling lists inside popups could shrink to a line or two, like the font list did. Add one shared popup list with a minimum height. | C | S | Check | 263 |
| F14 | No app-wide volume or mute. Only Sound FX has its own preview volume. Check how loud the other previews start. | C | S | Code (no master control found) | 255 |
| F15 | Home's per-module counts stop at 400 files and 4 folders deep, without saying so. | C | S | Code | 285 |

### Later
| ID | Fix | Hurts | Size | How I know | Like card |
|---|---|---|---|---|---|
| F16 | Finish the visual rules: one look each for main action, delete, warning and success. Module colour now marks headings and top bars only. | C | M | Code | 282 |
| F17 | Text size check on every screen. The search found about 30 uses of text under 10 px (some are drawings, where it may be fine). | C | M | Check | 263, 284 |
| F18 | On-screen writing check against the "minimal writing" decision, including the windows added for these cards. | C | S | Check | 284 |
| F19 | Arrange modules: also reorder groups and move across them. | C | S | Code | 257 |
| F20 | The GitHub key is stored in a plain file (private on Linux; no extra protection set on Windows). Use the system's password store. | B | M | Code | 286 |
| F21 | Home reads every board in the project again every few seconds while it is open. Re-read only what changed. | C | S | Code | 290 |

## Status (2026-11-29, installed, not committed)
- Done, not tried by hand: F1, F2, F5, F6, F7, F9, F10, F12, F13, F14, F15, F19, F20, F21.
- Partly: F3 (no Audio Studio), F4 (Wine only), F8 (bundle building), F11 (five lists), F16 (delete buttons), F17 (fixed sizes), F18 (some screens). Details: end of [[Gaps]].

## Gaps in how we check
The 53 cards came from people using Kiln. The tests passed before they did that, and pass now.
- **Tests check that code works, not that a habit works.** Add one test per principle that runs across all modules: delete then undo; open every popup and measure its lists; every Delete button asks or can be undone.
- **No Windows run.** See F4.
- **No two-person run.** Two copies of one project, with a real server.
- **Keep QA sessions.** They found what the tests could not.

## Not verified from the last batch
See the end of [[Gaps]]. Above all: C# on Windows, GitHub sign-in, Git import and update, the desktop export button, and auto-export inside a real game.
