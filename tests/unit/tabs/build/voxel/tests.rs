    use super::*;
    fn volume(m: &EMesh) -> f32 { m.triangles().iter().map(|t| v3(m.verts[t.1 as usize]).dot(v3(m.verts[t.2 as usize]).cross(v3(m.verts[t.3 as usize]))) / 6.0).sum() }
    #[test] fn a_remeshed_box_keeps_its_size_and_is_closed() {
        let m = make_box(2.0, 2.0, 2.0); let out = Field::of_mesh(&m, 0.1).unwrap().surface();
        assert!((volume(&out) - 8.0).abs() < 0.5, "{}", volume(&out)); assert!(crate::tabs::build::meshtools::open_edges(&out).is_empty());
    }
    #[test] fn a_skin_around_an_edge_is_a_closed_capsule() {
        let out = Field::of_segments(&[(Vec3::ZERO, Vec3::Y * 2.0, 0.3, 0.3)], 0.06).unwrap().surface();
        let want = std::f32::consts::PI * 0.09 * 2.0 + 4.0 / 3.0 * std::f32::consts::PI * 0.027;
        assert!((volume(&out) - want).abs() < want * 0.1, "{} {want}", volume(&out)); assert!(crate::tabs::build::meshtools::open_edges(&out).is_empty());
    }
    #[test] fn nearest_finds_the_surface_from_far_and_near() {
        let n = Nearest::new(&make_box(2.0, 2.0, 2.0)).unwrap();
        for (p, want) in [(Vec3::new(50.0, 0.0, 0.0), Vec3::X), (Vec3::new(0.0, 0.6, 0.0), Vec3::Y)] { assert!(n.find(p).0.distance(want) < 1e-4, "{p} {}", n.find(p).0); }
    }
