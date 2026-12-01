# Now (2026-12-01) - the handoff. Read this, then [[Tokens]]. Keep it under 40 lines; overwrite.

## Current order (owner, 2026-12-01)
- Finish every `[~]` line in [[Gaps]] (46 on 2026-12-01). Work list with what already exists: [[Audit51]] (old numbering). Check the code before building anything ([[Decisions]]).
- Only at 0 gaps: rebuild the Windows engine and both engine packs, tools/test.sh full, tools/kit_test.sh, tools/view_parity.py, tools/test_windows.sh, version bump + CHANGES, site, install, publish Linux and Windows. Owner gave permission for this release.
- Dropped by the owner (never list again): iOS, macOS engine and installers, notarisation, code signing, DRM, Steam Workshop, legal review, machine translation, password reset email, AI assistant, live share, extensions, Live2D, Spine. Keep: Windows installer.
- Known duplicate to merge: VRM writers in `pose/glbfig.rs` and `formats/export/vrm.rs`.

## State
- Released: 0.29.2. All later work is in local commits on master, not pushed, not installed. Never git checkout/reset/stash/clean without asking.
- Last full suite: 2026-11-30. Since then only targeted tests.
- Run `cargo fmt --all` before each commit. Builds may use full power (24 cores).
- Card #225 stays tentative; F7/F8 stay. GPU brushes: later.
- Blender hybrid: scripts in `tools/blender/`; attach `dist/kiln-blender-scripts.zip` to every release ([[Release]]).

## Handy
- One test with the engine: build tests with `cargo test --profile quick --lib --no-run`, run the binary with `HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off`, unset WAYLAND_DISPLAY and DISPLAY, `--exact --include-ignored`.
- Render screens: `app::shell::dogfood::screenshot_every_module` with `KILN_SHOTS=dir`.
- Never give `add_sized` a width smaller than the label.

## Behaviour changes to mention at release (old tests may fail on them)
Brushes, rig assets, pose library and saved engine parts now live in each project (`kiln/library/`), starting as a copy of the old shared set ·
C#-style Ember: a script's own constants keep their exact names (`MaxHp` no longer compiles to `MAX_HP`; GDScript that used `MAX_HP` for such a file must be updated) · Model switches are now Build/Pose/Rooms and Shape/Animate ·
New background "Ember by SweaterWeather" · Sound FX tile gone (Audio tab; edits change the sound at once, rolling copies a sound an instrument uses) · World tab gone (Level > Scene > Environment, Game look button, env-only export in Export) · Pose and Rooms tiles are Model tabs (New in Model clears all three) ·
Sculpt: Shift smooths, Ctrl reverses · `,` orientation pie · X in edge mode deletes edges and their faces · multi-face Inset is a region · M in Model moves to collection (M in Animate adds a marker) · Ctrl+Tab mode pie · I in Animate opens the insert-key menu · Sound FX export is one menu.

## Standing rules
- Never launch the GUI. Low-CPU builds. Short answers, key point first. Keep Kiln's warm look; no text overlap. Never call the 3D module "Blender".
- **Commit often** (owner, 2026-11-30): a local commit after each finished piece that compiles. No push or release unless asked. Publishing: tests first, bump `Cargo.toml` + site VERSION + CHANGES, `./install.sh`, deploy kiln-site.
- Owner mentions a change or bug while not asking for a fix -> add a board card, reply "done".
- engine-patch changes: see top of [[Gotchas]].
