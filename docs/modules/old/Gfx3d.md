# gfx3d (src/gfx/gfx3d)
Shared 3D engine pieces, generic over what is drawn. Clients: Model, Level, Animate (scene3d), shader preview, texgen cube, Forge stage overlays.
- camera.rs: `Cam` (orbit/ortho/fly/look-through, project, ray, pixel_scale, `orbit_about`, `from_orbit_array`).
- gizmo.rs: translate/rotate/scale handles, hit test, drag maths, drawing. GizmoMode lives in gfx3d.rs.
- pick.rs: rays against triangles, planes and lines, `MeshBvh`, and `Picker`, which finds what a ray meets in any scene that implements `Bodies` (scene3d/picker.rs does for Model and Level).
- transform.rs: numbers and sums typed while something moves, falloff shapes and reach, axes from a direction, part of a change.
- mesh.rs + mesh/: the new Model's mesh (nothing in the app uses it yet). Points, edges, faces; layers with a role that fixes where they sit and how they mix; neighbours, loops and rings; normals and triangles. Tools never edit the lists: they write a `Draft` that says which pieces go, which come and what from, and `finish` carries every layer along. `Mesh::faults` must be empty after every tool (tests).
- render.rs + render/: the renderer. It draws a `Frame` of anything that implements `render::Scene` (surfaces, materials, lamps, fog, helper lines, the edited mesh as `Cages`) and asks for something large only when its key changed. materials.rs, surfaces.rs (with skins), cage.rs (points, edges, faces: drawn and picked), custom.rs (project shaders, animated textures, outlines, picking whole things), paint.rs (dabs on a texture), frame.rs (one picture, the grid too). scene3d/render.rs says what a `BuildScene` holds.
- view.rs: what a view shows (`ViewOpts`) and its menu rows. environment.rs: sky, sun, fog, lamps. lines.rs: helper lines and boxes.
- target.rs: offscreen colour+depth registered with egui (shader preview).
- scene3d re-exports camera, gizmo, environment, lines and view, so old paths still work.
Tests: tests/unit/gfx/gfx3d, tests/unit/modules/engine/gizmo_live.
Open (steps in docs/status/tasks.md): the view cube still lives in Forge's viewcube.rs; cube and shader preview keep their own pipelines.
Target (owner, 2026-12-03): all 3D outside Forge's Godot game view runs on this engine, generic over what is drawn: camera, grid, gizmos, view cube, picking, mesh upload and render-to-texture. Model, Level and Animate share `modules/scene3d` (about 57k lines). Forge's scene view is Godot on purpose (it must match the game); only its overlays use the shared camera and gizmo maths.
