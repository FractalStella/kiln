//! What the mixer keeps from one picture to the next, and what goes to the card and back.

mod common;

use common::{PLAIN, SIDE, SIZE, card, draw, lower, mixed, read, send, upper};
use kiln_base::blend::BlendSpace;
use kiln_gpu::{Cut, Look, Mixer, Picture, Step};

#[test]
fn only_the_area_is_mixed_again() {
    let (under, top) = (send(&lower()), send(&upper()));
    let before = mixed(BlendSpace::Linear, &[draw(&under, PLAIN)]);
    let steps = [draw(&under, PLAIN), Step::Group(vec![draw(&top, PLAIN)], PLAIN)];
    let after = mixed(BlendSpace::Linear, &steps);

    let mut mixer = Mixer::new(card());
    mixer.mix(SIZE, BlendSpace::Linear, &[draw(&under, PLAIN)], None);
    // It goes over the edge of the canvas, which is cut off.
    mixer.mix(SIZE, BlendSpace::Linear, &steps, Some([4, 6, 20, SIDE + 50]));
    for (n, pixel) in read(&mixer).into_iter().enumerate() {
        let (x, y) = (n as u32 % SIDE, n as u32 / SIDE);
        let inside = (4..20).contains(&x) && y >= 6;
        assert_eq!(pixel, if inside { after[n] } else { before[n] }, "at {x}, {y}");
    }
}

#[test]
fn an_area_outside_the_canvas_changes_nothing() {
    let (under, top) = (send(&lower()), send(&upper()));
    let mut mixer = Mixer::new(card());
    mixer.mix(SIZE, BlendSpace::Linear, &[draw(&under, PLAIN)], None);
    let before = read(&mixer);
    mixer.mix(SIZE, BlendSpace::Linear, &[draw(&top, PLAIN)], Some([SIDE, 0, SIDE + 9, 9]));
    assert_eq!(read(&mixer), before);
}

#[test]
fn another_size_and_a_rest_start_from_nothing() {
    let top = send(&upper());
    let mut mixer = Mixer::new(card());
    assert!(mixer.shown().is_none());
    mixer.mix([400, 300], BlendSpace::Linear, &[draw(&top, PLAIN)], None);
    assert_eq!(mixer.shown().map(Picture::size), Some([400, 300]));
    // The area does not count: there is nothing around it to keep.
    mixer.mix(SIZE, BlendSpace::Linear, &[draw(&top, PLAIN)], Some([0, 0, 1, 1]));
    assert_eq!(read(&mixer), mixed(BlendSpace::Linear, &[draw(&top, PLAIN)]));
    mixer.rest();
    assert!(mixer.shown().is_none());
}

#[test]
fn nothing_to_mix_is_an_empty_picture() {
    assert!(mixed(BlendSpace::Linear, &[]).iter().all(|pixel| *pixel == [0; 4]));
}

#[test]
fn each_group_inside_another_takes_more_memory() {
    let top = send(&upper());
    let plain = || draw(&top, PLAIN);
    let group = |steps| Step::Group(steps, PLAIN);
    let size = [100, 10];
    assert_eq!(Mixer::bytes_for(size, &[plain()]), 20_000);
    assert_eq!(Mixer::bytes_for(size, &[group(vec![plain()]), group(vec![plain()])]), 36_000);
    assert_eq!(Mixer::bytes_for(size, &[group(vec![group(vec![plain()])])]), 52_000);
    let cut = [plain()];
    let look = Look { cut: Some(Cut::Steps(&cut)), ..PLAIN };
    assert_eq!(Mixer::bytes_for(size, &[draw(&top, look)]), 36_000);
    assert_eq!(Mixer::bytes_for(size, &[Step::Group(vec![plain()], look)]), 52_000);
}

#[test]
fn a_part_of_a_picture_is_written_and_read() {
    let picture = Picture::grey(card(), [5, 3]);
    assert_eq!((picture.size(), picture.bytes()), ([5, 3], 15));
    picture.write(card(), [0, 0], [5, 3], &[1; 15]);
    picture.write(card(), [3, 1], [2, 2], &[6, 7, 8, 9]);
    picture.write(card(), [0, 0], [0, 3], &[]);
    assert_eq!(picture.read(card()), Ok(vec![1, 1, 1, 1, 1, 1, 1, 1, 6, 7, 1, 1, 1, 8, 9]));
}
