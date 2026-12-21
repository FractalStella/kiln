# gfx3d (src/gfx/gfx3d)
Shared 3D engine pieces, generic over what is drawn. Clients: Model, Level, Animate (scene3d), Pose, Rooms (+plan render), shader preview, texgen cube, Forge stage overlays.
- camera.rs: `Cam` (orbit/ortho/fly/look-through, project, ray, pixel_scale, `orbit_about`, `from_orbit_array`) and `Pinhole` (eye/fwd/right/up/f with `look`, `orbit`, `view`, `ray`; `mirror` = Rooms handedness). rooms::Cam is an alias of Pinhole.
- gizmo.rs: translate/rotate/scale handles, hit test, drag maths, drawing. GizmoMode lives in gfx3d.rs.
- target.rs: offscreen colour+depth registered with egui (shader preview).
- scene3d re-exports camera and gizmo, so old paths still work.
Tests: tests/unit/gfx/gfx3d/camera, tests/unit/modules/engine/gizmo_live.
Open (steps in docs/status/tasks.md): grid, view cube, picking and mesh upload still live in scene3d / Forge viewcube.rs; Pose and Rooms still rasterise on the CPU with their own input handling; cube and shader preview keep their own pipelines.
Target (owner, 2026-12-03): all 3D outside Forge's Godot game view runs on this engine, generic over what is drawn: camera, grid, gizmos, view cube, picking, mesh upload and render-to-texture. Model, Level and Animate share `modules/scene3d` (about 57k lines, the only wgpu 3D renderer). Forge's scene view is Godot on purpose (it must match the game); only its overlays use the shared camera and gizmo maths.
