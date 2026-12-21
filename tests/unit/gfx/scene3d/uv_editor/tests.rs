use super::*;
#[test]
fn grid_keeps_every_face_in_its_own_cell() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    unwrap_grid(&mut m, &all, 0.0);
    for f in &m.faces {
        assert!(!f.tx.auto);
        for u in &f.uv {
            assert!(u[0] >= -1e-4 && u[0] <= 1.0001 && u[1] >= -1e-4 && u[1] <= 1.0001, "{u:?}");
        }
    }
    let cell = |f: &emesh::Face| {
        let c = bounds(f.uv.iter().copied());
        (((c.0[0] + 0.01) * 3.0) as i32, ((c.0[1] + 0.01) * 2.0) as i32)
    };
    let cells: HashSet<_> = m.faces.iter().map(cell).collect();
    assert_eq!(cells.len(), 6);
}
#[test]
fn view_projection_fills_the_square() {
    let mut m = emesh::make_box(2.0, 4.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    project_view(&mut m, &all, Vec3::X, Vec3::Y);
    let (a, b) = bounds(m.faces.iter().flat_map(|f| f.uv.iter().copied()));
    assert!(a[0].abs() < 1e-4 && a[1].abs() < 1e-4);
    assert!((b[1] - 1.0).abs() < 1e-4);
    assert!((b[0] - 0.5).abs() < 1e-4, "keeps its proportions: {b:?}");
}
#[test]
fn mirrored_side_copies_the_layout() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    unwrap_grid(&mut m, &all, 0.0);
    assert_eq!(share_mirrored(&mut m, &all), 1);
    let (l, r) = (m.faces.iter().find(|f| m.face_center(f).x < -0.5).unwrap(), m.faces.iter().find(|f| m.face_center(f).x > 0.5).unwrap());
    for (k, v) in l.v.iter().enumerate() {
        let p = emesh::v3(m.verts[*v as usize]);
        let o = r.v.iter().position(|w| (emesh::v3(m.verts[*w as usize]) - Vec3::new(-p.x, p.y, p.z)).length() < 0.01).unwrap();
        assert_eq!(l.uv[k], r.uv[o]);
    }
}
#[test]
fn welded_finds_shared_corners_only_at_the_same_spot() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    for f in &mut m.faces {
        f.uv = vec![[0.0, 0.0]; f.v.len()];
    }
    let all: Vec<usize> = (0..6).collect();
    assert_eq!(welded(&m, &all, (0, 0)).len(), 3);
    m.faces[1].uv = vec![[0.5, 0.5]; m.faces[1].v.len()];
    assert!(welded(&m, &all, (0, 0)).len() <= 3);
}
#[test]
fn round_projection_wraps() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    project_round(&mut m, &all, 0);
    assert!(m.faces.iter().all(|f| f.uv.len() == f.v.len() && f.uv.iter().all(|u| u[1] >= -0.001 && u[1] <= 1.001)));
    project_round(&mut m, &all, 1);
    assert!(m.faces.iter().all(|f| f.uv.iter().all(|u| u[1] >= -0.001 && u[1] <= 1.001)));
}
#[test]
fn layout_png_draws_the_uv_edges_and_leaves_faces_empty() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    unwrap_grid(&mut m, &all, 0.0);
    let (w, h) = (64u32, 64u32);
    let (_, _, px) = crate::imgfmt::decode_rgba(&layout_png(&m, &all, w, h)).unwrap();
    // The same mapping as layout_png: u 0..1 to pixels 0..w-1, v upwards.
    let alpha = |u: f32, v: f32| {
        let (x, y) = ((u * (w - 1) as f32) as u32, ((1.0 - v) * (h - 1) as f32) as u32);
        px[((y * w + x) * 4 + 3) as usize]
    };
    for &i in &all {
        let f = &m.faces[i];
        for uv in &f.uv {
            assert_eq!(alpha(uv[0], uv[1]), 255, "face {i}: corner {uv:?} is drawn");
        }
        let n = f.uv.len() as f32;
        let mid = f.uv.iter().fold([0.0, 0.0], |a, b| [a[0] + b[0] / n, a[1] + b[1] / n]);
        assert_eq!(alpha(mid[0], mid[1]), 0, "face {i}: only the edges are drawn, the inside stays clear");
    }
}
