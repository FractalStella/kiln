use super::*;
use serde_json::json;

#[test]
fn identity_keys_come_first_and_the_rest_is_sorted() {
    let v = json!({"zeta": 1, "format": 3, "alpha": {"b": 2, "a": [1, 2.5, null]}, "kiln": "paint"});
    assert_eq!(
        to_string(&v),
        "{\n  \"kiln\": \"paint\",\n  \"format\": 3,\n  \"alpha\": {\n    \"a\": [1, 2.5, null],\n    \"b\": 2\n  },\n  \"zeta\": 1\n}\n"
    );
}

#[test]
fn same_data_in_another_order_gives_the_same_bytes() {
    let a: Value = serde_json::from_str(r#"{"b":[{"y":1,"x":2}],"a":"t"}"#).unwrap();
    let b: Value = serde_json::from_str(r#"{"a":"t","b":[{"x":2,"y":1}]}"#).unwrap();
    assert_eq!(to_vec(&a), to_vec(&b));
    let back: Value = serde_json::from_slice(&to_vec(&a)).unwrap();
    assert_eq!(back, a);
}

#[test]
fn only_the_top_level_puts_identity_keys_first() {
    let v = json!({"inner": {"version": 1, "a": 2}});
    let s = to_string(&v);
    assert!(s.find("\"a\": 2").unwrap() < s.find("\"version\"").unwrap());
}

#[test]
fn an_entrys_own_json_keeps_its_key_order() {
    let v: serde_json::Value = serde_json::from_str(r#"{"entries": {"a": {"json": {"z": 1, "b": {"y": 2, "c": 3}}}}}"#).unwrap();
    let s = to_string(&v);
    assert!(s.find("\"z\"").unwrap() < s.find("\"b\"").unwrap(), "{s}");
    assert!(s.find("\"y\"").unwrap() < s.find("\"c\"").unwrap(), "{s}");
}
