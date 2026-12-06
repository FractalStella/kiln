# Brain

Kiln's working memory for whoever works on it (mostly Claude). Reasons that do not fit in a short code comment live here.
What is open (tasks, bugs, untested, questions) lives in docs/status/, not here.
Pattern: the "memory bank" (Cline/Roo) plus a dated log, kept small so a session reads 2–3 notes instead of the code.

| Note | What | When to read | When to write |
|---|---|---|---|
| [[Tokens]] | how to work cheaply | every session start | when a new saving is found |
| [[Decisions]] | dated choices + why + what was rejected | before changing direction | whenever the user decides something |
| [[Gotchas]] | traps, tool quirks, rules that cost time before | before building, testing, installing | when something bites |
| [[Why]] | old code comments that explained reasons, per file | grep the file you edit | never (archive) |
| `Log/YYYY-MM.md` | one line per change: date · what · files · version | to answer "when did we change X" | after every change |
| `../Modules/*.md` | per-module code map, layout, status | before touching a module | when the module changes |
| [[Design]] (Plans/Design.md), [[Aim]] | design principles, what Kiln aims for | when designing | when the owner changes direction |

Rules
- Read docs/status/tasks.md first; grep before opening code; open line ranges, not whole files.
- Never put the same fact in two notes: link with the note name.
- Dates are absolute (2026-11-23), never "yesterday".
