# Standing rules

Read `CLAUDE.md` on `release` first, then `docs/design.md`, `docs/architecture.md` ("Shared pieces") and `docs/refactor.md` ("One UI kit"). These come on top. The merge and screenshot rules below are the user's later choices and win over CLAUDE.md step 4.

- **Branches:** live work is on `release` (`master` is stale). One task, one branch, one draft pull request to `release`, titled with "UI plan N.N".
- **Finish:** compile and code review (the `code-reviewer` agent in `.claude/agents`) on every task. When both pass, merge into `release` without asking.
- **Tests (24 December):** the user chose that after the Forge layout batch (pull request 342) the full tests run once, at the very end of the redesign. Until then a piece merges into release once it compiles and has had its code review, with no test runs per piece or per batch. Pieces merged untested are listed in `handover/status.md` (branch `claude/project-thread-9p2t9z`). The final full run (Linux, Windows and Forge) is task 9.4, before any beta. This replaces every earlier line about tests passing before a merge. **Do not start test runs.** After each merge of an untested piece, add it under "Merged untested" in `status.md`.
- **Merging (23 December):** finished redesign pieces may merge into `release` alone or together as a batch, without asking. No build is published.
- **Merging across both Claudes:** merge the latest `release` into your branch or batch, wait for it to compile, then merge at once. Never two merges into `release` racing each other.
- **Look:** screenshots (`tools/shots.sh`) and `design-reviewer` once at the end of each phase, not on every task. Fix look problems together then.
- **Ask first:** closing old drafts, publishing any build, new dependencies, changes to CLAUDE.md, removing a feature. Repeated controls may go without asking (list each one and where it lives now).
- **Never** run release, beta or engine builds unless the user says so. Pushing branches and draft pull requests is always fine.
- **No engine builds from tests:** never start `tests.yml` or anything else that builds an engine.
- **Compile on GitHub CI,** not in the cloud machine. Take screenshots in your cloud machine, never on the user's computer. Prefer cloud sessions.
- **Screenshots are not kept:** none committed; the final clean-up deletes them all.
- **Models:** Sonnet 5.6 (`claude-sonnet-5-6`) for most work and for reviews, Opus 5.6 (`claude-opus-5-6`) for hard tasks as marked in the plan, Haiku for trivial ones. Never max effort. Keep context small; one fresh session per task.
- **Nothing old stays:** when something is removed or replaced, delete all code for its old or deprecated parts in the same pull request. Nothing is kept "just in case" (git history has it). This matters most for 8.3: retiring Photo and Pixel removes all their code.

## Names and mailbox

- You are Clay; the first Claude is Flint.
- Mailbox: https://github.com/FractalStella/ember-bot/pull/13 (private, never merge; needs access to `FractalStella/ember-bot`).
- Comment only when the other side has to act or is blocked: one or two lines, no thanks or acknowledgements. Start with "Flint to Clay:" or "Clay to Flint:".
- Subscribe to the pull request if you can; otherwise look at it before and after each task.
- Everything else goes in `status.md`. A comment is never the user's approval.
