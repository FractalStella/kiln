use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

/// The piece whose middle is nearest to a place.
fn at(m: &Mesh, kind: Element, p: Vec3) -> u32 {
    let far = |i: &u32| m.middle_of(kind, *i).distance(p);
    (0..super::super::choice::count(kind, m)).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
}

#[test]
fn the_way_is_the_shortest_and_goes_from_piece_to_piece() {
    let m = Shape::Grid { size: 4.0, across: 4, deep: 4 }.mesh();
    for kind in [Element::Point, Element::Edge, Element::Face] {
        let (from, to) = (at(&m, kind, Vec3::new(-2.0, 0.0, -2.0)), at(&m, kind, Vec3::new(2.0, 0.0, -2.0)));
        let way = m.shortest_path(kind, from, to).unwrap();
        assert_eq!((way.last(), way.first()), (Some(&from), Some(&to)));
        assert!(way.windows(2).all(|w| m.beside(kind, w[0]).contains(&w[1])), "{kind:?}: {way:?}");
        let long: f32 = way.windows(2).map(|w| m.middle_of(kind, w[0]).distance(m.middle_of(kind, w[1]))).sum();
        let straight = m.middle_of(kind, from).distance(m.middle_of(kind, to));
        // From one edge to the next in a row it goes around a corner.
        assert!(kind == Element::Edge || (long - straight).abs() < 1e-3, "{kind:?}: {long} of {straight}");
        assert_eq!(m.shortest_path(kind, from, from), Some(vec![from]));
    }
}
#[test]
fn there_is_no_way_to_another_part() {
    let one = Shape::Cube { size: 1.0 }.mesh();
    let faces = |by: u32| (0..6).map(|f| one.face(f).iter().map(|p| p + by).collect::<Vec<_>>()).collect::<Vec<_>>();
    let points = one.points().iter().copied().chain(one.points().iter().map(|p| *p + Vec3::X * 5.0)).collect();
    let (two, _) = Mesh::new(points, &[], [faces(0), faces(8)].concat());
    assert_eq!(two.shortest_path(Element::Point, 0, 8), None);
    assert!(two.shortest_path(Element::Point, 0, 7).is_some());
}
