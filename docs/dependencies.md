# Dependencies

Direct dependencies only (not the dependencies of these). Adding one needs the user's approval. Licences of everything shipped, transitive ones included, are collected by the build script (build/credits.rs) for the About credits.

## Rust crates (Cargo.toml)

| Crate | Version | Licence | What it is | What Kiln uses it for |
|---|---|---|---|---|
| ab_glyph | 0.2 | Apache-2.0 | font rasteriser | draws text into pictures (font sheets, previews) |
| anyhow | 1.0 | MIT/Apache-2.0 | simple error type | error handling |
| arboard | 3.7 | MIT/Apache-2.0 | clipboard access | system clipboard (text and pictures) |
| base64 | 0.22 | MIT/Apache-2.0 | base64 encoding | base64 in Story, Forge's clipboard, Model's glTF import, Mind, Music, Present |
| bladeink-compiler | 2.1.0 (exact) | Apache-2.0 | Ink compiler | checks and compiles the Ink of Story; tests/ink/compile uses it for tools/ink_check.sh (approved 2026-12-25) |
| brotli | 8.0 | BSD-3-Clause and MIT | Brotli compression | compresses web exports |
| bytemuck | 1.25 | Zlib/Apache-2.0/MIT | safe casting of plain data | turns data into GPU buffers |
| color_quant | 2.0 | MIT | colour palette reduction (NeuQuant) | reduces colours for GIF export |
| cpal | 0.18 | Apache-2.0 | cross-platform audio input/output | audio playback and recording |
| crc32fast | 1.5 | MIT/Apache-2.0 | CRC32 checksums | checksums in the PNG/APNG writers and Present's export |
| eframe | 0.37 | MIT/Apache-2.0 | window and app framework for egui | the app window and main loop. Its `system_fonts` feature (approved 2026-12-26; adds egui_system_font_provider, fontique and five small crates, all MIT/Apache) finds a font of the computer for letters Kiln's own fonts lack. Patched copy in vendor/eframe, see "Patched eframe" below |
| egui | 0.37 | MIT/Apache-2.0 | immediate-mode UI toolkit | the whole UI |
| egui-wgpu | 0.37 | MIT/Apache-2.0 | egui renderer on wgpu (GPU) | GPU drawing inside the UI (canvases, 3D views) |
| egui_system_font_provider | 0.37 | MIT/Apache-2.0 | finds the computer's fonts | letters Kiln's fonts lack, in text drawn into pictures (`gfx/letters.rs`); already came with eframe's `system_fonts`. Approved for direct use 2026-12-26 |
| ember-lang (crate `ember`) | commit in Cargo.toml | ours, no licence chosen yet | the compiler and language server of `.ember` scripts, without dependencies of its own | mistakes, suggestions, play and export of Ember scripts (src/lang/dot_ember.rs). Asked for by the owner 2026-12-25 |
| flate2 | 1.1 | MIT/Apache-2.0 | gzip/deflate compression | gzip (downloads, archives; build script credits) |
| getrandom | 0.3 | MIT/Apache-2.0 | OS random numbers | random ids and seeds |
| gif | 0.13 | MIT/Apache-2.0 | GIF writer | animated GIF export of textures (Kiln keeps its own colour reduction and frame cropping) |
| gilrs | 0.11 | Apache-2.0/MIT | gamepad input | gamepads (Forge) |
| glam | 0.34 | MIT/Apache-2.0 | vector and matrix maths | 3D maths |
| gltf | 1.4 | MIT/Apache-2.0 | glTF 3D model reader | reads glTF/GLB models |
| harfrust | 0.12 | MIT | text shaping | joins Arabic letters, places accents and kerns in text drawn into pictures; already came with egui. Approved for direct use 2026-12-26 |
| image | 0.25 | MIT/Apache-2.0 | picture decoding and encoding | reads and writes pictures |
| keyring-core | 1 | MIT/Apache-2.0 | one API over system password stores | keeps the GitHub token and itch key out of the settings file (platform/secret.rs) |
| png | 0.18 | MIT/Apache-2.0 | PNG and APNG writer | animated PNG export of textures |
| portable-pty | 0.9 | MIT | pseudo-terminal | runs a shell for the Code module's terminal |
| rayon | 1.12 | MIT/Apache-2.0 | parallel processing | runs work on several cores |
| regex | 1.13 | MIT/Apache-2.0 | regular expressions | find and replace in the code editor; matching engine messages |
| resvg | 0.45 | Apache-2.0/MIT | SVG renderer and parser | draws SVG pictures in Vector and Forge; its tiny_skia fills the shapes of Paint's lettering; reads SVG files into Vector (its text feature adds fontdb, rustybuzz and three unicode crates, all MIT/Apache) |
| rfd | 0.17 | MIT | native file dialogs | native file dialogs |
| roxmltree | 0.20 | MIT/Apache-2.0 | XML reader | reading Word files (Scribe) and XLIFF translations (Forge) |
| rtrb | 0.4 | MIT/Apache-2.0 | lock-free ring buffer | real-time audio buffer |
| rusqlite | 0.41 | MIT | SQLite database | SQLite: PureRef boards (.pur), Clip Studio files (.clip) |
| rustls | 0.23 | Apache-2.0/ISC/MIT | TLS (encrypted connections) | HTTPS for testing web exports on phones (Forge web export: Also over HTTPS) |
| serde | 1.0 | MIT/Apache-2.0 | serialisation framework | saving and loading |
| serde_json | 1.0 | MIT/Apache-2.0 | JSON reader and writer | JSON files (also the build script) |
| sha2 | 0.10 | MIT/Apache-2.0 | SHA-256 hashing | checks downloads against their SHA256 |
| symphonia | 0.6 | MPL-2.0 | audio decoders (MP3, OGG, FLAC, WAV...) | decodes audio files |
| tar | 0.4 | MIT/Apache-2.0 | tar archives | unpacks downloads (engine, C# pack) |
| tempfile | 3 | MIT/Apache-2.0 | temporary files with unique names, deleted on failure | safe saves: the temporary file a save writes before swapping it in (util/files.rs) |
| time | 0.3 | MIT/Apache-2.0 | calendar dates | dates in Board, Jams, Database formulas, Playtest, Scribe (util::time) |
| tiny_http | 0.12 | MIT/Apache-2.0 | small HTTP server | small web server (web export preview) |
| ttf-parser | 0.25 | MIT/Apache-2.0 | font file reader | reads fonts (3D text, Vector letters, Paint's lettering) |
| unicode-bidi | 0.3 | MIT/Apache-2.0 | order of right-to-left text | puts Arabic and Hebrew words in their order in text drawn into pictures; already came with resvg. Approved for direct use 2026-12-26 |
| ureq | 3.5 | MIT/Apache-2.0 | HTTP client | HTTP: downloads, GitHub API, updates |
| vt100 | 0.18 | MIT | terminal screen parser | reads the terminal's screen for the Code module |
| windows-sys | 0.61 (Windows only) | MIT/Apache-2.0 | Microsoft's raw bindings to the Windows API | Kiln's window hears Windows shutting down and stops its engines first (platform/session_end.rs, QA-0134); Kiln's own drop target takes pictures dragged from a browser (platform/drops/win.rs, QA-0135: more features of the same crate); already in the build through winit; it also reads pen tilt from pen messages (Win32_UI_Input_Pointer, platform/tablet.rs, QA-0145); the unit tests name the DLL a crash happened in (LibraryLoader, Kernel: tests/unit/support/crash.rs) |
| windows-native-keyring-store | 1 (Windows only) | MIT/Apache-2.0 | Windows Credential Manager store for keyring-core | the password store on Windows |
| wayland-backend | 0.3 (Linux only) | MIT | Wayland connection backend | shares winit's libwayland connection (client_system) for tablet input and drops (platform/wayland.rs) |
| wayland-client | 0.31 (Linux only) | MIT | Wayland client library | reads tablet pens and drag-and-drop on Wayland (platform/tablet.rs, platform/drops/wl.rs); winit 0.30 has neither |
| wayland-protocols | 0.32 (Linux only) | MIT | Wayland protocol bindings | the tablet protocol (zwp_tablet_v2) for pens |
| x11rb | 0.13 (Linux only, xinput feature) | MIT/Apache-2.0 | pure-Rust X11 client (XCB protocol bindings) | reads pen tilt on X11 from XInput 2 valuators, which winit 0.30 drops (platform/tablet.rs, QA-0145); already in the build through winit. Approved by the owner 2026-12-12 |
| zbus-secret-service-keyring-store | 1 (Linux only) | MIT/Apache-2.0 | Secret Service store for keyring-core, pure Rust | the password store on Linux (GNOME Keyring, KWallet), no secret-tool needed |
| zip | 9.1 | MIT | zip archives | zip files (project files, add-ons, downloads) |


### C++ library in Kiln's engine (godot/patches/module)

| Library | Version | Licence | What it is | What Kiln uses it for |
|---|---|---|---|---|
| inkcpp | 0.1.12 (the inkcpp-py source package from PyPI, SHA256 checked by tools/fetch_inkcpp.sh when the engine is built) | MIT | plays Ink stories | `KilnInk`, dialogue in games (approved 2026-12-25). Carries JSON for Modern C++ (MIT) |

### Patched eframe (vendor/eframe)

eframe 0.37.0 (MIT/Apache-2.0, unchanged licence) is vendored, used through `[patch.crates-io]` in Cargo.toml. Approved by the owner (Fractal, 2026-12-13: "cant we fork the library and fix that"; vendored instead of a GitHub fork so the build needs no extra repository).
- Why: on Wayland, `platform/tablet.rs` reads the pen on Kiln's own connection and gets the `wl_surface` a pen is over, but eframe does not say which egui viewport (popped-out tab, presenter view, game window) owns which surface, so pen events could only go to the main window. `platform/drops` needs the same for drops, on Windows too (since 2026-12-26, for beta 32).
- What changed (every spot is marked `KILN PATCH`): `src/lib.rs` gains `pub mod window_surfaces` (a table of viewport id to `wl_surface` pointer or Windows `HWND`, with `surface_of`, `viewport_of` and `all`); `src/native/wgpu_integration.rs` fills it when a window is created (root and `initialize_window`, via `note_surface`) and empties it when a viewport is pruned or its window recreated. Only the wgpu backend is patched (Kiln does not use glow). `src/frame_ahead.rs` and its use in `src/native/run.rs` (2026-12-27): on Wayland a window may start its next frame one refresh after the last one began, with one of the compositor's answers still outstanding; upstream always waits for the answer, which halved the frame rate on a compositor that answers late. Only where the driver offers Mailbox, which `config_to_paint_ahead` in `src/native/wgpu_integration.rs` then sets: a Fifo driver can wait inside `present` for as long as the window is hidden. Tests: `tests/unit/platform/wayland/frame_ahead.rs`. Nothing else differs from the crate (no `Cargo.lock`, no `Cargo.toml.orig` change).
- The patch is kept as `vendor/eframe.patch` (the diff against the crates.io release). Update with `tools/eframe.sh update 0.38.1`: it downloads that release from crates.io, re-applies the patch, moves eframe, egui, egui-wgpu and egui_kittest together in Cargo.toml and updates Cargo.lock. If a hunk no longer fits, it leaves `.rej` files in vendor/eframe: redo those spots by hand, delete the `.rej` files and run `tools/eframe.sh save`. After any hand edit in vendor/eframe, run `tools/eframe.sh save` so the patch file matches; `tools/eframe.sh diff` shows the current changes. Drop the patch if upstream exposes each viewport's window handle. The change is small and clean, so it could be offered upstream.
- Not a git submodule or a GitHub fork: eframe builds against the other egui crates from crates.io, and a fork would mean patching the whole egui family to the fork and recursive clones in CI and installs, for a change of a few files.

### Patched egui (vendor/egui)

egui 0.37.0 (MIT/Apache-2.0, unchanged licence) is vendored the same way as eframe, with its patch in `vendor/egui.patch`. No new dependency: the same crate and version Kiln already used, asked for by the owner as the fix of the Board crash (2026-12-27).
- Why: `ScrollArea` panics when its bar is pressed in a frame where the bar is shorter than its handle's least length (a list that just became empty or low; seen on Board). The bar's height is only known inside egui, after the content is drawn, so no wrapper around the ~300 lists of Kiln can prevent it. Not fixed upstream (0.38.1 and main, looked at on 2026-12-27).
- What changed (marked `KILN PATCH`): in `src/containers/scroll_area.rs` a short bar gets a handle of at most half its length, and the place a press moves the handle to is never above the bar; `src/lib.rs` allows deprecated names. Test: `pressing_the_bar_of_a_list_that_just_shrank_is_safe`.
- Update together with eframe: `tools/eframe.sh update` only knows eframe, so afterwards unpack the same version of egui from crates.io into vendor/egui (without its Cargo.lock) and run `patch -p1 < ../egui.patch` in it. Otherwise cargo says the patch is unused, and the test fails. Drop it once upstream has the fix.

### Build only (the build script in build/, never shipped)

| Crate | Version | Licence | What it is | What Kiln uses it for |
|---|---|---|---|---|
| flate2 | 1.1 | MIT/Apache-2.0 | gzip/deflate compression | compresses the About credits |
| resvg | 0.45 | Apache-2.0/MIT | SVG renderer | draws the Kiln logo into the app icons and Godot's editor SVGs into Forge's node icon atlas |
| roxmltree | 0.20 | MIT/Apache-2.0 | XML reader | reads Godot's doc XML for the API lists and class reference |
| serde_json | 1.0 | MIT/Apache-2.0 | JSON reader and writer | writes the generated Godot docs |
| winresource | 0.1 | MIT | Windows resource compiler | puts the icon and program details into the Windows .exe |

### Tests only (never shipped)

| Crate | Version | Licence | What it is | What Kiln uses it for |
|---|---|---|---|---|
| egui_kittest | 0.37 | MIT/Apache-2.0 | egui test harness | runs the UI without a window, so tests can click and take screenshots |
| naga | 30 | MIT/Apache-2.0 | shader translator | checks that Kiln's WGSL shaders are valid |

## Outside programs

### Required, installed by the user

| Program | Licence | What it is | What Kiln uses it for |
|---|---|---|---|
| git (Linux) | GPLv2 | version control | every git job: Git Tracker, merges (Kiln's merge runs as a git merge driver), Code and Forge git views. On Windows Kiln downloads MinGit instead (below) |

### Downloaded by Kiln when first needed

| Program | Version | Licence | What it is | What Kiln uses it for | From | Checked |
|---|---|---|---|---|---|---|
| Kiln engine | Godot 4.8 + Kiln patches | MIT | the game engine | Forge (Studio edition) | kiln-releases (a test build takes the one in its own channels.json entry first) | SHA256 from GitHub or channels.json |
| Kiln itself (updates) | each release | Kiln's | the program | the updater (src/platform/update.rs). Stable: kiln-releases. Alpha/Beta channel (Settings > Updates): also kiln.genofrac.com/downloads/preview/channels.json | kiln-releases, kiln.genofrac.com | SHA256 from GitHub or channels.json |
| Export templates, Kiln build | Godot 4.8 + Kiln patches | MIT | per-platform game player (three downloads, each only when first exporting to it: Linux, Windows and slim 2D; web; Android) | exporting games | kiln-releases | SHA256 from GitHub |
| C# pack | built with each engine release (Godot 4.8 .NET, Kiln's patches) | MIT | Godot's .NET build, its templates and NuGet packages | C# in Forge (optional) | kiln-releases | SHA256 from GitHub |
| Roslyn language server | 5.11.0 | MIT | Microsoft's C# language server | C# editing help (completion, errors, go to definition) | NuGet | SHA256 |
| .NET SDK | 10.0.404 | MIT | Microsoft's C# compiler and runtime | building and running C# (own copy in Kiln's data folder) | Microsoft | SHA512 |
| netcoredbg | 3.2.0-1092 | MIT | Samsung's .NET debugger | C# debugger in the Code module (Microsoft's vsdbg may not be used outside its products) | GitHub | SHA256 |
| rust-analyzer | 2026-11-30 | MIT/Apache-2.0 | Rust language server | Rust editing help in the Code module | GitHub | SHA256 |
| clangd | 23.1.0 | Apache-2.0 with LLVM exception | C/C++ language server | C/C++ editing help in the Code module | GitHub | SHA256 |
| MinGit (Windows only) | 2.56.1.2 | GPLv2 | Git for Windows' build for apps, run as a separate program | every git job (Git Tracker, merges, Code and Forge git views); credited in assets/licenses/credits.txt | GitHub | SHA256 |
| ffmpeg (Windows only) | 9.1 (BtbN autobuild-2026-11-30) | GPL build (libx264 for Cut's MP4; runs as a separate program) | audio and video converter | video in Cut, MP4/WebM/MOV export | GitHub BtbN | SHA256 |
| Blender | 5.2.5 | GPL | 3D suite, run as a separate program | heavy 3D jobs (normal-map bake); Kiln's Blender scripts are GPL and ship separately | blender.org | SHA256 |
| butler | 15.32.0 | MIT | itch.io's upload tool | uploading games to itch.io | itch.io | SHA256 (taken from the download: itch publishes none) |
| steamcmd | latest | Valve, proprietary | Steam's command-line tool | uploading games to Steam | Valve | no: Valve only publishes the latest and steamcmd updates itself, so it cannot be pinned |

### Used only if installed

| Program | Licence | What it is | What Kiln uses it for |
|---|---|---|---|
| ffmpeg, ffprobe (Linux) | LGPL/GPL | audio and video converter | video in Cut, MP4/WebM/MOV export, Rig export |
| tar (Linux) | GPL | archive tool | unpacking Blender (.tar.xz) |
| Java, keytool | GPLv2 with Classpath exception (OpenJDK) | Java runtime and key tool | Android export, signing keys |
| openssl | Apache-2.0 | crypto toolkit | a self-signed certificate for testing web exports on phones over HTTPS (optional) |
| pyright, typescript-language-server, gopls | MIT, MIT, BSD-3-Clause | language servers | Python, TypeScript and Go editing help |

### Used only by CI (GitHub Actions on GitHub's machines, never shipped with Kiln)

PulseAudio, Mesa EGL and the .NET SDK in beta.yml's test jobs: approved by the owner 2026-12-12.

| Program | Licence | What it is | Used by |
|---|---|---|---|
| actions/checkout, actions/cache, actions/upload-artifact, actions/download-artifact | MIT | GitHub's own workflow steps | every workflow; beta.yml pins them by commit |
| Swatinem/rust-cache | LGPL-3.0 (runs on the CI machine only) | caches Rust dependencies between runs | every workflow |
| dtolnay/rust-toolchain | MIT/Apache-2.0 | installs Rust | check.yml, tests.yml (beta.yml, stable.yml and the shared workflows call rustup themselves) |
| llvm-mingw 20261117 (from its GitHub release, SHA256 checked) | as below | Windows cross-compiler | kiln_builds.yml (beta and stable) |
| PulseAudio (Ubuntu package) | LGPL-2.1 (separate program, not part of Kiln) | a sound server with no sound card, so games the engine tests start find an audio device | beta.yml test job |
| Mesa EGL and drivers (libegl1, libgl1-mesa-dri, mesa-vulkan-drivers; Ubuntu packages) | MIT | off-screen OpenGL and Vulkan without a GPU | beta.yml test job |
| .NET SDK 10.0.404 (from Microsoft, SHA512 checked) | MIT | builds the C# engine's assemblies for the C# engine test | beta.yml csharp-linux job |
| rsync, rrsync (on the site's server) | GPL-3.0 (separate programs, not part of Kiln) | file upload, limited to the site folder | tools/preview_deploy.sh |

### Used only by the public boards server (server/boards, on the owner's machine, never shipped with Kiln)

Owner, 2026-12-30: public boards for all Kiln users.

| Program | Licence | What it is | What it does |
|---|---|---|---|
| Python 3.12 (Docker image `python:3.12-slim`), standard library only | PSF | language | runs the server |
| Docker, Caddy (both already on that machine for Ember) | Apache-2.0 | containers, web server | keep it apart and running, HTTPS |
| Cloudflare (already in front of that machine) | proprietary service | proxy | names the visitor, for the limits by address |
| Discord webhook (optional, off until its address is set) | proprietary service | messages | tells the owner of a report |

### Used only to build a release (tools/release.sh on the maintainer's computer, never shipped with Kiln)

| Program | Licence | What it is | What it builds |
|---|---|---|---|
| SCons | MIT | Godot's build tool | the engine and the export templates |
| zstandard (Python package; not needed on Python 3.14+, which has compression.zstd) | BSD-3-Clause | zstd compression for Python | Godot 4.8's build compresses a generated header with it (the engine and the templates) |
| llvm-mingw | Apache-2.0 with LLVM exception, mingw-w64 (ZPL and others) | Windows cross-compiler | Kiln, the engine and the templates for Windows |
| Emscripten (the version Godot's web builds use, through emsdk; fetched into ../toolchains on first use) | MIT / University of Illinois NCSA | C++ to WebAssembly compiler | the web export templates (its small JavaScript runtime is inside them) |
| Android SDK (command-line tools 11076708, SHA256 checked, same packages as Kiln's Android setup; fetched into ../toolchains on first use, licences accepted by you), Java 17 | Android SDK License Agreement; OpenJDK GPLv2 with Classpath exception | Android build tools (Gradle) | the Android export templates (Godot's Android library, with AndroidX under Apache-2.0) |
