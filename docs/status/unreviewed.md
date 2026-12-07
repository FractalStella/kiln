# Unreviewed: merged into release without the user's review

Merged to be reviewed in the beta. When reviewed, delete the line (and fix what was found, or move it to broken.md).

From pull request #5 (branch refactor, 2026-12-07):
- Git program instead of git2: Git Tracker on a real project (status, commit, pull, push, branches, history rewrite, submodules), clone with SSH and with a credential helper, the "git missing" note on Linux (install command, Copy, Check again) and on Windows (Download git: MinGit 2.56.1.2), the removed SSH passphrase field.
- Kiln's merge as git's merge driver: set up locally in .git/config and .git/info/attributes; a command-line `git merge` in a Kiln project.
- Merge clashes: the conflict panel in Git Tracker (Keep mine / Use theirs keep the other side's other work, Fix by hand opens Code, Mark as fixed, Cancel the merge), its texts, and a pull that stops on a clash.
- anyhow everywhere: error messages now show the whole cause and may read longer; look at a few failures (a bad file import, an offline pull, a failed export).
- Export templates: the Build page buttons (one per pack: Linux and Windows, the web, Android; no sizes on them, the size shows when the download starts), the export window downloading the pack it needs, the slim 2D toggle on Windows presets.
- Release side: tools/build_templates.sh (all platforms, toolkits fetched into ../toolchains, Google's licences shown to accept), release.sh (three template packs, web and Android rebuilt only when a patch can reach them). Run once with --engine before anyone exports: no release has the new packs yet.
- New build tools in docs/dependencies.md: Emscripten and the Android SDK (with Java 17), fetched only on the release machine.
