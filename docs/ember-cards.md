# Ember cards: how QA cards are fixed, merged and shipped

Ember is the Discord bot that turns every QA report into a numbered card (QA-0010 and so on). The owner says
"Grab 3 new cards", and this file is the whole workflow: grab, fix, PR, review, merge, beta build. The first full run
(QA-0009 to QA-0039, beta 0.32.0-beta.3) taught the rules marked **Lesson**.

Roles: the **orchestrator** (the main Claude session) talks to the owner, Ember and GitHub, starts agents and runs the
merge train itself. Each batch of cards is fixed by one `qa-card-worker` agent (.claude/agents/). Use only the agents in
.claude/agents/ (CLAUDE.md). Keep the orchestrator's context small: workers read the repo, the orchestrator does not.

## 1. Talking to Ember

Ember runs on the VPS. Her source is the repo `FractalStella/ember-bot` (`bot.py`, `README.md` "Control API"). Cards
change only when a button is pressed in Discord, or through her **control API**, which any session (cloud or local)
reaches over HTTPS, no ssh:

- Base URL: `https://files.fractalstella.com/ember` (the host must be on the environment's network allowlist).
- Each person has their own token (name + scope `read` or `write`, revocable) from the owner. Put yours in the environment variable `EMBER_API_TOKEN` (an environment secret); the owner's own token is the same variable. Send it as
  `Authorization: Bearer $EMBER_API_TOKEN`. Never print it in chat, a PR, a log or a file in the repo.
- Errors are `{"error": "..."}` (400 input, 401 token, 403 read-only token, 404 no such card, 409 wrong state, 502 Discord refused).
  Every POST answers with the card as it is afterwards.
- The owner makes tokens with the owner token: `ember /tokens -X POST -d '{"name":"amy","scope":"write"}'` (shown once), lists them with `ember /tokens`, revokes with `ember /tokens/amy/revoke -X POST`. Comments, notes, edits and done show the token's name on the card.
- Deleting a card is not in the API: the owner presses Delete in Discord.
- If the API is down: the owner redeploys Ember (`ember-bot/deploy.sh`, needs their ssh key on Bliss).

```bash
ember() { curl -sS -H "Authorization: Bearer $EMBER_API_TOKEN" -H 'Content-Type: application/json' "${@:2}" "https://files.fractalstella.com/ember$1"; }
ember '/cards?n=20'                       # oldest open cards, with full text and attachment links; ?status=working|done|all, &after=<n> pages
ember /card/12                            # one card in full (text, fields with notes and comments, url), also archived ones
ember /card/12/working -X POST -d '{"branch":"claude/qa-0012-bring-in-wording"}'
ember /card/12/open    -X POST            # stop working, back to open
ember /card/12/done    -X POST            # also archives it, like the Done button; check channel_id/url in the answer
ember /card/12/archive -X POST            # move an already-done card from the forge to the archive
ember /card/12/comment -X POST -d '{"text":"PR 123 is up, waiting for review"}'   # adds a comment, any state
ember /card/12/note    -X POST -d '{"text":"Held: needs the owner to decide X"}'  # the single "Note from Claude" field
ember /card/12/edit    -X POST -d '{"title":"New title","details":"New details"}'  # either optional, any state
```

Card attachments are image links on `files.fractalstella.com`. Open them with the built-in browser (navigate, then
screenshot). Cards the owner deleted or moved elsewhere simply disappear from `/cards`: do not chase them.

## 2. Grabbing cards

1. `ember '/cards?n=20'` and read every card.
2. Check open and recently merged PRs for the same work first: `gh pr list --state open`,
   `gh pr list --state merged --limit 20`, and for big ones `git diff --name-only origin/release...origin/<branch>`.
   No duplicate work or code. Note clash risks in the PR.
3. Pick the next 3 cards that can be fixed. Mark each one **Working** with its branch name, then start the worker.
4. Cards that are not fixed get a **note** on the card (`/note`) saying why, and are reported to the owner:
   - needs a product or design decision: ask the owner (see 3), or note it (card and `docs/status/questions.md`) and move on;
   - asks for mockups: make 3 mockups as pictures, show them to the owner, build the pick;
   - belongs to a module another open PR or branch owns (clash): note it, or put it on that module's branch;
   - not reproducible: note it with a question for the reporter; the owner may withdraw a card (then the owner deletes it in Discord).
5. A card is **Done** in Ember when its fix is in a pushed PR. Put the numbers in the PR title, so the owner can match them.

## 3. Asking the owner

When a card needs a real decision or conflicts with `docs/design.md`, ask with AskUserQuestion (2 to 4 options, the
recommended one first, one question per decision, each option says what happens). Record the decision in the card's
commit and the PR ("Owner decision: ..."). Do not guess. Cards that wait for a decision get a note on the card and a line in `docs/status/questions.md`.

## 4. Names and descriptions (one format for everything)

| Thing | Format | Example |
|---|---|---|
| Branch | `claude/qa-<first>-<last>-<slug>` for a batch, `claude/qa-<number>-<slug>` for one card, `claude/<module>-qa-cards` for a module with many cards | `claude/qa-0010-0012-new-game-form` |
| PR title | `QA-0010, QA-0011, QA-0012: <what changed, per card>` | `QA-0010, QA-0011, QA-0012: new-game name cleaning, close cross instead of Esc hint, bring-in wording` |
| Commit | what and why, one commit per card, ends with the Co-Authored-By line | `Paint: Fill covers the soft edge of a line (QA-0038)` |

PR titles must say what changed, so they can be told apart in the list. Never just "QA cards" or only numbers. A big
card gets its own PR. A module that many cards touch gets ONE branch with one commit per card and one PR (see 6).

PR description template (every PR, every section, nothing left out):

```
## QA-00NN: <card title>
- Problem: what the reporter saw.
- Decision: the owner's choice, if one was asked.
- Fix: how, and the files.
(repeat per card)
## Checked
What was compiled, tested (by name), looked at on screen.
## Not checked
Everything skipped or only compiled (it also goes to docs/status/untested.md).
## Other changes
Docs, tests, helpers, status files.
## Overlap with other PRs
The duplicate-check result and the likely merge clashes.
```

It ends with `🤖 Generated with [Claude Code](https://claude.com/claude-code)`. When more is pushed, update the
description (`gh pr edit N --body-file`). Reviews add a section "Review and merge fixes".

## 5. Fixing a batch (the `qa-card-worker` agent)

One `qa-card-worker` per batch of 3 cards, not one per card. Write the brief yourself and make it self-contained (card text,
attachment links, owner decisions, the rules below, the PR template), so the worker does not need your chat.

- Start on the right base: `git fetch origin release && git switch -c <branch> origin/release && git branch --unset-upstream`.
  Never work on `master` or `release`.
- Work in a **git worktree** (`git worktree add -b <branch> ../<dir> origin/release && git -C ../<dir> branch --unset-upstream`; `-b` refuses a branch that already exists, never reset one) when another agent is using the
  main checkout. Builds share the compiled dependencies: `export CARGO_TARGET_DIR=<main checkout>/target`, and
  `KILN_JOBS=2 tools/check.sh` (this machine has 14 GB: two builds at once is the limit, a third gets killed).
  **Lesson:** `tools/test.sh` looks for the test binary under `$ROOT/target`: symlink the worktree's `target` to the main
  one instead of using the env var for test runs.
- Compile with `tools/check.sh` (both editions, 0 warnings). Compile only until the test split in docs/status/tasks.md is done
  (CLAUDE.md); after it, run only the new tests by name. CI runs the whole suite on the PR when it can, and the beta build
  (section 8) runs it too.
- Format with `cargo fmt` before committing (docs/coding.md: CI refuses unformatted code). If it changes files the card
  did not touch, leave those out of the commit and mention them in the PR.
- Rules that bite: colours only from theme roles (src/ui/theme/colours.rs); named constants, no magic numbers; buttons
  through `theme::btn` / `icon_btn` with tooltips; sentence case; no caption text under controls (icons and colour, tooltip
  for explanations; the owner dislikes hint text such as "Esc closes"); files over about 1000 lines get new code in a new
  file; tests only in `tests/unit/`; save through `util::files::save_file`; search with `tools/s.sh` before writing a
  helper (no duplicates); `docs/design.md`, `docs/coding.md` and `docs/architecture.md` are read first.
- After each card: `docs/status/untested.md` (what was not checked), the module note in `docs/modules/` (or
  `docs/modules/old/`), `docs/testing.md` if a screenshot name is added.
- Windowless screenshots (never open Kiln's window): see `docs/testing.md` (`screenshot_every_module`, `shoot_png_of`).
- Push the branch and open the PR to `release` as a **draft**; mark it ready for review when the work is done (CLAUDE.md
  git workflow). While the account billing is unpaid GitHub refuses to start jobs, so every "compile" check fails in 2
  seconds: check the annotation once (`gh run view <id>`); if it says billing, write "CI did not run (billing)" in the
  PR's Not checked section and in the merge ask, never treat it as passing.
- A worker never merges and never touches Ember: the orchestrator does both.

## 6. Many cards in one module (for example Paint)

If most cards touch the same files, one PR per card clashes with itself. Instead: one branch for the module, the open
PRs of that module merged into it first, **one commit per card**, one big PR. Its description explains why it holds so
many cards, lists every card with its commit, and says which older PRs it contains (they close when it merges).
Work through the cards in two or three worker runs one after another; never two workers on the same files.

## 7. Reviews and merging into release

**The reviewers always run. No PR is merged without a code-reviewer pass, and a design-reviewer pass if it touches the
interface.** **Lesson:** run them *again* after every merge of `release` into the PR branch: the second pass caught many
issues the first one could not see (conflict resolutions that dropped a side, magic numbers, a missing module note,
tooltip text that contradicted another PR).

**No PR is merged before the owner says yes to it** (CLAUDE.md git workflow step 4). Before each merge, or once for the
whole train, give the owner a short ask per PR: what it changes, that the reviewers ran and what they found, what was
tested and what was not (including "CI did not run"), and any catches. Then ask whether to merge now or later.

The merge train, one PR at a time, in a separate worktree, run by the orchestrator:

1. Order the PRs: small and independent first, big module PR last, PRs that edit the same files next to each other.
2. For each PR: `git fetch origin`; `git switch -c merge-<n> origin/<pr-branch>` (delete a stale `merge-<n>` first, never reset it); `git merge origin/release` (never rebase,
   never force-push). Resolve conflicts keeping the intent of both sides: docs and status files keep both lines, code is
   reconciled. `tools/check.sh` must show 0 warnings. Commit and push to the PR branch.
3. Run `code-reviewer` (and `design-reviewer` for UI) on the PR. Fix real rule breaks. Where a request contradicts an
   explicit owner decision written in the PR, keep the decision, write it as a note in the PR and leave a short comment in the code saying why (CLAUDE.md).
4. If fixes were made, merge `release` again if it moved, re-run check, and run the reviewers once more on the final head.
5. Only after the owner's yes for this PR: add "Review and merge fixes" to the PR description, then `gh pr merge <n> --merge` (a merge commit keeps the per-card
   commits). No `--admin`, no protection bypass, no branch deletion. If GitHub refuses, stop and report.
6. After the train, `gh pr list --state open`: only drafts that belong to someone else should remain. PRs that were
   contained in a bigger one show as merged by themselves.
7. Collect what the reviewers asked for that the owner must decide (naming rules, palette values, label wording) and ask
   the owner in one AskUserQuestion round; make the answers one small follow-up PR through the same train.

Never let the merge train and a fix agent push to the same branch. The automatic "merge conflict" and "CI failed"
notices that arrive during a train are expected: leave the PRs to the train.

## 8. The beta build

Only when the owner asks for it ("make a beta build", "deploy"). Everything must be in `release` first.

1. Worktree on `origin/release` (`git worktree add -b claude/beta-build ../kiln-beta origin/release`, then `git -C ../kiln-beta branch --unset-upstream`); symlink its `target`
   to the main checkout's `target` (see the lesson in 5).
2. Version: the stable version is in `Cargo.toml`. List the builds already on the site:
   `curl -s https://kiln.genofrac.com/downloads/preview/channels.json`. A beta is `X.Y.Z-beta.N`, newer than every build
   there (the script refuses otherwise): take the highest version on the site and add 1 to N, or start `X.Y+1.0-beta.1`.
3. Notes: 3 to 8 plain lines about what players see (no card numbers, no jargon).
4. Windows needs `LLVM_MINGW` (found at `~/Projects/base/toolchains/llvm-mingw-*`); without it use `--linux-only` and say so.
5. `tools/release.sh <version> "<notes>"` hands it to `tools/release_preview.sh`: full tests (20 to 60 minutes), builds,
   and asks "Upload?". Answer y only after the tests passed. It uploads to `kiln.genofrac.com/downloads/preview/<version>/`,
   checks every SHA256 on the server, replaces `channels.json`, and tags locally (never push the tag).
6. Test failures: a test that expects an old label, colour, count or text is fixed through a small PR and the train
   (never weaken or skip a test unless the owner changed that behaviour on purpose). A real bug stops the run: publish
   nothing and report. Known flaky tests that pass on the script's retry: `e2e_build_profile_and_project_input`,
   `e2e_surface_snap_lands_on_a_csg_shape`, `e2e_games_can_use_window_mouse_and_display_apis` (a transient
   "Parse error res://scenes/main.tscn"). Note flaky ones in `docs/status/broken.md`.
7. Ember announces new test builds herself: she reads `channels.json` every 5 minutes. Nothing to do, but verify the file
   shows the new version.
8. Do not run `tools/install.sh`, do not open Kiln's window.

## 9. Rules of engagement

- The owner merges and releases. Merging a PR or publishing a beta happens only when the owner said so in that session.
- Ask before removing, moving or simplifying an existing feature or control (CLAUDE.md).
- `CLAUDE.md` changes need the owner's approval.
- Anything not run on screen or not run at all goes into the PR's "Not checked" and `docs/status/untested.md`. Never
  say a thing works that was only compiled.
- Agents report back in a few lines: PR URL, per card done/skipped (and why), what is unverified.
