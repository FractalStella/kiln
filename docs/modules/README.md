# Module notes

One note per module the user can open (the list in src/app/suite.rs, panels included), plus Kiln's own screens (Home). Tabs and modes inside a module are sections of its note. Shared engines (canvas2d, gfx3d, ide...) are documented by a comment at the top of their own code and one line in Architecture.md, not here.

Keep a note short and only write reasons and must-keeps: what someone could break without realising it. Never describe what the screen or the code already shows (layout, tools, entry points). No code maps or file lists (the code shows them), no change logs (git log), no status, to-dos or untested items (docs/status/), no shortcuts (F1 shows them). Update the note in the same pull request as the code it describes.

Notes here are only for modules that have been through the architecture rework; the others keep their old note in old/ until then. When a module's note is written here, set `reworked: true` on its entry in src/app/suite.rs.

Template:

```markdown
# <Module>
<One sentence: what it is for, from the user's side.>
Files: .<ext> · Modelled on: <apps> · Studio only (only if so)
Uses: <shared parts, from tools/shared_usage.sh at the rework>

## Design
Must-keeps of the layout and why (what it copies from the reference app, what it does differently).

## Architecture
Why it is built this way: file format choices, rules between pieces.

## Traps
Only if any: non-obvious things that span several files.

```
