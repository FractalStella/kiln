# Brain

Kiln's working memory for whoever works on it (mostly Claude). Kiln's code has no comments, so the reasons live here.
Pattern: the "memory bank" (Cline/Roo) plus a dated log, kept small so a session reads 2–3 notes instead of the code.

| Note | What | When to read | When to write |
|---|---|---|---|
| [[Now]] | the ONLY handover: rules, state, current tasks, release recipe (overwrite, keep it short) | every session start | as you go, and at the end |
| [[Tokens]] | how to work cheaply | every session start | when a new saving is found |
| [[Decisions]] | dated choices + why + what was rejected | before changing direction | whenever the user decides something |
| [[Gotchas]] | traps, tool quirks, rules that cost time before | before building, testing, installing | when something bites |
| [[Why]] | old code comments that explained reasons, per file | grep the file you edit | never (archive) |
| `Log/YYYY-MM.md` | one line per change: date · what · files · version | to answer "when did we change X" | after every change |
| `../Modules/*.md` | per-module code map, layout, status | before touching a module | when the module changes |
| [[Design]] (Plans/Design.md), [[Aim]] | design principles, what Kiln aims for | when designing | when the owner changes direction |
| [[Gaps]] | open items only (skipped, untested, partial) | before declaring a step done | the same turn anything is skipped; delete the line when done and log how |

Rules
- Read the index (Kiln.md) and Now.md first; grep before opening code; open line ranges, not whole files.
- Never put the same fact in two notes: link with the note name.
- Keep Now.md short: move finished items to the Log.
- Dates are absolute (2026-11-23), never "yesterday".
