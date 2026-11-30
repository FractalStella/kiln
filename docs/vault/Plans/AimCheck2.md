# Second hunt for pain points (2026-11-29)

A new round after F1 to F21, measured against [[Aim]]. First round: [[AimCheck]].

**Status (2026-11-29, installed, not committed):** on the board and fixed, except G18 (your call). Partly: G10, G14, G19, G21. The tables below describe the problems as found.

## What is new this time
Every module tab (all but Forge) was drawn in a 1100 × 700 window inside an empty project, and each picture was looked at. The first round only searched the code, so it missed what is plain on screen.

**How sure:** **Seen** = in a screenshot. **Code** = read in the source. **Likely** = the code points that way, not proven. **Check** = a search flagged it.
Nothing was tried by hand. Forge, popups and screens with real work in them were not looked at.

**Hurts:** **A** loses work, **B** blocks or misleads, **C** annoys. **Size:** S, M, L.

## Do first
| ID | Problem and fix | Hurts | Size | How I know |
|---|---|---|---|---|
| G1 | **Text overlaps in the top bar.** At 1100 wide, the Audio and Texture sub-tabs run under the File button, even with one module open. With many modules open, the "+N" button collides with File or "Saved automatically". Fine at 1366 with one module. Breaks the no-overlap rule. | B | M | Seen |
| G2 | **Paint's brush bar overlaps itself** at 1100 wide: "Mirror X" and the pen button sit on top of the Steady slider. | B | S | Seen |
| G3 | **A new project looks full of your work.** Assets shows 13 items you never made (sound presets, checker textures, a floor model, a brush, a shader), and offers "Export all". Show only what this project made; put built-ins behind a switch. | B | M | Seen |
| G4 | **Git conflict: a failed save still marks the file resolved.** "Save and mark resolved" ignores the save error. | A | S | Code (`tabs/projects/tools.rs`) |
| G5 | **Present says "Saved N slide pictures" even if saving failed.** | A | S | Code (`tabs/office/present.rs`) |
| G6 | **Forge game data can fail to save without a word:** cast, moments, events, currencies, online and achievement settings. Report the error and keep the change. | A | S | Code (`tabs/engine/hub.rs`, `studio.rs`) |

## Next
| ID | Problem and fix | Hurts | Size | How I know |
|---|---|---|---|---|
| G7 | **Side panels cut off values** at 1100 wide: Model and Level position and scale (third box), Particles "Life to", Scenes "Buttons". Model's "Modifiers" and "Material" tabs run together. | B | M | Seen |
| G8 | **Toolbars hide tools** at 1100 wide: Scribe's formatting row scrolls sideways, Vector's hint is cut mid-word. Wrap or fold into a menu. | C | M | Seen |
| G9 | **Two "File" menus.** Audio's editor and Scribe have their own File menu under Kiln's File button. | B | M | Seen, Code |
| G10 | **Export looks different everywhere:** Export, Export PNG, Export CSV, Export font, Export to Forge, Export Godot project, Save PNG, Render. Sound FX has two grey ones and no orange one. One button, one place, same window. | C | M | Seen |
| G11 | **On-screen instructions remain** (against "minimal writing"): Mind, Fonts, Animate, Vector, Pose, Rooms, Sound FX, Particles, Patterns, Anim nodes. Move to tooltips. | C | M | Seen |
| G12 | **The same action offered two or three times** on empty screens: Notes has three "New note" buttons, Playtest three ways to report, Photo says "open a picture" twice. | C | S | Seen |
| G13 | **Settings live in two places.** The Settings module and Preferences both have "Interface size"; volume is only in Preferences. | C | S | Seen |
| G14 | **Undo and Redo move around:** top left (Pixel, Mind), top right (Photo, Vector, Rooms), by the timeline (Cut), and no button in several modules that now have Ctrl+Z. | C | M | Seen |
| G15 | **Possible freezes:** importing FBX in Model or Pose (and .blend/.dae in Pose) runs another program, and Cut reads each added video, apparently on the screen thread. Move to the background with a progress line. | B | M | Likely |
| G16 | **"Open in editor" may fail on Windows** for editors such as VS Code, whose command is a `.cmd` file. | B | S | Likely, needs real Windows |
| G17 | **A locked password store may freeze Kiln or ask repeatedly** (new with F20): a failed key read is not remembered. | B | S | Likely |

## Later, or your call
| ID | Problem or question | Hurts | Size | How I know |
|---|---|---|---|---|
| G18 | **Team is "Shared by every project".** After the per-project cards, should each project have its own team? Your call. | C | M | Seen |
| G19 | **Rig looks like a different program:** its own toolbar style and teal frames. | C | L | Seen |
| G20 | **Texture sub-tabs shrink to "Gener…", "Patter…", "Shad…"** when many modules are open. Goes with G1. | C | S | Seen |
| G21 | **Greyed-out buttons often give no reason.** A search found up to about 225 without a hover note on the same line. Needs a screen-by-screen check. | C | L | Check |
| G22 | **Brush export can say "Saved" when the side pictures failed** to save. | C | S | Code (`tabs/brushes.rs`) |

## Checks worth adding
- **Top bar test:** every module at 1100, 1366 and 1920 wide, no overlapping text. The current overlap test does not catch G1 or G2.
- **Empty project test:** a new project's Assets lists nothing.
- **Failed save test:** make the folder read-only, then check that every save reports it.
