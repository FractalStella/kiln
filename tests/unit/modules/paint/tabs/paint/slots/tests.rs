use super::*;

const RED: [u8; 3] = [255, 0, 0];
const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255; 3];
const BLUE: [u8; 3] = [0, 0, 255];

fn row(colours: &[[u8; 3]]) -> Img {
    Img { w: colours.len() as i32, h: 1, d: colours.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect() }
}
fn colours(img: &Img) -> Vec<[u8; 3]> {
    img.d.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
}

#[test]
fn two_slots_in_one_colour_stay_two() {
    let first = Slots::of(&[RED, BLACK]);
    let mut img = row(&[RED, BLACK, RED]);
    let same = first.with_colour(0, BLACK).unwrap();
    assert_ne!(same.colours[0], same.colours[1]);
    assert!(same.colours[0].iter().all(|v| *v <= 1), "nobody sees the difference: {:?}", same.colours);
    first.changes(&same).run(&mut img.d);
    let apart = same.with_colour(0, WHITE).unwrap();
    same.changes(&apart).run(&mut img.d);
    assert_eq!(colours(&img), [WHITE, BLACK, WHITE]);
}

#[test]
fn colours_change_places_at_once() {
    let first = Slots::of(&[RED, BLACK]);
    let mut img = row(&[RED, BLACK]);
    first.changes(&first.placed(&[BLACK, RED]).unwrap()).run(&mut img.d);
    assert_eq!(colours(&img), [BLACK, RED]);
}

#[test]
fn moving_a_slot_changes_no_picture_and_removing_one_goes_to_the_nearest() {
    let all = Slots::of(&[RED, BLACK, WHITE]);
    let moved = all.moved(0, 2).unwrap();
    assert_eq!(moved.colours, [BLACK, WHITE, RED]);
    assert!(all.changes(&moved).is_none() && all.all_in(&moved));
    let fewer = Slots::of(&[[240, 240, 240], BLACK, WHITE]).without(0).unwrap();
    let mut img = row(&[[240, 240, 240]]);
    Slots::of(&[[240, 240, 240], BLACK, WHITE]).changes(&fewer).run(&mut img.d);
    assert_eq!(colours(&img), [WHITE]);
    assert!(Slots::of(&[RED]).without(0).is_none(), "one always stays");
}

#[test]
fn a_new_slot_never_gets_the_number_of_one_that_is_gone() {
    let was = Slots::of(&[RED, BLACK]);
    let dark = [0, 0, 200];
    let now = was.without(1).unwrap().added(dark).unwrap();
    assert!(!was.all_in(&now));
    assert_eq!(was.changes(&now).one(BLACK), dark, "the nearest left, not the slot in its place: {now:?}");
    assert_eq!(was.changes(&was.without(1).unwrap().added(WHITE).unwrap()).one(BLACK), RED);
}

#[test]
fn a_canvas_keeps_the_paint_whose_slot_a_shared_palette_lost() {
    let was = Slots::of(&[RED, BLACK, WHITE]);
    let source = was.without(1).unwrap().with_colour(0, BLUE).unwrap();
    let now = was.following(&source, || [RED, BLACK].into()).unwrap();
    assert_eq!(now.colours, [BLUE, WHITE, BLACK]);
    assert_eq!((was.changes(&now).one(RED), was.changes(&now).one(BLACK)), (BLUE, BLACK));
    assert!(now.following(&source, || panic!("nothing changed")).is_none());
    let back = now.following(&was, || [BLUE, BLACK].into()).unwrap();
    assert_eq!(back.colours, was.colours, "the slot that comes back is the same one");
}

#[test]
fn a_stroke_goes_to_the_slot_of_the_brush() {
    let twins = Slots::of(&[[100, 100, 100], [100, 100, 100], WHITE]);
    let brush = twins.colours[1];
    let mut img = row(&[[101, 99, 100], [250, 250, 250], twins.colours[0]]);
    twins.snap_near(&mut img, &[brush]);
    assert_eq!(colours(&img), [brush, WHITE, twins.colours[0]]);
}

#[test]
fn a_picture_from_outside_follows_the_slot_it_was_matched_to() {
    let s = Slots::of(&[RED, BLACK]).with_colour(0, [0, 40, 0]).unwrap();
    let mut img = row(&[[250, 10, 10], [5, 5, 5]]);
    s.index(&mut img);
    assert_eq!(colours(&img), [[0, 40, 0], BLACK]);
    let mut img = row(&[[0, 40, 0], [250, 10, 10]]);
    s.take_in(&mut img);
    assert_eq!(colours(&img), [[0, 40, 0], [0, 40, 0]], "what is in its colours already stays");
}

#[test]
fn a_file_with_only_colours_is_read() {
    let s = Slots::read(&serde_json::json!({ "colours": [[255, 0, 0], [0, 0, 0]] })).unwrap();
    assert_eq!(*s, Slots::of(&[RED, BLACK]));
    assert!(Slots::read(&serde_json::json!({ "colours": [] })).is_none());
}

#[test]
fn a_colour_new_in_the_shared_palette_leaves_the_canvas_its_own() {
    let list = |n: u8| (0..n).map(|k| [k * 40, 0, 0]).collect::<Vec<_>>();
    let own = Slots::of(&list(5));
    let node = Slots::of(&[[0, 200, 0], [0, 210, 0], [0, 220, 0], [0, 230, 0]]);
    let used: HashSet<[u8; 3]> = own.colours.iter().copied().collect();
    let (on, _) = own.taking(&node, &used);
    assert_eq!(on.colours[4], [160, 0, 0], "the fifth has no place in the node's palette");
    let more = node.added([0, 0, 255]).unwrap();
    let next = on.following(&more, || used.clone()).unwrap();
    assert_eq!(next.colours[4..], [[0, 0, 255], [160, 0, 0]]);
    assert!(on.changes(&next).is_none(), "no pixel changes");
    // The node's step is undone and another colour gets the number of the one that went.
    let other = node.added([255, 255, 0]).unwrap();
    let after = next.following(&other, || [[0, 0, 255]].into_iter().collect()).unwrap();
    assert_eq!(next.changes(&after).one([0, 0, 255]), [0, 0, 255]);
}
