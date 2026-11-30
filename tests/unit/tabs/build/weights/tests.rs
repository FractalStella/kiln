use super::*;
fn sums(s: &model::Skin) -> bool {
    s.w.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-4)
}
#[test]
fn locked_bones_keep_their_share_and_groups_normalise() {
    let (before_j, before_w) = ([0u16, 1, 2, 0], [0.5f32, 0.3, 0.2, 0.0]);
    let (mut j, mut w) = (before_j, before_w);
    set_weight(&mut j, &mut w, 2, 0.9, None);
    hold(&mut j, &mut w, (&before_j, &before_w), &[0], 2);
    assert!(
        (weight_of(&j, &w, 0) - 0.5).abs() < 1e-5
            && (weight_of(&j, &w, 2) - 0.5).abs() < 1e-5
            && (w.iter().sum::<f32>() - 1.0).abs() < 1e-5,
        "{j:?} {w:?}"
    );
    let mut m = emesh::make_box(1.0, 1.0, 1.0);
    m.groups = vec![emesh::VGroup { name: "a".into(), w: vec![(0, 0.2)] }, emesh::VGroup { name: "b".into(), w: vec![(0, 0.2)] }];
    assert_eq!(normalise_groups(&mut m, &["a".to_string()].into()), 1);
    assert!((m.groups[0].weight(0) - 0.2).abs() < 1e-5 && (m.groups[1].weight(0) - 0.8).abs() < 1e-5);
    let stroke = Stroke { at: Vec3::from(m.verts[1]), radius: 0.1, joint: 0, brush: WeightBrush::Draw, value: 1.0, strength: 1.0 };
    assert_eq!(paint_group(&mut m, 0, &stroke, 0.1, false), 1);
    assert!((m.groups[0].weight(1) - 1.0).abs() < 1e-5);
}
#[test]
fn one_weight_changes_and_the_others_share_the_rest() {
    let (mut j, mut w) = ([0u16, 1, 2, 0], [0.5f32, 0.3, 0.2, 0.0]);
    set_weight(&mut j, &mut w, 0, 0.8, None);
    assert!((weight_of(&j, &w, 0) - 0.8).abs() < 1e-5);
    assert!((weight_of(&j, &w, 1) / weight_of(&j, &w, 2) - 1.5).abs() < 1e-4);
    set_weight(&mut j, &mut w, 0, 0.0, None);
    assert_eq!(weight_of(&j, &w, 0), 0.0);
    assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    let (mut j, mut w) = ([3u16, 0, 0, 0], [1.0f32, 0.0, 0.0, 0.0]);
    set_weight(&mut j, &mut w, 3, 0.25, Some(1));
    assert!((weight_of(&j, &w, 3) - 0.25).abs() < 1e-5 && (weight_of(&j, &w, 1) - 0.75).abs() < 1e-5);
    let (mut j, mut w) = ([3u16, 0, 0, 0], [1.0f32, 0.0, 0.0, 0.0]);
    set_weight(&mut j, &mut w, 3, 0.25, None);
    assert_eq!(weight_of(&j, &w, 3), 1.0, "with nowhere to go it stays whole");
    let (mut j, mut w) = ([0u16, 1, 2, 3], [0.4f32, 0.3, 0.2, 0.1]);
    set_weight(&mut j, &mut w, 9, 0.5, None);
    assert!((weight_of(&j, &w, 9) - 0.5).abs() < 1e-3 && (w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
}
fn arms() -> (BuildScene, ObjId) {
    let mut s = BuildScene::default();
    let mut m = emesh::make_box(4.0, 1.0, 1.0);
    for p in m.verts.iter_mut() {
        p[1] += 0.5;
    }
    let mesh = s.add_mesh_object("Body", m);
    for (name, x) in [("arm.L", 1.0f32), ("arm.R", -1.0)] {
        let id = s.add_mesh_object(name, emesh::EMesh::default());
        let o = s.obj_mut(id).unwrap();
        o.kind = ObjKind::Bone;
        o.pos = [x, 0.0, 0.0];
        o.length = 1.0;
    }
    s.touch();
    let sel = Sel { objs: vec![mesh], ..Sel::default() };
    ops::auto_skin(&mut s, &sel).unwrap();
    (s, mesh)
}
#[test]
fn painting_keeps_every_corner_whole_and_mirrors_to_the_other_bone() {
    let (mut s, mesh) = arms();
    let skin = s.obj(mesh).unwrap().skin.clone().unwrap();
    assert!(sums(&skin));
    let corner = s.obj(mesh).unwrap().mesh.verts.iter().position(|p| p[0] > 1.0 && p[1] > 0.5 && p[2] > 0.0).unwrap();
    let at = Vec3::from(s.obj(mesh).unwrap().mesh.verts[corner]);
    let left = mirror_joint(&s, mesh, &skin.joints, 0);
    assert_eq!(left, 1, "the two arms mirror each other");
    s.obj_mut(mesh).unwrap().sym_x = true;
    assert_eq!(
        paint(&mut s, mesh, &Stroke { at, radius: 0.2, joint: 1, brush: WeightBrush::Draw, value: 1.0, strength: 1.0 }),
        2,
        "one corner and its mirror"
    );
    let skin = s.obj(mesh).unwrap().skin.clone().unwrap();
    assert!(sums(&skin));
    assert!((weight_of(&skin.j[corner], &skin.w[corner], 1) - 1.0).abs() < 1e-4);
    let other = s
        .obj(mesh)
        .unwrap()
        .mesh
        .verts
        .iter()
        .position(|p| (p[0] + at.x).abs() < 1e-4 && (p[1] - at.y).abs() < 1e-4 && (p[2] - at.z).abs() < 1e-4)
        .unwrap();
    assert!((weight_of(&skin.j[other], &skin.w[other], 0) - 1.0).abs() < 1e-4, "the mirrored corner follows the mirrored bone");
    assert!(smooth_all(&mut s, mesh, 2));
    assert!(sums(s.obj(mesh).unwrap().skin.as_ref().unwrap()));
    clean(&mut s, mesh, 0.3);
    assert!(sums(s.obj(mesh).unwrap().skin.as_ref().unwrap()));
    assert!(mirror_weights(&mut s, mesh, true) >= 4);
    let skin = s.obj(mesh).unwrap().skin.clone().unwrap();
    assert!(sums(&skin));
    assert!((weight_of(&skin.j[other], &skin.w[other], 0) - weight_of(&skin.j[corner], &skin.w[corner], 1)).abs() < 1e-4);
}
#[test]
fn the_heat_colours_run_from_blue_to_red() {
    assert!(heat(0.0)[2] > heat(0.0)[0]);
    assert!(heat(1.0)[0] > heat(1.0)[2]);
    assert_eq!(heat(2.0), heat(1.0));
}
