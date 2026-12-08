use super::*;
#[test]
fn twist_bend_taper_and_stretch_change_what_they_should() {
    let tall = || {
        let mut m = make_box(1.0, 4.0, 1.0);
        for _ in 0..3 {
            let all: HashSet<usize> = (0..m.faces.len()).collect();
            subdivide_faces(&mut m, &all);
        }
        m
    };
    let with = |mode, angle: f32, factor: f32| {
        let mut m = tall();
        apply_kind(&mut m, &ModKind::SimpleDeform { mode, angle, factor, axis: 1 }, false, &mut None);
        m
    };
    let base = tall();
    let top = (0..base.verts.len()).find(|&i| base.verts[i] == [0.5, 2.0, 0.5]).expect("a top corner");
    let twisted = with(Deform::Twist, 180.0, 0.0);
    let p = Vec3::from(twisted.verts[top]);
    assert!(
        (p.y - 2.0).abs() < 1e-4 && (p.x - 0.5).abs() < 1e-4 && (p.z + 0.5).abs() < 1e-4,
        "the top turns a quarter the right-hand way round +Y: {p}"
    );
    let tapered = with(Deform::Taper, 0.0, 0.5);
    assert!((tapered.verts[top][0] - 0.75).abs() < 1e-4);
    let bent = with(Deform::Bend, 90.0, 0.0);
    let middle = (0..base.verts.len()).find(|&i| base.verts[i] == [0.0, 2.0, 0.0]).expect("the middle of the top");
    let end = Vec3::from(bent.verts[middle]);
    assert!(
        (end.x - 4.0 / std::f32::consts::FRAC_PI_2 * (1.0 - std::f32::consts::FRAC_PI_4.cos())).abs() < 1e-3
            && (end.y - 4.0 / std::f32::consts::FRAC_PI_2 * std::f32::consts::FRAC_PI_4.sin()).abs() < 1e-3,
        "the top follows a quarter circle: {end}"
    );
    let long = with(Deform::Stretch, 0.0, 1.0);
    assert!((long.bounds().max.y - 4.0).abs() < 1e-4);
    assert!(long.verts.iter().filter(|v| v[1].abs() < 1e-4).all(|v| v[0].abs() <= 0.5 / 2f32.sqrt() + 1e-3), "the middle gets thinner");
    assert_eq!(with(Deform::Bend, 0.0, 0.0).verts, base.verts);
}
#[test]
fn cast_makes_a_ball_and_displace_stays_gentle() {
    let mut m = make_box(2.0, 2.0, 2.0);
    for _ in 0..3 {
        let all: HashSet<usize> = (0..m.faces.len()).collect();
        subdivide_faces(&mut m, &all);
    }
    let mut ball = m.clone();
    apply_kind(&mut ball, &ModKind::Cast { shape: CastShape::Sphere, factor: 1.0, radius: 1.0 }, false, &mut None);
    assert!(ball.verts.iter().all(|v| (Vec3::from(*v).length() - 1.0).abs() < 1e-4));
    let mut tube = m.clone();
    apply_kind(&mut tube, &ModKind::Cast { shape: CastShape::Cylinder, factor: 1.0, radius: 1.0 }, false, &mut None);
    assert!(tube.verts.iter().filter(|v| v[0].abs() + v[2].abs() > 1e-4).all(|v| (v[0].hypot(v[2]) - 1.0).abs() < 1e-4));
    let mut rough = m.clone();
    apply_kind(&mut rough, &ModKind::Displace { strength: 0.2, midlevel: 0.5, size: 0.4, seed: 3 }, false, &mut None);
    let moved: Vec<f32> = rough.verts.iter().zip(&m.verts).map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b))).collect();
    assert!(
        moved.iter().all(|d| *d <= 0.1001) && moved.iter().filter(|d| **d > 0.01).count() > m.verts.len() / 4,
        "moves most points a little and none far"
    );
    let mut again = m.clone();
    apply_kind(&mut again, &ModKind::Displace { strength: 0.2, midlevel: 0.5, size: 0.4, seed: 3 }, false, &mut None);
    assert_eq!(again.verts, rough.verts, "the same every time");
}
#[test]
fn wireframe_leaves_a_closed_cage() {
    let mut m = make_box(2.0, 2.0, 2.0);
    apply_kind(&mut m, &ModKind::Wireframe { thickness: 0.2 }, false, &mut None);
    assert!(
        m.faces.len() > 24 && meshtools::open_edges(&m).is_empty(),
        "{} faces, {} open edges",
        m.faces.len(),
        meshtools::open_edges(&m).len()
    );
    assert!(
        !m.faces.iter().any(|f| {
            let c = m.face_center(f);
            c.abs().max_element() > 0.9 && c.abs().x + c.abs().y + c.abs().z < 1.3
        }),
        "the middles of the sides are open"
    );
}
fn half_box() -> EMesh {
    let mut m = make_box(2.0, 2.0, 2.0);
    for p in m.verts.iter_mut() {
        if p[0] < 0.0 {
            p[0] = 0.0;
        }
    }
    let side: HashSet<usize> = (0..m.faces.len()).filter(|&i| m.face_center(&m.faces[i]).x.abs() < 1e-4).collect();
    delete_faces(&mut m, &side);
    m
}
fn run(m: &EMesh, k: ModKind) -> EMesh {
    let md = Modifier::new(k);
    evaluate(m, &[&md], false).0
}
#[test]
fn mirror_welds_the_seam() {
    let h = half_box();
    let r = run(&h, ModKind::new("mirror").unwrap());
    assert_eq!(r.faces.len(), 2 * h.faces.len());
    assert_eq!(r.verts.len(), 12, "seam welded: {}", r.verts.len());
    let b = r.bounds();
    assert!((b.min.x + 1.0).abs() < 1e-4);
}
#[test]
fn subsurf_and_solidify_and_array() {
    let b = make_box(2.0, 2.0, 2.0);
    assert_eq!(run(&b, ModKind::Subsurf { levels: 2, render_levels: 2, simple: false }).faces.len(), 96);
    let p = make_plane(1.0, 1.0, 1, 1);
    let s = run(&p, ModKind::Solidify { thickness: 0.1, offset: -1.0, even: false, rim: true });
    assert_eq!(s.faces.len(), 2 + 4);
    assert_eq!(s.verts.len(), 8);
    let a = run(&b, ModKind::Array { count: 3, rel: [1.0, 0.0, 0.0], constant: [0.0; 3], merge: true });
    assert_eq!(a.faces.len(), 18);
    assert!((a.bounds().max.x - 5.0).abs() < 1e-4);
}
#[test]
fn decimate_halves() {
    let s = make_sphere(1.0, 24, 16);
    let t0 = s.tri_count();
    let r = run(&s, ModKind::Decimate { ratio: 0.5, planar: false, angle: 5.0 });
    let t = r.tri_count();
    assert!(t <= t0 / 2 + 4 && t > t0 / 4, "{t0} -> {t}");
}
#[test]
fn bevel_triangulate_weld_and_roundtrip() {
    let b = make_box(2.0, 2.0, 2.0);
    assert!(run(&b, ModKind::Bevel { width: 0.1, angle: 30.0, by_weight: false, arc: false }).faces.len() > 6);
    assert_eq!(run(&b, ModKind::Triangulate {}).faces.len(), 12);
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("a", half_box());
    s.obj_mut(id).unwrap().mods.push(Modifier::new(ModKind::new("mirror").unwrap()));
    let j = serde_json::to_string(&s.objects[0]).unwrap();
    let o: Object = serde_json::from_str(&j).unwrap();
    assert_eq!(o.mods, s.objects[0].mods);
    let old: Object = serde_json::from_str(&j.replace(",\"mods\":", ",\"x_mods\":")).unwrap();
    assert!(old.mods.is_empty(), "older files load");
    let e = s.with_modifiers(true).unwrap();
    assert_eq!(e.objects[0].mesh.verts.len(), 12);
    assert!(e.objects[0].mods.is_empty());
    {
        let mut t = s.clone();
        let v: Vec<P3> = t.objects[0].mesh.verts.iter().map(|p| [p[0], p[1] * 2.0, p[2]]).collect();
        t.objects[0].morphs.push(Morph { name: "Tall".into(), weight: 0.0, verts: v });
        let e = t.with_modifiers(true).unwrap();
        let o = &e.objects[0];
        assert_eq!(o.morphs.len(), 1, "shape key kept through Mirror");
        assert_eq!(o.morphs[0].verts.len(), o.mesh.verts.len());
        assert!(t.morphs_lost(true).is_empty());
    }
    let o = s.obj_mut(id).unwrap();
    apply(o, Some(0)).unwrap();
    assert!(o.mods.is_empty());
    assert_eq!(o.mesh.verts.len(), 12);
}
