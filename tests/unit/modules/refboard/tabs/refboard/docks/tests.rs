use super::*;

#[test]
fn hex_is_upper_case_and_padded() {
    assert_eq!(hex([0, 10, 255]), "#000AFF");
}

#[test]
fn a_note_is_named_by_its_first_line() {
    let note = Item { w: 0, text: "  \n  red scarf\nsecond".into(), ..Item::default() };
    assert_eq!(item_name(&note), "red scarf");
    assert_eq!(item_size(&note), "Note");
    assert_eq!(item_name(&Item { w: 0, ..Item::default() }), "Empty note");
}

#[test]
fn a_picture_is_named_by_its_file_its_comment_or_its_number() {
    let pic = Item { id: 7, w: 100, h: 50, crop: [0.0, 0.0, 0.5, 1.0], ..Item::default() };
    assert_eq!(item_name(&pic), "Picture 7");
    assert_eq!(item_size(&pic), "50 \u{d7} 50");
    let said = Item { comment: "sky\nmore".into(), ..pic };
    assert_eq!(item_name(&said), "sky");
    assert_eq!(item_name(&Item { name: "harbour.png".into(), ..said }), "harbour.png");
}

#[test]
fn the_status_bar_counts_pictures_and_notes() {
    let pic = Item { w: 10, h: 10, ..Item::default() };
    let note = Item::default();
    assert_eq!(counts(&[]), "0 pictures");
    assert_eq!(counts(&[pic.clone()]), "1 picture");
    assert_eq!(counts(&[note.clone(), note.clone()]), "2 notes");
    assert_eq!(counts(&[pic.clone(), note, pic]), "2 pictures, 1 note");
}

#[test]
fn a_hidden_panel_comes_back_on_the_right() {
    let ctx = egui::Context::default();
    let now = || host::read(&ctx, actions::TAB, default_tree);
    assert_eq!(now().edge(Side::Right).unwrap().names(), [ITEMS, PROPERTIES, PALETTE]);
    HOST.put_away(&ctx, default_tree, PALETTE);
    assert!(!now().shown(PALETTE));
    HOST.bring(&ctx, default_tree, PALETTE, |t| home(t, PALETTE));
    assert_eq!(now().edge(Side::Right).unwrap().names(), [ITEMS, PROPERTIES, PALETTE]);
}

#[test]
fn a_layout_from_before_properties_gets_it_in_front_of_the_palette() {
    let mut old = default_tree();
    old.take(PROPERTIES);
    assert!(adopt_properties(&mut old));
    assert_eq!(old.edge(Side::Right).unwrap().names(), [ITEMS, PROPERTIES, PALETTE]);
    assert!(old.fronts().iter().any(|p| p == PROPERTIES));
    old.hide(PROPERTIES);
    assert!(!adopt_properties(&mut old), "put away by the user, it stays away");
    let mut alone = default_tree();
    alone.take(PROPERTIES);
    alone.hide(PALETTE);
    assert!(adopt_properties(&mut alone));
    assert!(alone.shown(PROPERTIES));
}

#[test]
fn drawings_and_text_are_counted_and_named() {
    let drawing = Item::drawn(3, &[egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0)], true).unwrap();
    assert_eq!(item_name(&drawing), "Arrow 3");
    assert_eq!(item_size(&drawing), "Drawing");
    assert_eq!(counts(&[drawing]), "1 drawing");
    assert_eq!(item_size(&Item { bare: true, ..Item::default() }), "Text");
}
