# Backends: should Kiln lean on more open source? (2026-11-30)

Research only. No code changed. **Not legal advice.** Blender question: **[[BlenderBackend]]**. Related: [[Plan3D]], [[ModelQA]], [[Gaps]].

How to read the claims:
- Plain claims have a source in [Sources](#sources), as [n].
- **(unverified)** = I did not confirm it today. It is from background knowledge or a weak source.
- "Seen in code" = I read it in this repo. "Measured" = I timed it on this PC.
- Effort: S = small, M = medium, L = large, XL = very large. These are not time estimates.
- blender.org and docs.blender.org refused automated fetches. Blender's licence wording comes from search quotes [5] and GitHub copies of its docs [8][9].

## Ranked list

| # | What | For | Verdict | Effort | Why, in one line |
|---|---|---|---|---|---|
| 0 | Fix licence housekeeping | Whole app | **Do now** | S | Two likely licence problems exist today. |
| 1 | Blender as an optional **job worker** | Model | **Do** (prototype first) | M | Cycles, baking and retopo without rebuilding them. |
| 2 | xatlas + meshoptimizer + Manifold | Model, Level | **Do** | S each | Small permissive libraries for hard geometry. |
| 3 | resvg/usvg + kurbo | Vector | **Do** | M | Real SVG import. Better curve maths. All Rust. |
| 4 | ffmpeg (keep it) | Cut, GIF/video | **Do** (already) | S | Right design today. Do not switch to MLT or GStreamer. |
| 5 | libmypaint + CC0 brushes | Paint | **Maybe**, try it | M | Closest real thing to a "Krita engine" we may use. |
| 6 | ufbx | FBX import | **Maybe** | S to M | FBX without the engine or Blender. |
| 7 | CLAP plugin hosting (clack) | Audio | **Maybe** later | L | Real synths and effects. A lot of UI and crash work. |
| 8 | Typst | Scribe, Present | **Maybe** | M | Good PDF output in Rust. |
| 9 | Tiled / LDtk / .map / .aseprite file support | Tiles, Level, Pixel | **Maybe** | S each | Exchange files. No backend needed. |
| - | Krita, GIMP/GEGL, Inkscape, LibreOffice, Ardour, Audacity, LMMS, MLT, Olive, Skia | Various | **No** | - | Too big, wrong shape, or GPL. |
| - | Blender as the **full** backend | Model | **No** | XL | Slow live edits, no headless sculpt, GPL risk. |

## Plain recommendation
- **Keep Kiln's own cores.** They are what makes it one program.
- **Add libraries for hard maths.** UVs, simplify, booleans, SVG, text, FBX.
- **Add big programs only as optional helpers.** Separate process. File in, file out. Like ffmpeg today.
- **Never link GPL code into Kiln.** Kiln is closed source (`EULA.md`: free, "not open source").
- **There is no ready-made "Krita framework"** for a closed app.
- **First:** fix item 0. **Then:** prototype one Blender job (baking).

## Item 0: licence things to fix now (seen in code)
1. **Blender scripts are built into Kiln.**
   - `src/tabs/build/formats.rs` holds `TO_GLB` and `FROM_GLB`. `src/tabs/pose.rs` (`import_figure`) holds another.
   - All three use `bpy`. They are compiled into the closed binary.
   - Blender says published scripts that use its Python API must be GPL-compatible [5][6].
   - Safer: move them to separate `.py` files, shipped as readable GPL-3.0-or-later files. Do not `include_str!` them. [[Plan3D]] already raised this.
2. **A libgit2 notice looks missing.**
   - Kiln builds libgit2 in (`vendored-libgit2`). libgit2 is GPLv2 **with a linking exception**, which allows closed apps [47].
   - `assets/third_party.txt.gz` lists only `libgit2-sys` (MIT/Apache). The text "linking exception" is not in it.
   - Likely cause: `tools/third_party.py` reads licence files only at each crate's top folder.
3. **Check vendored OpenSSL, libssh2 and SQLite notices the same way.** The word "OpenSSL" is not in the notices file.
4. **EULA and LGPL.** The EULA bans reverse engineering. LGPL asks that users may swap the library and debug that **(unverified wording)**. If any LGPL library is ever added: load it as a separate .so/.dll, and add an exception to the EULA.

## GPL in 6 lines (not legal advice)
- **Linking GPL code into Kiln** (static, dynamic, or `import bpy` in-process): treat Kiln as having to be GPL. **Do not.**
- **Separate program, command line or files:** the FSF says this *usually* means separate programs. It also says the line is not always clear [4].
- **A rich, constant, two-way protocol** that shares internal data can still count as one program [4] **(exact FSF wording not re-read: gnu.org fetch failed)**.
- **Scripts that use `bpy`:** make them GPL [5][6].
- **Your art made with Blender:** yours. The GPL does not cover normal output [7].
- **If we host a GPL binary ourselves:** we must give its licence and source. **If the user installs it, or fetches it from the official site,** others distribute it.

---

# Why isn't Blender the backend for Model?

Full answer, three designs, measurements and code line counts: **[[BlenderBackend]]**.

- **Do:** hybrid. Kiln keeps live editing. Blender is an **optional** helper for render, bake and retopo.
- **No:** Blender owning the scene. Too slow live (measured), no headless sculpt, high GPL risk.
- **Prototype first:** a headless normal-map bake.
- No written record of the original choice was found in `Brain/Decisions.md` or `Brain/Why.md`.

---

# Detail by area

"Size" = added download. "Linux/Win" = both unless said.

## Paint

### Is there a "Krita framework"?
- **No stable one.** Krita is GPL-3.0 as a whole. Some files are more permissive, marked one by one [18].
- `libkis` is its **scripting** wrapper for use inside Krita. Licence marks differ between files. The internal libraries are described as volatile [19].
- The real painting libraries are tied to Qt and KDE code **(unverified)**.

| Candidate | Replaces / adds | How | Licence for Kiln | Maturity | Size | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|---|
| Krita libraries | Paint core | C++ FFI | **GPL: Kiln would have to be GPL** | Very popular app. 5.3.5 on 2026-11-25 per Wikipedia (sources disagree) [20] | Large (app is about 110 to 215 MB) [20] | XL | Great brushes / closed source, Qt, own UI | **No** (GPL, not a library) |
| Krita as external editor | "Open in Krita" | Subprocess + .kra/.png/.psd | Separate program: fine | Same | 0 if installed | S | Pro painting on demand. `.kra` is a zip with `mergedimage.png`. CLI export is reported flaky [21] | **Maybe** |
| libmypaint | Paint's brush engine | C FFI (needs json-c [22]) | ISC: fine [22] | 1.6.x, long used in MyPaint, GIMP [23]. 394 stars [22]. Slow releases. Windows build needs work (vcpkg port exists [23]) | Small, about 1 MB **(unverified)** | M | Smudge, texture, many feels / you still write layers, undo, GPU upload. CPU based | **Maybe**: best candidate |
| mypaint-brushes | Brush presets | Data files | Brushes CC0. Install scripts GPL-2+, so ship only brushes [24] | 44 stars, 2.x branch has no release [24] | A few MB **(unverified)** | S (after libmypaint) | Ready-made brush set | **Maybe** |
| hokusai | Same, in Rust | Crate | MIT/Apache | 0.3.0, about 3,000 downloads [25]. "Inspired by libmypaint". **Not popular yet** | Small | M | No C build / young, brush match **unverified** | **No** for now |
| GEGL + babl | Filters, non-destructive graph | C FFI + GLib | LGPL **(unverified)** | GEGL 0.4.68 shipped with GIMP 3.2 (2026-03-14) [26] | Large with GLib | L | Many filters / heavy Windows packaging, static Rust + LGPL trouble | **No** |
| Skia (skia-safe) | 2D drawing | Crate over C++ | Binding MIT, Skia BSD **(Skia part unverified)** [27] | skia-safe 0.99.0 [27]. Skia itself is huge in use | Likely tens of MB **(unverified)** | L | Mature paths and text / second renderer next to wgpu. Not a paint engine | **No** |
| Vello | GPU vector drawing | Rust crate, wgpu | Apache/MIT: fine | 0.12.0, 2026-11-11, 1.3M downloads [28]. Still pre-1.0 | Small | M | Fast vectors on our GPU stack / API changes. Check wgpu version match with egui **(unverified)**. Not a paint engine | **Maybe** for Vector later |

## Model and geometry (small libraries)
All compile in. All fine on Linux and Windows **(Windows builds not tried here)**.

| Candidate | Replaces | How | Licence | Maturity | Size | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|---|
| xatlas | Basic unwrap / auto atlas | C++ FFI | MIT [29] | 2.6k stars [29]. Release dates not seen. Rust binding quality **unverified** | Under 1 MB (estimate) | S | One-click clean atlas for paint and bakes / not an artist's seam tool. Keep `unwrap.rs` | **Do** |
| meshoptimizer (`meshopt`) | Decimate, LODs, export optimising | Crate | MIT [30]. Binding MIT/Apache | Crate 0.7.0, 2026-10-17, 1.05M downloads [31] | Under 1 MB (estimate) | S | Fast, proven / works on triangles, not quads | **Do** |
| Manifold (`manifold-csg`) | Hand-made BSP in `csg.rs` (112 lines) | C++ via crate | Apache-2.0 [32] | Library 3.5.x in 2026. Rust crate young (0.2.0, May 2026) [32] | A few MB (estimate) | S to M | Robust booleans / needs watertight meshes. Check Level's per-face textures survive | **Do** (test first) |
| OpenSubdiv | Own Catmull-Clark | C++ FFI | Tomorrow Open Source Technology License 1.0 (Apache-like) [33] | Pixar. 3.1k stars [34] | A few MB (estimate) | M | Creases, speed, limit surface / own code works already | **Maybe** only if subdivision is slow |
| CoACD | Convex collision shapes | C++ FFI | MIT [35] | Active (2026) [35] | Small to medium **(unverified)** | M | Good game colliders / extra C++ deps | **Maybe** |
| V-HACD | Same | - | BSD-3 | **Archived.** Points to CoACD [36] | - | - | - | **No** |
| QuadriFlow / AutoRemesher | Quad retopo | C++ FFI or CLI | MIT [37]. Check bundled deps | Research-grade. Crash reports exist [17] | Medium **(unverified)** | M to L | Retopo without Blender / quality | **Maybe** after the Blender test |
| Instant Meshes | Same | CLI | Licence **unverified** | Older | - | - | - | **No** for now |
| ufbx (`ufbx`, or pure-Rust `fbx-rs`) | FBX via engine or Blender | Crate | MIT or public domain [38] | `ufbx` crate 0.11.5, 2026-09-25, 727k downloads [39]. Blender uses ufbx [38] | Under 2 MB (estimate) | S to M | FBX in plain Kiln, no engine / import only. `fbx-rs` is new | **Maybe** (Do if users report FBX pain) |

## Path tracing and physics
| Candidate | Replaces | How | Licence | Maturity | Size | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|---|
| Open Image Denoise | Noise in `pathtrace.rs` | C++ FFI | Apache-2.0 [40] | 2.5.0 in 2026. Used in Blender [40] | Tens of MB or more **(unverified)** | M | Cleaner renders / big | **Maybe** |
| Embree | Ray tracing speed | C++ FFI | Apache-2.0 [41] | Intel, widely used **(version unverified)** | Tens of MB **(unverified)** | M | Faster CPU render / non-Intel CPU performance **unverified** | **No** unless we commit to own renderer |
| Cycles standalone | Path tracer | C++ build or CLI | Apache-2.0, official mirror [42] | Builds as a standalone app [42]. No packaged releases seen | Very large with GPU kernels **(unverified)** | L to XL | Blender-quality, permissive / hard build, own scene format work | **No** (use Blender first) |
| Rapier | Own rigid bodies | Rust crate | Apache-2.0 | `rapier3d` 0.36.1, 2026-10-10, 2.3M downloads [43] | A few MB (estimate) | M | Solid rigid physics / no cloth or hair. Preview may differ from the game | **Maybe** |
| Jolt | Same | C++ FFI | MIT | 12.6k stars [44] | A few MB (estimate) | M to L | Matches Godot's Jolt option **(unverified)** / C++ | **No** (Rapier is easier in Rust; the engine has its own physics) |

## Video (Cut)
| Candidate | Replaces | How | Licence | Maturity | Size | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|---|
| **ffmpeg** (today) | Render, probe, preview, GIF/MP4/WebM/MOV | Subprocess (seen in code) | LGPL or GPL by build. **x264 builds are GPL** [45]. As a separate program: the low-risk shape. Kiln's Windows button fetches a GPL build **from BtbN**, not from us (seen in code) | Very popular. 9.1 and 9.0.3 in Nov 2026 [46] | 0 on Linux. Windows: large, size **unverified** | S | Keep. Improve: proxies, waveforms, clearer errors. Pin a known Windows build and check its hash (today: `latest`) | **Do** |
| Link FFmpeg libraries | Faster preview frames | FFI | LGPL build only, dynamic [45]. No x264 | Same | Large | L | Smooth scrubbing / build pain on two systems | **Maybe** only if scrubbing is the top complaint |
| MLT (powers Kdenlive, Shotcut) | Cut's engine | C FFI or `melt` CLI | LGPL-2.1, some parts GPL [48] | 7.42.0, 2026-10-03 [48]. Windows build harder **(unverified)** | Large | L | Real editing engine / replaces a working graph builder | **No** |
| GStreamer (+ editing services) | Same | Rust crate `gstreamer-rs` | LGPL core, plugins vary **(unverified)** | 1.28.9, 2026-11-06 [49] | Large | L | Live playback / heavy Windows runtime | **No** |
| Olive | - | - | GPL-3.0 | Alpha. Reports it stalled [50] | - | - | - | **No** |

## Vector, SVG, text
| Candidate | Replaces | How | Licence | Maturity | Size | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|---|
| resvg + usvg | Own SVG reader (`vector/svg.rs`, 254 lines) and SVG pictures elsewhere | Rust crates | Apache/MIT [51] | 0.48.1, 2026-08-02 [52]. 4.2k stars [51] | A few MB (estimate) | M | Opens real-world SVG / static SVG only [51]. Import flattens things Vector cannot edit, so keep our writer | **Do** |
| kurbo | Own curve maths | Crate | Apache/MIT **(MIT part unverified)** | Active, Nov 2026 [53] | Tiny | S | Strokes, offsets, nearest point. Base for **path booleans**, which Vector lacks (seen in module note). Pick a boolean crate after a test (`linesweeper` **unverified**) | **Do** |
| lyon | Path to triangles | Crate | MIT/Apache **(unverified)** | resvg moved from it to kurbo [53] | Small | S | Only needed to draw paths on GPU | **No** unless needed |
| Inkscape | Export, boolean ops | CLI actions [54] | GPL: separate program only | Very popular. 1.4 (2024-10). Newer **unverified** [54] | Large if bundled | S | EPS/PDF extras / slow, not installed | **No** (maybe an "Open in Inkscape" button) |
| Graphite | Vector module | - | Apache-2.0 | Alpha. No supported embed library found [55] | - | XL | - | **No**, watch |
| HarfRust + skrifa (or parley) | Basic text layout in Scribe, Present, canvases | Crates | HarfRust MIT [56]. Others permissive **(unverified)** | harfrust 0.16.2, 2026-11-27, 25M downloads [56]. parley 0.11.0, June 2026 [57] | A few MB (estimate). resvg's text already uses skrifa + harfrust [52] | M to L | Arabic, Indic, ligatures, right-to-left. egui lacks full shaping **(unverified)** / editor rewrite | **Maybe** |

## Fonts
| Candidate | Replaces | How | Licence | Maturity | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|
| fontations `write-fonts` | Own `font/ttf.rs` writer | Crate | MIT/Apache **(unverified)** | Used by Google's `fontc` compiler [58] | M | Kerning, variable fonts, safer files / only pays off with new font features | **Maybe** |
| FontForge | Font export, OTF | CLI + script | Mixed GPL-3 / BSD [59]. Separate program only | Release 20251009 [59] | M | Many formats / big, clumsy | **No** |

## Audio
| Candidate | Replaces / adds | How | Licence | Maturity | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|
| CLAP hosting (`clack-host`) | Adds third-party synths and effects to Compose / Arrange | Rust crate | MIT/Apache [60] | 0.2.0, 2026-09-12. Feature complete, API may still break [60] | L | Big sound upgrade / plugin windows (Wayland), crashes, saved projects need the same plugin | **Maybe** later |
| LV2 hosting (`livi`) | Same, Linux plugins | Crate over lilv | MIT [61] | 0.9.0, 2026-10-25, small user base [61] | M | Many free Linux effects / weak Windows story **(unverified)** | **No** for now |
| VST3 hosting | Same, widest choice | C++ SDK | **MIT since 3.8 (Oct 2025)** [62] | Industry standard | L to XL | Most plugins / hardest to host | **Maybe** after CLAP |
| rustysynth | Own SoundFont player (`music/sf2.rs`) | Crate | MIT | 1.3.8, 2026-10-20, 209k downloads [63] | S | Better SF2 accuracy **(unverified by ear)** | **Maybe** |
| FluidSynth | Same | C FFI | LGPL [64] | Very mature. Latest version: sources disagree [64] | M | Gold-standard SF2 / LGPL dynamic linking | **No** |
| Rubber Band | Time stretch, pitch | C++ FFI | **GPL or paid licence** [65] | Mature | M | Top quality / cost or GPL | **No** unless we buy |
| signalsmith-stretch | Same | C++ / crate | MIT **(unverified)** | **(unverified)** | S to M | Free stretching | **Maybe**, check first |
| SoX | Conversions | CLI | GPL/LGPL **(unverified)** | Maintenance doubts **(unverified)** | S | Nothing ffmpeg and our code cannot do | **No** |
| Ardour | DAW | Separate app | GPL-2 [66] | 9.10, Nov 2026 [66] | - | Not a library | **No** |
| LMMS | Tracker / DAW | Separate app | GPL-2+ [67] | Stable 1.2.2 is old. 1.3 in alpha [67] | - | Not a library | **No** |
| Audacity / libaudacity | Wave editor | - | GPL-3 [68] | 4.0, Sept 2026 [68]. No supported reusable library found | - | Not a library | **No** |

## Office (Scribe, Present, Database)
| Candidate | Replaces / adds | How | Licence | Maturity | Size | Effort | Gain / lose | Verdict |
|---|---|---|---|---|---|---|---|---|
| Typst | HTML-then-print PDF path in Scribe | Rust crate or CLI | Apache-2.0 | 0.15.1, 2026-07-17 [69]. Pre-1.0 | About 20 MB for the CLI zip [70] plus fonts. In-crate size **unverified** | M | Real PDFs, page layout / convert our document model. Not a live editor | **Maybe** |
| pandoc | Extra import/export formats | CLI | GPL-2+: separate program [71] | 3.10.1+, 2026 [71] | About 35 to 41 MB (3.9) [71] | S | Many formats / we already do docx and Markdown | **Maybe** as "use if installed" |
| LibreOffice headless | Convert docx/odt/pptx to PDF | CLI `--convert-to` **(unverified today)** | MPL-2.0 **(unverified)** | 26.8.3, Nov 2026 [72] | About 360 MB [72] | S | High fidelity / huge | **No** to bundle |
| Collabora Online | Editor | Web server | MPL **(unverified)** | Active [72] | Huge | XL | A server product, not a desktop widget | **No** |
| Database | - | `rusqlite` is already in (seen in code) | - | - | 0 | - | Keep own formulas | Nothing to add |

## Levels, tiles, pixel art
| Candidate | What | Licence | Maturity | Effort | Verdict |
|---|---|---|---|---|---|
| Tiled files (`tiled` crate; export TMX/TMJ) | Import/export, no app needed | Crate MIT [73]. Tiled's repo mixes GPL, BSD, Apache [74]. Using the **format** is fine; copy no GPL code | 13.1k stars [74]. 1.12.2, May 2026 [75]. Crate 0.16.0 [73] | S | **Maybe**: best Tiles win |
| LDtk files (JSON) | Import | MIT [76] | 1.5.3, release pace looks slow [76] | S | **Maybe** |
| TrenchBroom `.map` | Import/export brushes | App GPL-3 **(unverified)**. Own parser is fine | 2026.2 [77] (unverified listing) | S to M | **Maybe**. Embedding the app: **No** |
| **Aseprite** | - | **Not open source.** Own EULA. No sharing of compiled copies [78] | Very popular | - | **No** to any code or bundling |
| `.aseprite` file import (`asefile`) | Open users' files | Crate MIT | 0.3.8, **March 2024**, 96k downloads [79] | S | **Maybe** |
| LibreSprite | Pixel editor fork | GPL [78] | Activity **unverified** | - | **No** |

## Image processing (Photo, Texture)
| Candidate | Licence | Maturity | Verdict |
|---|---|---|---|
| `image` + own GPU shaders (today) | Permissive | In use | **Keep** |
| libvips | LGPL-2.1+ [80] | 8.18.8, Nov 2026 [80] | **No**: LGPL + GLib weight; our images are small |
| ImageMagick CLI | Permissive own licence **(unverified)** | Very popular **(unverified today)** | **No**: ffmpeg and `image` cover it |
| OpenCV | Apache-2.0 **(unverified)** | Very popular **(unverified today)** | **No**: wrong tool, large |
| GEGL | see Paint | | **No** |

## 2D rigging (Rig)
| Candidate | Licence | Maturity | Gain / lose | Verdict |
|---|---|---|---|---|
| Spine runtimes | **Own licence.** Users of your product need their own Spine Editor licence [81] | Industry standard | Compatibility / bad fit for a free authoring tool. Even export-only needs a licence check | **No** |
| DragonBones | Open runtimes **(unverified)** | Looks abandoned **(unverified)** | Old format | **No** |
| Inochi2D / `inox2d` | BSD-2 [82] | Still beta. Rust port says **not for production** [82] | Live2D-like puppets / young | **No** now, watch |

- Live2D is proprietary **(unverified today)**. Not a candidate.
- **Keep Kiln's own rig.**

## Git, nodes, misc
| Candidate | Finding | Verdict |
|---|---|---|
| libgit2 via `git2` (today) | Fine for closed apps. Fix the notice (item 0) [47] | **Keep** |
| gitoxide (`gix`) | **No push yet** (checked Nov 2026) [83] | **No** now |
| System `git` CLI | Brings the user's LFS, SSH and credential setup. Could be a fallback | **Maybe** |
| egui-snarl (node graphs) | 0.13.0, 2026-11-26, MIT/Apache [84]. Kiln has node UIs of its own | **Maybe** for new graphs only. Check egui version match |
| Godot (today) | Already shipped, MIT | **Keep** |

## What to do, in order
1. **Item 0** (S). Split the three scripts. Fix notices.
2. **Blender bake prototype** (M). Decide from results.
3. **meshoptimizer, xatlas** (S each). Then test **Manifold**.
4. **kurbo + usvg** in Vector (M).
5. **libmypaint spike** (S to try): one brush, one stroke, both systems. Feel test by the owner.
6. Everything "Maybe": only when a user need shows up.

**Rule for any new backend:** Linux and Windows both build. Licence added to the notices. Kiln still opens without it. Download size measured, not guessed. (All "estimate" sizes above are guesses.)

## Limits of this research
- Star and download numbers were checked only where shown. Popularity elsewhere is common knowledge **(unverified)**.
- No library was built or linked. No Windows test. No GPU test.
- Several "latest version" pages disagreed. Check again before pinning.
- Some sources are search summaries, aggregators or Wikipedia. Re-read the real licence file before adding anything.

## Sources
Checked 2026-11-30.
2. [bpy on PyPI](https://pypi.org/project/bpy/) (page also lists newer 5.2.x/4.5.x uploads)
4. [GNU GPL FAQ](https://www.gnu.org/licenses/gpl-faq.html) (quoted via search)
5. [Blender licence page](https://www.blender.org/about/license/) and [Blender FAQ](https://www.blender.org/support/faq/) (quoted via search; direct fetch refused)
6. [Blender extension licences](https://docs.blender.org/manual/en/latest/advanced/extensions/licenses.html)
7. [Blender GPL for artists, archived](https://archive.blender.org/www/education-help/faq/gpl-for-artists/index.html)
8. [bpy module limits (source file)](https://raw.githubusercontent.com/blender/blender/main/doc/python_api/rst/info_advanced_blender_as_bpy.rst)
9. [Operator gotchas (source file)](https://raw.githubusercontent.com/blender/blender/main/doc/python_api/rst/info_gotchas_operators.rst)
10. Blender mirror: [5.3](https://mirror.blender.org/release/Blender5.3/), [5.2](https://mirror.blender.org/release/Blender5.2/)
11. [Blender bug 73321](https://projects.blender.org/blender/blender/issues/73321), [headless sculpt report](https://github.com/luxuride-pi-extensions/pi-blender/pull/94)
12. [blender man page](https://manpages.debian.org/testing/blender-data/blender.1.en.html)
13. [Cluster guide, command line rendering](https://hpcdocs.hpc.arizona.edu/running_jobs/visualization/blender/command_line_rendering/)
14. [Thread safety forum thread](https://devtalk.blender.org/t/thread-safety-with-bpy-api/16468)
15. [Blender 5.0 Python API changes](https://developer.blender.org/docs/release_notes/5.0/python_api/)
16. [Blender releases](https://www.blender.org/download/releases/), [5.2 LTS milestone](https://projects.blender.org/blender/blender/milestone/33)
17. [Headless pipeline notes](https://github.com/mandymozart/osct/issues/256), [retopology overview](https://voyager.so/blog/ai-retopology) (weak sources)
18. [Krita licence](https://krita.org/en/about/license/)
19. [libkis docs](https://github.com/KDE/krita/blob/master/libs/libkis/Mainpage.dox)
20. [Krita, Wikipedia](https://en.wikipedia.org/wiki/Krita), [VideoHelp](https://www.videohelp.com/software/Krita)
21. [Krita CLI export notes](https://www.exodrifter.space/notes/krita-cli-mass-export), [forum](https://krita-artists.org/t/a-for-loop-to-make-png-from-all-krita-documents-from-the-commande-line/26938)
22. [libmypaint](https://github.com/mypaint/libmypaint)
23. [libmypaint 1.6.0](https://github.com/mypaint/libmypaint/releases/tag/v1.6.0), [vcpkg port](https://vcpkg.link/ports/libmypaint)
24. [mypaint-brushes](https://github.com/mypaint/mypaint-brushes)
25. [hokusai](https://crates.io/crates/hokusai)
26. [GIMP 3.2 release](https://www.gimp.org/news/2026/03/14/gimp-3-2-released/)
27. [skia-safe](https://docs.rs/crate/skia-safe/latest)
28. [vello](https://crates.io/crates/vello)
29. [xatlas](https://github.com/jpcy/xatlas)
30. [meshoptimizer](https://github.com/zeux/meshoptimizer/blob/master/README.md)
31. [meshopt crate](https://crates.io/crates/meshopt)
32. [manifold-csg](https://lib.rs/crates/manifold-csg), [manifold3d](https://libraries.io/pypi/manifold3d)
33. [OpenSubdiv licence](https://raw.githubusercontent.com/PixarAnimationStudios/OpenSubdiv/release/LICENSE.txt)
34. [OpenSubdiv](https://github.com/PixarAnimationStudios/OpenSubdiv)
35. [CoACD](https://github.com/SarahWeiii/CoACD)
36. [V-HACD](https://github.com/kmammou/v-hacd)
37. [QuadriFlow](https://github.com/hjwdzh/QuadriFlow), [AutoRemesher](https://github.com/huxingyi/autoremesher)
38. [ufbx notes](https://hysenlabs.com/projects/ufbx-ufbx), [Blender's ufbx update](https://projects.blender.org/blender/blender/commit/f639a4342a158bb6252bb5eb3a07459b5e96f5d9), [fbx-rs](https://github.com/Tavrin/fbx-rs)
39. [ufbx crate](https://crates.io/crates/ufbx)
40. [Open Image Denoise](https://www.openimagedenoise.org/), [2.5.0](https://github.com/RenderKit/oidn/releases/tag/v2.5.0)
41. [Embree](https://github.com/RenderKit/embree)
42. [Cycles mirror](https://github.com/blender/cycles)
43. [rapier3d](https://crates.io/crates/rapier3d)
44. [JoltPhysics](https://github.com/jrouwe/JoltPhysics)
45. [FFmpeg legal](https://www.ffmpeg.org/legal.html)
46. [FFmpeg download](https://www.ffmpeg.org/download.html)
47. [libgit2](https://github.com/libgit2/libgit2)
48. [MLT news](https://www.mltframework.org/blog/), [Wikipedia](https://en.wikipedia.org/wiki/Media_Lovin%27_Toolkit)
49. [GStreamer 1.28](https://gstreamer.freedesktop.org/releases/1.28/)
50. [Olive site](https://new.olivevideoeditor.org/), [Wikipedia](https://en.wikipedia.org/wiki/Olive_(software))
51. [resvg](https://github.com/linebender/resvg)
52. [resvg changelog](https://github.com/linebender/resvg/blob/main/CHANGELOG.md)
53. [Linebender](https://github.com/linebender), [resvg's move to kurbo](https://github.com/RazrFalcon/resvg/commit/708d0fff2bf47939587e0d562085a65f6dbf794f)
54. [Inkscape 1.4 notes](https://inkscape.org/doc/release_notes/1.4/Inkscape_1.4.html), [command line](https://wiki.inkscape.org/wiki/Using_the_Command_Line)
55. [Graphite](https://github.com/GraphiteEditor/Graphite), [overview](https://www.blog.brightcoding.dev/2026/10/25/graphiteeditorgraphite-open-source-node-based-2d-graphics-engine-in-rust)
56. [harfrust](https://crates.io/crates/harfrust)
57. [parley](https://docs.rs/crate/parley/latest)
58. [fontations](https://github.com/googlefonts/fontations)
59. [FontForge](https://en.wikipedia.org/wiki/FontForge)
60. [clack](https://github.com/prokopyl/clack), [clack-host](https://crates.io/crates/clack-host)
61. [livi](https://crates.io/crates/livi)
62. [VST3 under MIT](https://librearts.org/2025/11/steinberg-relicenses-vst3-and-asio/), [Steinberg press release](https://ocl-steinberg-live.steinberg.net/_storage/asset/819253/storage/master/Press%20Release%20-%202025-10-29%20-%20VST%203.8%20-%20EN.pdf)
63. [rustysynth](https://crates.io/crates/rustysynth)
64. [FluidSynth releases](https://github.com/FluidSynth/fluidsynth/releases), [Wikipedia](https://en.wikipedia.org/wiki/FluidSynth)
65. [Rubber Band](https://github.com/breakfastquay/rubberband)
66. [Ardour news](https://ardour.org/whatsnew.html), [Wikipedia](https://en.wikipedia.org/wiki/Ardour_(software))
67. [LMMS 1.3.0-alpha.2](https://newreleases.io/project/github/LMMS/lmms/release/v1.3.0-alpha.2)
68. [Audacity 4.0](https://phoronix.com/news/Audacity-4.0-Released)
69. [typst crate](https://crates.io/crates/typst)
70. [Typst CLI files (mirror)](https://sourceforge.net/projects/typst.mirror/files/v0.14.2)
71. [pandoc releases](https://github.com/jgm/pandoc/releases), [3.9 sizes (mirror)](https://sourceforge.net/projects/pandoc.mirror/files/3.9)
72. [LibreOffice 26.8.3 listing](https://www.majorgeeks.com/files/details/libreoffice_productivity_suite.html), [Collabora Online](https://en.wikipedia.org/wiki/Collabora_Online)
73. [tiled crate](https://crates.io/crates/tiled)
74. [Tiled repo](https://github.com/mapeditor/tiled)
75. [Tiled 1.12](https://thorbjorn.itch.io/tiled/devlog/1459206/tiled-112-released)
76. [LDtk](https://github.com/deepnight/ldtk)
77. [TrenchBroom](https://github.com/TrenchBroom/TrenchBroom), [winget listing](https://www.wingetgui.com/apps/TrenchBroom-TrenchBroom)
78. [Aseprite FAQ](https://aseprite.org/faq/)
79. [asefile](https://crates.io/crates/asefile)
80. [libvips](https://www.libvips.org/)
81. [Spine editor licence](http://en.esotericsoftware.com/spine-editor-license)
82. [Inochi Creator](https://store.steampowered.com/app/2108550/Inochi_Creator/), [inox2d](https://github.com/Inochi2D/inox2d)
83. [gitoxide](https://github.com/GitoxideLabs/gitoxide), [push check](https://github.com/wyrd-company/beholder/issues/29)
84. [egui-snarl](https://crates.io/crates/egui-snarl)

## GPU brush engines (checked 2026-11-30)
Owner wants GPU brushes, so libmypaint (CPU) is out. Checked on GitHub: licence, size, age, crate layout, READMEs. **Nothing was built or tried.**

**Pick: Kiln's own GPU brush in wgpu**, using ProCraft's brush shaders as a reference (MIT or Apache: keep the notice for anything copied).

| Project | Licence | Facts | Verdict |
|---|---|---|---|
| [ProCraft](https://github.com/artcraft-android/procraft) | MIT/Apache | wgpu 30 (same as Kiln). `gpu` crate has `stamp.wgsl`, `smudge.wgsl`. About 1,200 stars, beta 0.0.8, repo since 2026-10-23, nearly all one author. `engine` + `gpu` (about 4.8 MB of source) hold its own document, layers and canvas | Reference and small borrowings. Not as a dependency. **Not its stock brushes**: they are modelled on familiar default brushes with each value moved 1 to 3% |
| [Capy Canvas](https://github.com/capyatelier/capycanvas) | MIT/Apache, names reserved | wgpu 30, wet paint on the GPU. Since 2026-09-07, 75 stars, one main author. Brush code tied to its own large layer and render crates | Reference for wet mixing |
| [wetpaint](https://github.com/bgyss/wetpaint) | MIT/Apache | Wet media simulation. 6 commits, quiet since 2026-11-10 | No |
| [Ciallo](https://github.com/ShenCiao/Ciallo) | **AGPL** | GPU stroke research. Its tutorial repo has no licence | No code. Read the paper for ideas |
| darkly, Lapiz, onepaint | AGPL / GPL (from search results) | | No |

All the permissive ones are weeks or months old, so where their code came from cannot be fully checked.

**Test plan:** one stamp brush (pressure, tip, grain) drawn on the GPU into a stroke texture over the canvas; on pen lift, read back only the touched rectangle into `PixBuf`, so layers, undo and saving stay as they are. Owner compares the feel and speed with today's brush. Smudge comes second.
