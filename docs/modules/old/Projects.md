# Projects (Git Tracker)
- Tab ids: `projects` · module `projects`, title Git Tracker (shelf PLANNING, no file extension). Opens as a tab; the Git button in the top bar goes to it.
- Source: src/modules/git/tabs/projects.rs (state, background reads, jobs) and projects/: docks.rs (the panels on the dock host), headline.rs (the one row at the top, the status bar), list_ui.rs, commit.rs with commit/{ask,conflicts,diff}.rs (Changes and the diff; Forge's git dock uses the same `Commit`), branches_ui.rs, history_ui.rs, issues_ui.rs, release_ui.rs (panels), acts.rs (what the panels ask for, done after they are drawn), dialogs.rs (new project, clone, account, collaborator), tools.rs (the Git commands dialog), core.rs (scan, status, graph, templates), net.rs (config, GitHub API, clone/pull/push, `run`), vcs.rs (local git), history.rs (rewrite, submodules, side by side), remote.rs (GitHub writes, device flow, steamcmd), release.rs (Godot build, butler, zip, Steam files), cloud.rs and cloud_ui.rs (repositories that are only on GitHub)
- Reference apps: GitHub Desktop, Fork. Ported from the user's ProjMan (~/Projects/base/projman, Python), which is still there.
- See [[Design system]] · [[Workflow]] · [[Kiln]]
- Project layout (owner, KLN-246): a project's module source files go in kiln/<module>/; exports go by file kind.
- Git in a project (owner 2026-12-06): git tracks sources only: the project settings, the module source files and the game's own files. Anything Kiln can regenerate from them (game files exported by modules, imports, final builds) stays out of git and is rebuilt after a pull; Godot IDs and import settings are kept in kiln/godot_ids.json (committed) so rebuilds stay stable.
## What
Project list for the projects folder (default ~/Projects; data_dir/projects/root.txt). Git runs through the git program (on Windows Kiln's own MinGit once downloaded, else git on PATH), src/platform/git.rs; logins come from git itself (SSH keys and agent, credential helpers), the GitHub sign-in is only for the GitHub API. Kiln's merge runs as git's merge driver (kiln_merge::install_driver_once: merge.kiln.driver in .git/config, local to each copy; the committed .gitattributes block that `project::store::ensure_attributes` writes routes Kiln documents to it). Config + GitHub token + itch key: data_dir/projects/config.json (plain text).
## Layout
One row at the top: All projects / This project only, the project (its menu opens it, its page, a terminal, copies its path, adds a collaborator), its branch (shows Branches), and Push, Pull, Check or Publish. Panels (dock host): Projects and Branches as tabs at the left, Changes with the commit form beside them, History, Issues, Release and Output along the bottom. What changed in the selected file is the work area in the middle, not a panel: the host keeps most of the width for the work, a docked diff would be too narrow to read. Projects shows only when all projects are asked for, Issues with a GitHub remote, Release for a game, Output once a task ran.
Each job has one place (UI plan 7.7): stage, commit, change the last commit, store and discard in Changes; make, switch, merge, rebase, rename and delete branches, tags and stored changes in Branches; undo (revert, reset hard) and copying a commit in History. What is rare is in the ☰ and opens the Git commands dialog (`tools::PAGES`: Rewrite history, Commit by its hash (copy or undo one), Issues and pull requests, Project setup).
A project's menu (its name in the headline, or a right click in the list) opens it, its folder, its page and a terminal; in the list it also takes the project off (`Cfg::hidden`; the filter Removed brings it back, files are never touched).
Signing in is one window for all of Kiln (`github_login`): `account()` from ☰ and Settings > This computer, `sign_in_note` where a part needs it, `ask_then` when a button goes on by itself afterwards. Publish asks Private or Public in its dialog.
Release has three steps: 1. Build (export presets come from Forge's Ship page), 2. Put it online (a card for each place: itch.io, Steam, Zip file; added with Add a place, kept in `ProjCfg::places`), 3. Tell people (changelog, Patreon post).
## Behaviour notes
- Not cloned (2026-11-26): when signed in, the GitHub repo list (`net::repos`, up to 1000, loaded at tab start, on Refresh and after sign-in) is compared with the scanned projects. A repo counts as cloned when a local project's origin resolves to the same owner/name (https, ssh and git@ forms, case-insensitive: `cloud::remote_slug`) or when `<projects folder>/<repo name>` already exists. The rest show under All (section "On GitHub, not cloned") and under the Not cloned filter; selecting one opens a detail pane with Clone and Open on GitHub. Repos cloned outside the projects folder, or into a different folder name with no matching origin, still show as not cloned. Kind filters hide them (GitHub gives no project kind). The list is rebuilt only after a scan finishes, so a repo never flashes as not cloned during startup.
- Jobs (`spawn`) run on a thread and stream lines to the log; `After` decides what happens when they finish.
- Pull (`net::pull`): fast-forward when it can, otherwise a merge commit "Merge remote changes" where every clashing Kiln file is combined by `kiln_merge::merge_file`; only real clashes stop it. A real clash (both changed the same spot, one deleted what the other changed, a binary file both changed) is never decided by Kiln: the file stays conflicted, with git's markers (`<<<<<<< yours` / `>>>>>>> theirs`, `git::merge_file`) when it is text, and Git Tracker's conflict panel asks: Keep mine / Use theirs (`vcs::resolve`: Kiln's merge with that side winning at the clashing spots only, so the other side's other work stays), Fix by hand (an editor in the work area with Save and mark as fixed; Open in Code is its second choice, then Mark as fixed; both are refused while markers remain), or Cancel the merge. Both versions go to .git/kiln-rescue. The same rule holds for command-line `git merge` through Kiln's merge driver (`kiln_merge::run_driver`: merged → exit 0; clash → markers or yours, exit 1). Whole text files are merged by `git merge-file` (Kiln's line table in util/textmerge.rs is the fallback when git cannot run, and still merges text fields inside Kiln's JSON and scene files). While git is missing, `forge_ui::git_missing` shows the install note in Git Tracker, Forge's git dock, Code's file tree and the home overview. Tests: tests/unit/modules/projects/vcs/merge_tests.rs (every case on real repositories). Merging a branch is in the Branches panel (`vcs::merge`). The pull message names the newest commit ("N commits from A: \"summary\" (+N-1 more)", `net::arrived_text`). Rebase is in a branch's menu (`vcs::rebase`). Credentials come from git itself (an SSH agent, keys, credential helpers); a key with a passphrase needs an SSH agent.
- Build runs `godot --headless --export-release` from PATH (bundled Godot comes with the Engine, R2); export templates must already be installed.
- butler downloads itself into data_dir/projects/butler on first push. steamcmd is NOT bundled (must be installed).
- Templates: Godot 2D/3D, static, landing, multi-page, Vite, blank.

## R9 additions
vcs.rs = local git (all tested on temp repos); remote.rs = GitHub writes, device flow, steamcmd; tools.rs = the Git commands dialog.

## Changes from the 2026-11-29 sweeps

- Card 239: Now called Git Tracker and follows the current project.
- Card 286: Sign-in offered when GitHub refuses.
- Card 287: Clone from a Git address (menu label "Clone from Git").
- Card 289: Fetches when a tracked project opens.
- G4: a failed save no longer marks a conflict resolved.
- G16: Open in editor on Windows (not run on Windows).
- G17: a failed password-store read is remembered.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-01: now a panel over the current work (Settings menu / top bar), not a wall module.
- 2026-12-23: a tab like other modules again (UI plan 3.4).

- 2026-12-01: Board conflicts combine by themselves on pull and merge; no Combine button.

- 2026-12-01: Story conflicts combine by themselves on pull/merge (projects/kiln_merge.rs): 3-way by graph/node/character id, functions/variables by name; clashing portrait pictures renumbered.

- 2026-12-02: one merge engine for every module (kiln_merge.rs); board_merge/story_merge removed. Pull/merge keep uncommitted work. See Decisions "Every module merges with git".

- 2026-12-02: a project pinned to an older Kiln can open in that version (downloaded once to data/versions/<v>, own data folder).
- Git chip in the top bar (QA-0015, owner chose option B of the mockups): label "Git", one state icon and a count, no branch text. Not started: dashed circle; saved: green check; changed files: amber pencil and the count; files to choose between: red warning triangle and the count; waiting to sync: teal sync arrows and the count. The hover tip says it in plain words and names the branch. State logic: `overview::git_chip`; drawn by `theme::icon_count_button`; the glyphs `dashed`, `pencil`, `warning`, `sync` are in theme/glyphs.rs. `Project` has `started` (first save made) and `conflicts`; a folder with nothing saved has the branch name or an empty one (it used to say "(no commits)").
- 2026-12-12 (QA-0074, 0075, 0093, 0094, 0096, 0097): the Git tracker loses the My to-dos tab, the Suggest summary stars and the folder switch inside a project; Open in terminal (`remote::open_shell`) came; Open is named for what it opens (editor, Godot or folder) and sits next to Open in browser; the Set itch.io API key button moves to the Release tab, next to the itch.io target.
