# What Kiln is aiming for

**In one line:** one program where a small team makes a whole game, and never has to think about the tool.

Kiln can be used for any game, adult games included, but its tools stay neutral and generic: nothing is built for one kind of content (owner, before 2026-11-23).

Direction (owner 2026-11-30): Kiln is a one-studio tool: plugins, better export than Godot, and modules that export directly and automatically into the game, so no time goes into sorting files and exporting.

This is the target to check Kiln against. It comes from the 53 QA cards (KLN-238 to 290) and from the owner's decisions. Lines marked *(my reading)* are conclusions from the cards, not something the owner said. Correct them.

## Who it is for *(my reading)*
- A small team making games together, on Windows and Linux.
- Some are new to making games. Some know VS Code, Chrome and Excel well and expect Kiln to behave the same way.

## The journey that must feel effortless
1. Open Kiln. See your project: what is in it, what changed, what is yours, what to do next.
2. Make something in any module. Press save once.
3. It is already in the game.
4. Press Play. It runs.
5. Teammates pull and have the same thing.
6. Export for Windows, Linux or web with one button.

## Principles
Each has a test you can run by hand.

### 1. No steps that Kiln could do itself
- Never ask what has one sensible answer (where a source file goes, whether to use git).
- Ask only when the answer changes something the person cares about (where an exported asset goes).
- Names Kiln picks are readable, and easy to change.
- **Test:** new project to a sprite in the running game, counting dialogs. Target: none besides naming.
- Cards: 246, 247, 258

### 2. Work flows between modules on its own
- Saved work reaches the game without a second action.
- A file opens in the module made for it.
- Kiln never overwrites work it did not make.
- **Test:** change a line in Story, press Play, hear the new line.
- Cards: 247, 258, 274, 275

### 3. Nothing is ever lost or surprising
- Every edit can be undone. Every delete can be undone or asks first.
- Undo goes back one visible step. It never jumps further, and the view stays sensible.
- Nothing makes a sound, opens a window or pops a dialog unasked.
- **Test:** in each module, delete something, then press Ctrl+Z.
- Cards: 252, 254, 255, 260

### 4. Kiln always says what is happening
- Anything slower than a moment shows progress and keeps the screen usable.
- A failure says why and what to do next.
- After a big action (import, export), the next step is on screen.
- Status stays true (a checklist ticks itself off).
- **Test:** export on a fresh computer with a slow connection. You always know what it is doing.
- Cards: 256, 271, 279, 283, 285, 289

### 5. It behaves like the tools people already know
- Browser tabs, spreadsheet formulas, IDE completion and docs, file-manager keys.
- The same key does the same thing in every module: Ctrl+Z, Ctrl+Y, Delete, F2, Esc, Shift to constrain.
- Selection and typing focus stay where you left them.
- **Test:** use a module without reading help, only habits.
- Cards: 253, 259, 264, 266, 267, 269, 273, 276, 277, 278

### 6. The current project is the world
- Recent files, git, widgets and search show this project only, unless you ask for more.
- **Test:** switch project. Nothing from the old one is visible.
- Cards: 238, 239, 270, 285, 288

### 7. Readable at a glance
- Lists and popups are big enough to use.
- Colour and icons carry meaning, the same everywhere.
- Little writing. Nothing overlaps. Text is large enough to read.
- The main action is in an obvious place.
- **Test:** show a screen to someone for five seconds and ask what to click.
- Cards: 240, 245, 261, 263, 268, 272, 280, 281, 282, 284

### 8. Same quality on Windows and Linux
- No stray console windows. Every extra download works on both.
- **Test:** the six-step journey on a clean Windows PC.
- Cards: 248, 249, 260

### 9. Made for a team
- Know who you are, what is yours and what changed.
- Getting a teammate's project takes an address and one click. Sign-in is offered when needed.
- Generated files never cause conflicts or go missing.
- **Test:** two people, one project, a day of work.
- Cards: 241, 286, 287, 289

### 10. One program, its own character
- No outside program is needed for normal work.
- The warm kiln look stays. Engine habits carry over without looking like Godot.

## What Kiln is not *(my reading)*
- Not an exporter for other engines. The destination is Forge or your computer. (KLN-247)
- Not a set of separate apps that share a window.
