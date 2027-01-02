//! Tests of the box that transforms a piece: its handles, how it is drawn, and undo inside it.

mod common;

use common::{CLEAR, RED, SIZE, block, busy, changed, rectangle};
use kiln_layers::{Area, Pixels};
use kiln_selections::Selection;
use kiln_selections::liquify::Does;
use kiln_selections::transform::{Drag, Grab, Mode, Tip, Transform};

const GRID: usize = 4;

fn at(at: [f32; 2]) -> Drag {
    Drag { at, shift: false, alt: false, tip: Tip { does: Does::Push, size: 30.0, strength: 1.0 } }
}

/// Takes hold of what is at the first place, and lets go at the last one.
fn drag(piece: &mut Transform, way: &[[f32; 2]]) -> Grab {
    let grab = piece.grab(way[0], 1.0).expect("there is something to hold");
    piece.press(grab, &at(way[0]));
    way[1..].iter().for_each(|to| piece.drag(&at(*to)));
    piece.let_go();
    piece.settle();
    grab
}

fn of_block() -> Transform {
    let area = Area::new(30, 20, 20, 20);
    Transform::of_selection(&block(area), &Selection::rectangle(area).unwrap(), GRID, true).unwrap()
}

#[test]
fn an_untouched_box_changes_nothing() {
    let layer = busy();
    let soft = Selection::ellipse(Area::new(10, 10, 50, 40)).unwrap().softened(4, SIZE).unwrap();
    let mut piece = Transform::of_selection(&layer, &soft, GRID, true).unwrap();
    assert!(!piece.is_changed());
    assert_eq!(changed(&piece.draw(), &layer), 0);
}

#[test]
fn it_is_moved_by_whole_pixels_and_its_selection_goes_along() {
    let mut piece = of_block();
    assert_eq!(drag(&mut piece, &[[40.0, 24.0], [55.0, 40.0]]), Grab::Move);
    let drawn = piece.draw();
    assert_eq!([[30, 20], [45, 36], [64, 55], [65, 56]].map(|at| drawn.get(at)), [CLEAR, RED, RED, CLEAR]);
    assert_eq!(piece.selection().unwrap().area(), Area::new(45, 36, 20, 20));
}

#[test]
fn a_corner_stretches_it_and_the_far_one_stays() {
    let mut piece = of_block();
    piece.change(|pose| pose.smooth = false);
    assert_eq!(drag(&mut piece, &[[50.0, 40.0], [70.0, 60.0]]), Grab::Stretch([1, 1]));
    let corners = piece.corners();
    assert!((corners[0][0] - 30.0).abs() < 0.01 && (corners[2][0] - 70.0).abs() < 0.01);
    assert_eq!(piece.draw().drawn(), Area::new(30, 20, 40, 40));
}

#[test]
fn it_is_mirrored_and_turned() {
    let layer = busy();
    let mut piece = Transform::of_selection(&layer, &rectangle(10, 10, 20, 10), GRID, true).unwrap();
    piece.change(|pose| pose.smooth = false);
    piece.flip(true);
    assert_eq!(piece.draw().get([10, 10]), layer.get([29, 10]));
    piece.change(|pose| (pose.turn, pose.flipped) = (180.0, [false; 2]));
    assert_eq!(piece.draw().get([10, 10]), layer.get([29, 19]));
}

#[test]
fn undo_inside_the_box_goes_back_and_forth() {
    let mut piece = of_block();
    piece.settle();
    let first = piece.pose().clone();
    drag(&mut piece, &[[40.0, 24.0], [55.0, 40.0]]);
    let second = piece.pose().clone();
    drag(&mut piece, &[[55.0, 40.0], [20.0, 40.0]]);
    assert!(piece.step(true) && *piece.pose() == second);
    assert!(piece.step(true) && *piece.pose() == first);
    assert!(!piece.step(true), "that was all");
    assert!(piece.step(false) && *piece.pose() == second);
}

#[test]
fn the_grid_bends_it_and_a_corner_pulls_it() {
    for mode in [Mode::Warp, Mode::Distort, Mode::Perspective, Mode::Skew] {
        let mut piece = of_block();
        let straight = piece.draw();
        piece.mode = mode;
        let (_, held) = piece.handles()[0];
        drag(&mut piece, &[held, [held[0] - 12.0, held[1] - 9.0]]);
        assert!(changed(&piece.draw(), &straight) > 0, "{mode:?}");
        assert_eq!((piece.is_bent(), piece.is_plain()), (mode == Mode::Warp, mode == Mode::Warp), "{mode:?}");
    }
}

#[test]
fn liquify_pushes_pixels_and_the_part_it_draws_is_as_all_of_it() {
    let (layer, all) = (busy(), rectangle(10, 10, 80, 60));
    let mut piece = Transform::of_selection(&layer, &all, GRID, true).unwrap();
    piece.mode = Mode::Liquify;
    piece.press(Grab::Liquify, &at([30.0, 30.0]));
    let mut drawn = piece.draw();
    for x in [40.0, 50.0, 60.0] {
        piece.drag(&at([x, 35.0]));
        drawn = piece.draw();
    }
    piece.let_go();
    assert!(changed(&drawn, &layer) > 0);
    let mut anew = Transform::of_selection(&layer, &all, GRID, true).unwrap();
    let pose = piece.pose().clone();
    anew.change(|own| *own = pose);
    assert_eq!(changed(&anew.draw(), &drawn), 0);
}

#[test]
fn a_picture_from_elsewhere_lies_on_the_layer() {
    let layer = Pixels::filled(SIZE, [9, 9, 9, 255]);
    let mut piece = Transform::of_picture(&layer, Pixels::filled([10, 10], RED), GRID);
    let drawn = piece.draw();
    assert!(piece.is_changed(), "putting it there is a change");
    assert_eq!(changed(&drawn, &layer), 100);
}
