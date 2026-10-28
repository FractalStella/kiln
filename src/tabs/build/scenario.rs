//! Scripted editing session for headless tests (`KILN_SCENARIO=1`). Env: KILN_PSX=1 PSX look, KILN_STRESS=n adds n extra meshes,
//! KILN_MODE=vertex|edge|face|object picks the final edit mode, KILN_EXPORT=<path.glb> writes the GLB.
use super::*;

impl BuildTab {
    pub(super) fn scenario(&mut self, cx: &mut TabCtx) {
        let handle = self.handle.clone(); let mut g = handle.write().unwrap(); let scene: &mut BuildScene = &mut g;
        self.ensure_defaults(scene, cx); let m = self.active_mat; let t0 = Instant::now();
        let at = |x: f32, z: f32| ops::Place { x, y: 0.0, z, rot_y: 0.0, snap: true };
        // a lit room with furniture
        ops::add_block(scene, &mut self.sel, Vec3::new(-6.0, 0.0, -6.0), Vec3::new(6.0, 3.5, 6.0), true, m);
        for (k, x, z) in [("stairs", 3.5, -3.5), ("pillar", -4.0, -4.0), ("pillar", 4.0, 4.0), ("rock", -3.0, 3.0), ("tree", 2.0, 2.5), ("leafytree", -2.0, -2.0), ("grasspatch", 0.0, 3.5), ("flowers", 1.0, 3.0), ("fern", -1.0, 3.5), ("torus", 0.0, -3.5), ("humanoid", 0.0, 0.0)] {
            let mut pl = at(x, z); if k == "torus" { pl.y = 1.2; } ops::add_primitive(scene, &mut self.sel, cx.shared, k, &pl, m); }
        ops::add_entity(scene, &mut self.sel, "omni", &ops::Place { x: 0.0, y: 0.8, z: 0.0, rot_y: 0.0, snap: false });
        ops::add_entity(scene, &mut self.sel, "spot", &ops::Place { x: -3.0, y: 1.0, z: 3.0, rot_y: 0.0, snap: false });
        ops::add_entity(scene, &mut self.sel, "spawn", &at(-4.5, 4.5));
        let cam = ops::add_camera(scene, &mut self.sel, Vec3::new(4.0, 0.0, 4.0), Vec3::new(-0.3, 0.6, 0.0)); let _ = cam;
        let b1 = ops::add_bone(scene, &mut self.sel, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 1.0, 0.0), None); ops::add_bone(scene, &mut self.sel, Vec3::new(5.0, 1.0, 0.0), Vec3::new(5.4, 1.8, 0.0), Some(b1));
        // vertex colour on the floor block + bake light
        let floor = scene.objects.iter().find(|o| o.name == "Floor").map(|o| o.id).unwrap();
        self.sel.set_objs(vec![floor], scene); ops::bake_light(scene, &self.sel, true).ok();
        // edit the stairs: select a face, extrude, inset, loop cut
        let st = scene.objects.iter().find(|o| o.name.starts_with("Stairs")).map(|o| o.id).unwrap();
        self.sel.set_objs(vec![st], scene); ops::set_mode(scene, &mut self.sel, Mode::Face).unwrap();
        self.sel.faces.insert(0); ops::extrude(scene, &mut self.sel, 0.5).unwrap(); ops::inset(scene, &mut self.sel, 0.3).unwrap();
        let n0 = scene.obj(st).unwrap().mesh.faces.len();
        self.commit(scene, "scenario edits");
        // undo / redo round trip
        let before = scene.obj(st).unwrap().mesh.faces.len(); self.do_undo(scene); let u = scene.obj(st).map(|o| o.mesh.faces.len()); self.do_redo(scene); assert_eq!(scene.obj(st).unwrap().mesh.faces.len(), before, "redo restores"); println!("scenario: undo/redo ok (faces {before}, after undo {u:?})");
        // GPU picking + box select on a cube (no frame needed)
        let cube = scene.add_mesh_object("PickCube", emesh::make_box(2.0, 2.0, 2.0)); scene.obj_mut(cube).unwrap().pos = [0.0, 8.0, 0.0];
        let mut c = Cam::default(); c.target = Vec3::new(0.0, 8.0, 0.0); c.dist = 8.0; c.yaw = 0.0; c.pitch = 0.0; let px = (800u32, 600u32);
        let all = self.r.box_select(scene, cube, &c, px, [0.0, 0.0, 800.0, 600.0]); println!("scenario: box_select all -> {}/8 verts", all.iter().filter(|b| **b).count()); assert_eq!(all.iter().filter(|b| **b).count(), 8);
        let none = self.r.box_select(scene, cube, &c, px, [0.0, 0.0, 10.0, 10.0]); assert_eq!(none.iter().filter(|b| **b).count(), 0);
        let (p0, _, _) = c.project(Vec3::new(1.0, 9.0, 1.0), Vec2::new(800.0, 600.0)); let hit = self.r.pick_element(scene, cube, render::PickKind::Vert, &c, px, p0 + Vec2::new(2.0, 1.0), 12.0, true);
        println!("scenario: pick vertex near projected corner -> {hit:?}"); assert!(hit.is_some());
        scene.delete_objects(&[cube].into());
        let tris = scene.tri_count(); println!("scenario: scene has {} objects, {} tris, stairs faces {n0}, built in {:?}", scene.objects.len(), tris, t0.elapsed());
        // optional stress scene
        if let Some(n) = std::env::var("KILN_STRESS").ok().and_then(|v| v.parse::<usize>().ok()) {
            let t = Instant::now(); let side = (n as f32).sqrt().ceil() as usize;
            for i in 0..n { let id = scene.add_mesh_object("S", emesh::make_cylinder(0.4, 1.0 + (i % 5) as f32 * 0.3, 8, true, true, None)); let o = scene.obj_mut(id).unwrap(); o.pos = [(i % side) as f32 * 1.2 - side as f32 * 0.6, 0.5, (i / side) as f32 * 1.2 - 40.0]; for f in o.mesh_mut().faces.iter_mut() { f.m = m; } }
            println!("scenario: stress added {n} objects in {:?}", t.elapsed());
        }
        if let Ok(p) = std::env::var("KILN_EXPORT") { let t = Instant::now(); let b = glb::export_glb(scene, cx.shared).unwrap(); std::fs::write(&p, &b).unwrap(); println!("scenario: exported {} ({} KB) in {:?}", p, b.len() / 1024, t.elapsed()); }
        // final view
        self.view.psx = std::env::var("KILN_PSX").is_ok(); self.view.game = std::env::var("KILN_GAME").is_ok();
        let mode = std::env::var("KILN_MODE").unwrap_or("face".into());
        self.sel.set_objs(vec![st], scene);
        match mode.as_str() { "object" => { self.sel.set_objs(vec![st, floor], scene); } "vertex" => { ops::set_mode(scene, &mut self.sel, Mode::Face).ok(); self.sel.faces = [0, 1, 2].into(); self.set_mode(scene, Mode::Vertex); }
            "edge" => { ops::set_mode(scene, &mut self.sel, Mode::Edge).ok(); let e = emesh::EdgeTable::build(&scene.obj(st).unwrap().mesh); self.sel.edges = e.edges.iter().take(6).copied().collect(); }
            _ => { ops::set_mode(scene, &mut self.sel, Mode::Face).ok(); self.sel.faces = (0..4).collect(); } }
        self.sel.touch();
        self.cam.target = Vec3::new(0.0, 1.0, 0.0); self.cam.yaw = 0.7; self.cam.pitch = 0.62; self.cam.dist = 17.0; self.cam.view = ViewName::Persp;
        scene.touch(); self.commit(scene, "scenario done");
    }
}
