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
