use super::*;
fn uv_area(m: &EMesh, f: usize) -> f64 {
    let uv = &m.faces[f].uv;
    (0..uv.len())
        .map(|i| {
            let (a, b) = (uv[i], uv[(i + 1) % uv.len()]);
            f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1])
        })
        .sum::<f64>()
        * 0.5
}
fn solid_area(m: &EMesh, f: usize) -> f64 {
    f64::from(emesh::newell_raw(&m.verts, &m.faces[f]).length()) * 0.5
}
fn inside(m: &EMesh) -> bool {
    m.faces.iter().all(|f| f.uv.iter().all(|u| (-1e-4..=1.0001).contains(&u[0]) && (-1e-4..=1.0001).contains(&u[1])))
}
fn same_density(m: &EMesh) -> (f64, f64) {
    let r: Vec<f64> = (0..m.faces.len()).map(|f| uv_area(m, f).abs() / solid_area(m, f)).collect();
    (r.iter().copied().fold(f64::MAX, f64::min), r.iter().copied().fold(0.0, f64::max))
}
fn covers(m: &EMesh, f: usize, p: [f32; 2]) -> bool {
    crate::geom::inside_polygon(p, m.faces[f].uv.iter().copied())
}
fn no_two_faces_share_space(m: &EMesh) {
    for f in 0..m.faces.len() {
        let n = m.faces[f].uv.len() as f32;
        let mid = m.faces[f].uv.iter().fold([0.0, 0.0], |a, u| [a[0] + u[0] / n, a[1] + u[1] / n]);
        for g in 0..m.faces.len() {
            if g != f {
                assert!(!covers(m, g, mid), "face {f} lies under face {g}");
            }
        }
    }
}

