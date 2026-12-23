# Standing rules

Read `CLAUDE.md` on `release` first, then `docs/design.md`, `docs/architecture.md` ("Shared pieces") and `docs/refactor.md` ("One UI kit"). These come on top. The merge and screenshot rules below are the user's later choices and win over CLAUDE.md step 4.

- **Branches:** live work is on `release` (`master` is stale). One task, one branch, one draft pull request to `release`, titled with "UI plan N.N".
- **Finish:** compile, tests and code review (the `code-reviewer` agent in `.claude/agents`) on every task. When all pass, merge into `release` without asking.
- **Merging (23 December, updated):** the user chose that finished redesign pieces (this plan, and the fix for the five engine tests) may merge into release together as a batch, with one test run for all of them, without asking. The same checks apply: it compiles, the Linux and Windows tests pass, and each piece is code reviewed. Every test must pass: the exception for the five known engine test failures ended when PR 281 merged. No build is published.
- **Merging across both Claudes:** merge the latest `release` into your branch or batch, wait for green checks on that, then merge at once. Never two merges into `release` racing each other.
- **Look:** screenshots (`tools/shots.sh`) and `design-reviewer` once at the end of each phase, not on every task. Fix look problems together then.
- **Ask first:** closing old drafts, publishing any build, new dependencies, changes to CLAUDE.md, removing a feature. Repeated controls may go without asking (list each one and where it lives now).
- **Never** run release, beta or engine builds unless the user says so. Pushing branches and draft pull requests is always fine.
- **No engine builds from tests:** a `tests.yml` run on a branch with no filter can start an engine build, which isn't approved. For work in progress, always give a filter (`gh workflow run tests.yml --ref <branch> -f filter=<name>`); that skips the engine.
- **Compile on GitHub CI,** not in the cloud machine. Take screenshots in your cloud machine, never on the user's computer. Prefer cloud sessions.
- **Screenshots are not kept:** none committed; the final clean-up deletes them all.
- **Models:** Sonnet 5.6 (`claude-sonnet-5-6`) for most work and for reviews, Opus 5.6 (`claude-opus-5-6`) for hard tasks as marked in the plan, Haiku for trivial ones. Never max effort. Keep context small; one fresh session per task.
- **Nothing old stays:** when something is removed or replaced, delete all code for its old or deprecated parts in the same pull request. Nothing is kept "just in case" (git history has it). This matters most for 8.3: retiring Photo and Pixel removes all their code.
