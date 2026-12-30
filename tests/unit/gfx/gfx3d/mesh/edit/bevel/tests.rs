use super::*;
use crate::gfx::gfx3d::mesh::{layers::*, tests::*};

const FLAT: Bevel = Bevel { width: 0.1, segments: 1, shape: 0.5, clamp: true };
fn round(segments: u32) -> Bevel {
    Bevel { segments, ..FLAT }
}
fn all(count: usize) -> BTreeSet<u32> {
    (0..count as u32).collect()
}
fn edges(m: &Mesh, chosen: &BTreeSet<u32>, how: Bevel) -> Mesh {
    m.bevel(What::Edges, chosen, how, |_| 1.0).unwrap().done.mesh
}

#[test]
fn one_edge_of_a_cube() {
    let m = cube();
    let e = m.edge_between(2, 3).unwrap();
    let made = m.bevel(What::Edges, &set([e]), FLAT, |_| 1.0).unwrap();
    let out = &made.done.mesh;
    assert_eq!(sizes(out), (10, 15, 7));
    closed(out);
    assert_eq!(made.choice.pieces().len(), 1);
    assert!((volume(out) - (1.0 - 0.1 * 0.1 / 2.0)).abs() < 1e-5);
    let out = edges(&m, &set([e]), round(8));
    closed(&out);
    assert_eq!(out.face_count(), 6 + 8);
    let quarter = 0.1 * 0.1 * (1.0 - std::f32::consts::FRAC_PI_4);
    assert!((volume(&out) - (1.0 - quarter)).abs() < 2e-4, "{} has no round edge", volume(&out));
}
#[test]
fn a_whole_cube_gets_round_corners() {
    let m = cube();
    for segments in 1..=6 {
        let out = edges(&m, &all(12), round(segments));
        closed(&out);
        let corner = match segments {
            1 => 1,
            s if s % 2 == 0 => 3 * (s / 2) * (s / 2),
            s => 3 * (s / 2) * (s / 2) + 3 * (s / 2) + 1,
        };
        assert_eq!(out.face_count() as u32, 6 + 12 * segments + 8 * corner, "{segments}");
        if segments == 1 {
            continue;
        }
        // Points near the corner at 1, 1, 1 are all on a ball.
        let middle = Vec3::splat(0.9);
        for p in out.points().iter().filter(|p| p.cmpge(middle - 1e-4).all()) {
            assert!(((*p - middle).length() - 0.1).abs() < 0.0015, "{p} is {} away", (*p - middle).length());
        }
    }
}
#[test]
fn a_loop_around_the_middle_keeps_the_faces_square() {
    let m = cube().loop_cut(cube().edge_between(0, 2).unwrap(), 1, 0.0);
    let out = edges(&m.done.mesh, m.choice.pieces(), round(3));
    closed(&out);
    assert_eq!(out.face_count(), 10 + 4 * 3);
    assert!((0..out.face_count() as u32).all(|f| out.face(f).len() == 4));
    assert!((volume(&out) - 1.0).abs() < 1e-5, "nothing to round off on a flat side");
}
#[test]
fn an_edge_that_ends_in_the_middle_of_a_surface() {
    let m = with_flat_uvs(grid(4, 4));
    let e = m.edge_between(11, 12).unwrap();
    for how in [FLAT, round(4)] {
        let out = edges(&m, &set([e]), how);
        sound(&out);
        uvs_fit(&out);
        assert!((0..out.face_count() as u32).all(|f| out.face_normal(f).y > 0.99), "a face is turned over");
        let area: f32 = (0..out.face_count() as u32).map(|f| out.face_area(f).length() / 2.0).sum();
        assert!((area - 16.0).abs() < 1e-3, "{area}: faces lie over each other");
    }
}
#[test]
fn a_line_to_the_border_and_a_crossing() {
    let m = grid(4, 4);
    let line: Vec<u32> = (0..4).map(|z| m.edge_between(z * 5 + 2, z * 5 + 7).unwrap()).collect();
    let across: Vec<u32> = (0..4).map(|x| m.edge_between(10 + x, 11 + x).unwrap()).collect();
    for chosen in [line.clone(), [line, across].concat()] {
        for how in [FLAT, round(2), round(5)] {
            let out = edges(&with_flat_uvs(m.clone()), &chosen.iter().copied().collect(), how);
            sound(&out);
            uvs_fit(&out);
            let area: f32 = (0..out.face_count() as u32).map(|f| out.face_area(f).y / 2.0).sum();
            assert!((area - 16.0).abs() < 1e-3, "{area}");
            assert!((0..out.face_count() as u32).all(|f| out.face_area(f).y > 0.0));
        }
    }
}
#[test]
fn border_edges_cannot_be_bevelled() {
    let m = grid(2, 1);
    assert!(m.bevel(What::Edges, &set([m.edge_between(0, 1).unwrap()]), FLAT, |_| 1.0).is_none());
    assert!(m.bevel(What::Edges, &set([]), FLAT, |_| 1.0).is_none());
}
#[test]
fn too_wide_a_bevel_stops_in_time() {
    let m = cube();
    let out = edges(&m, &all(12), Bevel { width: 5.0, ..round(16) });
    closed(&out);
    let ball = std::f32::consts::PI / 6.0;
    assert!((volume(&out) - ball).abs() < 0.01, "{} is no ball", volume(&out));
    let out = m.bevel(What::Points, &all(8), Bevel { width: 5.0, ..FLAT }, |_| 1.0).unwrap().done.mesh;
    closed(&out);
    assert!(out.points().iter().all(|p| p.cmpge(Vec3::ZERO).all() && p.cmple(Vec3::ONE).all()));
}
#[test]
fn points_are_cut_off() {
    let m = cube();
    let made = m.bevel(What::Points, &set([7]), FLAT, |_| 1.0).unwrap();
    assert_eq!(sizes(&made.done.mesh), (10, 15, 7));
    closed(&made.done.mesh);
    assert!((volume(&made.done.mesh) - (1.0 - 0.001 / 6.0)).abs() < 1e-6);
    for segments in [2, 3, 4] {
        closed(&m.bevel(What::Points, &all(8), round(segments), |_| 1.0).unwrap().done.mesh);
    }
}
#[test]
fn shapes_from_flat_to_sharp() {
    let m = cube();
    let volumes = [0.0, 0.25, 0.5, 0.75, 1.0].map(|shape| volume(&edges(&m, &all(12), Bevel { shape, ..round(6) })));
    assert!(volumes.windows(2).all(|w| w[0] < w[1]), "{volumes:?}");
    assert!((volumes[4] - 1.0).abs() < 1e-3, "{volumes:?}");
}
#[test]
fn edges_get_their_share() {
    let m = cube();
    let (a, b) = (m.edge_between(2, 3).unwrap(), m.edge_between(0, 1).unwrap());
    let out = m.bevel(What::Edges, &set([a, b]), FLAT, |e| if e == a { 0.5 } else { 0.0 }).unwrap().done.mesh;
    assert_eq!(out.face_count(), 7);
    assert!((volume(&out) - (1.0 - 0.05 * 0.05 / 2.0)).abs() < 1e-5);
}
#[test]
fn strange_corners_stay_closed() {
    use crate::gfx::gfx3d::mesh::shapes::Shape;
    let shapes = [
        Shape::Cone { radius: 1.0, top: 0.0, height: 1.0, sides: 5, filled: true },
        Shape::Icosphere { radius: 1.0, divisions: 1 },
        Shape::Ball { radius: 1.0, sides: 7, rings: 4 },
        Shape::Torus { radius: 1.0, tube: 0.4, sides: 6, tube_sides: 4 },
    ];
    for shape in shapes {
        let m = shape.mesh();
        let count = m.edges().len() as u32;
        for (step, segments) in [(1, 1), (1, 3), (2, 2), (3, 4), (5, 2), (7, 1)] {
            let chosen = (0..count).filter(|e| e % step == 0).collect();
            let out = edges(&m, &chosen, Bevel { width: 0.05, ..round(segments) });
            closed(&out);
            assert!(out.points().iter().all(|p| p.is_finite()));
            assert!(volume(&out) < volume(&m) && volume(&out) > volume(&m) * 0.8, "{shape:?} {step} {segments}");
        }
    }
}
#[test]
fn seams_and_weights_go_on() {
    let mut m = grid(2, 2);
    let (kept, cut) = (m.edge_between(1, 4).unwrap(), m.edge_between(4, 5).unwrap());
    m.layer_mut(SEAM, "")[kept as usize] = true;
    m.layer_mut(SEAM, "")[cut as usize] = true;
    m.layer_mut(WEIGHT, "Arm").fill(0.5);
    let out = edges(&m, &set([m.edge_between(3, 4).unwrap(), cut]), round(4));
    sound(&out);
    assert_eq!(out.layer(SEAM, "").unwrap().iter().filter(|s| **s).count(), 2);
    assert!(out.layer(WEIGHT, "Arm").unwrap().iter().all(|w| (w - 0.5).abs() < 1e-5));
}
#[test]
fn a_loop_through_a_point_with_many_edges_leaves_no_hole() {
    use crate::gfx::gfx3d::mesh::shapes::Shape;
    for sides in [6, 8, 32] {
        let m = Shape::Ball { radius: 1.0, sides, rings: 8 }.mesh();
        let pole = m.topology().point_edges.row(0).to_vec();
        let half = sides as usize / 2;
        for chosen in [vec![pole[0], pole[half]], vec![pole[0], pole[2], pole[half]], vec![pole[1]], vec![pole[0], pole[1], pole[half]]] {
            for segments in 1..=4 {
                closed(&edges(&m, &chosen.iter().copied().collect(), Bevel { width: 0.02, ..round(segments) }));
            }
        }
    }
}
