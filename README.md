# Kiln (native) — Rust + wgpu + egui

GPU-native rewrite of Kiln. `./install.sh` builds a release binary and installs `kiln-native`.

**RIG 2D (done):** open `.clip` / `.psd` / `.psb` / `.png` / `.jpg` (or drop on the window) — layers, groups, masks, clipping layers and 20 blend modes all composite on the GPU.
Tools (Q select, B bone, M mesh, O pivot), SETUP vs ANIMATE (Tab), bones + auto-weight skinning, grid-mesh deform keys, 21 procedural effects
(jiggle, wind, liquid, boil, flutter, …), timeline with draggable keys + easing, undo/redo, `.kiln` project save/open (Ctrl+S / Ctrl+O),
export `.glb` (skeleton, skinned meshes, effects baked to blend shapes, clips — verified to import in Godot 4), sprite sheet + Godot SpriteFrames `.tres`, PNG frames.

**Not ported yet from the web Kiln:** 3D Build, Paint, Generate, Patterns, Shaders, Anim nodes, World, 3D Animate, Dialogue, Music, Library.

Testing: `kiln-rs --probe file` (import stats), `kiln-rs --shot in out.png` (headless render), `kiln-rs file --auto-shot out.png` (GUI screenshot; `KILN_SCENARIO=1` runs a scripted rig session, `KILN_EXPORT_DIR=dir` also writes exports).
