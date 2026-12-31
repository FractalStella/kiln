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

#[test]
fn guides_stay_on_the_picture_through_canvas_wide_steps() {
    use super::super::layers::Remap;
    let was = Guides { v: vec![2.0], h: vec![1.0, 3.0] };
    let after = |place: Remap| {
        let mut g = was.clone();
        g.follow(&place);
        (g.v, g.h)
    };
    // On a canvas 8 wide and 4 high.
    assert_eq!(after(Remap::quarter(4)), (vec![3.0, 1.0], vec![2.0]), "turned: upright guides lie flat");
    assert_eq!(after(Remap::flip_h(8)), (vec![6.0], vec![1.0, 3.0]));
    assert_eq!(after(Remap::flip_v(4)), (vec![2.0], vec![3.0, 1.0]));
    assert_eq!(after(Remap::framed((1.0, 1.0), (-2, 5))), (vec![0.0], vec![6.0, 8.0]), "cropped at the left, grown at the top");
    assert_eq!(after(Remap::framed((2.0, 0.5), (0, 0))), (vec![4.0], vec![1.0, 2.0]), "scaled, on whole pixels");
}

#[test]
fn page_lines_are_millimetres_at_the_canvas_resolution() {
    let [trim, safe] = page_lines((1000.0, 1400.0), 254, 3.0, 5.0);
    assert_eq!(trim, Some([30.0, 30.0, 970.0, 1370.0]));
    assert_eq!(safe, Some([80.0, 80.0, 920.0, 1320.0]));
    // Too small a canvas for the margin: only the cut shows.
    let [trim, safe] = page_lines((100.0, 100.0), 254, 3.0, 5.0);
    assert!(trim.is_some() && safe.is_none());
}
