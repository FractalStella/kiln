use super::*;
use crate::gfx::scene3d::emesh::make_box;
#[test]
fn picks_nearest_box() {
    let mut s = BuildScene::default();
    let a = s.add_mesh_object("a", make_box(2.0, 2.0, 2.0));
    let b = s.add_mesh_object("b", make_box(2.0, 2.0, 2.0));
    s.obj_mut(b).unwrap().pos = [0.0, 0.0, -5.0];
    let w = s.world_matrices();
    let vis = s.effective_visible();
    let mut p = Picker::default();
    let h = p.pick(&s, &w, &vis, Vec3::new(0.0, 0.0, 10.0), Vec3::NEG_Z, &|_| true).unwrap();
    assert_eq!(h.id, a);
    assert!((h.t - 9.0).abs() < 1e-3 && h.face.is_some());
    let h = p.pick(&s, &w, &vis, Vec3::new(0.0, 0.0, -20.0), Vec3::Z, &|_| true).unwrap();
    assert_eq!(h.id, b);
    assert!(p.pick(&s, &w, &vis, Vec3::new(5.0, 0.0, 10.0), Vec3::NEG_Z, &|_| true).is_none());
}
/// A bone takes clicks on itself and close by, however far the flat camera stands, and leaves the mesh next to it alone.
#[test]
fn a_bone_leaves_the_mesh_beside_it_alone() {
    use crate::gfx::{gfx3d::camera::Cam, scene3d::ops};
    let mut s = BuildScene::default();
    let body = s.add_mesh_object("body", make_box(2.0, 2.0, 0.2));
    let bone = ops::add_bone(&mut s, &mut Default::default(), Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.0, 0.5, 0.0), None);
    let (w, vis) = (s.world_matrices(), s.effective_visible());
    for flat in [true, false] {
        let cam = Cam { dist: 5.0, yaw: 0.0, pitch: 0.0, target: Vec3::ZERO, flat, ..Default::default() };
        let mut p = Picker::default();
        p.look_through(&cam, 800.0);
        let mut at = |x: f32, y: f32| {
            let on_screen = cam.project(Vec3::new(x, y, 0.0), glam::Vec2::splat(800.0)).0;
            let (o, d) = cam.ray(glam::Vec2::new(on_screen.x / 400.0 - 1.0, 1.0 - on_screen.y / 400.0), 1.0);
            p.pick_select(&s, &w, &vis, o, d, &|_| true, &[], true).map(|h| h.id)
        };
        assert_eq!(at(0.0, 0.0), Some(bone), "flat {flat}");
        assert_eq!(at(0.25, 0.0), Some(body), "flat {flat}");
        assert_eq!(at(0.12, 0.48), Some(body), "the tip is narrow, flat {flat}");
    }
}

/// A bone starts inside the body, not on its skin.
#[test]
fn inside_is_halfway_through_the_mesh() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("body", make_box(2.0, 2.0, 0.5));
    s.obj_mut(id).unwrap().pos = [0.0, 0.0, 1.0];
    let (w, vis) = (s.world_matrices(), s.effective_visible());
    let mut p = Picker::default();
    let hit = p.pick(&s, &w, &vis, Vec3::new(0.3, 0.0, 10.0), Vec3::NEG_Z, &|_| true).unwrap();
    assert!((p.inside(&s, &hit, Vec3::NEG_Z) - Vec3::new(0.3, 0.0, 1.0)).length() < 1e-2);
}
