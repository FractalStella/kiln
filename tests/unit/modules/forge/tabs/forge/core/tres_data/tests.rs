use super::*;

#[test]
fn text_unescapes_in_one_pass() {
    assert_eq!(read_text(r#""C:\\new\nline \"q\"""#), "C:\\new\nline \"q\"");
}

#[test]
fn values_godot_writes_come_back_as_written() {
    for raw in ["{1: \"a\"}", "Vector2(1, 2)", "\"hi\"", "true", "3", "0.5", "[1, 2]", "{\"a\": 1}"] {
        let back = literal(&value(raw));
        assert_eq!(value(&back), value(raw), "{raw}");
    }
    assert_eq!(literal(&value("Vector2(1, 2)")), "Vector2(1, 2)");
}

#[test]
fn spread_values_are_joined() {
    let body: Vec<String> = ["a = {", "\"x\": 1", "}", "b = \"two", "lines\"", "c = 3"].iter().map(|s| s.to_string()).collect();
    let got = lines(&body);
    assert_eq!(got.len(), 3);
    assert_eq!(get(&got, "b").unwrap(), "\"two\nlines\"");
    assert_eq!(refs("Array[ExtResource(\"e1\")]([SubResource(\"a\"), SubResource(\"b\")])"), vec!["a", "b"]);
}
