use super::brush::{Brush, Dab, Kind, Stroke};
use super::pull::Pull;
use super::whole::{Filter, MaskChange};
use super::*;
use crate::gfx::gfx3d::transform::PropShape;
use glam::Vec2;

const SIDE: u32 = 21;

/// A flat square of two metres on the floor, `SIDE` points to a side, that looks up.
fn sheet() -> Mesh {
    let at = |i: u32| i as f32 / (SIDE - 1) as f32 * 2.0 - 1.0;
    let points = (0..SIDE * SIDE).map(|i| Vec3::new(at(i % SIDE), 0.0, at(i / SIDE))).collect();
    let cell = |(x, z): (u32, u32)| {
        let p = z * SIDE + x;
        [p, p + SIDE, p + SIDE + 1, p + 1]
    };
    let cells = (0..SIDE - 1).flat_map(|z| (0..SIDE - 1).map(move |x| (x, z)));
    Mesh::new(points, &[], cells.map(cell)).0
}
fn brush(kind: Kind) -> Brush {
    Brush {
        kind,
        radius: 0.5,
        strength: 1.0,
        falloff: PropShape::Smooth,
        symmetry: Symmetry::default(),
        is_inverse: false,
        smooths: 0.0,
        offset: 0.0,
        faces: None,
        holds_edges: false,
    }
}
fn dab(at: Vec3) -> Dab {
    Dab { at, travel: Vec3::X * 0.05, force: 1.0 }
}
/// The height of the point nearest to a place.
fn height(clay: &Clay, x: f32, z: f32) -> f32 {
    let far = |p: &&Vec3| Vec2::new(p.x, p.z).distance(Vec2::new(x, z));
    clay.mesh().points().iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap().y
}

