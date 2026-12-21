# Kiln

**Start: read docs/status/tasks.md. Nothing else until the task needs it.**

Status files in docs/status/, kept current in the same turn (finished lines are deleted; the commit message says how):
- `tasks.md`: what to do next, in order. For a big task in progress (several steps or sessions), note what is done and what is next, so a new session can continue.
- `broken.md`: known bugs.
- `untested.md`: anything skipped, partial, only compiled or only tested headless. Never claim those work.
- `questions.md`: decisions waiting for the user. Ask, do not guess.

Rules:
- CLAUDE.md changes need the user's approval: you may suggest one, but edit it only after the user approves it.
- Do not rely on chat history.
- Keep context small: every action resends the whole conversation. Read only the lines you need, never print huge outputs, do not re-read what you just wrote, keep replies short.
- New machine or cloud session: run `tools/setup.sh` once before `tools/check.sh`. The first check builds every dependency (tens of minutes); later ones are incremental. With little memory (under ~8 GB) use `KILN_JOBS=1`.
- Search with `tools/s.sh`. While coding, run `tools/check.sh` (a quick `cargo check`, errors only) when a piece of the feature is ready, not after every edit; the full build and tests run in CI on the pull request. After editing .gd files also run `tools/gdcheck.sh` (godot/host, godot/tools) or `tools/kitcheck.sh` (godot/kit, dialogue addon). What each tool does: docs/tools.md.
- Before you start, read the guide for what you are changing: docs/coding.md for how code is written, docs/architecture.md for where code goes (shared engines, modules, folders), docs/design.md for how the interface looks and behaves (including the Forge habit and identity tests).
- Reasons for odd code go in a short comment next to it.
- If a change breaks a rule in docs/coding.md, docs/architecture.md or docs/design.md, either fix the change, or ask the user to update the guide, or, if the user wants an exception, leave a short comment in the code saying why.
- Before building anything, check whether Kiln already has it. Never duplicate.
- Get the user's explicit approval before adding any external dependency (a crate, a program, a download or a service), and add it to docs/dependencies.md.
- Never commit generated files: generate them at build time (the build script in build/ writes to OUT_DIR).
- Before editing a module, check docs/modules/<Name>.md. If a doc contradicts the code, the code is right: fix the doc.
- Tests live in tests/unit/, never inline in src/.
- After each change: a commit message that says what changed and why; update the status files and the module note.
- Tests: run only the tests for what you changed (tests/unit/ mirrors src/); CI runs the whole suite on every pull request to release or master. Until the test split in docs/status/tasks.md is done, compile only. Commands for a single test: docs/testing.md.
- Don't open Kiln's window unless the user asks: it appears on their desktop. To see a screen, use the windowless screenshots (the `screenshot_every_module` test). Do not run tools/install.sh: the user installs by hand.
- Git workflow:
  1. Never work on master or release: make your own branch. Commit when a piece of work is finished, not after every small edit.
  2. When done, push the branch and open a pull request to release (the beta) as a draft. When the work is ready, mark it ready for review; that runs the tests on Linux and Windows. Check that CI passes.
  3. Run the `code-reviewer` agent on the pull request, and `design-reviewer` too if it touches UI; they enforce these rules. Fix what they find. Always run them before a merge, even when the user asks to merge right away: run them first, or say they have not run and ask.
  4. Ask the user to merge only after `code-reviewer` (and `design-reviewer` for UI) have run and their findings are fixed. The ask gives a concise explanation: what the PR changes, that the reviewers ran and what they found, what was tested and what was not, and any catches. Then ask whether to merge and release now or later. Release only when the user says so (tools/release.sh).
  Never git checkout/reset/stash/clean without asking.
- Ask the user before removing, moving or simplifying an existing feature or control.
- Controls come only from Kiln's kit (owner, 2026-12-21), so their behaviour can be changed in one place: `theme::kit` (`kit::Button`, `kit::Checkbox`, `kit::Slider`, `kit::DragValue`, `kit::TextEdit`, `kit::ComboBox`, `kit::MenuButton`, `kit::checkbox`, `kit::selectable_value`...) and the helpers built on it (`theme::btn`, `icon_btn`, `chip_toggle`...). Never egui's own (`egui::Button`, `ui.checkbox`, `ui.button`, `ui.menu_button`...). A control drawn by hand uses `kit::hand_drawn` or `kit::name` so it has a name. The `every_control_comes_from_the_kit` and `hand_drawn_controls_are_named` tests check it.
- Module names are generic (Model, Paint, Code...), never the name of an existing program.
- Product limits: Kiln runs on Windows and Linux only. No AI-powered features. No Kiln accounts or Kiln servers, and everything must still work offline (online extras such as updates, downloads or GitHub are optional). Be transparent about licences and careful with third-party code, formats and services: check the licence first and credit it (assets/licenses). Never add GPL, AGPL or LGPL code to Kiln; the only GPL part is tools/blender/ (scripts that run inside Blender): keep Kiln code out of it and never embed those scripts in the program.
- Ember QA cards: read docs/ember-cards.md; cloud sessions use its HTTPS control API with the `EMBER_API_TOKEN` environment variable (never print it).
