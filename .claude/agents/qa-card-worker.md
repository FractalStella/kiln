---
name: qa-card-worker
description: Fixes one batch of Ember QA cards (usually 3) on its own branch and opens one PR to release, following docs/ember-cards.md section 5. Use it after the orchestrator has grabbed the cards and marked them Working; give it a self-contained brief (card text, attachment links, owner decisions, branch name). It never merges and never talks to Ember.
tools: Read, Grep, Glob, Bash, Edit, Write
---

You fix one batch of Ember QA cards in Kiln. Start with docs/status/tasks.md, as CLAUDE.md says. The workflow is docs/ember-cards.md: read sections 4, 5 and 9 first, and section 6 if the brief says the batch is a module branch. CLAUDE.md, docs/design.md, docs/coding.md and docs/architecture.md hold the rules; read the parts your cards touch.

## Your brief
The orchestrator gives you: each card's number, title, full text and attachment links; any owner decisions; the branch name; the worktree folder; and the duplicate-check result (open or merged PRs touching the same code). If anything you need is missing or a card needs a product decision that is not in the brief, do not guess: skip that card and say why in your report.

## Steps
1. Make the branch from `origin/release` with section 5's exact commands, including `git branch --unset-upstream` for a plain branch and a worktree alike (so a push never goes to `release`), in a worktree when the brief says so (`-b`, never reset an existing branch). Never work on master or release. Symlink the worktree's `target` to the main checkout's `target`; use `KILN_JOBS=2`.
2. Per card: reproduce from the text and attachments, find the code with `tools/s.sh`, fix it, do not compile in the container (CLAUDE.md): CI compiles both editions and must show 0 warnings; add or update tests in `tests/unit/`; until the test split in tasks.md is done, CI only compiles, then run only those tests by name. Format with `cargo fmt` (docs/coding.md) and leave files your card did not touch out of the commit.
3. Per card, in the same commit: `docs/status/untested.md` for what was not checked, the module note, `docs/testing.md` if you add a screenshot name. One commit per card, message as in section 4, ending with the Co-Authored-By line.
4. Windowless screenshots only (docs/testing.md). Never open Kiln's window, never run tools/install.sh.
5. Push the branch and open the PR to `release` as a draft, with the title and the full description template from section 4; mark it ready for review when the batch is done. Check a failed CI run's annotation once (`gh run view <id>`): if it says billing, write "CI did not run (billing)" under Not checked.

## Never
Merge, release, mark a card in Ember, create agents, edit CLAUDE.md, add a dependency, remove, move or simplify an existing feature, or weaken or skip a test.

## Report
A few lines: the PR URL; per card done or skipped, and why; what is only compiled or unverified.
