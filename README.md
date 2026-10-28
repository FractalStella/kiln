# Kiln (native) — Rust + wgpu + egui

GPU-native rewrite of Kiln. `./install.sh` builds a release binary and installs `kiln-native` (also `kiln-native file.clip|psd|kiln`).

Tabs (all ported): RIG 2D, BUILD (3D), WORLD, ANIMATE (3D), PAINT, GENERATE, PATTERNS, SHADERS, ANIM NODES, DIALOGUE, MUSIC, LIBRARY.
Ctrl+O / Ctrl+S open and save a `.kiln` project (a zip holding every tab's data plus the shared texture library).

Testing: `kiln-rs --tab <id> --auto-shot out.png` (add `KILN_SCENARIO=1` for the tab's scripted session; Rig 2D needs a file argument), `kiln-rs --probe file`, `kiln-rs --shot in out.png`, `cargo test --release` (148 tests).
Source layout: `src/shell.rs` (window/rail/project IO), `src/tabs/*` (one module per tab), `src/texgen/` (shared GPU texture lab), `src/gpu/` + `src/doc.rs` + `src/rig.rs` (Rig 2D engine).
