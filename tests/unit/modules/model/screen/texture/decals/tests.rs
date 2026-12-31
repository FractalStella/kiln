use super::*;

const AT: Spot = Spot { middle: Vec2::new(100.0, 50.0), height: 20.0, wide: 1.0, turn: 0.0, is_flipped: false };

#[test]
fn a_drag_moves_sizes_and_turns_about_the_middle() {
    let (from, to) = (Vec2::new(110.0, 50.0), Vec2::new(120.0, 50.0));
    assert!(dragged(AT, Grip::Move, from, to, false).middle == Vec2::new(110.0, 50.0));
    assert_eq!(dragged(AT, Grip::Size, from, to, false).height, 40.0);
    assert_eq!(within(dragged(AT, Grip::Size, from, AT.middle, false), false).height, *TEXELS.start());
    let turned = dragged(AT, Grip::Turn, from, Vec2::new(100.0, 60.0), false);
    assert!((turned.turn - 90.0).abs() < 0.01);
    let even = dragged(AT, Grip::Turn, from, Vec2::new(110.0, 52.5), true);
    assert_eq!(even.turn, 15.0);
}
#[test]
fn a_side_makes_it_wider_or_higher_alone() {
    let (from, to) = (Vec2::new(110.0, 50.0), Vec2::new(120.0, 50.0));
    let size = |s: Spot| s.size(2.0).round().to_array();
    assert_eq!(size(dragged(AT, Grip::Wide, from, to, false)), [80.0, 20.0]);
    assert_eq!(size(dragged(AT, Grip::High, Vec2::new(100.0, 60.0), Vec2::new(100.0, 80.0), false)), [40.0, 60.0]);
    // Along its own sides when it is turned.
    let turned = Spot { turn: 90.0, ..AT };
    assert_eq!(size(dragged(turned, Grip::Wide, Vec2::new(100.0, 60.0), Vec2::new(100.0, 70.0), false)), [80.0, 20.0]);
}
fn on(normal: Vec3) -> Anchor {
    Anchor { object: 1, at: [1.0, 2.0, 3.0], normal: normal.into(), up: [0.0, 1.0, 0.0], mirror: false }
}
#[test]
fn a_decal_stands_upright_on_a_wall_and_a_ray_finds_its_place() {
    let wall = Plane::new(&on(Vec3::Z), Mat4::IDENTITY);
    assert!(wall.right.distance(Vec3::X) < 1e-6 && wall.up.distance(Vec3::Y) < 1e-6);
    let p = Vec2::new(0.5, 0.25);
    let there = wall.place(p);
    assert!(there.distance(Vec3::new(1.5, 1.75, 3.0)) < 1e-6);
    assert!(wall.hit((there + Vec3::Z, Vec3::NEG_Z)).unwrap().distance(p) < 1e-5);
    assert!(wall.hit((there + Vec3::Z, Vec3::X)).is_none());
    let floor = Plane::new(&on(Vec3::Y), Mat4::IDENTITY);
    assert!(floor.up.distance(Vec3::NEG_Z) < 1e-6 && floor.right.distance(Vec3::X) < 1e-6);
}
#[test]
fn a_decal_turns_and_grows_with_its_object() {
    let world = Mat4::from_rotation_z(90.0_f32.to_radians()) * Mat4::from_scale(Vec3::new(2.0, 3.0, 1.0));
    let wall = Plane::new(&on(Vec3::Z), world);
    let p = Vec2::new(0.5, 0.25);
    // 1.5 along its x is 3 up in the world, 1.75 along its y is 5.25 to the left.
    assert!(wall.place(p).distance(Vec3::new(-5.25, 3.0, 3.0)) < 1e-5);
    assert!(wall.hit((wall.place(p) + Vec3::Z, Vec3::NEG_Z)).unwrap().distance(p) < 1e-5);
    assert!(wall.scale(&AT).distance(Vec2::new(2.0, 3.0)) < 1e-5);
    assert!(wall.scale(&Spot { turn: 90.0, ..AT }).distance(Vec2::new(3.0, 2.0)) < 1e-5);
    // Made larger by as much as the object makes it smaller, it is as large as before.
    let same = grown(AT, 1.0 / wall.scale(&AT)).size(2.0) * wall.scale(&AT);
    assert!(same.distance(AT.size(2.0)) < 1e-4);
}
#[test]
fn a_flat_box_has_no_handles_over_its_middle() {
    let count = |w: f32, h: f32| sides([(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(Pos2::from)).count();
    assert_eq!([count(200.0, 200.0), count(200.0, 40.0), count(200.0, 20.0)], [4, 2, 0]);
}
