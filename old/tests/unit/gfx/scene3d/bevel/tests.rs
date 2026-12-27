use super::*;
fn edge_use(m: &EMesh) -> HashMap<Edge, i32> {
    let mut h = HashMap::new();
    for f in &m.faces {
        for i in 0..f.v.len() {
            *h.entry(edge_key(f.v[i], f.v[(i + 1) % f.v.len()])).or_insert(0) += 1;
        }
    }
    h
}
fn volume(m: &EMesh) -> f32 {
    let mut v = 0.0;
    for f in &m.faces {
        for i in 1..f.v.len() - 1 {
            let (a, b, c) = (v3(m.verts[f.v[0] as usize]), v3(m.verts[f.v[i] as usize]), v3(m.verts[f.v[i + 1] as usize]));
            v += a.dot(b.cross(c)) / 6.0;
        }
    }
    v
}
fn check(m: &EMesh) {
    for (e, n) in edge_use(m) {
        assert_eq!(n, 2, "edge {e:?} used {n} times (not watertight)");
    }
    assert!(volume(m) > 0.0, "outward orientation, volume {}", volume(m));
}
#[test]
fn bevel_one_edge_of_a_box() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let et = EdgeTable::build(&m);
    let e = et.edges[0];
    let v0 = volume(&m);
    check(&m);
    let n = bevel_edges(&mut m, &[e].into(), 0.2).unwrap();
    assert_eq!(n, 1);
    check(&m);
    assert!(volume(&m) < v0 && volume(&m) > v0 * 0.9, "{} vs {v0}", volume(&m));
}
#[test]
fn bevel_all_edges_of_a_box() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let et = EdgeTable::build(&m);
    let all: HashSet<Edge> = et.edges.iter().copied().collect();
    bevel_edges(&mut m, &all, 0.2).unwrap();
    check(&m);
    assert_eq!(m.faces.len(), 6 + 12 + 8);
    assert_eq!(m.verts.len(), 24);
}
#[test]
fn bevel_segments_round_the_edge_and_stay_watertight() {
    let volumes: Vec<f32> = [1u32, 2, 5]
        .iter()
        .map(|n| {
            let mut m = make_box(2.0, 2.0, 2.0);
            let e = EdgeTable::build(&m).edges[0];
            bevel_round(&mut m, &[e].into(), 0.4, *n).unwrap();
            check(&m);
            assert_eq!(m.faces.len(), 6 + *n as usize);
            volume(&m)
        })
        .collect();
    assert!(volumes[0] < volumes[1] && volumes[1] < volumes[2] && volumes[2] < 8.0, "rounder keeps more volume: {volumes:?}");
    let mut all = make_box(2.0, 2.0, 2.0);
    let every: HashSet<Edge> = EdgeTable::build(&all).edges.into_iter().collect();
    bevel_round(&mut all, &every, 0.3, 4).unwrap();
    check(&all);
    let mut cy = make_cylinder(1.0, 2.0, 8, true, true, None);
    let et = EdgeTable::build(&cy);
    let top: HashSet<Edge> =
        et.edges.iter().copied().filter(|e| cy.verts[e.0 as usize][1] > 0.9 && cy.verts[e.1 as usize][1] > 0.9).collect();
    bevel_round(&mut cy, &top, 0.2, 3).unwrap();
    check(&cy);
}
#[test]
fn arc_mitred_corners_stay_watertight_and_add_a_curve() {
    for segments in [1u32, 4] {
        let mut sharp = make_box(2.0, 2.0, 2.0);
        let top: HashSet<Edge> = EdgeTable::build(&sharp)
            .edges
            .into_iter()
            .filter(|e| sharp.verts[e.0 as usize][1] > 0.9 && sharp.verts[e.1 as usize][1] > 0.9)
            .collect();
        let mut round = sharp.clone();
        bevel_mitred(&mut sharp, &top, 0.2, segments, 0.5, true, &|_| 1.0, 0.0).unwrap();
        bevel_mitred(&mut round, &top, 0.2, segments, 0.5, true, &|_| 1.0, 1.0).unwrap();
        check(&sharp);
        check(&round);
        assert!(round.verts.len() >= sharp.verts.len() + 12);
    }
}
#[test]
fn bevel_corner_edges_and_cylinder_ring() {
    let mut m = make_box(1.0, 1.0, 1.0);
    let et = EdgeTable::build(&m);
    let c = et.edges[0].0;
    let some: HashSet<Edge> = et.edges.iter().copied().filter(|e| e.0 == c || e.1 == c).collect();
    assert_eq!(some.len(), 3);
    bevel_edges(&mut m, &some, 0.1).unwrap();
    check(&m);
    let mut cy = make_cylinder(1.0, 2.0, 8, true, true, None);
    let et = EdgeTable::build(&cy);
    let top: HashSet<Edge> =
        et.edges.iter().copied().filter(|e| cy.verts[e.0 as usize][1] > 0.9 && cy.verts[e.1 as usize][1] > 0.9).collect();
    assert_eq!(top.len(), 8);
    bevel_edges(&mut cy, &top, 0.1).unwrap();
    check(&cy);
}
