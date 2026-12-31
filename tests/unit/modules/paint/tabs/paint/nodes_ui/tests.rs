use super::*;

fn area(x: f32, y: f32, w: f32, h: f32) -> ERect {
    ERect::from_min_size(pos2(x, y), vec2(w, h))
}

#[test]
fn a_nodes_controls_keep_clear_of_what_lies_over_it() {
    let node = area(0.0, 0.0, 100.0, 200.0);
    assert_eq!(beside(node, area(100.0, 0.0, 50.0, 50.0)), node, "side by side");
    assert_eq!(beside(node, area(60.0, 150.0, 80.0, 80.0)), area(0.0, 0.0, 100.0, 150.0), "over a corner");
    assert!(!beside(node, area(-10.0, -10.0, 200.0, 300.0)).is_positive(), "all of it");
}

// QA-0285: a note is sized without its letters changing size.
#[test]
fn a_note_is_made_wider_and_taller_at_the_same_scale() {
    let mut note = Node::new(1, Kind::Note, [0, 0], 512);
    assert_eq!(across(&note), WIDTH, "as it starts");
    let (wide, values) = note_sized(2.0, vec2(400.0, 300.0));
    (note.width, note.values) = (wide, values.to_vec());
    assert_eq!((note.width, across(&note)), (800, 400.0));
    assert_eq!(values[1], 300.0 - HEAD - PAD * 2.0);
    assert_eq!(note_sized(2.0, vec2(1.0, 1.0)), (256, [NOTE_ACROSS, 0.0]), "no narrower than this");
    // 128 units are 42.24 pixels here: rounding to whole pixels falls under the least.
    assert_eq!(note_sized(0.33, vec2(1.0, 1.0)).1[0], NOTE_ACROSS);
}
