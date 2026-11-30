use super::*;
fn with(kind: ModKind) -> Modifier {
    Modifier::new(kind)
}
fn run(base: &EMesh, md: &Modifier) -> EMesh {
    let mut m = base.clone();
    apply(&mut m, md, base, false, &mut None);
    m
}
fn volume(m: &EMesh) -> f32 {
    m.triangles().iter().map(|t| v3(m.verts[t.1 as usize]).dot(v3(m.verts[t.2 as usize]).cross(v3(m.verts[t.3 as usize]))) / 6.0).sum()
}
fn linked(mesh: EMesh, rel: Mat4) -> Link {
    Link(Some(Arc::new(Linked { mesh, rel, lattice: None, key: 1 })))
}

#[test]
fn a_rest_lattice_changes_nothing_and_a_moved_point_pulls_the_shape() {
    let cube = make_box_segs(1.0, 1.0, 1.0, 4, 4, 4);
    for size in [[2u8, 2, 2], [4, 3, 5]] {
        let rest = lattice_rest(size);
        let mut md = with(ModKind::Lattice { strength: 1.0 });
        md.link = Link(Some(Arc::new(Linked { mesh: rest.clone(), rel: Mat4::from_scale(Vec3::splat(1.2)), lattice: Some(size), key: 1 })));
        let same = run(&cube, &md);
        assert!(cube.verts.iter().zip(&same.verts).all(|(a, b)| v3(*a).distance(v3(*b)) < 1e-4), "{size:?}");
        let mut pulled = rest.clone();
        for p in pulled.verts.iter_mut() {
            if p[1] > 0.49 {
                p[1] += 0.5;
            }
        }
        md.link = Link(Some(Arc::new(Linked { mesh: pulled, rel: Mat4::from_scale(Vec3::splat(1.2)), lattice: Some(size), key: 2 })));
        assert!(run(&cube, &md).bounds().max.y > 0.8, "{size:?}");
    }
}
#[test]
fn shrinkwrap_curve_and_boolean_use_the_other_shape() {
    let ball = make_sphere(2.0, 24, 12);
    let mut md = with(ModKind::Shrinkwrap { project: false, offset: 0.0, axis: 1 });
    md.link = linked(ball, Mat4::IDENTITY);
    let wrapped = run(&make_box_segs(1.0, 1.0, 1.0, 3, 3, 3), &md);
    assert!(wrapped.verts.iter().all(|p| (v3(*p).length() - 2.0).abs() < 0.08));
    let mut path = EMesh::default();
    let a = path.add_vert([0.0, 0.0, 0.0]);
    let b = path.add_vert([0.0, 4.0, 0.0]);
    path.add_wire(a, b);
    tidy_wires(&mut path);
    let mut md = with(ModKind::Curve { axis: 0 });
    md.link = linked(path, Mat4::IDENTITY);
    let bent = run(&make_box_segs(4.0, 0.2, 0.2, 8, 1, 1), &md);
    let size = bent.bounds().max - bent.bounds().min;
    assert!((size.y - 4.0).abs() < 1e-3 && size.x < 0.3, "{size}");
    let mut md = with(ModKind::Boolean { op: 0 });
    md.link = linked(make_box(1.0, 1.0, 1.0), Mat4::from_translation(Vec3::new(0.5, 0.5, 0.5)));
    let cut = run(&make_box(1.0, 1.0, 1.0), &md);
    assert!((volume(&cut) - 0.875).abs() < 1e-3, "{}", volume(&cut));
}
#[test]
fn screw_skin_remesh_and_split_make_new_geometry() {
    let mut profile = EMesh::default();
    let a = profile.add_vert([1.0, 0.0, 0.0]);
    let b = profile.add_vert([1.5, 0.0, 0.0]);
    profile.add_wire(a, b);
    tidy_wires(&mut profile);
    let disc = run(&profile, &with(ModKind::Screw { angle: 360.0, screw: 0.0, steps: 16, iterations: 1, axis: 1 }));
    assert_eq!((disc.faces.len(), disc.verts.len()), (16, 32));
    let spring = run(&profile, &with(ModKind::Screw { angle: 360.0, screw: 1.0, steps: 16, iterations: 3, axis: 1 }));
    assert!((spring.bounds().max.y - 3.0).abs() < 1e-3);
    let stick = run(&profile, &with(ModKind::Skin { radius: 0.1, smooth: 1 }));
    assert!(!stick.faces.is_empty() && meshtools::open_edges(&stick).is_empty());
    let rough = run(&make_box(2.0, 2.0, 2.0), &with(ModKind::Remesh { voxel: 0.2, smooth: 0 }));
    assert!(rough.faces.len() > 400 && (volume(&rough) - 8.0).abs() < 1.0);
    let split = run(&make_box(2.0, 2.0, 2.0), &with(ModKind::EdgeSplit { angle: 30.0, use_sharp: true }));
    assert_eq!(split.verts.len(), 24);
    let part = run(&make_box(2.0, 2.0, 2.0), &with(ModKind::Build { factor: 0.5, random: false, seed: 0 }));
    assert_eq!(part.faces.len(), 3);
}
#[test]
fn a_vertex_group_limits_a_deformer_and_drives_the_mask() {
    let mut cube = make_box(2.0, 2.0, 2.0);
    let top: Vec<(u32, f32)> = (0..8).filter(|&i| cube.verts[i as usize][1] > 0.0).map(|i| (i, 1.0)).collect();
    cube.groups.push(VGroup { name: "top".into(), w: top });
    let mut md = with(ModKind::Cast { shape: modifiers::CastShape::Sphere, factor: 1.0, radius: 0.5 });
    md.group = "top".into();
    let out = run(&cube, &md);
    for i in 0..8 {
        assert_eq!(out.verts[i] == cube.verts[i], cube.verts[i][1] < 0.0);
    }
    let mut md = with(ModKind::Mask { threshold: 0.5 });
    md.group = "top".into();
    let only = run(&cube, &md);
    assert_eq!((only.verts.len(), only.faces.len()), (4, 1));
    md.invert_group = true;
    assert!(run(&cube, &md).verts.iter().all(|p| p[1] < 0.0));
}
#[test]
fn targets_are_followed_when_they_move() {
    let mut s = BuildScene::default();
    let a = s.add_mesh_object("a", make_box(1.0, 1.0, 1.0));
    let b = s.add_mesh_object("b", make_box(1.0, 1.0, 1.0));
    s.obj_mut(b).unwrap().pos = [0.5, 0.5, 0.5];
    let mut md = with(ModKind::Boolean { op: 0 });
    md.target = Some(b);
    s.obj_mut(a).unwrap().mods.push(md);
    assert!(s.link_modifiers());
    assert!(!s.link_modifiers(), "nothing changed");
    let first = modifiers::sig(s.obj(a).unwrap(), false, false);
    s.obj_mut(b).unwrap().pos = [0.25, 0.5, 0.5];
    assert!(s.link_modifiers());
    assert_ne!(modifiers::sig(s.obj(a).unwrap(), false, false), first);
    s.delete_objects(&[b].into());
    assert!(s.link_modifiers());
    assert!(s.obj(a).unwrap().mods[0].link.0.is_none());
}
