# Clunk audit: why the Engine feels heavy, and what makes it a real Godot/Unity alternative (2026-11-24)

Desktop, installed build of branch `engine` @ 7dcb9fa. Tags: **[measured]** run windowless with tools/engine_harness.py, **[code]** read in source, **[infer]** reasoned, not measured.

## Status 2026-11-24 night
Done: P0-1 (READY 2 version check + install.sh warning), P1-4 (2 ms round trip), P1-5a (async readback: 1080p 21 -> 49 fps), P1-8 (view repaint is already adaptive 16/120 ms). Open: P1-5b/c (buffer reuse, shared image), P1-6 resize, P1-7 idle flag, P1-9 request ids (needs engine rebuild). P0-2 failure toasts are done (play errors, host crashes and game exits raise toasts).

## 0. The "Starting game" hang (FIXED)
Cause **[measured]**: the engine binary on this machine (godot-src, built 2026-11-23 14:00) was compiled from an OLD `kiln_host.cpp` without the game-frame capture. `engine-patch/kiln/kiln_host.cpp` in the repo had it, the binary did not, so `<shm>.game` was never created and the Game pane waited forever. Every other engine feature worked, which hid it.
Fix: copied the repo patch into godot-src, `scons` (13 s incremental), reinstalled. Game frame now 60 fps, Scene frame 60 fps.
Guard added: after 8 s without a frame the Game pane says the engine is out of date or the scene failed, instead of "Starting" forever.
Root problem still open: nothing ties the engine binary to the Kiln source. See P0-1.

## P0: trust and first minutes
1. **Engine/Kiln version lock [code].** install.sh copies whatever godot-src has. Add a protocol version the host prints on READY (`\x01KILN READY <n>`) and Kiln checks it; install.sh diffs `engine-patch/kiln` against godot-src and refuses/rebuilds when stale. Ship the engine as a pinned artifact, not a side directory.
2. **Every failure must be visible [code].** Play errors, scene load failures and engine stderr go to the Output panel only if it is open. A failed Play, a crashed host (3 silent restarts) or a missing frame should raise a toast with the first error line and a "Show Output" button.
3. **Hand-testing debt [gaps].** Gaps.md: the Handtest list is entirely unticked. The clunk the owner feels is exactly what static review cannot find. Do one 30-minute pass with a real mouse and write down every stall.

## P1: latency and smoothness (the "clunky" feel)
4. **API round trip is one engine frame [measured].** 17 consecutive calls: `open` 6 ms, everything else 15-17 ms. Each call waits for the next 60 Hz iteration. A gizmo drag that sends one call per egui frame is therefore capped and laggy, and two calls in a row cost 33 ms. Fix: process commands more than once per frame (drain stdin before AND after `Main::iteration`), and coalesce drag deltas client-side (send latest only).
5. **Frame transport is a GPU stall [code/infer].** `capture()` does `Viewport::get_texture()->get_image()` every frame: a synchronous GPU readback, then `memcpy` to shm, then Kiln allocates a fresh `Vec` (3.7 MB at 720p), copies into a `ColorImage` (another copy), uploads to egui. With Game and Scene both live that is about 4 full-frame copies per tick plus 2 GPU syncs. Options in order of payoff: (a) double-buffer the readback with async `texture_get_data` (one frame of latency, no stall); (b) reuse buffers, skip the `ColorImage` copy (write straight into the texture); (c) long term: share the Vulkan image with the egui wgpu/glow context (dmabuf) and delete the copy entirely.
6. **Resize is debounced 250 ms then rebuilds the viewport [code].** Dragging a panel edge shows a stretched stale image for a quarter second. Keep rendering at the old size, scale on the GPU, switch when the new frame arrives.
7. **Idle rate [code].** Host drops to 100 ms steps and captures every 10th idle tick (about 1 s) after `g_settle` runs out. Any edit that does not wake it properly (property change from another panel, animation tick, particle preview) looks frozen. Make "needs frame" an explicit flag set by every mutating API, not a counter.
8. **Constant repaint [code].** `ctx.request_repaint_after(16 ms)` in the pane keeps Kiln at 60 fps on every idle second; fine on desktop, bad for the laptop requirement. Repaint only on new frame or input.
9. **Process boundary protocol is text on stdin/stdout [code].** JSON strings per call, replies matched by FIFO order. One lost or extra reply (a script error, as seen in the harness log when a call gets bad args) shifts every later reply onto the wrong caller. Add request ids.

## P1: scene editing feel (what Unity/Godot users test in the first hour)
10. Undo/redo must be one global timeline across scene, inspector, script and asset operations; today scene undo and play-undo are separate and scripts undo only inside the text editor.
11. Inspector: scrub-drag on numbers, vector fields with per-axis reset, colour picker with eyedropper, resource slots that accept drag from Library, multi-edit of several selected parts. Verify each with a real mouse.
12. Hierarchy: drag to reparent with drop-line preview, rename on F2, filter box, per-row visibility/lock toggles, prefab (scene instance) badge that opens the source on click.
13. Viewport: the parity matrix in [[EngineAudit]] (RMB fly, Alt-orbit, Q/W/E/R/T, snap, local/global, pivot, frame selected, multi-viewport). Re-test after any shortcut change; it was the first audit's loudest finding.
14. Play loop: Play must start in under 1 s for a small scene [measured: `play` call 15 ms, scene load in engine is fast], keep editor state, and surface runtime errors with click-to-jump to the script line.

## P2: what would make it a better engine, not a re-skin
15. **One-click everything.** New project to running game in under a minute with no engine, SDK or template choice. Export to Linux/Windows/Web/Android with a single Build button and a size/time estimate (Fire exists; verify it end to end once).
16. **Live edit while playing that keeps changes** ("Keep these changes") plus hot-reload of Ember/GDScript and assets. Game view runtime edit exists; persistence of the edit back to the scene does not.
17. **Asset pipeline that just works:** drag any glTF/FBX/PNG/WAV into Library, get sane import defaults, thumbnails, re-import on file change, find-uses. Partly built (import settings, find uses). Needs a stress test with real packs.
18. **Built-in collaboration/versioning** (git exists; scene files need a merge-friendly text diff and a visual diff of scenes). This is where both engines are weak.
19. **Performance honesty:** profiler, frame graph, draw-call/memory view, and budgets per scene (profiler exists; wire it to Play).
20. **Docs inside the tool:** hover docs on every Trait/property, searchable command palette (Ctrl+K) covering every Stage command, first-run guided project (not genre templates, per the direction change).

## Suggested order
A. P0-1,2 (version lock, visible errors): a day, removes the class of bug that just bit.
B. P1-4,5,7,8 (command latency, async readback, idle flag, repaint): the biggest "feel" win, about two days, all in `kiln_host.cpp` and `game_view.rs`/`view.rs`.
C. Hand-test pass (P0-3), fix what it finds, then P1-10..13.
D. P2 items after the core loop feels instant.
