use kiln_base::json::strings;
use serde_json::json;

#[test]
fn only_the_texts_of_a_list_are_read() {
    assert_eq!(strings(&json!(["a", 1, null, "b", ["c"]])), ["a", "b"]);
}

#[test]
fn anything_but_a_list_is_empty() {
    for value in [json!(null), json!("a"), json!({"a": "b"}), json!([])] {
        assert!(strings(&value).is_empty(), "{value}");
    }
}
