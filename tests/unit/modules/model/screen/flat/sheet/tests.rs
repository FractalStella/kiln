use super::*;
use crate::gfx::gfx3d::mesh::{shapes::Shape, uv::pack::Pack};

/// A cube whose sides are islands of their own.
fn cube() -> (Mesh, Sheet) {
    let mut mesh = Shape::Cube { size: 1.0 }.mesh();
    let mut places = mesh.uv_places("UVMap");
    let all = (0..6).collect();
    mesh.unwrap(&mut places, &all, Some(1.0), Default::default(), &Pack { margin: 0.02, turn: false });
    mesh.set_uv_places("UVMap", &places);
    let sheet = Sheet::new(&mesh, "UVMap");
    (mesh, sheet)
}
fn middle(mesh: &Mesh, sheet: &Sheet, face: u32) -> Vec2 {
    mesh.corners(face).map(|c| sheet.places[c]).sum::<Vec2>() / 4.0
}

#[test]
fn a_click_takes_what_is_under_it() {
    let (mesh, sheet) = cube();
    let at = middle(&mesh, &sheet, 3);
    for by in [By::Piece(Element::Face), By::Island] {
        let found = sheet.pick(&mesh, by, at, 0.0).unwrap();
        assert_eq!((found.pieces, found.corners.len()), (BTreeSet::from([3]), 4));
    }
    assert_eq!(sheet.pick(&mesh, By::Piece(Element::Point), at, 0.001), None);
    let corner = mesh.corners(3).start as u32;
    let near = sheet.places[corner as usize].lerp(at, 0.05);
    let point = sheet.pick(&mesh, By::Piece(Element::Point), near, 0.1).unwrap();
    assert_eq!(point, Found { pieces: BTreeSet::from([mesh.corner_point(corner)]), corners: BTreeSet::from([corner]) });
    let beside = sheet.places[corner as usize].lerp(sheet.places[mesh.next_corner(corner) as usize], 0.5);
    let edge = sheet.pick(&mesh, By::Piece(Element::Edge), beside.lerp(at, 0.05), 0.1).unwrap();
    assert_eq!(edge.pieces, BTreeSet::from([mesh.corner_edge(corner)]));
    assert_eq!(edge.corners.len(), 2, "the other side of the cut stays");
}
#[test]
fn a_box_takes_what_is_in_it() {
    let (mesh, sheet) = cube();
    let all = sheet.pick_in(&mesh, By::Piece(Element::Point), Vec2::ONE, Vec2::ZERO);
    assert_eq!((all.pieces.len(), all.corners.len()), (8, 24));
    let at = middle(&mesh, &sheet, 2);
    let one = sheet.pick_in(&mesh, By::Island, at - 0.01, at + 0.01);
    assert_eq!(one.pieces, BTreeSet::from([2]));
    assert!(sheet.pick_in(&mesh, By::Piece(Element::Edge), at - 0.01, at + 0.01).pieces.is_empty());
}
#[test]
fn hidden_faces_are_not_on_the_sheet() {
    let (mut mesh, sheet) = cube();
    let at = middle(&mesh, &sheet, 0);
    mesh.hide(&crate::gfx::gfx3d::mesh::choice::Choice::new(Element::Face, [0]), false);
    let sheet = Sheet::new(&mesh, "UVMap");
    assert_eq!((sheet.faces.len(), sheet.pick(&mesh, By::Piece(Element::Face), at, 0.0)), (5, None));
}
#[test]
fn more_and_less_go_by_the_faces_on_the_sheet() {
    let mesh = Shape::Grid { size: 1.0, across: 3, deep: 3 }.mesh();
    let sheet = Sheet::new(&mesh, crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    let middle = (0..9).find(|f| mesh.face_edges(*f).iter().all(|e| mesh.topology().edge_corners.row(*e).len() == 2)).unwrap();
    let one = sheet.spots.grown(&mesh.corners_of(&BTreeSet::from([middle])));
    let all = sheet.more(&mesh, &one);
    assert_eq!(all.len(), 36);
    assert!(sheet.less(&mesh, &one).is_empty());
    assert_eq!(sheet.less(&mesh, &all), all, "nothing is beside it");
}
