use super::*;
fn piece_volumes(m: &EMesh) -> Vec<f32> {
    let mut root: Vec<usize> = (0..m.verts.len()).collect();
    fn find(r: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while r[i] != i {
            r[i] = r[r[i]];
            i = r[i];
        }
        i
    }
    for f in &m.faces {
        for &v in f.v.iter().skip(1) {
            let (a, b) = (find(&mut root, f.v[0] as usize), find(&mut root, v as usize));
            root[a] = b;
        }
    }
    let mut volume: std::collections::BTreeMap<usize, f32> = Default::default();
    for f in &m.faces {
        let p: Vec<Vec3> = f.v.iter().map(|&i| Vec3::from(m.verts[i as usize])).collect();
        let k = find(&mut root, f.v[0] as usize);
        for i in 1..p.len().saturating_sub(1) {
            *volume.entry(k).or_default() += p[0].dot(p[i].cross(p[i + 1])) / 6.0;
        }
    }
    volume.into_values().collect()
}
#[test]
fn every_library_shape_and_primitive_faces_outward() {
    let mut bad = vec![];
    for (kind, _) in LIBRARY {
        let m = build(kind, &[]).unwrap();
        let total: f32 = piece_volumes(&m).iter().sum();
        if total <= 0.0 {
            bad.push(format!("shape {kind}: {total}"));
        }
    }
    for p in emesh::PRIMS.iter().filter(|p| p.group.is_empty() && !p.compound && !matches!(p.key, "room" | "plane" | "tunnel")) {
        let Some(m) = emesh::make_prim(p.key) else { continue };
        let total: f32 = piece_volumes(&m).iter().sum();
        if total < -1e-4 {
            bad.push(format!("primitive {}: {total}", p.key));
        }
    }
    assert!(bad.is_empty(), "inside out: {bad:?}");
}
#[test]
fn level_path_boxes_are_not_mirrored() {
    use super::super::level::{PathKind, PathTool, path_pieces};
    for kind in [PathKind::Stairs, PathKind::Wall, PathKind::Corridor] {
        let p = PathTool { kind, ..Default::default() };
        for pts in [[Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0)], [Vec3::ZERO, Vec3::new(-1.0, 0.0, -5.0)]] {
            for m in path_pieces(&p, &pts) {
                assert!(m.determinant() > 0.0, "{kind:?} piece is mirrored");
            }
        }
    }
}
