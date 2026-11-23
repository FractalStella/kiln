# Release checklist (engine branch to master)
Not done until the user says Release (master push + site deploy are outward-facing).
- [ ] Version bump (Cargo.toml 0.21.0 -> 0.22.0), `src/update.rs` picks it up
- [ ] Merge `engine` into master; run `cargo test --release --lib` (known failing and not from this work: shaders golden_plain, texgen GPU tests need a device)
- [ ] `./install.sh`, `tools/package.sh` and `tools/package.sh studio`; check the archives start
- [ ] Website (kiln-site): VERSION, CHANGES entry, EXTRA[engine] features, Engine page, screenshots; `./deploy.sh fractal`
- [ ] GitHub release with the two Linux archives (Windows/macOS from CI once the engine patch series exists)
- [ ] Legal review of EULA.md