#[test]
fn seams_survive_saving_and_renumbered_corners() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let far = m.faces.iter().position(|f| !f.v.contains(&0)).expect("a face away from corner 0");
    let cut = emesh::edge_key(m.faces[far].v[0], m.faces[far].v[1]);
    mark(&mut m, &[cut].into(), true);
    let ends = |m: &EMesh| {
        let mut e = [m.verts[m.seams[0][0] as usize], m.verts[m.seams[0][1] as usize]];
        e.sort_by(|a, b| a.iter().zip(b).fold(std::cmp::Ordering::Equal, |o, (x, y)| o.then(x.total_cmp(y))));
        e
    };
    let before = ends(&m);
    let bytes = crate::gfx::scene3d::model::encode_mesh(&m, &[]);
    let back = crate::gfx::scene3d::model::decode_mesh(&bytes, &mut []).expect("reads back");
    assert_eq!(back.seams, m.seams);
    emesh::delete_verts(&mut m, &[0].into());
    assert_eq!((m.seams.len(), ends(&m)), (1, before));
    let mut joined = emesh::make_box(1.0, 1.0, 1.0);
    emesh::append_mesh(&mut joined, &m, &|p| p, false);
    assert_eq!(joined.seams.len(), 1);
    assert!(joined.seams[0].iter().all(|v| *v >= 8));
}
#[test]
fn islands_even_out_and_pack_inside_the_square() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    unwrap(&mut m, &all, 0.01).unwrap();
    assert_eq!(uv_islands(&m, &all).len(), 6);
    for u in m.faces[2].uv.iter_mut() {
        u[0] = u[0] * 3.0 + 5.0;
        u[1] = u[1] * 3.0;
    }
    assert_eq!(average_island_scale(&mut m, &all), 6);
    let (lo, hi) = same_density(&m);
    assert!(hi / lo < 1.01, "{lo} {hi}");
    assert_eq!(pack_islands(&mut m, &all, 0.01), 6);
    assert!(inside(&m));
    no_two_faces_share_space(&m);
    let mut strip = emesh::make_plane(2.0, 2.0, 3, 1);
    let every: Vec<usize> = (0..3).collect();
    unwrap(&mut strip, &every, 0.0).unwrap();
    assert_eq!(uv_islands(&strip, &every).len(), 1);
}
#[test]
fn a_flat_grid_stays_flat_and_square() {
    let mut m = emesh::make_plane(2.0, 2.0, 4, 4);
    let all: Vec<usize> = (0..m.faces.len()).collect();
    assert_eq!(unwrap(&mut m, &all, 0.0).unwrap(), 1);
    assert!(inside(&m));
    let sides: Vec<f32> = m
        .faces
        .iter()
        .flat_map(|f| {
            (0..4).map(move |i| {
                let (a, b) = (f.uv[i], f.uv[(i + 1) % 4]);
                (a[0] - b[0]).hypot(a[1] - b[1])
            })
        })
        .collect();
    assert!(sides.iter().all(|s| (s - 0.25).abs() < 0.003), "every square keeps its shape: {sides:?}");
    assert!((0..m.faces.len()).all(|f| uv_area(&m, f) > 0.0), "seen from its front the layout is not mirrored (V points up)");
    no_two_faces_share_space(&m);
}
#[test]
fn a_cube_without_seams_gives_six_equal_islands() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let all: Vec<usize> = (0..6).collect();
    assert_eq!(unwrap(&mut m, &all, 0.01).unwrap(), 6);
    assert!(inside(&m));
    no_two_faces_share_space(&m);
    let (lo, hi) = same_density(&m);
    assert!(hi / lo < 1.01, "same texel density on every face: {lo} {hi}");
}
#[test]
fn seams_cut_a_cylinder_into_a_strip_and_two_caps() {
    let mut m = emesh::make_cylinder(1.0, 2.0, 16, true, true, None);
    let all: Vec<usize> = (0..m.faces.len()).collect();
    let caps: HashSet<usize> = all.iter().copied().filter(|&f| m.faces[f].v.len() > 4).collect();
    assert_eq!(caps.len(), 2);
    let mut cut: HashSet<Edge> = emesh::edges_of_faces(&m, &caps);
    let upright = emesh::EdgeTable::build(&m)
        .edges
        .into_iter()
        .find(|e| {
            let (a, b) = (v3(m.verts[e.0 as usize]), v3(m.verts[e.1 as usize]));
            (a.x - b.x).abs() < 1e-4 && (a.z - b.z).abs() < 1e-4 && (a.y - b.y).abs() > 1.0
        })
        .expect("an upright edge");
    cut.insert(upright);
    assert_eq!(mark(&mut m, &cut, true), 33);
    assert_eq!(unwrap(&mut m, &all, 0.005).unwrap(), 3);
    assert!(inside(&m));
    no_two_faces_share_space(&m);
    let strip: Vec<usize> = all.iter().copied().filter(|f| !caps.contains(f)).collect();
    let (lo, hi) = strip
        .iter()
        .flat_map(|&f| m.faces[f].uv.iter())
        .fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), u| ([a[0].min(u[0]), a[1].min(u[1])], [b[0].max(u[0]), b[1].max(u[1])]));
    let ratio = (hi[0] - lo[0]) / (hi[1] - lo[1]);
    let around = 16.0 * 2.0 * (std::f32::consts::PI / 16.0).sin();
    assert!((ratio - around / 2.0).abs() < 0.05, "the side unrolls to its real length: {ratio} against {}", around / 2.0);
    let (lo, hi) = same_density(&m);
    assert!(hi / lo < 1.05, "{lo} {hi}");
    assert_eq!(mark(&mut m, &cut, false), 33);
    assert!(m.seams.is_empty());
}
#[test]
fn an_uncut_tube_and_a_ball_still_unwrap_without_overlap() {
    for mut m in [emesh::make_cylinder(1.0, 2.0, 12, false, false, None), emesh::make_sphere(1.0, 12, 8)] {
        let all: Vec<usize> = (0..m.faces.len()).collect();
        let islands = unwrap(&mut m, &all, 0.005).unwrap();
        assert!(islands > 1 && inside(&m), "{islands}");
        assert!(m.faces.iter().all(|f| !f.tx.auto && f.uv.len() == f.v.len() && f.uv.iter().all(|u| u[0].is_finite() && u[1].is_finite())));
    }
}
#[test]
fn only_the_chosen_faces_move_and_nothing_chosen_is_refused() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let next = (1..6).find(|&g| m.faces[g].v.iter().filter(|v| m.faces[0].v.contains(v)).count() == 2).expect("a neighbour");
    let other = (1..6).find(|&g| g != next).unwrap();
    let before = m.faces[other].uv.clone();
    assert_eq!(unwrap(&mut m, &[0, next], 0.01).unwrap(), 1);
    assert_eq!(m.faces[other].uv, before);
    assert!(unwrap(&mut m, &[], 0.01).is_err());
}
