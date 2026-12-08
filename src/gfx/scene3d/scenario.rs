use super::*;

impl BuildTab {
    pub(super) fn scenario(&mut self, cx: &mut TabCtx) {
        let handle = self.handle.clone();
        let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
        let scene: &mut BuildScene = &mut g;
        self.ensure_defaults(scene, cx);
        let m = self.active_mat;
        let t0 = Instant::now();
        let at = |x: f32, z: f32| ops::Place { x, y: 0.0, z, rot_y: 0.0, snap: true };
        ops::add_block(scene, &mut self.sel, Vec3::new(-6.0, 0.0, -6.0), Vec3::new(6.0, 3.5, 6.0), true, m, 0.25, true);
        for (k, x, z) in [
            ("stairs", 3.5, -3.5),
            ("pillar", -4.0, -4.0),
            ("pillar", 4.0, 4.0),
            ("rock", -3.0, 3.0),
            ("tree", 2.0, 2.5),
            ("leafytree", -2.0, -2.0),
            ("grasspatch", 0.0, 3.5),
            ("flowers", 1.0, 3.0),
            ("fern", -1.0, 3.5),
            ("torus", 0.0, -3.5),
            ("humanoid", 0.0, 0.0),
        ] {
            let mut pl = at(x, z);
            if k == "torus" {
                pl.y = 1.2;
            }
            ops::add_primitive(scene, &mut self.sel, cx.shared, k, &pl, m);
        }
        ops::add_entity(scene, &mut self.sel, "omni", &ops::Place { x: 0.0, y: 0.8, z: 0.0, rot_y: 0.0, snap: false });
        ops::add_entity(scene, &mut self.sel, "spot", &ops::Place { x: -3.0, y: 1.0, z: 3.0, rot_y: 0.0, snap: false });
        ops::add_entity(scene, &mut self.sel, "spawn", &at(-4.5, 4.5));
        let cam = ops::add_camera(scene, &mut self.sel, Vec3::new(4.0, 0.0, 4.0), Vec3::new(-0.3, 0.6, 0.0));
        let _ = cam;
        let b1 = ops::add_bone(scene, &mut self.sel, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 1.0, 0.0), None);
        ops::add_bone(scene, &mut self.sel, Vec3::new(5.0, 1.0, 0.0), Vec3::new(5.4, 1.8, 0.0), Some(b1));
        let Some(floor) = scene.objects.iter().find(|o| o.name == "Floor" || o.name == "Cube").map(|o| o.id) else { return };
        self.sel.set_objs(vec![floor], scene);
        ops::bake_light(scene, &self.sel, true).ok();
        let Some(st) = scene.objects.iter().find(|o| o.name.starts_with("Stairs")).map(|o| o.id) else { return };
        self.sel.set_objs(vec![st], scene);
        ops::set_mode(scene, &mut self.sel, Mode::Face).unwrap();
        self.sel.faces.insert(0);
        ops::extrude(scene, &mut self.sel, 0.5).unwrap();
        ops::inset(scene, &mut self.sel, 0.3).unwrap();
        let n0 = scene.obj(st).unwrap().mesh.faces.len();
        self.commit(scene, "scenario edits");
        let before = scene.obj(st).unwrap().mesh.faces.len();
        self.do_undo(scene);
        let u = scene.obj(st).map(|o| o.mesh.faces.len());
        self.do_redo(scene);
        assert_eq!(scene.obj(st).unwrap().mesh.faces.len(), before, "redo restores");
        println!("scenario: undo/redo ok (faces {before}, after undo {u:?})");
        let cube = scene.add_mesh_object("PickCube", emesh::make_box(2.0, 2.0, 2.0));
        scene.obj_mut(cube).unwrap().pos = [0.0, 8.0, 0.0];
        let mut c = Cam::default();
        c.target = Vec3::new(0.0, 8.0, 0.0);
        c.dist = 8.0;
        c.yaw = 0.0;
        c.pitch = 0.0;
        let px = (800u32, 600u32);
        let all = self.r.box_select(scene, cube, &c, px, [0.0, 0.0, 800.0, 600.0]);
        println!("scenario: box_select all -> {}/8 verts", all.iter().filter(|b| **b).count());
        assert_eq!(all.iter().filter(|b| **b).count(), 8);
        let none = self.r.box_select(scene, cube, &c, px, [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(none.iter().filter(|b| **b).count(), 0);
        let (p0, _, _) = c.project(Vec3::new(1.0, 9.0, 1.0), Vec2::new(800.0, 600.0));
        let hit = self.r.pick_element(scene, cube, render::PickKind::Vert, &c, px, p0 + Vec2::new(2.0, 1.0), 12.0, true);
        println!("scenario: pick vertex near projected corner -> {hit:?}");
        assert!(hit.is_some());
        scene.delete_objects(&[cube].into());
        let tris = scene.tri_count();
        println!("scenario: scene has {} objects, {} tris, stairs faces {n0}, built in {:?}", scene.objects.len(), tris, t0.elapsed());
        {
            let bytes = glb::export_glb(scene, cx.shared).unwrap();
            let (mut s2, mut sh2) = (BuildScene::default(), Shared::default());
            let (rep, _) = import::import_into(&mut s2, &mut sh2, &bytes, None, "rt").unwrap();
            println!("scenario: GLB round trip import -> {}", rep.summary());
            assert_eq!(rep.objects, scene.objects.len());
            assert!(rep.tris > 100);
            let bx = scene.add_mesh_object("BevelBox", emesh::make_box(1.0, 1.0, 1.0));
            self.sel.set_objs(vec![bx], scene);
            ops::set_mode(scene, &mut self.sel, Mode::Object).ok();
            ops::bevel(scene, &mut self.sel, 0.1).unwrap();
            let nf = scene.obj(bx).unwrap().mesh.faces.len();
            println!("scenario: bevel box -> {nf} faces");
            assert_eq!(nf, 6 + 12 + 8);
            let (mat, tex) = modelpaint::make_paintable(scene, cx.shared, &[bx], 64, "skin").unwrap();
            let t0 = cx.shared.texture(tex).unwrap().clone();
            assert_eq!(scene.mat(mat).unwrap().tex, Some(tex));
            self.r.paint_begin(&t0);
            self.paint_color = [1.0, 0.0, 0.0];
            self.r.paint_apply(&[modelpaint::Dab::brush(10.5, 10.5, 3.0, 1.0, false)], [1.0, 0.0, 0.0], false);
            let (id, w, _h, px) = self.r.paint_end().unwrap();
            assert_eq!(id, tex);
            let at = |x: usize, y: usize| {
                let i = (y * w as usize + x) * 4;
                [px[i], px[i + 1], px[i + 2], px[i + 3]]
            };
            assert_eq!(at(10, 10), [255, 0, 0, 255]);
            assert_eq!(at(9, 11), [255, 0, 0, 255]);
            assert_eq!(at(20, 20), [0xc9, 0xc1, 0xae, 255]);
            println!("scenario: GPU paint dab ok (texel 10,10 = red, outside untouched)");
            cx.shared.update_texture(tex, 64, 64, px);
            self.r.paint_begin(&cx.shared.texture(tex).unwrap().clone());
            self.r.paint_apply(&[modelpaint::Dab::brush(10.5, 10.5, 1.0, 1.0, false)], [0.0; 3], true);
            let (_, _, _, px2) = self.r.paint_end().unwrap();
            assert_eq!(px2[(10 * 64 + 10) * 4 + 3], 0, "erase clears alpha");
            scene.delete_objects(&[bx].into());
            if crate::dev_env("KILN_SHADER").is_ok() {
                crate::gfx::shaderdef::publish_shaders(&[
                    crate::gfx::shaderdef::ShaderDef::new("Water", "water"),
                    crate::gfx::shaderdef::ShaderDef::new("Lava", "lava"),
                ]);
                let (_, list) = crate::gfx::shaderdef::published_shaders();
                let wt = scene.new_material("water", Some(scene.materials[0].tex.unwrap()));
                scene.mat_mut(wt).unwrap().shader_id = Some(list[0].id.clone());
                let lv = scene.new_material("lava", Some(scene.materials[0].tex.unwrap()));
                scene.mat_mut(lv).unwrap().shader_id = Some(list[1].id.clone());
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let i = (y * 64 + x) * 4;
                        let c = if (x / 8 + y / 8) % 2 == 0 { [250, 220, 60] } else { [40, 160, 220] };
                        px[i..i + 3].copy_from_slice(&c);
                        px[i + 3] = 255;
                    }
                }
                let at = cx.shared.add_texture("anim_tiles", 64, 64, px);
                crate::texgen::anim::store_set(
                    at,
                    crate::texgen::anim::build_quick(&crate::texgen::anim::QuickOpts { kind: "scroll".into(), ..Default::default() }),
                );
                let an = scene.new_material("animtex", Some(at));
                for (pre, mm) in [("Torus", wt), ("Pillar", lv), ("Rock", an)] {
                    for o in scene.objects.iter_mut().filter(|o| o.name.starts_with(pre) && o.is_mesh()) {
                        for f in o.mesh_mut().faces.iter_mut() {
                            f.m = Some(mm);
                        }
                    }
                }
                let files = glb::godot_bundle(scene, cx.shared, "res://levels/t").unwrap();
                let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
                println!("scenario: bundle files {names:?}");
                assert!(
                    names.iter().any(|n| n.ends_with(".gdshader"))
                        && names.iter().any(|n| n.starts_with("materials/") && n.ends_with(".tres"))
                        && names.iter().any(|n| n.contains("_anim.gdshader"))
                );
                if let Ok(d) = crate::dev_env("KILN_BUNDLE") {
                    for (n, b) in &files {
                        let p = std::path::Path::new(&d).join(n);
                        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                        std::fs::write(p, b).unwrap();
                    }
                    println!("scenario: bundle written to {d}");
                }
            }
            if crate::dev_env("KILN_MORPH").is_ok() {
                if let Some(o) = scene.objects.iter_mut().find(|o| o.name.starts_with("Pillar")) {
                    let v: Vec<_> = o.mesh.verts.iter().map(|p| [p[0] * 2.5, p[1], p[2] * 2.5]).collect();
                    o.morphs.push(Morph { name: "Fat".into(), weight: 0.8, verts: v });
                    o.rev = next_gen();
                }
                scene.touch();
            }
            if let Ok(list) = crate::dev_env("KILN_IMPORT") {
                for f in list.split(':') {
                    let (mut s3, mut sh3) = (BuildScene::default(), Shared::default());
                    let t = Instant::now();
                    match import::import_file(&mut s3, &mut sh3, std::path::Path::new(f)) {
                        Ok((r, _)) => println!("import {f}: {} in {:?}", r.summary(), t.elapsed()),
                        Err(e) => println!("import {f}: FAILED {e}"),
                    }
                }
            }
            self.selftest = 1;
            self.selftest_shown = scene.objects.iter().filter(|o| o.is_mesh() && o.visible).count();
            scene.touch();
        }
        if let Some(n) = crate::dev_env("KILN_STRESS").ok().and_then(|v| v.parse::<usize>().ok()) {
            let t = Instant::now();
            let side = (n as f32).sqrt().ceil() as usize;
            for i in 0..n {
                let id = scene.add_mesh_object("S", emesh::make_cylinder(0.4, 1.0 + (i % 5) as f32 * 0.3, 8, true, true, None));
                let o = scene.obj_mut(id).unwrap();
                o.pos = [(i % side) as f32 * 1.2 - side as f32 * 0.6, 0.5, (i / side) as f32 * 1.2 - 40.0];
                for f in o.mesh_mut().faces.iter_mut() {
                    f.m = m;
                }
            }
            println!("scenario: stress added {n} objects in {:?}", t.elapsed());
        }
        if let Ok(p) = crate::dev_env("KILN_EXPORT") {
            let t = Instant::now();
            let b = glb::export_glb(scene, cx.shared).unwrap();
            std::fs::write(&p, &b).unwrap();
            println!("scenario: exported {} ({} KB) in {:?}", p, b.len() / 1024, t.elapsed());
        }
        self.view.psx = crate::dev_env("KILN_PSX").is_ok();
        self.view.game = crate::dev_env("KILN_GAME").is_ok();
        let mode = crate::dev_env("KILN_MODE").unwrap_or("face".into());
        self.sel.set_objs(vec![st], scene);
        match mode.as_str() {
            "object" => {
                self.sel.set_objs(vec![st, floor], scene);
            }
            "vertex" => {
                ops::set_mode(scene, &mut self.sel, Mode::Face).ok();
                self.sel.faces = [0, 1, 2].into();
                self.set_mode(scene, Mode::Vertex);
            }
            "edge" => {
                ops::set_mode(scene, &mut self.sel, Mode::Edge).ok();
                let e = emesh::EdgeTable::build(&scene.obj(st).unwrap().mesh);
                self.sel.edges = e.edges.iter().take(6).copied().collect();
            }
            _ => {
                ops::set_mode(scene, &mut self.sel, Mode::Face).ok();
                self.sel.faces = (0..4).collect();
            }
        }
        if crate::dev_env("KILN_SELALL").is_ok() {
            let ids: Vec<ObjId> = scene.objects.iter().filter(|o| o.is_mesh()).map(|o| o.id).collect();
            self.sel.set_objs(ids, scene);
            self.sel.mode = Mode::Object;
        }
        self.sel.touch();
        self.cam.target = Vec3::new(0.0, 1.0, 0.0);
        self.cam.yaw = 0.7;
        self.cam.pitch = 0.62;
        self.cam.dist = 17.0;
        self.cam.view = ViewName::Persp;
        scene.touch();
        self.commit(scene, "scenario done");
    }
}
