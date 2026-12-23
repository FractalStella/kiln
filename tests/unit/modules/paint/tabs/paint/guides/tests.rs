use super::*;

#[test]
fn a_point_snaps_to_the_nearest_guide_within_reach() {
    let g = Guides { v: vec![10.0, 40.0], h: vec![20.0] };
    assert_eq!(snap_point((12.0, 50.0), &g, None, (100.0, 100.0), 3.0), (Some(10.0), None));
    assert_eq!(snap_point((25.0, 21.0), &g, None, (100.0, 100.0), 3.0), (None, Some(20.0)));
}

#[test]
fn a_point_snaps_to_the_grid_and_the_canvas_edges() {
    let g = Guides::default();
    assert_eq!(snap_point((33.0, 98.0), &g, Some(32.0), (100.0, 100.0), 2.0), (Some(32.0), Some(100.0)));
    assert_eq!(snap_point((48.0, 1.0), &g, Some(32.0), (100.0, 100.0), 2.0), (None, Some(0.0)));
}

#[test]
fn a_box_between_two_guides_covers_the_pixels_between_them() {
    assert_eq!(pixel_of(10.0, None), 10);
    assert_eq!(pixel_of(20.0, Some(10)), 19);
    assert_eq!(pixel_of(5.0, Some(10)), 5);
}

#[test]
fn hit_finds_the_nearest_guide_on_either_axis() {
    let g = Guides { v: vec![10.0], h: vec![30.0, 31.5] };
    assert_eq!(g.hit((11.0, 100.0), 2.0), Some((Axis::V, 0)));
    assert_eq!(g.hit((50.0, 31.0), 2.0), Some((Axis::H, 1)));
    assert_eq!(g.hit((50.0, 50.0), 2.0), None);
}

#[test]
fn only_tools_that_place_an_edge_snap() {
    assert!(Tool::Shape.snaps());
    assert!(Tool::Select.snaps());
    assert!(!Tool::Pencil.snaps());
    assert!(!Tool::Wand.snaps());
}

#[test]
fn guides_save_and_load() {
    let g = Guides { v: vec![1.0], h: vec![2.0, 3.0] };
    let s = serde_json::to_string(&g).unwrap();
    assert_eq!(serde_json::from_str::<Guides>(&s).unwrap(), g);
    assert_eq!(serde_json::from_str::<Guides>("{}").unwrap(), Guides::default());
}
