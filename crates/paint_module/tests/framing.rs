//! Tests of the frame of the Crop tool and of the window for another size, without a screen.
use egui::ViewportId;
use kiln_layers::{Area, Reshape};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint_module::cropping::{Grip, dragged};
use kiln_paint_module::resizing::{Resizing, fitted, in_shape};
use kiln_paint_module::size::MOST_SIDE;

const SIZE: [u32; 2] = [200, 120];
const WAS: Area = Area::new(50, 40, 60, 30);

#[test]
fn a_new_frame_goes_from_corner_to_corner_and_stays_on_the_canvas() {
    for (to, square, wanted) in [
        ([90.4, 60.6], false, Area::new(50, 40, 40, 21)),
        ([10.0, 20.0], false, Area::new(10, 20, 40, 20)),
        ([900.0, -50.0], false, Area::new(50, 0, 150, 40)),
        ([90.0, 50.0], true, Area::new(50, 40, 40, 40)),
        ([190.0, 50.0], true, Area::new(50, 40, 80, 80)),
    ] {
        assert_eq!(dragged(Grip::New([50.0, 40.0]), to, square, SIZE), wanted, "{to:?}");
    }
}

#[test]
fn a_frame_is_moved_as_it_is() {
    let moved = |to| dragged(Grip::Move([60.0, 50.0], WAS), to, false, SIZE);
    assert_eq!(moved([70.0, 45.0]), Area { x: 60, y: 35, ..WAS });
    assert_eq!(moved([999.0, -999.0]), Area { x: 140, y: 0, ..WAS });
}

#[test]
fn a_side_changes_one_direction_and_a_corner_both() {
    let pulled = |way, to| dragged(Grip::Pull(way, WAS), to, false, SIZE);
    assert_eq!(pulled([1, 0], [130.0, 5.0]), Area { w: 80, ..WAS });
    assert_eq!(pulled([0, -1], [0.0, 30.0]), Area { y: 30, h: 40, ..WAS });
    assert_eq!(pulled([-1, 1], [40.0, 100.0]), Area::new(40, 40, 70, 60));
}

#[test]
fn a_size_keeps_the_shape_and_fits_the_most() {
    assert_eq!(in_shape(SIZE, SIZE, [100, 120]), [100, 60]);
    assert_eq!(in_shape(SIZE, SIZE, [200, 240]), [400, 240]);
    assert_eq!(in_shape(SIZE, [100, 60], [100, 60]), [100, 60]);
    assert_eq!(fitted([f64::from(MOST_SIDE) * 2.0, f64::from(MOST_SIDE)]), [MOST_SIDE, MOST_SIDE / 2]);
    assert_eq!(fitted([0.2, 50.0]), [1, 50]);
}

#[test]
fn the_window_begins_with_the_size_as_it_is() {
    let window = Resizing::new(Place::canvas(Id::random(), Id::random()), SIZE, ViewportId::ROOT);
    assert_eq!(window.reshape(), Reshape::Size { size: SIZE, smooth: true });
}
