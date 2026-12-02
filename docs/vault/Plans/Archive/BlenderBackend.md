# Blender as a backend for Model? (2026-11-30)

Research only. No code changed. **Not legal advice.** Other backends: [[Backends]]. Related: [[Plan3D]], [[ModelQA]].

## Short ranked summary
| Rank | Design | Verdict | Effort | Why |
|---|---|---|---|---|
| 1 | **2. Hybrid:** Kiln edits live, Blender does heavy one-shot jobs, optional | **Do** (prototype first) | M (L with sims) | Big new powers. Kiln stays small, fast and closed. |
| 2 | **1. Own core only** (today) | **Fallback** | none now | Safe and instant. Deep tools take forever. |
| 3 | **3. Blender owns the scene** | **No** | XL | Slow on big meshes, no headless sculpt, high GPL risk. |

- **Measured here:** 100k verts takes about 15 ms to edit and read back. With one Subdivision level, 179 ms. A frame is 16.7 ms.
- **Measured here:** headless sculpt brush check = False.
- **Fix now:** three `bpy` scripts are built into the closed binary (`build/formats.rs`, `pose.rs`).
- **Code deleted:** none if Blender stays optional.
- **First prototype:** headless normal-map bake.

How to read the claims:
- [n] = see [Sources](#sources). **(unverified)** = not confirmed today. "Measured" = timed on this PC. "Seen in code" = read in this repo.
- blender.org and docs.blender.org refused automated fetches. Licence wording comes from search quotes [5] and GitHub copies of Blender's docs [8][9].

## Licence basics (not legal advice)
- **GPL code inside Kiln** (linked, or `import bpy` in-process): treat Kiln as having to be GPL. **Do not.**
- **Separate program, command line or files:** the FSF says this *usually* means separate programs. The line is not always clear [4].
- **A rich, constant, two-way protocol** sharing internal data can still count as one program [4] **(exact FSF wording not re-read: gnu.org fetch failed)**.
- **Scripts that use `bpy`:** GPL-compatible if published [5][6].
- **Art made with Blender:** the user's. The GPL does not cover normal output [7].
- **If we host Blender ourselves:** ship its licence and offer its source. **If the user installs it or fetches the official build:** others distribute it.
- **Existing problem:** `TO_GLB` and `FROM_GLB` (`src/tabs/build/formats.rs`) and the script in `import_figure` (`src/tabs/pose.rs`) use `bpy` and are compiled into Kiln. Safer: separate readable `.py` files, GPL-3.0-or-later, loaded from disk.

---

# Detail

**Honest note:** I found no written record of the original choice in `Brain/Decisions.md` or `Brain/Why.md`. [[Plan3D]] says "not by embedding it: Blender is GPL and Kiln is closed source". Below is what holds up today.

## Short answer
- **For heavy one-shot jobs, Blender is a great fit.** Use it.
- **For live editing, it is a poor fit.** Sculpt brushes do not run headless. Big meshes are too slow per drag.
- **Recommended: design 2, with Blender optional.**

## The three designs side by side

| | 1. Own core (today) | 2. Hybrid | 3. Blender owns the scene |
|---|---|---|---|
| Live editing | Kiln, in process | Kiln, same as 1 | Every edit goes to Blender |
| Sculpt and paint | Kiln's, basic | Kiln's, same | Must stay in Kiln anyway |
| Cycles, baking, retopo, sims | Kiln's smaller versions or none | Blender when present | Blender |
| Works without Blender | Yes | Yes (those buttons ask for it) | **No** |
| Extra download | 0 | 0, or about 370 to 410 MB if wanted [10] | About 370 to 430 MB, required [2][10] |
| GPL risk | Low once scripts are split out | Low to medium | **High** |
| Offline | Yes | Yes, once Blender is there | Yes, once Blender is there |
| Windows | Ships today | Official Blender builds exist. Not tried | Same. Not tried |
| Headless GPU render | No Cycles | Cycles flag exists [12]. Not tested | Same |
| Effort | None now. Endless catching up. | M (L with sims) | XL |
| Code we could delete | None | None if optional | In theory much. In practice little. |

## Facts that decide it

### Speed (measured)
PC: 24 threads. Arch package of Blender 5.3.0. `-b --factory-startup`, `nice -n 19`. One run set, so read as rough.

| Test | Result |
|---|---|
| Start and quit | 1.2 s first time, then 0.43 to 0.51 s |
| Memory when idle | About 336 MB |
| Move vertices (whole position array), update, read mesh back: 10k verts | about 2 ms |
| Same, 100k verts | about 15 ms |
| Same, with one Subdivision level: 10k base | 33 ms |
| Same, 100k base | **179 ms** |
| glTF export: 10k / 100k | 75 / 102 ms |
| Smart UV, small sphere | 16 ms |
| Cycles on CPU, 12 threads, 640x360, 32 samples, one sphere | 0.84 s |
| `bpy.ops.sculpt.brush_stroke.poll()` headless | **False** |

- A 60 fps frame is **16.7 ms**.
- These times do **not** include sending data between programs or redrawing in Kiln.
- So at 100k verts the budget is already gone. With modifiers it is about 5 fps.
- **Not tested:** GPU rendering, Windows, bake time, a live pipe, real scenes.

### Sculpt and paint
- Sculpt strokes need a 3D View window. Headless fails the check [11]. My test agrees.
- A third-party report got it to run only with a live window, and results varied between runs [11] (one person's report).
- Texture paint strokes work through the same kind of window operator, so expect the same **(unverified)**.
- Operators in general depend on "context", return only finished/cancelled, and can fail without saying why [9].
- **So in design 3, Kiln must keep its own sculpt, paint and renderer.** Headless Blender gives no live viewport to show.

### GPU rendering headless
- `-b` needs no window. Cycles takes `--cycles-device CPU / CUDA / OPTIX / HIP / ONEAPI / METAL` after `--` [12].
- One cluster guide says some builds still try to reach a display [13]. Test it.
- EEVEE headless: **(unverified)**. It needs working graphics drivers. Plan on Cycles only.

### `bpy` module or separate program?
| | `bpy` Python module | Blender program as a subprocess |
|---|---|---|
| Size | 427.5 MB Linux, 356.3 MB Windows wheel [2] | About 388 MiB Linux, 406 MiB Windows zip (5.3.0) [10] |
| Also needs | Exactly Python 3.13 [2] | Nothing |
| Inside Kiln's process | Would link GPL into Kiln. **No.** | Never |
| Limits | One .blend per process, no reload, no crash log [8]. Not thread safe (old forum post) [14] | A crash only kills the worker |
| User's own Blender | Not used | Used |

**Pick the program.** `bpy` adds Python and removes nothing.

### Python API stability
- Blender 5.0 removed and changed Python APIs [15].
- LTS versions get two years: 4.5 until July 2027, 5.2 until July 2028 [16]. 5.3 is not LTS.
- So: **support 5.2 LTS first.** Check the version at start. Test each new LTS before allowing it.
- Linux distro Blender (like 5.3.0 here) will often differ from what we tested. Show the version in the error.

### Offline and Windows
- Both work offline once Blender is there.
- Official Windows builds exist (zip about 406 MiB, installer about 366 MiB for 5.3.0) [10].
- Kiln currently calls plain `blender` from PATH (seen in code). On Windows the installer usually does not add it **(unverified)**. Needs a "find Blender" setting.

## Design 1: keep Kiln's own Model core
- **Feasible:** yes, it is what ships.
- **GPL:** fine, once the three scripts are split out (see Licence basics).
- **Download:** nothing extra.
- **Existing code:** all stays. `src/tabs/build` is about **21,000 lines** including shaders. Level shares it.
- **Gain:** instant edits, one look, one undo, small app.
- **Lose:** deep tools take forever to match.
- **Can still improve** with xatlas, meshoptimizer, Manifold, OpenSubdiv, Embree, OIDN (see [[Backends]]).

## Design 2: hybrid (recommended)
**How it works**
- Kiln writes a job folder: scene file + `job.json`.
- Kiln runs `blender -b --factory-startup --python kiln_job.py -- <folder>`.
- Blender writes result files and progress lines. Kiln imports the result as **one undo step**.
- Start one process per job. 0.5 s start-up does not matter for jobs. No server to keep alive.

**Which jobs**
| Job | Fit | Catch |
|---|---|---|
| Cycles render | Very good | GPU setup differs per PC |
| Bake high to low (normal, AO) | Very good | Kiln also needs normal-map support to show and export it. [[Plan3D]] lists that as missing (may have changed) |
| Voxel / quad remesh (retopo) | Good | Operators need the right mode. Headless quad remesh is **(unverified)** [17] |
| Boolean | OK | Manifold is better for this: instant, no Blender |
| UV unwrap | OK | xatlas is better for this: instant, no Blender |
| Cloth, soft body, rigid sims | Good but harder | Result must come back as shape keys or a point cache |
| DAE / USD / Alembic / .blend | Already done | Move scripts out (see Licence basics) |

**The hard part: round trips.**
- glTF is triangles only, so quads get lost ([[Plan3D]]). Kiln-only data (collision, engine settings) would be lost too.
- Rule: send a copy. **Bring back only the thing asked for** (image, UVs, positions, new mesh).
- Remesh and retopo need a format that keeps quads (OBJ or PLY, or a small own format).
- Material and light look in Cycles will **not** match Kiln's view exactly.

**GPL**
- Separate process, files only, one-shot, worker script published as GPL: the lowest-risk shape [4][5].
- Kiln must stay fully useful without Blender.
- No Kiln code in the script. No script text inside the binary.

**Download:** first use the user's own Blender. Later maybe a "Get Blender" button that fetches the **official** pinned LTS from blender.org and checks its hash.

**Existing code**
- Optional Blender: **delete nothing.** Just stop growing the path tracer and sims.
- If Blender became **required** for rendering and sims, these could go:

| File | Lines |
|---|---|
| `pathtrace.rs` | 317 |
| `rendering.rs` + `render_image.rs` (parts also do non-path-traced output) | up to 392 |
| `physics.rs` + `simulate.rs` | 995 |
| **At most** | **about 1,700** |

- Keep: `voxel.rs` (used by brush, modifiers, nodes, sim), `csg.rs` (used by Level and live tools), `unwrap.rs` (live UV editor), `multires.rs` (live editing).

**Effort:** S to split out scripts + find Blender. M for worker + bake + render + retopo. L with sims.

## Design 3: Blender is the full backend
**How it would work:** a long-running Blender owns the scene. Kiln is only the screen. Every click is a message.

- **Feasible:** object-level and small mesh edits, yes. A "Blender-smooth" editor, no.
- **Live drag:** fine near 10k verts, marginal near 100k, bad with modifiers (table above). To hide this, Kiln would preview edits itself. That means **keeping a mesh core anyway**.
- **Sculpt and paint:** stay in Kiln. Then two copies of the mesh must be kept in step.
- **Undo in background mode:** may be limited **(unverified, test before anything)**.
- **Modal tools** (loop cut, knife, bevel drag) are built around Blender's window **(partly unverified)** [9]. Kiln would drive lower-level `bmesh` calls and keep its own tool code.
- **GPL:** Kiln would not work without Blender and would talk to it constantly about internal data. That is the risky end of "separate programs" [4]. **A lawyer is needed**, or the module goes GPL.
- **Download:** required.
- **Existing code, on paper** (line counts from `src/tabs/build`):

| Group | Lines |
|---|---|
| Mesh editing core and tools | 4,682 |
| Jobs: render, sims, remesh, multires, unwrap | 2,449 |
| Nodes, curves, text, constraints | 2,396 |
| Rig and weights | 1,090 |
| Sculpt and paint | 977 |
| UV | 639 |
| **Could "move to Blender"** | **about 12,200** |
| Stays: view, UI, input, data model | 5,191 |
| Stays: Level-only files | 1,752 |
| Stays: file formats | 1,025 |
| Stays: shaders, render folder, `build.rs` | about 1,300 |

- **In practice, much less goes.** Level uses the same scene and mesh code. Animate uses the same scene. Sculpt and paint must stay. A new bridge, mirror and error layer would add many thousands of lines.
- **Also:** saved `.kmodel` files need a migration or two engines.
- **Effort:** XL. **Verdict: No.**

## What to prototype first (small, throwaway)
1. **Bake job.** Kiln mesh high + low, headless Cycles bake, normal map comes back.
   - Pass: right result on Linux **and** Windows, CPU **and** GPU, with progress and Cancel.
2. **Retopo job.** Quad remesh. Pass: quads survive the trip back, one undo step.
3. **Render job.** Same camera, same sun. Compare with Kiln's own render.
- Pin 5.2 LTS. Run each job 20 times. Kill Blender mid-job once.
- If 1 fails on a normal Windows PC, stop and keep design 1.
- **Do not** prototype a live bridge. The numbers above already answer it.

## Sources
Checked 2026-11-30. Numbers match [[Backends]], so there are gaps.

- **[2]** [bpy on PyPI](https://pypi.org/project/bpy/) (page also lists newer 5.2.x/4.5.x uploads)
- **[4]** [GNU GPL FAQ](https://www.gnu.org/licenses/gpl-faq.html) (quoted via search)
- **[5]** [Blender licence page](https://www.blender.org/about/license/) and [Blender FAQ](https://www.blender.org/support/faq/) (quoted via search; direct fetch refused)
- **[6]** [Blender extension licences](https://docs.blender.org/manual/en/latest/advanced/extensions/licenses.html)
- **[7]** [Blender GPL for artists, archived](https://archive.blender.org/www/education-help/faq/gpl-for-artists/index.html)
- **[8]** [bpy module limits (source file)](https://raw.githubusercontent.com/blender/blender/main/doc/python_api/rst/info_advanced_blender_as_bpy.rst)
- **[9]** [Operator gotchas (source file)](https://raw.githubusercontent.com/blender/blender/main/doc/python_api/rst/info_gotchas_operators.rst)
- **[10]** Blender mirror: [5.3](https://mirror.blender.org/release/Blender5.3/), [5.2](https://mirror.blender.org/release/Blender5.2/)
- **[11]** [Blender bug 73321](https://projects.blender.org/blender/blender/issues/73321), [headless sculpt report](https://github.com/luxuride-pi-extensions/pi-blender/pull/94)
- **[12]** [blender man page](https://manpages.debian.org/testing/blender-data/blender.1.en.html)
- **[13]** [Cluster guide, command line rendering](https://hpcdocs.hpc.arizona.edu/running_jobs/visualization/blender/command_line_rendering/)
- **[14]** [Thread safety forum thread](https://devtalk.blender.org/t/thread-safety-with-bpy-api/16468)
- **[15]** [Blender 5.0 Python API changes](https://developer.blender.org/docs/release_notes/5.0/python_api/)
- **[16]** [Blender releases](https://www.blender.org/download/releases/), [5.2 LTS milestone](https://projects.blender.org/blender/blender/milestone/33)
- **[17]** [Headless pipeline notes](https://github.com/mandymozart/osct/issues/256), [retopology overview](https://voyager.so/blog/ai-retopology) (weak sources)
