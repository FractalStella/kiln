use super::super::{Mesh, layers::*, tests::*};
use glam::Vec3;

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-4
}
#[test]
fn faces_look_out() {
    let m = cube();
    assert!(near(m.face_normal(0), Vec3::Y));
    for f in 0..6 {
        assert!(m.face_normal(f).dot(m.face_centre(f) - Vec3::splat(0.5)) > 0.4, "{f}");
    }
    for (p, n) in m.points().iter().zip(m.point_normals()) {
        assert!(near(n, (*p - Vec3::splat(0.5)).normalize()));
    }
}
#[test]
fn smooth_shading_breaks_at_sharp_edges() {
    let mut m = cube();
    let flat = m.corner_normals();
    assert!((0..6).all(|f| m.corners(f).all(|c| near(flat[c], m.face_normal(f)))));
    m.layer_mut(SMOOTH, "").fill(true);
    let smooth = m.corner_normals();
    assert!((0..24).all(|c| near(smooth[c], (m.point(m.corner_point(c as u32)) - Vec3::splat(0.5)).normalize())));
    // Sharp all around the top: it is flat again, and the sides stay smooth among themselves.
    for e in m.face_edges(0).to_vec() {
        m.layer_mut(SHARP, "")[e as usize] = true;
    }
    let cut = m.corner_normals();
    assert!(m.corners(0).all(|c| near(cut[c], Vec3::Y)));
    let side = m.corners(2).find(|c| m.corner_point(*c as u32) == 7).unwrap();
    assert!(near(cut[side], Vec3::new(1.0, 0.0, 1.0).normalize()));
}
#[test]
fn hollow_faces_are_covered_once() {
    // An L, an arrow head with four corners, and the L again a tenth of a millimetre large.
    let l = [[0, 0], [2, 0], [2, 1], [1, 1], [1, 2], [0, 2]].map(|[x, y]| Vec3::new(x as f32, y as f32, 0.0));
    let arrow = [[0, 0], [2, -1], [1, 0], [2, 1]].map(|[x, y]| Vec3::new(x as f32, y as f32, 0.0));
    for (points, area) in [(l.to_vec(), 3.0), (arrow.to_vec(), 1.0), (l.map(|p| p * 5e-5).to_vec(), 3.0 * 25e-10)] {
        for turn in 0..points.len() {
            let mut points = points.clone();
            points.rotate_left(turn);
            let around: Vec<u32> = (0..points.len() as u32).collect();
            let (m, _) = Mesh::new(points, &[], [around]);
            let t = m.triangles();
            assert_eq!(t.corners.len(), m.corner_count() - 2);
            let mut sum = 0.0;
            for [a, b, c] in t.corners.iter().map(|t| t.map(|c| m.point(m.corner_point(c)))) {
                let part = (b - a).cross(c - a).z * 0.5;
                assert!(part >= 0.0, "a triangle looks the wrong way, turned {turn}");
                sum += part;
            }
            assert!((sum / area - 1.0).abs() < 1e-3, "{sum} instead of {area}, turned {turn}");
        }
    }
}
#[test]
fn a_ray_finds_the_face() {
    let hit = cube().pick_surface().raycast(Vec3::new(0.3, 5.0, 0.6), Vec3::NEG_Y, f32::INFINITY).unwrap();
    assert_eq!(hit.face, 0);
    assert!((hit.t - 4.0).abs() < 1e-5);
}
#[test]
fn faces_without_area_bend_no_normals() {
    let mut m = cube();
    m.layer_mut(SMOOTH, "").fill(true);
    let before = m.point_normals();
    // Nothing has moved yet: the walls have no area.
    let done = m.extrude_faces(&[4]);
    let stayed = done.points[0].unwrap() as usize;
    assert!(near(done.mesh.point_normals()[stayed], before[0]));
    let bottom = done.mesh.face_normal(done.faces[4].unwrap());
    let lifted = done.mesh.corners(done.faces[4].unwrap()).start;
    assert!(near(done.mesh.corner_normals()[lifted], bottom));
}
