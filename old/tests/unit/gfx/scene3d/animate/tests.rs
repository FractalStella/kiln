use super::*;
#[test]
fn blend_applies_weights() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("m", crate::gfx::scene3d::emesh::make_box(1.0, 1.0, 1.0));
    let o = s.obj_mut(id).unwrap();
    let tgt: Vec<[f32; 3]> = o.mesh.verts.iter().map(|v| [v[0] * 3.0, v[1], v[2]]).collect();
    o.morphs.push(Morph { name: "k".into(), weight: 0.5, verts: tgt });
    let b = blend_mesh(o);
    let (a, c) = (o.mesh.verts[0], b.verts[0]);
    assert!((c[0] - a[0] * 2.0).abs() < 1e-5 && c[1] == a[1]);
}
#[test]
fn pose_never_touches_real_scene_and_resets() {
    let mut real = BuildScene::default();
    let id = real.add_object("b", ObjKind::Bone);
    let mut a = Anim::new(1, "t");
    set_key(&mut a.tracks.entry(id).or_default().pos, 0.0, [0.0; 3], None);
    set_key(&mut a.tracks.entry(id).or_default().pos, 1.0, [2.0, 0.0, 0.0], None);
    let mut posed = real.clone();
    let mut ov = HashSet::new();
    eval_pose(&real, &mut posed, Some(&a), 0.5, &mut ov);
    assert_eq!(posed.obj(id).unwrap().pos, [1.0, 0.0, 0.0]);
    assert_eq!(real.obj(id).unwrap().pos, [0.0; 3]);
    assert!(posed.xgen != real.xgen);
    eval_pose(&real, &mut posed, None, 0.5, &mut ov);
    assert_eq!(posed.obj(id).unwrap().pos, [0.0; 3]);
}
