use super::*;
fn closed(m: &EMesh) -> bool {
    EdgeTable::build(m).faces.iter().all(|f| f[1] != u32::MAX)
}
fn outward(m: &EMesh) -> bool {
    let c = m.centroid(&(0..m.verts.len() as u32).collect::<Vec<_>>());
    m.faces.iter().all(|f| m.face_normal(f).dot(m.face_center(f) - c) > -1e-4)
}
#[test]
fn box_is_closed_and_outward() {
    let m = make_box(2.0, 2.0, 2.0);
    assert!(closed(&m) && outward(&m) && m.verts.len() == 8 && m.faces.len() == 6);
}
#[test]
fn every_prim_is_made_of_real_faces() {
    for p in PRIMS {
        let m = make_prim(p.key).unwrap();
        assert!(!m.faces.is_empty(), "{}", p.key);
        for f in &m.faces {
            assert!(f.v.iter().all(|&i| (i as usize) < m.verts.len()), "{}: a face points past the vertices", p.key);
            assert!(f.v.iter().collect::<HashSet<_>>().len() >= 3, "{}: a face has fewer than three corners", p.key);
            assert!(f.uv.is_empty() || f.uv.len() == f.v.len(), "{}: a face has a UV per corner or none", p.key);
        }
    }
}
#[test]
fn convex_prims_outward() {
    for k in ["box", "cylinder", "sphere", "cone", "pyramid", "prism"] {
        let m = make_prim(k).unwrap();
        assert!(outward(&m), "{k}");
        assert!(closed(&m), "{k} closed");
    }
}
#[test]
fn extrude_adds_walls() {
    let mut m = make_box(1.0, 1.0, 1.0);
    let top: HashSet<usize> = [4].into();
    extrude_faces(&mut m, &top, 1.0);
    assert_eq!(m.faces.len(), 10);
    assert_eq!(m.verts.len(), 12);
    assert!(closed(&m));
}
#[test]
fn inset_and_subdivide() {
    let mut m = make_box(1.0, 1.0, 1.0);
    inset_faces(&mut m, &[0].into(), 0.25);
    assert_eq!(m.faces.len(), 10);
    subdivide_faces(&mut m, &[0].into());
    assert_eq!(m.faces.len(), 13);
}
#[test]
fn loop_cut_box() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let c = loop_cut(&mut m, (0, 1), 1);
    assert_eq!(c.len(), 4);
    assert_eq!(m.faces.len(), 10);
    assert!(closed(&m));
}
#[test]
fn merge_welds() {
    let mut m = make_box(1.0, 1.0, 1.0);
    let mut b = make_box(1.0, 1.0, 1.0);
    for f in &mut b.faces {
        for i in &mut f.v {
            *i += 8;
        }
    }
    m.verts.extend(b.verts.clone());
    m.faces.extend(b.faces);
    merge_verts(&mut m, 0.001, None);
    assert_eq!(m.verts.len(), 8);
}
#[test]
fn symmetrize_mirrors() {
    let mut m = make_box(2.0, 2.0, 2.0);
    for p in m.verts.iter_mut() {
        p[0] += 1.0;
    }
    symmetrize(&mut m, 1.0, 0);
    let b = m.bounds();
    assert!((b.min.x + 2.0).abs() < 1e-3 && (b.max.x - 2.0).abs() < 1e-3);
}
#[test]
fn humanoid_is_one_tree_of_closed_parts() {
    let s = humanoid_spec(1.0);
    let roots = s.iter().filter(|p| p.parent.is_none()).count();
    assert_eq!(roots, 1, "one root part, so posing the root moves the whole figure");
    for (i, p) in s.iter().enumerate() {
        if let Some(parent) = &p.parent {
            assert!(s[..i].iter().any(|q| &q.name == parent), "{} comes after its parent {parent}", p.name);
        }
        assert!(closed(&p.mesh), "{} is closed", p.name);
    }
    let joined = make_humanoid_joined();
    assert_eq!(joined.faces.len(), s.iter().map(|p| p.mesh.faces.len()).sum::<usize>(), "joining keeps every face");
}
#[test]
fn uv_projection_top() {
    let m = make_box(2.0, 2.0, 2.0);
    let f = &m.faces[4];
    let uv = project_face(&m, f, [1.0; 3], 64, 64, 32.0);
    assert!(uv.iter().all(|u| u[0].abs() <= 1.0 + 1e-4));
}
