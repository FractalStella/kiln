use super::*;
fn arm() -> (BuildScene, ObjId, ObjId, ObjId) {
    let mut s = BuildScene::default();
    let upper = s.add_object("arm", ObjKind::Bone);
    {
        let o = s.obj_mut(upper).unwrap();
        o.pos = [0.5, 0.0, 0.0];
        o.length = 1.0;
    }
    s.touch();
    let lower = extrude(&mut s, upper, Vec3::new(0.5, 2.0, 0.0), false)[0];
    let mesh = s.add_mesh_object("skin", emesh::make_box(0.4, 2.0, 0.4));
    {
        let o = s.obj_mut(mesh).unwrap();
        o.pos = [0.5, 1.0, 0.0];
    }
    s.touch();
    let mut sel = Sel::default();
    sel.objs = vec![mesh];
    ops::auto_skin(&mut s, &sel).unwrap();
    finish_edit(&mut s);
    (s, upper, lower, mesh)
}
fn shape(s: &BuildScene, mesh: ObjId) -> Vec<[f32; 3]> {
    let i = s.objects.iter().position(|o| o.id == mesh).unwrap();
    let w = s.world_matrices();
    let m = s.skin_matrices(i, &w);
    model::deformed_verts(&s.objects[i], m.as_deref()).unwrap_or_else(|| s.objects[i].mesh.verts.clone())
}
fn same(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    a.iter().zip(b).all(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b)) < 1e-3)
}
#[test]
fn editing_the_skeleton_never_bends_the_mesh() {
    let (mut s, upper, lower, mesh) = arm();
    let before = shape(&s, mesh);
    let joint = tail(&s, upper);
    edit_bone(&mut s, lower, joint, Vec3::new(1.5, 1.5, 0.2), false);
    finish_edit(&mut s);
    assert!(same(&before, &shape(&s, mesh)));
    roll(&mut s, upper, 0.7);
    finish_edit(&mut s);
    assert!(same(&before, &shape(&s, mesh)));
    let parts = subdivide(&mut s, upper, 3);
    assert_eq!(parts.len(), 3);
    assert!(same(&before, &shape(&s, mesh)));
    assert_eq!(s.obj(lower).unwrap().parent, Some(parts[2]));
    delete_bones(&mut s, &[parts[1]].into());
    finish_edit(&mut s);
    assert!(same(&before, &shape(&s, mesh)));
    let skin = s.obj(mesh).unwrap().skin.as_ref().unwrap();
    assert!(!skin.joints.contains(&parts[1]));
    assert!(skin.w.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-3));
}
#[test]
fn clear_pose_and_apply_as_rest() {
    let (mut s, _, lower, mesh) = arm();
    let flat = shape(&s, mesh);
    s.obj_mut(lower).unwrap().rot = [0.0, 0.0, 1.2];
    s.touch();
    let bent = shape(&s, mesh);
    assert!(!same(&flat, &bent));
    assert_eq!(clear_pose(&mut s, &[lower], Clear::All), 1);
    assert!(same(&flat, &shape(&s, mesh)));
    s.obj_mut(lower).unwrap().rot = [0.0, 0.0, 1.2];
    s.touch();
    apply_as_rest(&mut s);
    assert!(same(&bent, &shape(&s, mesh)));
    assert_eq!(clear_pose(&mut s, &[lower], Clear::All), 0);
}
#[test]
fn names_flip_and_the_other_side_is_built() {
    for (a, b) in [
        ("arm.L", "arm.R"),
        ("hand_R", "hand_L"),
        ("LeftLeg", "RightLeg"),
        ("l_toe", "r_toe"),
        ("ear.L.001", "ear.R.001"),
        ("ear.L 2", "ear.R 2"),
    ] {
        assert_eq!(flip_name(a).as_deref(), Some(b));
    }
    assert_eq!(flip_name("spine"), None);
    let (mut s, upper, lower, _) = arm();
    assert_eq!(symmetrize(&mut s, &[upper, lower]), 2);
    let other = s.objects.iter().find(|o| o.name == "arm.R").expect("mirrored").id;
    assert!(head(&s, other).distance(Vec3::new(-0.5, 0.0, 0.0)) < 1e-4 && tail(&s, other).distance(Vec3::new(-0.5, 1.0, 0.0)) < 1e-4);
    let base = head(&s, upper);
    edit_bone(&mut s, upper, base, Vec3::new(1.0, 1.0, 0.0), true);
    assert!(tail(&s, other).distance(Vec3::new(-1.0, 1.0, 0.0)) < 1e-3);
}
#[test]
fn a_pose_pasted_mirrored_lands_on_the_other_side() {
    let (mut s, upper, lower, _) = arm();
    symmetrize(&mut s, &[upper, lower]);
    s.obj_mut(upper).unwrap().rot = [0.0, 0.0, -0.8];
    s.touch();
    let clip = copy_pose(&s, &[upper]);
    assert_eq!(paste_pose(&mut s, &clip, true).len(), 1);
    let other = s.objects.iter().find(|o| o.name == "arm.R").unwrap().id;
    let (a, b) = (tail(&s, upper), tail(&s, other));
    assert!(Vec3::new(-a.x, a.y, a.z).distance(b) < 1e-3, "{a} {b}");
}
