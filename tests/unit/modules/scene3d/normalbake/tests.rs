use super::*;
#[test]
#[ignore = "needs Blender"]
fn blender_bakes_a_real_normal_map() {
    let mut s = BuildScene::default();
    let sh = Shared::default();
    let mut ids = vec![];
    for (name, bump) in [("high", 0.2), ("low", 0.0)] {
        let id = s.add_object(name, model::ObjKind::Mesh);
        if let Some(o) = s.obj_mut(id) {
            let mut m = emesh::EMesh::default();
            m.verts = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.5, bump, 0.5]];
            let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5]];
            for (a, b) in [(1usize, 0usize), (2, 1), (3, 2), (0, 3)] {
                let mut f = emesh::Face::new(vec![a as u32, b as u32, 4], None);
                f.uv = vec![uv[a], uv[b], uv[4]];
                f.tx.auto = false;
                m.faces.push(f);
            }
            o.mesh = Arc::new(m);
        }
        ids.push(id);
    }
    assert_eq!(uv_problem(&s.obj(ids[1]).unwrap().mesh), None);
    let folder = std::env::temp_dir().join(format!("kiln_bake_test_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (name, id) in [("high.glb", ids[0]), ("low.glb", ids[1])] {
        std::fs::write(folder.join(name), glb::export_glb_plain(&only(&s, &[id]), &sh).unwrap()).unwrap();
    }
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/blender/kiln_bake_normal.py");
    let events = crate::platform::blender::run(
        crate::platform::blender::program(),
        script,
        folder.clone(),
        vec!["128".into(), "0.4".into(), "0".into()],
        Default::default(),
    );
    let done = events
        .iter()
        .find_map(|e| match e {
            crate::platform::blender::Event::Done(d) => Some(d),
            _ => None,
        })
        .unwrap();
    assert!(done.is_ok(), "{done:?}");
    let picture = image::open(folder.join("normal.png")).unwrap().to_rgb8();
    let tilted = picture.pixels().filter(|p| (p[0] as i32 - 128).abs() > 20 || (p[1] as i32 - 128).abs() > 20).count();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(tilted > 1000, "only {tilted} tilted pixels");
}

#[test]
fn a_baked_map_does_not_leak_onto_models_that_share_a_material() {
    let mut s = BuildScene::default();
    let mat = s.new_material("stone", None);
    let mut ids = vec![];
    for name in ["low", "other"] {
        let id = s.add_object(name, model::ObjKind::Mesh);
        if let Some(o) = s.obj_mut(id) {
            let mut m = emesh::EMesh::default();
            m.verts = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
            m.faces = vec![emesh::Face::new(vec![0, 1, 2], Some(mat))];
            o.mesh = Arc::new(m);
        }
        ids.push(id);
    }
    assert!(apply_normal_map(&mut s, ids[0], 7));
    let of = |s: &BuildScene, id| {
        let m = s.obj(id).and_then(|o| o.mesh.faces[0].m);
        s.materials.iter().find(|x| Some(x.id) == m).and_then(|x| x.normal_map())
    };
    assert_eq!((of(&s, ids[0]), of(&s, ids[1])), (Some(7), None));
}
