//! Tests of what is done to the pixels that are selected: filling, clearing, carrying, and painting only inside.

mod common;

use common::{BLUE, CLEAR, RED, SIZE, block, busy, changed, rectangle};
use kiln_layers::{Area, Pixels};
use kiln_selections::loops::Loop;
use kiln_selections::{Carried, Keeper, Piece, Selection, clear, fill, lay, recolour};

#[test]
fn only_what_is_selected_is_filled_and_cleared() {
    let mut pixels = block(Area::new(0, 0, 50, 50));
    fill(&mut pixels, &rectangle(40, 40, 20, 20), BLUE, false);
    assert_eq!([[39, 40], [40, 40], [59, 59]].map(|at| pixels.get(at)), [RED, BLUE, BLUE]);
    clear(&mut pixels, &rectangle(0, 0, 10, 10));
    assert_eq!([[9, 9], [10, 10]].map(|at| pixels.get(at)), [CLEAR, RED]);
}

#[test]
fn a_layer_that_keeps_its_opacity_is_not_filled_where_nothing_is() {
    let mut pixels = block(Area::new(0, 0, 50, 50));
    fill(&mut pixels, &rectangle(40, 40, 20, 20), BLUE, true);
    assert_eq!([[40, 40], [55, 55]].map(|at| pixels.get(at)), [BLUE, CLEAR]);
    recolour(&mut pixels, &rectangle(0, 0, 90, 70), BLUE);
    assert_eq!([[0, 0], [55, 55]].map(|at| pixels.get(at)), [BLUE, CLEAR]);
}

#[test]
fn a_piece_lies_where_it_is_put() {
    let mut pixels = busy();
    let piece = Piece::of(&pixels, &rectangle(0, 0, 10, 10));
    lay(&mut pixels, &piece.moved_to([60, 50]));
    assert_eq!((pixels.get([65, 55]), pixels.get([70, 55])), (busy().get([5, 5]), busy().get([70, 55])));
}

#[test]
fn a_piece_that_goes_back_leaves_no_trace() {
    let (layer, round) = (busy(), Selection::ellipse(Area::new(10, 10, 41, 30)).unwrap());
    let soft = round.softened(5, SIZE).unwrap();
    let carried = Carried::lift(&layer, Some(&soft), false).unwrap();
    let away = carried.laid([30, 20], false);
    assert!(changed(&away, &layer) > 0 && away.get([30, 25]) == CLEAR);
    assert_eq!(changed(&carried.laid([0, 0], false), &layer), 0);
}

#[test]
fn a_carried_piece_takes_nothing_along() {
    let layer = busy();
    let carried = Carried::lift(&layer, Some(&rectangle(0, 0, 10, 10)), false).unwrap();
    carried.laid([50, 50], false);
    let end = carried.laid([20, 0], false);
    assert_eq!((end.get([5, 5]), end.get([25, 5]), end.get([55, 55])), (CLEAR, layer.get([5, 5]), layer.get([55, 55])));
    assert_eq!(carried.selection([20, 0]).unwrap().area(), Area::new(20, 0, 10, 10));
    let copy = Carried::lift(&layer, Some(&rectangle(0, 0, 10, 10)), true).unwrap().laid([20, 0], false);
    assert_eq!((copy.get([5, 5]), copy.get([25, 5])), (layer.get([5, 5]), layer.get([5, 5])));
}

#[test]
fn without_a_selection_all_that_is_drawn_is_carried_and_can_go_round() {
    let layer = block(Area::new(0, 0, 10, 10));
    let carried = Carried::lift(&layer, None, false).unwrap();
    assert!(carried.selection([5, 5]).is_none());
    assert_eq!(carried.laid([95, 0], false).read(Area::whole(SIZE)).iter().filter(|pixel| **pixel == RED).count(), 50);
    let round = carried.laid([95, 75], true);
    assert_eq!([[99, 79], [0, 0], [4, 4], [5, 5]].map(|at| round.get(at)), [RED, RED, RED, CLEAR]);
    assert!(Carried::lift(&Pixels::new(SIZE), None, false).is_none());
}

#[test]
fn what_was_painted_outside_comes_back() {
    let (before, selection) = (busy(), rectangle(20, 20, 10, 10));
    let mut pixels = before.clone();
    let mut keeper = Keeper::new(&before, Some(&selection), false).unwrap();
    pixels.write(Area::new(15, 15, 10, 10), &[RED; 100]);
    keeper.look(&mut pixels);
    assert_eq!([[15, 15], [22, 22]].map(|at| pixels.get(at)), [before.get([15, 15]), RED]);
    assert_eq!(changed(&pixels, &before), 25);
    assert!(Keeper::new(&before, None, false).is_none(), "nothing has to be kept");
}

#[test]
fn a_loop_that_is_filled_on_the_way_is_the_same_as_at_once() {
    let before = block(Area::new(30, 0, 40, 80));
    let points: Vec<[f32; 2]> = (0..60)
        .map(|n| (n as f32 * 0.37).sin_cos())
        .enumerate()
        .map(|(n, (x, y))| [50.0 + x * n as f32, 40.0 + y * n as f32 * 0.7])
        .collect();
    let within = Selection::ellipse(Area::new(10, 10, 80, 60)).unwrap();
    for (colour, within, lock_opacity) in [(Some(BLUE), None, false), (Some(BLUE), Some(&within), true), (None, Some(&within), false)] {
        let on_the_way = |step: usize| {
            let (mut pixels, mut known) = (before.clone(), 0);
            for end in (step..=points.len()).step_by(step) {
                let all = Loop { points: &points[..end], smooth: true, colour, lock_opacity, within };
                all.go_on(&mut pixels, &before, known);
                known = end;
            }
            pixels
        };
        let (slowly, at_once) = (on_the_way(3), on_the_way(points.len()));
        assert_eq!(changed(&slowly, &at_once), 0);
        assert!(changed(&at_once, &before) > 0);
    }
}
