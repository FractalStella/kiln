# Dependencies

Direct dependencies only (not the dependencies of these). Adding one needs the owner's approval. Licences of everything shipped, transitive ones included, are collected by build.rs for the About credits.

## Rust crates (Cargo.toml)

| Crate | Version | Licence | What Kiln uses it for |
|---|---|---|---|
| ab_glyph | 0.2 | Apache-2.0 | draws text into pictures (font sheets, previews) |
| anyhow | 1.0 | MIT/Apache-2.0 | error handling |
| arboard | 3.7 | MIT/Apache-2.0 | system clipboard (text and pictures) |
| argon2 | 0.5 | MIT/Apache-2.0 | password hashing in the self-hosted server (`kiln-native --serve`) |
| brotli | 8.0 | BSD-3-Clause and MIT | compresses web exports |
| bytemuck | 1.25 | Zlib/Apache-2.0/MIT | turns data into GPU buffers |
| color_quant | 2.0 | MIT | reduces colours for GIF export |
| cpal | 0.18 | Apache-2.0 | audio playback and recording |
| eframe | 0.37 | MIT/Apache-2.0 | the app window and main loop |
| egui | 0.37 | MIT/Apache-2.0 | the whole UI |
| egui-wgpu | 0.37 | MIT/Apache-2.0 | GPU drawing inside the UI (canvases, 3D views) |
| flate2 | 1.1 | MIT/Apache-2.0 | gzip (downloads, archives; build.rs credits) |
| getrandom | 0.3 | MIT/Apache-2.0 | random ids and seeds |
| gilrs | 0.11 | Apache-2.0/MIT | gamepads (Forge) |
| git2 | 0.20 | MIT/Apache-2.0 | git inside Kiln (Git Tracker, project merges) |
| glam | 0.34 | MIT/Apache-2.0 | 3D maths |
| gltf | 1.4 | MIT/Apache-2.0 | reads glTF/GLB models |
| image | 0.25 | MIT/Apache-2.0 | reads and writes pictures |
| md5 | 0.7 | Apache-2.0/MIT | file hashes (web export, Forge assets) |
| portable-pty | 0.9 | MIT | runs a shell for the Code module's terminal |
| rayon | 1.12 | MIT/Apache-2.0 | runs work on several cores |
| regex | 1.13 | MIT/Apache-2.0 | find and replace in the code editor; matching engine messages |
| rfd | 0.17 | MIT | native file dialogs |
| rtrb | 0.4 | MIT/Apache-2.0 | real-time audio buffer |
| rusqlite | 0.41 | MIT | SQLite: PureRef boards (.pur), brush files (.sut), the self-hosted server |
| rustls | 0.23 | Apache-2.0/ISC/MIT | TLS for the self-hosted server |
| serde | 1.0 | MIT/Apache-2.0 | saving and loading |
| serde_json | 1.0 | MIT/Apache-2.0 | JSON files (also build.rs) |
| sha2 | 0.10 | MIT/Apache-2.0 | checks downloads against their SHA256 |
| symphonia | 0.6 | MPL-2.0 | decodes audio files |
| tar | 0.4 | MIT/Apache-2.0 | unpacks downloads (engine, C# pack) |
| tiny_http | 0.12 | MIT/Apache-2.0 | small web server (web export preview, self-hosted server) |
| ttf-parser | 0.25 | MIT/Apache-2.0 | reads fonts (3D text, Vector letters) |
| ureq | 3.5 | MIT/Apache-2.0 | HTTP: downloads, GitHub API, updates |
| vt100 | 0.18 | MIT | reads the terminal's screen for the Code module |
| weezl | 0.2 | MIT/Apache-2.0 | LZW compression (GIF, TIFF) |
| zip | 9.1 | MIT | zip files (project files, add-ons, downloads) |

Build only (build.rs): flate2, resvg 0.45 (Apache-2.0/MIT, draws the SVG icons), roxmltree 0.20 (MIT/Apache-2.0, reads Godot's doc XML), serde_json, winresource 0.1 (MIT, Windows exe icon and details).
Tests only: egui_kittest 0.37 (MIT/Apache-2.0, UI tests without a window), naga 30 (MIT/Apache-2.0, checks WGSL shaders).

## Outside programs

Downloaded by Kiln when needed:
| Program | From | Pinned and checked | What for |
|---|---|---|---|
| Kiln engine (patched Godot 4.7, MIT) | kiln-releases | SHA256 from GitHub | Forge |
| Export templates, Kiln build | kiln.genofrac.com/downloads | SHA256 in code | exporting games (moving to kiln-releases: docs/status/tasks.md) |
| Export templates, Godot official | GitHub godot-builds | no | fallback for exporting |
| C# pack (Godot .NET build) | kiln-releases | SHA256 from GitHub | C# in Forge |
| Roslyn language server 5.11 (MIT) | NuGet | version | C# editing help |
| netcoredbg 3.2 (MIT, Samsung) | GitHub | SHA256 | C# debugger in the Code module (Microsoft's vsdbg may not be used outside its products) |
| rust-analyzer (MIT/Apache-2.0), clangd (Apache-2.0 with LLVM exception) | GitHub | SHA256 | Rust and C/C++ editing help |
| ffmpeg (GPL build, Windows only) | GitHub BtbN "latest" | no | video in Cut, GIF/MP4 export |
| Blender (GPL) | offered as a download, opened as a separate program | no | heavy 3D jobs (normal-map bake); Kiln's Blender scripts are GPL and ship separately |

Used only if installed:
| Program | What for |
|---|---|
| .NET SDK (`dotnet`) | building and running C# |
| ffmpeg, ffprobe (Linux) | video in Cut, GIF/MP4 export, Rig export |
| git | two calls when creating a Forge game (the rest uses git2) |
| Java, keytool | Android export |
| butler | uploading to itch.io |
| steamcmd | uploading to Steam |
| openssl | making a certificate for the self-hosted server |
| pyright, typescript-language-server, gopls | Python, TypeScript and Go editing help |
