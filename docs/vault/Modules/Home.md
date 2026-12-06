# Home
The screen Kiln opens on: reopen recent work or start a module.

## Design
- The brick-shaped module tiles are Kiln's identity: keep them.
- The modules get the room: Recent hides first when the window is narrow.

## Architecture
- Home only returns actions (open, add, pin, move...); the shell (src/app/shell.rs) carries them out, so Home never opens anything itself.
