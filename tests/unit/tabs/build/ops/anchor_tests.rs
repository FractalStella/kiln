use super::*;
#[test]
fn moving_the_anchor_leaves_the_shape_and_its_children_where_they_are() {
    let mut scene = BuildScene::default();
    let mut sel = Sel::default();
    let id = scene.add_mesh_object(
        "Box",
        super::super::shapes::build("ramp", &super::super::shapes::params("ramp").iter().map(|p| p.2).collect::<Vec<_>>()).unwrap(),
    );
    {
        let o = scene.obj_mut(id).unwrap();
        o.pos = [3.0, 1.0, 0.0];
        o.rot = [0.0, 90.0, 0.0];
        o.scl = [1.0, 2.0, 1.0];
    }
    let kid = scene.add_object("Mark", ObjKind::Empty);
    {
        let k = scene.obj_mut(kid).unwrap();
        k.parent = Some(id);
        k.pos = [1.0, 0.0, 0.0];
    }
    let points = |s: &BuildScene| -> Vec<glam::Vec3> {
        let w = s.world_of(id);
        let mut v: Vec<_> = s.obj(id).unwrap().mesh.verts.iter().map(|p| w.transform_point3(glam::Vec3::from(*p))).collect();
        v.push(s.world_of(kid).transform_point3(glam::Vec3::ZERO));
        v
    };
    sel.set_objs(vec![id], &scene);
    let before = points(&scene);
    for at in [Anchor::Bottom, Anchor::Corner, Anchor::World, Anchor::Top, Anchor::Centre] {
        set_anchor(&mut scene, &sel, at).unwrap();
        for (a, b) in before.iter().zip(points(&scene)) {
            assert!(a.distance(b) < 1e-3, "{at:?} moved {a} to {b}");
        }
    }
    set_anchor(&mut scene, &sel, Anchor::Bottom).unwrap();
    assert!(scene.obj(id).unwrap().mesh.bounds().min.y.abs() < 1e-4);
    assert!(set_anchor(&mut scene, &sel, Anchor::Selection).is_err());
}
