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
        let (out, read) = flat(&lines(), 7, &stroke([200, 40, 40, 255], paper), true, None).unwrap();
        let at = |x: usize, y: usize| out.d[(y * SIDE + x) * 4..][..4].to_vec();
        assert_eq!(at(80, 60), [200, 40, 40, 255], "in the box");
        assert_eq!(at(10, 10), [0; 4], "beside the box");
        let again = flat(&lines(), 7, &stroke([20, 40, 240, 255], paper), true, Some(&read)).unwrap();
        assert!(Arc::ptr_eq(&again.1.1, &read.1), "the lines are read once");
        let other = flat(&lines(), 8, &stroke([20, 40, 240, 255], paper), true, Some(&read)).unwrap();
        assert!(!Arc::ptr_eq(&other.1.1, &read.1), "until they change");
    }
}

#[test]
fn white_strokes_keep_a_place_empty_or_fill_it() {
    let hints = stroke([255; 4], [0; 4]);
    let size = (SIDE, SIDE);
    let (kept, none) = strokes(&hints, size, true);
    assert!(none.is_empty() && kept[80 * SIDE + 80] == BACKGROUND && kept[0] == NONE);
    let (filled, white) = strokes(&hints, size, false);
    assert!(white == [[255; 3]] && filled[80 * SIDE + 80] == 1);
}
