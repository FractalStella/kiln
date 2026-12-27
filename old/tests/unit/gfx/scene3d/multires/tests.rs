use super::*;
fn far(a: &EMesh, b: &EMesh) -> f32 {
    a.verts.iter().zip(&b.verts).map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b))).fold(0.0, f32::max)
}
#[test]
fn text_packing_survives_every_length() {
    for n in 0..40usize {
        let data: Vec<u8> = (0..n).map(|i| (i * 53 + 7) as u8).collect();
        assert_eq!(unpack(&pack(&data)).unwrap(), data);
    }
}
#[test]
fn detail_survives_a_trip_down_and_back_up_and_follows_the_base() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("rock", emesh::make_box(2.0, 2.0, 2.0));
    act(&mut s, id, Step::Add).unwrap();
    act(&mut s, id, Step::Add).unwrap();
    s.obj_mut(id).unwrap().mesh_mut().verts[3] = [3.0, 3.0, 3.0];
    let sculpted = (*s.obj(id).unwrap().mesh).clone();
    act(&mut s, id, Step::To(0)).unwrap();
    assert_eq!(s.obj(id).unwrap().mesh.verts.len(), 8);
    act(&mut s, id, Step::To(2)).unwrap();
    assert!(far(&sculpted, &s.obj(id).unwrap().mesh) < 1e-4);
    act(&mut s, id, Step::To(0)).unwrap();
    for p in s.obj_mut(id).unwrap().mesh_mut().verts.iter_mut() {
        p[0] += 5.0;
    }
    act(&mut s, id, Step::To(2)).unwrap();
    let now = &s.obj(id).unwrap().mesh;
    assert!(Vec3::from(now.verts[3]).distance(Vec3::new(8.0, 3.0, 3.0)) < 1e-3, "the detail rides along: {:?}", now.verts[3]);
    let before = (**now).clone();
    act(&mut s, id, Step::ReshapeBelow).unwrap();
    assert!(far(&before, &s.obj(id).unwrap().mesh) < 1e-3, "reshaping the lower levels leaves the top alone");
    let text = serde_json::to_string(s.obj(id).unwrap().multires.as_ref().unwrap()).unwrap();
    let back: Multires = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, s.obj(id).unwrap().multires.as_deref().unwrap());
    act(&mut s, id, Step::Apply).unwrap();
    assert!(s.obj(id).unwrap().multires.is_none());
}
#[test]
fn every_level_moves_with_the_mesh() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("rock", emesh::make_box(2.0, 2.0, 2.0));
    act(&mut s, id, Step::Add).unwrap();
    act(&mut s, id, Step::Add).unwrap();
    s.obj_mut(id).unwrap().mesh_mut().verts[3] = [3.0, 3.0, 3.0];
    act(&mut s, id, Step::To(1)).unwrap();
    act(&mut s, id, Step::To(2)).unwrap();
    let was: Vec<EMesh> = (0..3).map(|l| s.obj(id).unwrap().multires.as_ref().unwrap().build(l).unwrap()).collect();
    let by = Mat4::from_scale_rotation_translation(Vec3::new(1.0, 2.0, 0.5), glam::Quat::from_rotation_y(0.7), Vec3::X);
    ops::move_points(s.obj_mut(id).unwrap(), by);
    for (level, mut want) in was.into_iter().enumerate() {
        for p in want.verts.iter_mut() {
            *p = by.transform_point3(Vec3::from(*p)).to_array();
        }
        act(&mut s, id, Step::To(level as u8)).unwrap();
        assert!(far(&want, &s.obj(id).unwrap().mesh) < 1e-3, "level {level}");
    }
}