#[test]
fn draw_lifts_what_is_under_it_and_carving_digs() {
    for (is_inverse, sign) in [(false, 1.0), (true, -1.0)] {
        let mut clay = Clay::new(sheet());
        clay.dab(&Brush { is_inverse, ..brush(Kind::Draw) }, dab(Vec3::ZERO), &mut Stroke::default());
        assert!(height(&clay, 0.0, 0.0) * sign > 0.01);
        assert_eq!((height(&clay, 0.7, 0.0), height(&clay, 0.0, -0.9)), (0.0, 0.0));
    }
}
#[test]
fn normals_and_rays_follow_the_clay() {
    let mut clay = Clay::new(sheet());
    let ray = (Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y);
    assert_eq!(clay.touch(ray).unwrap().at.y, 0.0);
    for _ in 0..10 {
        clay.dab(&brush(Kind::Draw), dab(Vec3::ZERO), &mut Stroke::default());
    }
    let top = height(&clay, 0.0, 0.0);
    assert!(top > 0.1 && (clay.touch(ray).unwrap().at.y - top).abs() < 1e-4);
    let right = clay.mesh().point_normals();
    assert!(clay.normals().iter().zip(&right).all(|(a, b)| a.distance(*b) < 1e-4));
}
#[test]
fn every_brush_does_something_and_none_breaks_the_mesh() {
    use Kind::*;
    let all = [
        Draw, Sharp, Clay, Strips, ClayThumb, Layer, Inflate, Blob, Crease, Smooth, Flatten, Fill, Scrape, Pinch, SnakeHook, Nudge, Relax,
        Cloth, Mask, FaceSet,
    ];
    for kind in all {
        let mut clay = super::Clay::new(sheet());
        // Bumps, so that those that level have something to do.
        clay.filter(Filter::Roughen, 1.0, 3);
        let was = clay.mesh().clone();
        let mut stroke = Stroke::default();
        for k in 0..5 {
            clay.dab(&brush(kind), dab(Vec3::X * k as f32 * 0.05), &mut stroke);
        }
        let is = clay.mesh();
        assert!(!stroke.is_empty() && (is.points() != was.points() || is.layers() != was.layers()), "{kind:?} does nothing");
        assert!(is.points().iter().all(|p| p.is_finite() && p.length() < 2.0), "{kind:?}");
    }
}
#[test]
fn a_mask_holds_the_points_and_hidden_faces_stay() {
    let mut clay = Clay::new(sheet());
    clay.change_mask(MaskChange::Fill);
    clay.dab(&brush(Kind::Draw), dab(Vec3::ZERO), &mut Stroke::default());
    assert_eq!(height(&clay, 0.0, 0.0), 0.0);
    clay.change_mask(MaskChange::Invert);
    assert!(clay.mesh().layer(MASK, "").is_none(), "an empty mask is no layer");
    clay.dab(&brush(Kind::Draw), dab(Vec3::ZERO), &mut Stroke::default());
    assert!(height(&clay, 0.0, 0.0) > 0.0);

    let mut mesh = sheet();
    mesh.layer_mut(HIDDEN, "").fill(true);
    let mut clay = Clay::new(mesh);
    clay.dab(&brush(Kind::Draw), dab(Vec3::ZERO), &mut Stroke::default());
    assert!(clay.has_hidden() && height(&clay, 0.0, 0.0) == 0.0);
}
#[test]
fn a_mask_grows_blurs_and_is_painted() {
    let mut clay = Clay::new(sheet());
    clay.dab(&Brush { radius: 0.15, ..brush(Kind::Mask) }, dab(Vec3::ZERO), &mut Stroke::default());
    let covered = |clay: &Clay| (0..SIDE * SIDE).filter(|p| clay.mask(*p) > 0.0).count();
    let first = covered(&clay);
    clay.change_mask(MaskChange::Grow);
    let grown = covered(&clay);
    assert!(first > 0 && grown > first);
    clay.change_mask(MaskChange::Clear);
    assert_eq!(covered(&clay), 0);
}
#[test]
fn symmetry_does_the_same_on_the_other_side_but_once_in_the_middle() {
    let mirror = Symmetry { mirror: [true, false, false], ..Symmetry::default() };
    let mut clay = Clay::new(sheet());
    let small = Brush { radius: 0.3, symmetry: mirror, ..brush(Kind::Draw) };
    clay.dab(&small, dab(Vec3::X * 0.6), &mut Stroke::default());
    assert!(height(&clay, 0.6, 0.0) > 0.0 && (height(&clay, 0.6, 0.0) - height(&clay, -0.6, 0.0)).abs() < 1e-5);

    let once = |symmetry| {
        let mut clay = Clay::new(sheet());
        clay.dab(&Brush { symmetry, ..brush(Kind::Draw) }, dab(Vec3::ZERO), &mut Stroke::default());
        height(&clay, 0.0, 0.0)
    };
    assert_eq!(once(mirror), once(Symmetry::default()));
    assert_eq!(Symmetry { around: 5, ..mirror }.sides().len(), 10);
}
#[test]
fn layer_goes_to_one_height_however_often() {
    let mut clay = Clay::new(sheet());
    let mut stroke = Stroke::default();
    for _ in 0..50 {
        clay.dab(&brush(Kind::Layer), dab(Vec3::ZERO), &mut stroke);
    }
    assert!((height(&clay, 0.0, 0.0) - 0.1).abs() < 0.01, "{}", height(&clay, 0.0, 0.0));
}
#[test]
fn a_pull_moves_from_where_it_was_taken() {
    let mut clay = Clay::new(sheet());
    let hold = clay.hold(Pull::Grab, Vec3::ZERO, (0.5, PropShape::Smooth), &Symmetry::default());
    for y in [0.4, 0.1, 0.3] {
        clay.pull(&hold, Vec3::Y * y, 0.0);
        assert!((height(&clay, 0.0, 0.0) - y).abs() < 1e-5);
    }
    clay.pull(&hold, Vec3::ZERO, 0.0);
    assert!(clay.mesh().points().iter().all(|p| p.y == 0.0));
    assert!(clay.hold(Pull::Grab, Vec3::Y * 9.0, (0.5, PropShape::Smooth), &Symmetry::default()).is_empty());
}
#[test]
fn both_sides_of_a_twist_are_mirrored() {
    let mut clay = Clay::new(sheet());
    let mirror = Symmetry { mirror: [true, false, false], ..Symmetry::default() };
    let hold = clay.hold(Pull::Twist, Vec3::X * 0.5, (0.3, PropShape::Smooth), &mirror);
    clay.pull(&hold, Vec3::ZERO, 0.5);
    let points = clay.mesh().points();
    let has = |at: Vec3| points.iter().any(|p| p.distance(at) < 1e-4);
    assert!(points.iter().all(|p| has(*p * Vec3::new(-1.0, 1.0, 1.0))));
    assert_ne!(points, sheet().points());
}
#[test]
fn a_stroke_paints_one_face_set_and_the_next_another() {
    let mut clay = Clay::new(sheet());
    let small = Brush { radius: 0.3, ..brush(Kind::FaceSet) };
    let mut stroke = Stroke::default();
    clay.dab(&small, dab(Vec3::X * 0.5), &mut stroke);
    clay.dab(&small, dab(Vec3::X * 0.6), &mut stroke);
    clay.dab(&small, dab(Vec3::X * -0.5), &mut Stroke::default());
    let sets = clay.mesh().layer(super::super::layers::FACE_SET, "").unwrap();
    assert_eq!([0, 1, 2, 3].map(|n| sets.contains(&n)), [true, true, true, false]);
}
#[test]
fn a_pull_across_the_mirror_moves_both_sides_alike() {
    let mirror = Symmetry { mirror: [true, false, false], ..Symmetry::default() };
    for kind in [Pull::Grab, Pull::Elastic, Pull::Thumb, Pull::Twist, Pull::Pose] {
        let mut clay = Clay::new(sheet());
        // Both sides hold what lies between them.
        let hold = clay.hold(kind, Vec3::new(0.15, 0.0, 0.0), (0.4, PropShape::Smooth), &mirror);
        clay.pull(&hold, Vec3::new(0.1, 0.2, 0.15), 0.5);
        let points = clay.mesh().points();
        let has = |at: Vec3| points.iter().any(|p| p.distance(at) < 1e-4);
        assert!(points.iter().all(|p| has(*p * Vec3::new(-1.0, 1.0, 1.0))), "{kind:?}");
        assert_ne!(points, sheet().points(), "{kind:?}");
    }
}
#[test]
fn on_the_mirror_nothing_is_dragged_across_it() {
    let mirror = Symmetry { mirror: [true, false, false], ..Symmetry::default() };
    let mut clay = Clay::new(sheet());
    let along = Dab { at: Vec3::ZERO, travel: Vec3::new(0.2, 0.0, 0.1), force: 1.0 };
    clay.dab(&Brush { symmetry: mirror, ..brush(Kind::Nudge) }, along, &mut Stroke::default());
    let middle = (SIDE * SIDE / 2) as usize;
    let at = clay.mesh().points()[middle];
    assert!(at.x.abs() < 1e-6 && at.z > 0.05, "{at}");
}
#[test]
fn a_crease_goes_in_when_it_carves() {
    for (is_inverse, sign) in [(false, 1.0), (true, -1.0)] {
        let mut clay = Clay::new(sheet());
        clay.dab(&Brush { is_inverse, ..brush(Kind::Crease) }, dab(Vec3::ZERO), &mut Stroke::default());
        assert!(height(&clay, 0.0, 0.0) * sign > 0.01);
    }
}
#[test]
fn a_new_search_finds_the_same_place() {
    let mut clay = Clay::new(sheet());
    let hold = clay.hold(Pull::Grab, Vec3::ZERO, (0.9, PropShape::Smooth), &Symmetry::default());
    clay.pull(&hold, Vec3::Y * 9.0, 0.0);
    let ray = (Vec3::new(0.21, 20.0, 0.13), Vec3::NEG_Y);
    let (old, was) = (clay.tree.cost(), clay.touch(ray).unwrap().at);
    clay.tidy();
    assert!(clay.tree.cost() <= old && clay.touch(ray).unwrap().at.distance(was) < 1e-4);
}
