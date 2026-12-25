use super::*;
use crate::gfx::scene3d::glb;
#[test]
fn roundtrip_export_import() {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let t = sh.add_texture("chk", 4, 4, (0..64).map(|i| (i * 4) as u8).collect());
    let m = s.new_material("stone", Some(t));
    s.mat_mut(m).unwrap().color = [0.8, 0.5, 0.2];
    let id = s.add_mesh_object("Floor", make_box(2.0, 1.0, 2.0));
    {
        let o = s.obj_mut(id).unwrap();
        o.pos = [1.0, 2.0, 3.0];
        for f in o.mesh_mut().faces.iter_mut().take(3) {
            f.m = Some(m);
        }
        o.collision = Collision::Trimesh;
        let v: Vec<P3> = o.mesh.verts.iter().map(|p| [p[0], p[1] + 0.5, p[2]]).collect();
        o.morphs.push(Morph { name: "Up".into(), weight: 0.25, verts: v });
    }
    let l = s.add_object("Lamp", ObjKind::Light);
    s.obj_mut(l).unwrap().light = Some(Light::default());
    s.set_parent(l, Some(id));
    let c = s.add_object("Cam", ObjKind::Camera);
    s.obj_mut(c).unwrap().cam = Some(CameraData::default());
    let mut a = Anim::new(1, "Walk");
    let tr = a.tracks.entry(id).or_default();
    tr.pos = vec![Key { t: 0.0, v: [0.0; 3], e: Ease::Linear, b: None }, Key { t: 1.0, v: [1.0, 0.0, 0.0], e: Ease::Linear, b: None }];
    tr.morph.insert(
        "Up".into(),
        vec![Key { t: 0.0, v: [0.0; 3], e: Ease::Linear, b: None }, Key { t: 1.0, v: [1.0, 0.0, 0.0], e: Ease::Linear, b: None }],
    );
    a.length = 1.0;
    s.anims.push(a);
    let glb = glb::export_glb(&s, &sh).unwrap();
    let mut s2 = BuildScene::default();
    let mut sh2 = Shared::default();
    let (rep, roots) = import_into(&mut s2, &mut sh2, &glb, None, "t").unwrap();
    println!("{}", rep.summary());
    assert_eq!(rep.objects, 3);
    assert_eq!(roots.len(), 2);
    let f = s2.objects.iter().find(|o| o.name == "Floor").unwrap();
    assert_eq!(f.collision, Collision::Trimesh);
    assert_eq!(f.pos, [1.0, 2.0, 3.0]);
    assert_eq!(f.morphs.len(), 1);
    assert_eq!(f.morphs[0].name, "Up");
    assert!((f.morphs[0].weight - 0.25).abs() < 1e-5);
    assert_eq!(f.mesh.verts.len(), 8, "welded");
    assert_eq!(f.mesh.faces.len(), 12);
    assert_eq!(f.morphs[0].verts.len(), 8);
    assert_eq!(s2.materials.len(), 2, "stone + default");
    assert_eq!(sh2.textures.len(), 1);
    let sm = s2.materials.iter().find(|m| m.name == "stone").unwrap();
    assert!((sm.color[0] - 0.8).abs() < 0.01);
    assert!(sm.tex.is_some());
    assert!(s2.objects.iter().any(|o| o.kind == ObjKind::Light && o.parent == Some(f.id)));
    assert!(s2.objects.iter().any(|o| o.kind == ObjKind::Camera));
    assert_eq!(s2.anims.len(), 1);
    let tr = s2.anims[0].tracks.get(&f.id).unwrap();
    assert_eq!(tr.pos.len(), 2);
    assert_eq!(tr.morph["Up"].len(), 2);
    assert!((Vec3::from(f.mesh.bounds().max) - Vec3::new(1.0, 0.5, 1.0)).length() < 1e-4);
}

#[test]
fn a_huge_floor_still_holds_the_player() {
    use crate::gfx::scene3d::play::Tris;
    let (a, b) = (5000.0, -5000.0);
    let floor = Tris::new(vec![[Vec3::new(b, 0.0, b), Vec3::new(b, 0.0, a), Vec3::new(a, 0.0, a)]]);
    assert!(floor.ray(Vec3::new(-10.0, 1.0, 10.0), Vec3::NEG_Y, 5.0).is_some());
}

#[test]
fn a_model_reads_only_files_named_from_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("stone wall.bin"), b"x").unwrap();
    assert_eq!(load_uri("stone%20wall.bin", Some(folder.path())).unwrap(), b"x");
    let full = folder.path().join("stone wall.bin");
    assert!(load_uri(&full.to_string_lossy(), Some(folder.path())).is_err());
}
