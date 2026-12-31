# Keys
What the owner agreed on 2026-12-29. Kiln's own keys are in `crates/commands/src/fixed.rs`, and no module can take them.

When a module moves out of `old/`, it gets its old keys with these changes. Its list of actions is then the only place that has them.

| Action | Keys in every module that has it |
|---|---|
| go to a file | Ctrl+P (Code, Forge) |
| find in every file | Ctrl+Shift+F (Code, Forge) |
| find in the module | Ctrl+F; Board keeps / too |
| delete | Delete and Backspace |
| group, ungroup | Ctrl+G, Ctrl+Shift+G |
| show what is picked, or everything | F. Not in Paint (F flips the view, Ctrl+0 fits), Mind (F draws a frame) and Model while editing (F makes a face) |
| play the game, this scene, pause, stop | F5, F6 (Level: from the start), F7, F8. Shift+F5 also stops in Code |
| in a timeline | arrows one frame, Shift+arrows the next key, Home and End the ends, I adds a key |
| select tool | V in 2D, Q in 3D (Rig changes to V) |
| pen, brush | P, B (Fonts changes) |
| snapping on or off | Shift+Tab (Model, Level, Forge) |
| knife, loop cut | K, Ctrl+R (Model, Level) |
| hide the panels | Tab, or Ctrl+Space where Tab changes the mode (Model, Level, Rig) |
| a link | Ctrl+Shift+K (Scribe), because Ctrl+K is the search |

## Different on purpose
- Ctrl+D duplicates, but deselects in Paint, duplicates the line in Code and fills down in Database.
- The letters of tools follow the programs of each field.
- Ctrl+F, Ctrl+B, Ctrl+E and Ctrl+V open menus or change the shape in Model while editing.
- Music uses the letters as a piano.

## 3D views
W, E and R move, rotate and scale. Alt+left drag turns the view, middle drag pans, and the right button looks and flies (W A S D Q E), in Model, Level, Pose and Forge alike. Forge's choice to use the mouse as Godot or Blender does moves to the settings and counts for every 3D view.

## Controllers and tablets
A button of a controller, or of a tablet that the computer takes for one, runs an action beside its keys. No button does anything until the user gives it to an action (Settings, Keys). A module does nothing for this: `hear::heard` and `hear::is_held` know the buttons too. The user can also give one to Kiln's own keys, and none to two of those.

## Other keyboards
Keys go by the letter that is printed on them. Only the flying keys, [ and ] (brush size) and the piano keys of Music go by their place, and the help shows what is printed there. Never tried on a French keyboard.

On Home only, Ctrl+1 to Ctrl+6 open the pinned modules (`crates/home/src/modules.rs`). They cannot be changed, and a module can use them for itself.
