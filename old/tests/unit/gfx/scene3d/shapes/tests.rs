use super::*;
#[test]
fn a_polygon_room_has_solid_walls() {
    let outline = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 3.0),
        Vec3::new(3.0, 0.0, 3.0),
        Vec3::new(3.0, 0.0, 6.0),
        Vec3::new(0.0, 0.0, 6.0),
    ];
    for top in [false, true] {
        let (m, _) = poly_room(&outline, 3.0, top, 0.2).unwrap();
        let mut used: std::collections::HashMap<(u32, u32), i32> = Default::default();
        for f in &m.faces {
            for k in 0..f.v.len() {
                let (a, b) = (f.v[k], f.v[(k + 1) % f.v.len()]);
                *used.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(used.values().all(|n| *n == 2), "closed solid with ceiling {top}");
    }
}
#[test]
fn library_shapes_build_and_face_out() {
    for (k, _) in LIBRARY {
        let v: Vec<f32> = params(k).iter().map(|p| p.1).collect();
        let m = build(k, &v).unwrap_or_else(|| panic!("{k}"));
        assert!(!m.faces.is_empty(), "{k}");
        assert!(m.bounds().min.y > -1e-3, "{k} stands on the floor");
    }
    let l = triangulate(&[Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0), Vec2::new(4.0, 4.0), Vec2::new(2.0, 1.0), Vec2::new(0.0, 4.0)]);
    assert_eq!(l.len(), 3);
    let (m, _) =
        poly_mesh(&[Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 4.0), Vec3::new(0.0, 0.0, 4.0)], 2.0, false, false).unwrap();
    assert_eq!(m.faces.len(), 8);
}
