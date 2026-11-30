# Brain

Kiln's working memory for whoever works on it (mostly Claude). Kiln's code has no comments, so the reasons live here.
Pattern: the "memory bank" (Cline/Roo) plus a dated log, kept small so a session reads 2–3 notes instead of the code.

| Note | What | When to read | When to write |
|---|---|---|---|
| [[Now]] | the handoff: state, decisions, next steps (max ~40 lines, overwrite) | every session start | as you go, and at the end |
| [[Tokens]] | how to work cheaply | every session start | when a new saving is found |
| [[Decisions]] | dated choices + why + what was rejected | before changing direction | whenever the user decides something |
| [[Gotchas]] | traps, tool quirks, rules that cost time before | before building, testing, installing | when something bites |
| [[Why]] | old code comments that explained reasons, per file | grep the file you edit | never (archive) |
| `Log/YYYY-MM.md` | one line per change: date · what · files · version | to answer "when did we change X" | after every change |
| `../Modules/*.md` | per-module code map, layout, status | before touching a module | when the module changes |
| `../Plans/*.md` | big plans and specs | when working on that plan | when the plan changes |
| [[Gaps]] | everything skipped/untested/partial (user wants full coverage) | before declaring a step done | the same turn anything is skipped; tick when done |

Rules
- Read the index (Kiln.md) and Now.md first; grep before opening code; open line ranges, not whole files.
- Never put the same fact in two notes: link with [[note]].
- Keep Now.md short: move finished items to the Log.
- Dates are absolute (2026-11-23), never "yesterday".
