# Workflow

- Build + install: `./install.sh` in kiln-rs (release build, installs `kiln-native`). Always run it after edits. A running Kiln keeps old code: reopen it.
- Fast check: `cargo check --release`. Builds are niced (`~/.cargo/config.toml` rustc-wrapper, jobs = 6).
- NEVER launch the GUI or `--auto-shot` (moves the owner's Hyprland windows).
- Windowless screenshots (safe, no window): `KILN_SHOTS=/tmp/shots KILN_SHOT_TABS=font,studio KILN_SHOT_SAMPLE=1 KILN_SHOT_W=1280 KILN_SHOT_H=720 cargo test --release ui_shots -- --ignored`, then look at the PNGs. Test at 1280x720 AND 1920x1080.
- Overflow check: `cargo test --release panel_overflow -- --ignored --nocapture`.
- The owner tests by hand; don't run the full test suite unless needed.
- Deploy (owner's definition, 2026-11-27): bump `version` in Cargo.toml, commit, push master, start the CI job (`gh workflow run release.yml --ref master`, or push a `v*` tag), then update and upload the website. `./install.sh` is only a local install. Work happens on master only. CI (`Build and release`, ~17-27 min) publishes Linux + Windows to FractalStella/kiln-releases. Kiln's version label (bottom of the rail) checks for updates on click.
- Website: every release also updates `~/Projects/base/kiln-site/build.py` (VERSION, CHANGES top entry, EXTRA bullets) and runs `./deploy.sh fractal` → https://kiln.genofrac.com
- Parallel work: git worktrees under `.claude/worktrees/`; copy the target dir with `cp -r --reflink=auto` to skip a cold build.
