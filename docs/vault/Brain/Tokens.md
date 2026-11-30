# Tokens: how to work cheaply here (owner priority, 2026-11-30)

Cost = context size x number of steps. A long chat re-sends everything every step.

## Sessions
- **One task per session.** When it is done, update [[Now]] and tell the owner to start a new session.
- The brain is the memory, not the chat. Write to [[Now]] **as you go** (after each finished piece, before any long job), so a new session can continue at any moment.
- No agents. If the owner asks: state the likely cost first, one at a time, short brief.

## Reading
- Start with `Brain/Now.md` and this note only. Open other notes only for the task.
- Never read whole: `Log/*.md`, `Gotchas.md`, `Why.md`, `Plans/*.md`. Use `tools/s.sh` or `grep -n '^## '`, then a line range.
- Lines in this code are very long: **always search with `tools/s.sh`** (cuts each hit to 160 characters). Print part of a long line with `sed -n 24p file | cut -c1-300`.
- Do not re-read what you just wrote.

## Doing
- Compile with `tools/check.sh` (errors only). Never print full cargo or install output.
- Batch edits in one script with exact-match asserts; one compile after the batch.
- Add to the log with `>>`; do not open it.
- Install in the background with output to a file; read only the last 3 lines.
- Replies: short. Do not repeat reports that are already saved in a note; link them.

## Keeping it cheap
- [[Now]] under 40 lines. Finished items go to the Log.
- [[Gaps]] holds only open lines; ticked ones go to GapsDone.md.
- Reasons go in Decisions/Gotchas once; link, do not copy.
- Worth doing later (cleanup): split the biggest source files and very long lines, so a search or read costs less ([[Housekeeping]]).
