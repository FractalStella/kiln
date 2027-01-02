//! Tests of what is selected: its shapes, and how they are joined, grown and softened.

mod common;

use common::{CLEAR, RED, SIZE, block, rectangle};
use kiln_layers::{Area, Pixels};
use kiln_selections::find::{Reach, alike, touching};
use kiln_selections::{Join, Selection};

#[test]
fn a_rectangle_covers_its_pixels_and_no_others() {
    let all = rectangle(10, 20, 30, 5);
    assert!(all.is_rectangle());
    assert_eq!([[10, 20], [39, 24], [9, 20], [40, 24], [10, 25]].map(|at| all.cover(at)), [255, 255, 0, 0, 0]);
    assert!(Selection::rectangle(Area::new(3, 3, 0, 9)).is_none());
}

#[test]
fn an_ellipse_leaves_the_corners_out() {
    let round = Selection::ellipse(Area::new(10, 10, 40, 20)).unwrap();
    assert!(!round.is_rectangle());
    assert_eq!((round.cover([30, 20]), round.cover([10, 10]), round.cover([49, 29])), (255, 0, 0));
}

#[test]
fn a_loop_is_closed_and_soft_only_when_asked() {
    let points = [[10.0, 10.0], [60.0, 15.0], [20.0, 60.0]];
    let covers = |smooth| Selection::in_loop(&points, Area::whole(SIZE), smooth).unwrap().covers(Area::whole(SIZE));
    let is_between = |cover: &&u8| !matches!(cover, 0 | 255);
    assert_eq!(covers(false).iter().filter(is_between).count(), 0);
    assert!(covers(true).iter().filter(is_between).count() > 0);
    assert!(Selection::in_loop(&points[..2], Area::whole(SIZE), true).is_none(), "a line has nothing in it");
}

#[test]
fn selections_are_added_taken_away_and_overlapped() {
    let (a, b) = (rectangle(0, 0, 20, 20), rectangle(10, 10, 20, 20));
    let places = [[5, 5], [15, 15], [25, 25], [25, 5]];
    for (how, wanted) in
        [(Join::Replace, [0, 255, 255, 0]), (Join::Add, [255, 255, 255, 0]), (Join::Take, [255, 0, 0, 0]), (Join::Both, [0, 255, 0, 0])]
    {
        assert_eq!(places.map(|at| a.joined(&b, how).unwrap().cover(at)), wanted, "{how:?}");
    }
    assert!(a.joined(&a, Join::Take).is_none());
}

#[test]
fn inverting_twice_gives_the_same() {
    let round = Selection::ellipse(Area::new(10, 10, 40, 20)).unwrap();
    assert!(round.inverted(SIZE).unwrap().inverted(SIZE).unwrap() == round);
    assert!(rectangle(0, 0, SIZE[0] as i32, SIZE[1] as i32).inverted(SIZE).is_none());
}

#[test]
fn growing_shrinking_softening_and_the_border_keep_to_the_canvas() {
    let all = rectangle(2, 20, 30, 30);
    let covers = |selection: Option<Selection>, at| selection.map(|selection| selection.cover(at));
    assert_eq!(covers(all.grown(5, SIZE), [0, 30]), Some(255));
    assert_eq!(covers(all.grown(5, SIZE), [34, 30]), Some(255));
    assert_eq!(covers(all.grown(-5, SIZE), [30, 30]), Some(0));
    assert!(all.grown(-20, SIZE).is_none(), "nothing is left");
    let soft = all.softened(4, SIZE).unwrap();
    assert!((1..255).contains(&soft.cover([31, 35])) && soft.cover([17, 35]) == 255);
    let border = all.border(3, SIZE).unwrap();
    assert_eq!((border.cover([31, 35]), border.cover([17, 35]), border.cover([32, 35])), (255, 0, 0));
    for selection in [all.grown(50, SIZE), all.softened(40, SIZE), all.border(9, SIZE)] {
        let area = selection.unwrap().area();
        assert_eq!(area.meet(&Area::whole(SIZE)), area);
    }
}

#[test]
fn what_is_drawn_is_selected_as_much_as_it_shows() {
    let mut pixels = block(Area::new(5, 5, 10, 10));
    pixels.set([70, 70], [9, 9, 9, 80]);
    let selection = Selection::of_pixels(&pixels).unwrap();
    assert_eq!([[5, 5], [70, 70], [40, 40]].map(|at| selection.cover(at)), [255, 80, 0]);
    assert!(Selection::of_pixels(&Pixels::new(SIZE)).is_none());
}

#[test]
fn a_moved_selection_loses_what_is_past_the_edge_only_when_it_is_put_on_the_canvas() {
    let away = rectangle(0, 0, 20, 20).moved([-10, 0]);
    assert_eq!(away.area(), Area::new(-10, 0, 20, 20));
    assert_eq!(away.on(SIZE).unwrap().area(), Area::new(0, 0, 10, 20));
    assert!(away.moved([-10, 0]).on(SIZE).is_none());
}

#[test]
fn a_click_finds_what_touches_it_or_all_that_is_alike() {
    let mut pixels = block(Area::new(5, 5, 10, 10));
    pixels.write(Area::new(40, 40, 10, 10), &[RED; 100]);
    let reach = Reach { tolerance: 0.0, gap: 0, grow: 0 };
    let one = touching(&pixels, [7, 7], reach, pixels.area()).unwrap();
    assert!(one.has([14, 14]) && !one.has([45, 45]));
    let all = alike(&pixels, [7, 7], 0.0).unwrap();
    assert!(all.has([14, 14]) && all.has([45, 45]) && !all.has([20, 20]));
    let grown = touching(&pixels, [7, 7], Reach { grow: 2, ..reach }, pixels.area()).unwrap();
    assert!(grown.has([16, 10]) && !grown.has([18, 10]));
}

#[test]
fn a_gap_in_a_line_is_closed() {
    // A wall with a hole of two pixels in it.
    let mut pixels = Pixels::new(SIZE);
    for y in (0..80).filter(|y| ![40, 41].contains(y)) {
        pixels.set([50, y], RED);
    }
    let found = |gap| touching(&pixels, [10, 10], Reach { tolerance: 0.0, gap, grow: 0 }, pixels.area()).unwrap();
    assert!(found(0).has([90, 10]), "it leaks");
    assert!(!found(2).has([90, 10]) && found(2).has([10, 70]));
    assert_eq!(pixels.get([10, 10]), CLEAR);
}
