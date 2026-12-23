# Brief: your half of the Kiln UI clean-up

You are the second Claude on this. Another Claude (with sub-sessions) is working the same plan. Read in this order:

1. `rules.md`
2. `design-feedback.md`
3. `status.md`: what is merged and in progress
4. `plan.md`: the whole plan and every choice the user made. Your tasks are marked **other Claude**.
5. Only when a task needs it: `pictures/` (the accepted look, one per module), `findings/` (full text of each finding id), `finding-map.csv`.

This branch is only for this handover. **Never merge it into `release`** and never branch your work from it. It is public and gets deleted at the end. Get files without switching branch: `git fetch origin claude/project-thread-9p2t9z && git archive FETCH_HEAD handover | tar -x -C /tmp`.

## Your tasks

**Start now: 8.3, first half.** List what Photo and Pixel have that Paint lacks, by reading the code (the plan names crop frame, frames with onion skin and old hardware palettes; Paint already has `anim.rs`, so check what is really missing). Show the user the list, then add the missing features to Paint. Put new code in new files and keep edits to existing Paint files small, because the shared kit work is changing those files too: merge `release` often. Do **not** retire Photo or Pixel yet. **Animation (user's choice, 23 December): keep it, out of the way.** Paint gets Pixel's frames and onion skin, but the panel stays hidden until the user opens it, with one way to open it.

Later, each once what it waits for has merged:

| Task | What | Waits for (from the other side) |
|---|---|---|
| 2.7 | Popups that can float | nothing: start from the branch of #299 (2.5) |
| 2.12 | One colour picker | your 2.7 |
| 5.1 | Paint: floating brush settings and filters | your 2.7 |
| 5.2 | Paint: menus | 2.4, 2.8 |
| 5.3 | Paint: tool bar and column | 2.2, 2.11 |
| 5.4 | Paint: docks and layers | 2.6, 2.22 |
| 8.3 | Second half: retire Photo and Pixel | your 5.4. Remove all Photo and Pixel code |
| 5.5 | One brush editor | 2.3, 2.6, your 5.1 |
| 5.7 | Fonts | 2.6, 2.21 |
| 5.8 | Ref | 2.4, 2.8 |
| 6.11 | Rig: bar and tools | 1.9, 2.8 |
| 6.12 | Rig: panels, messages, menus | 2.7, your 6.11 |
| 7.1 | Story: canvas | 2.7, 2.24 |
| 7.2 | Story: panels and play test | 2.6, your 7.1 |
| 7.3 | Board: bars and menus | 2.8 |
| 7.4 | Board: cards and card panel | 2.3, 2.7 |
| 7.5 | Notes | 2.6, 2.8 |
| 7.6 | Team | 3.4 |
| 7.7 | Git Tracker: commit and branch | 2.5, 3.4 |
| 7.8 | Git Tracker: sign-in, clone, release | your 7.7 |
| 8.2 | Code | 2.6 |

## Files to stay out of

- `src/ui/` (the shared kit): call it, do not edit it, except for your own kit tasks (2.6, 2.7, 2.12; see "One UI kit" in `docs/refactor.md` for the files each owns). If a piece is missing or wrong, note it in `status.md`.
- `src/modules/forge/`, `src/gfx/scene3d/`, `src/modules/model/`, the Level module, `src/app/` (shell, Home, Settings).
- Hidden modules other than Code, Photo and Pixel: they come back only if the user asks.

Kit tasks will change calls inside your modules. That is expected: merge `release` before you start a task and again before you merge.

## Knowing what has merged

- Merged pull requests into `release`, with "UI plan N.N" in the title (some older ones have no number; `status.md` lists them).
- `status.md` on this branch. Edit only the "Other Claude" section, and pull before you push.
- A kit piece is ready when its row in `docs/architecture.md` "Shared pieces" no longer says "being built".
