# Module notes

One note per module the user can open (the list in src/app/suite.rs, panels included). Tabs and modes inside a module are sections of its note. Shared engines (canvas2d, gfx3d, ide...) are documented by a comment at the top of their own code and one line in Architecture.md, not here.

Keep a note under 30 lines and only write what does not change unless the owner decides it: no code maps or file lists (the code shows them), no change logs (git log), no status, to-dos or untested items (docs/status/), no shortcuts (F1 shows them). Update the note in the same pull request as the code it describes.

Template:

```markdown
# <Module>
<One sentence: what it is for, from the user's side.>
Files: .<ext> · Modelled on: <apps> · Studio only (only if so)

## Design
Layout (top, left, centre, bottom), what it copies from the reference app, what it does differently, and why.

## Architecture
Entry point, shared engines it uses, file format, and why it is built this way.

## Traps
Only if any: non-obvious things that span several files.

```
