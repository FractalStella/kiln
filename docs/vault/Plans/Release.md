# Release checklist (everything is on master since 2026-11-27)
Not done until the user says Release (master push + site deploy are outward-facing).
- [x] Version bump (Cargo.toml 0.21.0 -> 0.22.0), `src/platform/update.rs` picks it up (2026-11-26)
- [x] 2026-11-27 engine merged into master and the branch deleted; run `cargo test --release --lib` (known failing and not from this work: shaders golden_plain, texgen GPU tests need a device)
- [ ] `./install.sh`, `tools/package.sh` and `tools/package.sh studio`; check the archives start
- [ ] Rig screenshots: `cargo test --release --lib make_sample_layered_character -- --ignored`, then `KILN_SHOT_FILE=assets/examples/character.psd KILN_SHOT_TABS=rig2d KILN_SHOT_SIZE=1600x900 KILN_SHOTS=dir cargo test --release --lib screenshot_every_module -- --ignored` for rig2d.webp and rig_stage.webp
- [ ] Website (kiln-site): VERSION, CHANGES entry, EXTRA[engine] features, Engine page, screenshots; `./deploy.sh fractal`
- [ ] GitHub release with the two Linux archives (Windows/macOS from CI once the engine patch series exists)
- [ ] Every kiln-releases release must also carry dist/kiln-blender-scripts.zip (made by tools/build_windows.sh): the self-updater and Windows setup download it by that name
- [ ] Legal review of EULA.md

## 2026-11-26 notes
- The engine is a separate download now: `tools/package_engine.sh` makes `dist/kiln-engine-linux-x86_64.tar.gz`; Kiln fetches it from the newest release that has it (src/modules/engine/host/engine_dl.rs) when `<data>/engine/kiln-godot` is missing. Upload it next to `kiln-linux-x86_64`.
- Windows engine (2026-11-27, written, never built): see engine-patch/windows.patch and tools/build_engine_windows.sh. Before that: the display server patch was Linux-only (engine-patch/kiln, shm + poll). A Windows port needs a platform/windows copy (file mapping, PeekNamedPipe, OS_Windows loop) and a Windows build of Godot; the Kiln app itself builds on Windows in CI (release.yml, workflow_dispatch).
- release.yml was invalid YAML (an unquoted colon) and failed on every push; fixed.
