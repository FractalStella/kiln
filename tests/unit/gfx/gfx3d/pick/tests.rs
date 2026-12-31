use super::*;

/// A ball of triangles, and the number of the face (two triangles) each is part of.
fn ball(at: Vec3, radius: f32) -> (Vec<[Vec3; 3]>, Vec<u32>) {
    let point = |i: u32, k: u32| {
        let (a, b) = (i as f32 / 24.0 * std::f32::consts::TAU, k as f32 / 16.0 * std::f32::consts::PI);
        at + radius * Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin())
    };
    let quads = (0..24).flat_map(|i| (0..16).map(move |k| (i, k)));
    let tris = quads.flat_map(|(i, k)| {
        let (a, b, c, d) = (point(i, k), point(i + 1, k), point(i + 1, k + 1), point(i, k + 1));
        [[a, b, c], [a, c, d]]
    });
    let tris: Vec<_> = tris.collect();
    let face = (0..tris.len() as u32).map(|t| t / 2).collect();
    (tris, face)
}
#[test]
fn raycast_matches_bruteforce() {
    let mut tris = ball(Vec3::ZERO, 1.0).0;
    tris.extend(ball(Vec3::new(0.3, 0.0, 2.0), 0.4).0);
    let b = MeshBvh::new(tris.clone(), (0..tris.len() as u32).collect());
    for i in 0..200 {
        let a = i as f32 * 0.37;
        let o = Vec3::new(a.sin() * 5.0, (a * 1.3).cos() * 3.0, a.cos() * 5.0);
        let d = (Vec3::new(0.1, 0.0, 0.5) - o).normalize();
        let brute = tris.iter().filter_map(|t| tri_hit(t, o, d)).fold(f32::INFINITY, f32::min);
        let h = b.raycast(o, d, f32::INFINITY).map_or(f32::INFINITY, |h| h.t);
        assert!((brute - h).abs() < 1e-4 || (brute.is_infinite() && h.is_infinite()), "{i}: {brute} vs {h}");
    }
}

/// Balls, wires, bones and markers in a row along Z.
struct Row(Vec<Shape>);
impl Bodies for Row {
    type Id = char;
    fn count(&self) -> usize {
        self.0.len()
    }
    fn id(&self, i: usize) -> char {
        char::from(b'a' + i as u8)
    }
    fn world(&self, i: usize) -> Mat4 {
        Mat4::from_translation(Vec3::Z * i as f32 * -4.0)
    }
    fn shape(&self, i: usize) -> Shape {
        self.0[i]
    }
    fn key(&self, _: usize) -> u64 {
        0
    }
    fn bounds(&self, i: usize) -> Option<(Vec3, Vec3)> {
        (!matches!(self.0[i], Shape::Surface)).then_some((Vec3::NEG_ONE, Vec3::ONE))
    }
    fn surface(&self, _: usize) -> MeshBvh {
        let (tris, face) = ball(Vec3::ZERO, 1.0);
        MeshBvh::new(tris, face)
    }
    fn wires(&self, _: usize) -> Vec<(Vec3, Vec3)> {
        vec![(Vec3::NEG_X, Vec3::X)]
    }
}
#[test]
fn the_nearest_thing_let_through_is_picked() {
    let row = Row(vec![Shape::Marker, Shape::Surface, Shape::Wires, Shape::Surface]);
    let mut picker = Picker::default();
    let ray = (Vec3::new(0.01, 0.0, 10.0), Vec3::NEG_Z);
    let mut order = vec![];
    while let Some(hit) = picker.pick(&row, ray, &|i| !order.contains(&row.id(i))) {
        order.push(hit.id);
    }
    assert_eq!(order, ['a', 'b', 'c', 'd']);
    let ball = picker.pick(&row, ray, &|i| i == 1).unwrap();
    assert!((ball.t - 13.0).abs() < 0.02 && ball.face.is_some() && ball.normal.z.abs() > 0.9);
    assert!(picker.pick(&row, (Vec3::new(3.0, 0.0, 10.0), Vec3::NEG_Z), &|_| true).is_none());
}
#[test]
fn a_bone_wins_from_the_mesh_around_it() {
    let row = Row(vec![Shape::Surface, Shape::Bone { length: 1.0, width: |_, _| 0.1 }]);
    let ray = (Vec3::new(0.0, 0.5, 10.0), Vec3::NEG_Z);
    let mut picker = Picker::default();
    let click = |picker: &mut Picker<char>| picker.pick_select(&row, ray, &|i| i == 0, &|i| i == 1).unwrap().id;
    assert_eq!(click(&mut picker), 'a', "this bone stands behind the ball");
    let near = Row(vec![Shape::Bone { length: 1.0, width: |_, _| 0.1 }, Shape::Surface]);
    assert_eq!(Picker::default().pick_select(&near, ray, &|i| i == 1, &|i| i == 0).unwrap().id, 'a');
}
#[test]
fn a_ray_meets_a_plane_only_in_front() {
    let down = (Vec3::Y * 2.0, Vec3::NEG_Y);
    assert_eq!(ray_plane(down, Vec3::ZERO, Vec3::Y), Some(Vec3::ZERO));
    assert_eq!(ray_plane(down, Vec3::Y * 3.0, Vec3::Y), None);
    assert_eq!(plane_distance(down, Vec3::Y * 3.0, Vec3::Y), Some(-1.0));
    assert_eq!(plane_distance(down, Vec3::ZERO, Vec3::X), None);
}
#[test]
fn a_line_meets_a_triangle_behind_it_and_a_little_beside() {
    let t = [Vec3::ZERO, Vec3::X, Vec3::Z];
    let up = |x: f32| (Vec3::new(x, 1.0, 0.5), Vec3::Y);
    assert_eq!(line_triangle(up(0.25), &t, 0.0), Some(-1.0));
    assert_eq!(tri_hit(&t, up(0.25).0, Vec3::Y), None);
    assert_eq!((line_triangle(up(-5e-6), &t, 0.0), line_triangle(up(-5e-6), &t, 1e-5)), (None, Some(-1.0)));
}
#[test]
fn the_nearest_place_is_found_from_inside_and_far_away() {
    let mesh = crate::gfx::gfx3d::mesh::shapes::Shape::Cube { size: 2.0 }.mesh().pick_surface();
    for (from, to) in [(Vec3::new(50.0, 0.0, 0.0), Vec3::X), (Vec3::new(0.0, 0.6, 0.0), Vec3::Y), (Vec3::splat(3.0), Vec3::ONE)] {
        assert!(mesh.nearest(from).unwrap().0.distance(to) < 1e-4, "{from}");
    }
}
