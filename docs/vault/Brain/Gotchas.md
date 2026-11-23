# Gotchas

Build / install
- `./install.sh` after every change. A running Kiln keeps old code: the user must reopen it.
- Builds are niced via ~/.cargo/nice-rustc (parallel compiles lagged the PC).
- egui 0.37 API: `App::ui(&mut self, ui, frame)`, `egui::Panel::top/left/..show(ui, ..)`, `ctx.request_screenshot`.

Testing
- NEVER launch the GUI or `--auto-shot`: it moves the user's Hyprland windows. The user tests by hand.
- Safe, windowless: `cargo test --release panel_overflow -- --ignored --nocapture`; looks: `KILN_SHOTS=dir KILN_SHOT_TABS=a,b KILN_SHOT_SAMPLE=1 cargo test --release ui_shots -- --ignored`.
- Godot exports: tests/godot_export/run.sh (headless godot 4.7.2 at /usr/bin/godot). User project: ~/Projects/OOTDream.
- KILN_* hooks and --shot/--probe need cargo test or `--features dev`.

Shell
- zsh does not word-split `$VAR`: use `xargs -0`. `grep` is ugrep. `echo ==` fails in zsh.
- .claude/worktrees holds ~20 stale worktrees: exclude them from find/grep.
