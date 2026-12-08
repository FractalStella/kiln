use super::*;

fn round(text: &str, items: &[&str]) {
    let literal = read(text).unwrap_or_else(|| panic!("{text}"));
    assert_eq!(literal.items, items, "{text}");
    assert_eq!(write(&literal), text);
}

#[test]
fn arrays_dictionaries_and_packed_arrays_split_into_their_items() {
    round("[1, 2, 3]", &["1", "2", "3"]);
    round("[]", &[]);
    round("[\"a, b\", [1, 2], Vector2(3, 4), {\"k\": 1}]", &["\"a, b\"", "[1, 2]", "Vector2(3, 4)", "{\"k\": 1}"]);
    round("PackedStringArray(\"x\", \"y)\")", &["\"x\"", "\"y)\""]);
    round("PackedInt32Array([1, 2])", &["1", "2"]);
    round("Array[int]([4, 5])", &["4", "5"]);
    round("{\"a\": 1, \"b:c\": \"d\"}", &["\"a\": 1", "\"b:c\": \"d\""]);
    assert!(read("{\"a\": 1}").unwrap().keyed);
    round("Dictionary[String, int]({\"hp\": 3, \"mp\": 1})", &["\"hp\": 3", "\"mp\": 1"]);
    assert!(read("Dictionary[String, int]({\"hp\": 3})").unwrap().keyed);
    round("Dictionary[String, int]({})", &[]);
    assert_eq!(pair("\"b:c\": \"d\""), ("\"b:c\"".to_string(), "\"d\"".to_string()));
    for broken in ["hello", "[1, (2]", "[\"open]"] {
        assert!(read(broken).is_none(), "{broken}");
    }
}

#[test]
fn a_new_item_looks_like_the_ones_before_it() {
    let blank = |text: &str| blank_for(&read(text).unwrap());
    assert_eq!(blank("[1, 2]"), "0");
    assert_eq!(blank("[1.5]"), "0.0");
    assert_eq!(blank("[\"a\"]"), "\"\"");
    assert_eq!(blank("[true]"), "false");
    assert_eq!(blank("PackedVector2Array()"), "Vector2(0, 0)");
    assert_eq!(blank("{\"a\": \"x\"}"), "\"key2\": \"\"");
}

#[test]
fn flag_hints_give_each_name_its_bits() {
    assert_eq!(flag_names("Fire,Water,Wind"), vec![("Fire".into(), 1), ("Water".into(), 2), ("Wind".into(), 4)]);
    assert_eq!(flag_names("A:4,B:8,Both:12"), vec![("A".into(), 4), ("B".into(), 8), ("Both".into(), 12)]);
}
