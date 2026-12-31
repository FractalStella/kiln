use super::*;

const SIDE: usize = 160;

fn drawn(px: impl Fn(usize, usize) -> [u8; 4]) -> Img {
    Img { w: SIDE as i32, h: SIDE as i32, d: (0..SIDE * SIDE).flat_map(|i| px(i % SIDE, i / SIDE)).collect() }
}
/// A box from 40 to 120 with lines of four pixels.
fn lines() -> Img {
    let edge = |v: usize| (40..44).contains(&v) || (116..120).contains(&v);
    let in_box = |v: usize| (40..120).contains(&v);
    drawn(|x, y| if (edge(x) && in_box(y)) || (edge(y) && in_box(x)) { [0, 0, 0, 255] } else { [255; 4] })
}
fn stroke(colour: [u8; 4], else_: [u8; 4]) -> Img {
    drawn(|x, y| if (60..100).contains(&x) && (76..84).contains(&y) { colour } else { else_ })
}

#[test]
fn a_stroke_fills_its_shape_on_clear_and_on_white_hints() {
    for paper in [[0; 4], [255; 4]] {
        let Flat { img: out, read, found: colours, .. } = flat(&lines(), 7, &stroke([200, 40, 40, 255], paper), true, None).unwrap();
        let at = |x: usize, y: usize| out.d[(y * SIDE + x) * 4..][..4].to_vec();
        assert_eq!(at(80, 60), [200, 40, 40, 255], "in the box");
        assert_eq!(at(10, 10), [0; 4], "beside the box");
        assert_eq!(colours, [[200, 40, 40]]);
        let again = flat(&lines(), 7, &stroke([20, 40, 240, 255], paper), true, Some(&read)).unwrap();
        assert!(Arc::ptr_eq(&again.read.1, &read.1), "the lines are read once");
        let other = flat(&lines(), 8, &stroke([20, 40, 240, 255], paper), true, Some(&read)).unwrap();
        assert!(!Arc::ptr_eq(&other.read.1, &read.1), "until they change");
    }
}

#[test]
fn white_strokes_keep_a_place_empty_or_fill_it() {
    let hints = stroke([255; 4], [0; 4]);
    let size = (SIDE, SIDE);
    let (kept, none) = strokes(&hints, size, true);
    assert!(none.is_empty() && kept.numbers[80 * SIDE + 80] == BACKGROUND && kept.numbers[0] == NONE);
    let (filled, white) = strokes(&hints, size, false);
    assert!(white == [[255; 3]] && filled.numbers[80 * SIDE + 80] == 1);
}

const RED: [u8; 3] = [200, 40, 40];
const BLUE: [u8; 3] = [20, 40, 240];
const GREEN: [u8; 3] = [20, 200, 40];

#[test]
fn each_colour_keeps_its_dot_however_the_scribbles_change() {
    let none = |_: usize| false;
    let first = slots(&[], &[], &[RED, BLUE], &[], none);
    assert_eq!(first, [RED, BLUE]);
    assert_eq!(slots(&first, &[RED, BLUE], &[BLUE, RED], &[], none), first, "more scribbles of one change no order");
    assert_eq!(slots(&first, &[RED, BLUE], &[GREEN, BLUE], &[], none), [GREEN, BLUE], "a recolour takes the dot");
    assert_eq!(slots(&first, &[RED, BLUE], &[BLUE], &[], |n| n == 0), [RED, BLUE], "a wired one waits for its colour");
    assert_eq!(slots(&first, &[BLUE], &[BLUE, GREEN], &[], |n| n == 0), [RED, BLUE, GREEN], "and no new one takes it");
    assert_eq!(slots(&first, &[RED, BLUE], &[RED], &[], none), [RED], "an unwired one goes");
}

#[test]
fn a_colour_on_its_own_leaves_the_rest_clear() {
    let flat = drawn(|x, _| if x < 80 { [200, 40, 40, 255] } else { [20, 40, 240, 255] });
    let red = only(&flat, RED);
    assert_eq!(red.d[..4], [200, 40, 40, 255]);
    assert_eq!(red.d[(SIDE - 1) * 4..][..4], [0; 4]);
}

/// Three strokes side by side on nothing.
fn three(colours: [[u8; 3]; 3]) -> Img {
    drawn(|x, y| match colours.get(x / 40) {
        Some([r, g, b]) if (10..30).contains(&(x % 40)) && (76..84).contains(&y) => [*r, *g, *b, 255],
        _ => [0; 4],
    })
}
/// The dots after each of `hints`, all with a wire.
fn after(hints: &[[[u8; 3]; 3]]) -> Vec<[u8; 3]> {
    let (mut table, mut had, mut marks) = (vec![], vec![], Marks::default());
    for (n, hints) in hints.iter().enumerate() {
        let (now, found) = strokes(&three(*hints), (SIDE, SIDE), true);
        // The wires are there from the first answer on.
        table = slots(&table, &had, &found, &marks.now(&now, &found), |_| n > 0);
        marks = marks.read(&table, &now, &found);
        had = found;
    }
    table
}

#[test]
fn a_changed_colour_is_known_by_where_its_strokes_are() {
    const PINK: [u8; 3] = [255, 0, 200];
    const GOLD: [u8; 3] = [250, 200, 0];
    const WHITE: [u8; 3] = [255; 3];
    let first = after(&[[RED, BLUE, GREEN]]);
    let place = |c: [u8; 3]| first.iter().position(|f| *f == c).unwrap();
    let check = |table: Vec<[u8; 3]>, [red, blue, green]: [[u8; 3]; 3], why: &str| {
        assert_eq!(table.len(), 3, "{why}: no dot more");
        assert_eq!([table[place(RED)], table[place(BLUE)], table[place(GREEN)]], [red, blue, green], "{why}");
    };
    let many = [PINK, GOLD, GREEN];
    check(after(&[[RED, BLUE, GREEN], many]), many, "two at once");
    let round = [BLUE, GREEN, RED];
    check(after(&[[RED, BLUE, GREEN], round]), round, "swapped among themselves");
    check(after(&[[RED, BLUE, GREEN], [WHITE, BLUE, GREEN], [PINK, BLUE, GREEN]]), [PINK, BLUE, GREEN], "by way of white");
    check(after(&[[RED, BLUE, GREEN], [BLUE, BLUE, GREEN], [PINK, BLUE, GREEN]]), [PINK, BLUE, GREEN], "by way of another");
}

#[test]
fn a_wired_dot_takes_a_colour_before_one_without_a_wire() {
    let table = slots(&[RED, BLUE], &[RED, BLUE], &[BLUE], &[Some(BLUE), Some(BLUE)], |n| n == 0);
    assert_eq!(table, [BLUE], "and the other goes");
}

#[test]
fn two_dots_never_stand_for_one_colour() {
    let old = [RED, BLUE, GREEN];
    let table = slots(&old, &old, &[BLUE, GREEN], &[Some(BLUE), Some(GREEN), Some(GREEN)], |_| true);
    assert_eq!(table, [BLUE, RED, GREEN], "the one that lost its colour to another waits");
}
