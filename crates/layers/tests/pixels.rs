//! Tests of pixels in squares.

mod common;

use common::{BLUE, RED, SIZE, block, busy};
use kiln_layers::{Area, Pixels, SIDE};

/// What a picture of this size takes when each of its four squares is there.
const FOUR: usize = 4 * SIDE * SIDE * 4;

#[test]
fn what_is_written_is_read_again() {
    let area = Area::new(60, 50, 30, 20);
    let rows: Vec<_> = (0..area.w * area.h).map(|n| [n as u8, (n / 7) as u8, 9, 255]).collect();
    let mut pixels = Pixels::new(SIZE);
    pixels.write(area, &rows);
    assert_eq!(pixels.read(area), rows);
    assert_eq!(pixels.get([60, 50]), rows[0]);
    assert_eq!(pixels.get([59, 50]), [0; 4]);
    assert_eq!(pixels.drawn(), area);
    pixels.set([3, 70], BLUE);
    assert_eq!(pixels.get([3, 70]), BLUE);
    let whole = pixels.read(pixels.area());
    assert!(Pixels::from_rows(SIZE, &whole).is_some_and(|same| same == pixels));
    assert!(Pixels::from_rows(SIZE, &whole[1..]).is_none());
}

#[test]
fn outside_the_canvas_there_is_nothing() {
    let mut pixels = Pixels::filled(SIZE, RED);
    assert_eq!(pixels.get([-1, 0]), [0; 4]);
    assert_eq!(pixels.get([100, 0]), [0; 4]);
    assert_eq!(pixels.read(Area::new(-1, 79, 2, 2)), [[0; 4], RED, [0; 4], [0; 4]]);
    pixels.set([100, 3], BLUE);
    pixels.write(Area::new(98, 78, 4, 4), &[BLUE; 16]);
    assert_eq!(pixels.get([99, 79]), BLUE);
    assert!(pixels.parts(Area::new(200, 200, 5, 5)).next().is_none());
    assert!(pixels.parts(Area::new(5, 5, 0, 5)).next().is_none());
}

#[test]
fn empty_squares_take_no_memory() {
    assert_eq!(Pixels::new([20_000; 2]).bytes_beside(None), 0);
    assert_eq!(Pixels::filled([20_000; 2], RED).bytes_beside(None), 0);
    let mut pixels = block(RED, Area::new(0, 0, 100, 80));
    assert_eq!(pixels.bytes_beside(None), FOUR);
    pixels.write(pixels.area(), &[[0; 4]; 8000]);
    assert!(pixels.is_empty() && pixels.bytes_beside(None) == 0);
}

#[test]
fn a_copy_shares_all_but_the_squares_that_change() {
    let before = busy(1);
    let mut now = before.clone();
    assert!(now.changed_since(&before).is_empty());
    now.change(Area::new(70, 10, 5, 5), |part, square| part.rows().for_each(|(_, row)| square[row].fill(BLUE)));
    let changed = now.changed_since(&before);
    assert_eq!(changed.len(), 1);
    assert_eq!((changed[0].square, changed[0].area), ([1, 0], Area::new(64, 0, 36, 64)));
    assert_eq!(now.bytes_beside(Some(&before)), FOUR / 4);
    assert_eq!(before, busy(1), "the copy is as it was");
    assert_ne!(before, now);
}

#[test]
fn a_changed_colour_goes_through_every_square_and_the_empty_ones() {
    let swap = |[r, g, b, a]: [u8; 4]| [b, g, r, a];
    let mut pixels = Pixels::filled(SIZE, RED);
    pixels.set([2, 2], BLUE);
    let swapped = pixels.map(swap);
    assert_eq!(swapped.get([2, 2]), swap(BLUE));
    assert_eq!(swapped.get([99, 79]), swap(RED));
    assert!(pixels.map(|pixel| pixel).changed_since(&pixels).is_empty(), "squares that stay the same are shared");
    let used = pixels.used_pixels();
    assert_eq!((used[&BLUE], used[&RED]), (1, 7999));
}

#[test]
fn many_squares_at_once_are_the_same_as_one_by_one() {
    let size = [1000, 700];
    let area = Area::new(33, 50, 900, 600);
    let colour = |x: i32, y: i32| [x as u8, y as u8, (x / 256) as u8, 255];
    let pixels = {
        let mut pixels = Pixels::new(size);
        pixels.change(area, |part, square| {
            for ([x, y], row) in part.rows() {
                square[row].iter_mut().zip(x..).for_each(|(pixel, x)| *pixel = colour(x, y));
            }
        });
        pixels
    };
    for at in [[33, 50], [932, 649], [500, 300], [64, 64], [63, 127]] {
        assert_eq!(pixels.get(at), colour(at[0], at[1]));
    }
    for at in [[32, 50], [933, 649], [33, 49], [500, 650]] {
        assert_eq!(pixels.get(at), [0; 4]);
    }
}

#[test]
fn changing_all_pixels_leaves_no_square_behind() {
    // The last squares go past the edge of the canvas.
    let mut pixels = Pixels::filled([70, 70], [1, 2, 3, 255]);
    pixels.set([69, 69], [9, 9, 9, 255]);
    let plain = pixels.map(|_| [0, 0, 0, 255]);
    assert!(plain.is_empty() && plain.get([69, 69]) == [0, 0, 0, 255]);
}

#[test]
fn chosen_squares_change_with_what_is_given_for_each() {
    for is_shared in [false, true] {
        let (before, mut own) = (busy(1), 0);
        let mut now = before.clone();
        // In any order, and only these.
        let jobs = vec![([1, 1], BLUE), ([0, 0], RED)];
        now.change_squares(
            jobs,
            is_shared,
            &mut own,
            || 0,
            |count, at, square, colour| {
                *count += 1;
                square[at[0] as usize] = colour;
            },
        );
        assert_eq!([now.get([0, 0]), now.get([65, 64])], [RED, BLUE]);
        assert_eq!(now.changed_since(&before).len(), 2);
        assert_eq!(own, if is_shared { 0 } else { 2 });
    }
}

#[test]
fn a_picture_that_was_opened_gets_small() {
    let white = vec![[255; 4]; (SIZE[0] * SIZE[1]) as usize];
    let mut rows = Pixels::from_rows(SIZE, &white).expect("it has the right size");
    rows.set([3, 3], RED);
    let packed = rows.clone().packed();
    assert_eq!(packed.empty(), [255; 4]);
    assert_eq!(packed.read(packed.area()), rows.read(rows.area()));
    assert!(packed.square([0, 0]).is_some() && packed.square([1, 0]).is_none(), "only the square with paint is there");
    let busy = busy(3);
    assert!(busy.clone().packed() == busy);
}
