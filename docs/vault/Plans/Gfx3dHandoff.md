# gfx3d handoff (2026-12-03)
Task: all Kiln 3D on one shared engine in src/gfx/gfx3d (see docs/vault/Plans/Unify.md, Modules/Gfx3d.md, Plans/Gaps.md "gfx3d leftovers").

## Done (local commits on master, a2f9f2e0..5ec20a2a range, not pushed)
- camera.rs + gizmo.rs + GizmoMode moved from scene3d to gfx3d (scene3d re-exports).
- Cam::orbit_about, Cam::from_orbit_array, Pinhole (look/orbit/view/ray, mirror flag). rooms::Cam = Pinhole alias; Rooms, Pose cam_of, rooms/plan.rs use it.
- shader preview + texgen cube use Cam; shader preview uses gfx3d::target::Target.
- Forge stage nav.rs + gizmo_live::project use Cam.
- Unit tests added (tests/unit/gfx/gfx3d/camera, tests/unit/modules/engine/gizmo_live) but NEVER RUN.

## Not done
1. Run tests: `tools/test.sh quick` (build was blocked by other sessions' lang/ide + ide_ui.rs edits; check first with tools/check.sh).
2. Move grid, view cube (scene3d + engine/stage/viewcube.rs), picking (scene3d/picker.rs, bvh.rs), mesh upload into gfx3d.
3. Pose (src/modules/pose.rs ~lines 760-1010) and Rooms (rooms.rs ~1979-2008) orbit/pan/zoom input are still inline; make them call Cam (note rooms yaw convention: eye = c + (sin y cos p, sin p, -cos y cos p)*r, mirrored basis).
4. Pose/Rooms painter grid + gizmo drawing -> gfx3d::gizmo.
5. shader preview (modules/shaders/preview.rs) and texgen cube (gfx/texgen/cube.rs, ray-march shader) still build their own pipelines; world/preview.rs already uses scene3d Cam.
6. Screenshots: screenshot_every_module with KILN_SHOTS=dir KILN_SHOT_TABS=model,level,pose,rooms,shaders; compare before/after. Then ./install.sh.
Rules: no code comments, tests in tests/unit, log in Brain/Log/2026-12.md, update Unify.md/Now.md/Modules notes, commit only own files, never launch GUI, no push.
