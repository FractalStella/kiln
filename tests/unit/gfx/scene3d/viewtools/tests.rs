use super::*;
#[test]
fn a_lasso_takes_only_what_it_surrounds() {
    let ring = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(5.0, 3.0), pos2(0.0, 10.0)];
    assert!(inside_lasso(&ring, pos2(2.0, 2.0)) && !inside_lasso(&ring, pos2(5.0, 8.0)) && !inside_lasso(&ring[..2], pos2(5.0, 0.0)));
}
#[test]
fn statistics_count_what_is_visible() {
    let mut s = BuildScene::default();
    let a = s.add_mesh_object("a", emesh::make_box(1.0, 1.0, 1.0));
    let b = s.add_mesh_object("b", emesh::make_box(1.0, 1.0, 1.0));
    s.obj_mut(b).unwrap().visible = false;
    let sel = Sel { objs: vec![a], ..Sel::default() };
    let lines = counts(&s, &s.effective_visible(), &sel);
    assert!(lines.contains(&"Vertices 8".to_string()) && lines.contains(&"Triangles 12".to_string()), "{lines:?}");
}
