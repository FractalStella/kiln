use super::*;

fn brush(uuid: &str, name: &str) -> Brush {
    Brush { uuid: uuid.into(), name: name.into(), group: "Ink".into(), note: "Crisp lines".into(), ..Brush::default() }
}

fn ids(v: &[&Brush]) -> Vec<String> {
    v.iter().map(|b| b.uuid.clone()).collect()
}

#[test]
fn a_star_adds_and_takes_away_a_favourite() {
    let mut s = Shelf::default();
    s.toggle_favourite("a");
    assert!(s.is_favourite("a"));
    s.toggle_favourite("a");
    assert!(!s.is_favourite("a"));
}

#[test]
fn dragged_brushes_come_first_in_their_order_and_the_rest_keep_theirs() {
    let (a, b, c, d) = (brush("a", "A"), brush("b", "B"), brush("c", "C"), brush("d", "D"));
    let s = Shelf { order: vec!["c".into(), "a".into()], ..Shelf::default() };
    assert_eq!(ids(&s.arrange(vec![&a, &b, &c, &d])), ["c", "a", "b", "d"]);
}

#[test]
fn moving_a_tile_keeps_the_new_order_and_other_lists_untouched() {
    let mut s = Shelf { order: vec!["x".into(), "a".into(), "y".into()], ..Shelf::default() };
    let shown: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    let all: Vec<String> = ["x", "a", "y", "b", "c"].map(String::from).to_vec();
    s.move_to(&all, &shown, 2, 0);
    assert_eq!(s.order, ["x", "c", "y", "a", "b"]);
    let (a, b, c) = (brush("a", "A"), brush("b", "B"), brush("c", "C"));
    assert_eq!(ids(&s.arrange(vec![&a, &b, &c])), ["c", "a", "b"]);
    s.move_to(&all, &shown, 9, 0);
    assert_eq!(s.order.len(), 5);
}

#[test]
fn reordering_one_category_leaves_the_others_where_they_were() {
    let mut s = Shelf::default();
    let all: Vec<String> = ["a", "p", "b", "q", "c"].map(String::from).to_vec();
    let favourites: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    // a to the end of Favourites: p and q, which are not favourites, keep their places.
    s.move_to(&all, &favourites, 0, 2);
    assert_eq!(s.order, ["b", "p", "c", "q", "a"]);
}

#[test]
fn search_matches_every_word_in_name_group_or_note() {
    let b = brush("a", "Soft pencil");
    assert!(matches(&b, "PENCIL"));
    assert!(matches(&b, "ink crisp"));
    assert!(matches(&b, ""));
    assert!(!matches(&b, "pencil oil"));
}

#[test]
fn a_shelf_reads_back_what_it_wrote() {
    let s = Shelf {
        favourites: vec!["a".into()],
        order: vec!["b".into(), "a".into()],
        pins: vec![Pin { uuid: "a".into(), keys: "Shift+B".into() }],
        tool_pins: true,
        ..Shelf::default()
    };
    let back: Shelf = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(back, s);
}

#[test]
fn a_damaged_shelf_is_not_saved_over() {
    let library = tempfile::tempdir().unwrap();
    let file = library.path().join(SHELF_FILE);
    let mut s = Shelf::default();
    s.change_in(library.path(), |s| s.pin("a")).unwrap();
    assert!(Shelf::read_in(library.path()).unwrap().unwrap().is_pinned("a"));
    std::fs::write(&file, "{\"pins\": [").unwrap();
    assert!(s.change_in(library.path(), |s| s.pin("b")).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"pins\": [");
    assert!(!s.is_pinned("b"));
}

#[test]
fn pins_keep_their_order_and_keys() {
    let mut s = Shelf::default();
    s.pin("a");
    s.pin("b");
    s.pin("a");
    assert_eq!(s.pins.len(), 2);
    s.set_pin_keys("b", "Shift+B");
    s.set_pin_keys("nope", "X");
    s.move_pin(1, 0);
    assert_eq!(s.pins.iter().map(|p| (p.uuid.as_str(), p.keys.as_str())).collect::<Vec<_>>(), [("b", "Shift+B"), ("a", "")]);
    s.unpin("b");
    assert!(!s.is_pinned("b") && s.is_pinned("a"));
}

#[test]
fn a_brush_is_saved_inside_the_library_whatever_its_id_says() {
    let folder = tempfile::tempdir().unwrap();
    let library = folder.path().join("library");
    let b = Brush { uuid: "../../x".into(), ..Brush::default() };
    let saved = save_in(&library, &b).unwrap();
    assert_eq!(saved.parent(), Some(library.as_path()));
    assert!(saved.is_file());
}
