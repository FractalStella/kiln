use super::*;
fn grid(n: usize) -> EMesh {
    emesh::make_plane(1.0, 1.0, n as u32, n as u32)
}
fn high(m: &EMesh) -> f32 {
    m.verts.iter().map(|p| p[1].abs()).fold(0.0, f32::max)
}
fn at(c: Vec3) -> Stamp {
    Stamp { center: c, radius: 0.2, amount: 0.05, invert: false, travel: Vec3::new(0.05, 0.0, 0.0) }
}
fn go(m: &mut EMesh, b: &BrushSet, kind: Kind, stamp: Stamp) -> usize {
    let mut memory = Stroke::start(m);
    stroke(m, b, kind, stamp, &mut memory)
}

#[test]
fn every_brush_runs_and_stays_finite() {
    let b = BrushSet::default();
    for (kind, name, _) in KINDS {
        let mut m = grid(20);
        go(&mut m, &b, Kind::Draw, at(Vec3::ZERO));
        let before = m.verts.clone();
        if kind.drags() {
            let drag = grab_start(&m, &b, kind, Vec3::new(0.0, 0.05, 0.0), 0.2);
            grab_apply(&mut m, &drag, Vec3::ZERO, Vec3::new(0.08, 0.1, 0.02));
        } else {
            go(&mut m, &b, kind, at(Vec3::new(0.05, 0.02, 0.0)));
        }
        assert!(m.verts.iter().all(|p| p.iter().all(|c| c.is_finite())), "{name}");
        if kind == Kind::Mask {
            assert!(mask_of(&m).iter().any(|v| *v > 0.1));
        } else {
            assert_ne!(m.verts, before, "{name} changed nothing");
        }
    }
}
#[test]
fn a_mask_protects_and_symmetry_reaches_every_side() {
    let mut b = BrushSet::default();
    let mut m = grid(20);
    mask_all(&mut m, 1.0);
    go(&mut m, &b, Kind::Draw, at(Vec3::ZERO));
    assert_eq!(high(&m), 0.0);
    mask_invert(&mut m);
    assert!(m.group(MASK).is_none());
    go(&mut m, &b, Kind::Draw, at(Vec3::ZERO));
    assert!(high(&m) > 0.03);
    b.sym = [true, false, true];
    assert_eq!(images(&b).len(), 4);
    let mut s = grid(20);
    go(&mut s, &b, Kind::Draw, at(Vec3::new(0.25, 0.0, 0.25)));
    for (x, z) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        assert!(s.verts.iter().any(|p| p[0] * x > 0.2 && p[2] * z > 0.2 && p[1] > 0.02), "{x} {z}");
    }
    b.sym = [false; 3];
    b.radial = 6;
    assert_eq!(images(&b).len(), 6);
}
#[test]
fn falloffs_start_full_and_end_empty() {
    for (f, name) in Falloff::ALL {
        assert!((f.weight(0.0, 1.0) - 1.0).abs() < 1e-5, "{name}");
        assert_eq!(f.weight(1.0, 1.0), 0.0, "{name}");
    }
}
#[test]
fn dynamic_detail_adds_points_only_under_the_brush_and_keeps_it_closed() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let made = refine(&mut m, Vec3::new(1.0, 1.0, 1.0), 0.5, 0.3);
    assert!(made > 10);
    assert!(crate::gfx::scene3d::meshtools::open_edges(&m).is_empty());
    let near = m.verts.iter().filter(|p| v3(**p).distance(Vec3::ONE) < 0.8).count();
    let far = m.verts.iter().filter(|p| v3(**p).distance(-Vec3::ONE) < 0.8).count();
    assert!(near > far * 3, "{near} {far}");
}
#[test]
fn filters_respect_the_mask() {
    let mut m = grid(10);
    go(&mut m, &BrushSet::default(), Kind::Draw, at(Vec3::ZERO));
    let peak = high(&m);
    for _ in 0..5 {
        filter(&mut m, Filter::Smooth, 1.0, 0);
    }
    assert!(high(&m) < peak);
    mask_all(&mut m, 1.0);
    let before = m.verts.clone();
    filter(&mut m, Filter::Random, 1.0, 3);
    assert_eq!(m.verts, before);
}
