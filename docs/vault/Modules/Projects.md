# Projects
- Tab ids: `projects` · module `projects` (shelf PLANNING, no file extension)
- Source: src/tabs/projects.rs (UI), projects/core.rs (scan, git status/commit/graph, templates), projects/net.rs (config, GitHub API, clone/pull/push, branches, changelog, `run`), projects/release.rs (Godot build, butler, zip, Steam files)
- Reference apps: GitHub Desktop, Fork. Ported from the user's ProjMan (~/Projects/base/projman, Python), which is still there.
- See [[Design system]] · [[Workflow]] · [[Kiln]] · [[Engine]]
## What
Project list for the projects folder (default ~/Projects; data_dir/projects/root.txt). Git is built in (git2, vendored libgit2 + openssl, https only). Config + GitHub token + itch key: data_dir/projects/config.json (plain text).
## Layout
Top bar: kind filter, search | **New project** (primary), More (Clone from GitHub, GitHub sign-in (personal access token), itch.io API key, Refresh, Change folder). Left: project cards. Right: header (Open, Pull/Push or Publish to GitHub), then pages Changes · History · Branches · Issues & PRs (GitHub remotes) · Tasks (tasks + milestones) · Release (Godot: build presets, Push to itch, Zip, Steam vdf + steamcmd, changelog, Patreon post). Bottom panel = log of the running job (one job at a time).
## Behaviour notes
- Jobs (`spawn`) run on a thread and stream lines to the log; `After` decides what happens when they finish.
- Pull = fetch + fast-forward only (no merge). No merge/rebase UI. SSH remotes unsupported (https + token only).
- Build runs `godot --headless --export-release` from PATH (bundled Godot comes with the Engine, R2); export templates must already be installed.
- butler downloads itself into data_dir/projects/butler on first push. steamcmd is NOT bundled (must be installed).
- Templates: Godot 2D/3D, static, landing, multi-page, Vite, blank.

## R9 additions
vcs.rs = local git (all tested on temp repos); remote.rs = GitHub writes, device flow, steamcmd; tools.rs = the Git tools window (Files, Branches & tags, Merge, GitHub, Setup). net.rs credentials try ssh-agent then ~/.ssh keys.
