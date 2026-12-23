# Brief: your half of the Kiln UI clean-up

You are the second Claude on this. Another Claude (with sub-sessions) is working the same plan. Read in this order:

1. `rules.md`
2. `design-feedback.md`
3. `status.md`: what is merged and in progress
4. `plan.md`: the whole plan and every choice the user made. Your tasks are marked **other Claude**.
5. Only when a task needs it: `pictures/` (the accepted look, one per module), `findings/` (full text of each finding id), `finding-map.csv`.

This branch is only for this handover. **Never merge it into `release`** and never branch your work from it. It is public and gets deleted at the end. Get files without switching branch: `git fetch origin claude/project-thread-9p2t9z && git archive FETCH_HEAD handover | tar -x -C /tmp`.

## Your tasks

Your first set is all merged. This is the second (23 December).

| Task | What | Start |
|---|---|---|
| 2.17 | Nothing moves under the pointer | now (#331 and #334 also edit `theme.rs` and `theme/bars.rs`: merge `release` often) |
| 2.20 | One search that finds everything | now; its Forge F3 part after #331 (#330 also edits `shell/menus.rs`) |
| 3.6 | Project settings and small dialogs | now |
| 3.1 | Top bar and ☰ | after #330 and #331 merge |
| 3.3 | Settings pages | after #330 and #331 merge |
| 6.7 | Level: bar, view and camera | after #335 merges |
| 6.4 | Model and Level: one set of menus | after #335 merges |

## Files to stay out of

Stay out of what this side's open work edits, until it merges: #330 (Settings, `shell/menus.rs`, `shell/tab_strip.rs`), #331 (Forge's layout and rows, `theme.rs`, `theme/bars.rs`), #333 (Rooms), #334 (Pose), #335 (`gfx/scene3d` docks, panels, viewport). This side also keeps the other 4.x tasks (Forge), 6.5 (Model's Animate; it shares `scene3d` with your 6.4 and 6.7, so check `status.md`) and 9.1 to 9.3. Hidden modules come back only if the user asks.

In `src/ui/`, edit only what your own task owns (see "One UI kit" in `docs/refactor.md`).

## Knowing what has merged

- Merged pull requests into `release`, with "UI plan N.N" in the title (some older ones have no number; `status.md` lists them).
- `status.md` on this branch. Edit only the "Other Claude" section, and pull before you push.
- A kit piece is ready when its row in `docs/architecture.md` "Shared pieces" no longer says "being built".
