    use super::*;
    use crate::tabs::build::emesh::make_box;
    #[test] fn picks_nearest_box() {
        let mut s = BuildScene::default(); let a = s.add_mesh_object("a", make_box(2.0, 2.0, 2.0)); let b = s.add_mesh_object("b", make_box(2.0, 2.0, 2.0)); s.obj_mut(b).unwrap().pos = [0.0, 0.0, -5.0];
        let w = s.world_matrices(); let vis = s.effective_visible(); let mut p = Picker::default();
        let h = p.pick(&s, &w, &vis, Vec3::new(0.0, 0.0, 10.0), Vec3::NEG_Z, &|_| true).unwrap(); assert_eq!(h.id, a); assert!((h.t - 9.0).abs() < 1e-3 && h.face.is_some());
        let h = p.pick(&s, &w, &vis, Vec3::new(0.0, 0.0, -20.0), Vec3::Z, &|_| true).unwrap(); assert_eq!(h.id, b);
        assert!(p.pick(&s, &w, &vis, Vec3::new(5.0, 0.0, 10.0), Vec3::NEG_Z, &|_| true).is_none());
    }
