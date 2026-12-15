use super::*;

#[test]
fn hex_is_upper_case_and_padded() {
    assert_eq!(hex([0, 10, 255]), "#000AFF");
}

#[test]
fn a_note_is_named_by_its_first_line() {
    let note = Item { w: 0, text: "  red scarf\nsecond".into(), ..Item::default() };
    assert_eq!(item_name(&note), "Note: red scarf");
    assert_eq!(item_size(&note), "note");
    assert_eq!(item_name(&Item { w: 0, ..Item::default() }), "Note");
}

#[test]
fn a_picture_is_named_by_its_comment_or_number() {
    let pic = Item { id: 7, w: 100, h: 50, crop: [0.0, 0.0, 0.5, 1.0], ..Item::default() };
    assert_eq!(item_name(&pic), "Picture 7");
    assert_eq!(item_size(&pic), "50 \u{d7} 50");
    let said = Item { comment: "sky\nmore".into(), ..pic };
    assert_eq!(item_name(&said), "sky");
}
