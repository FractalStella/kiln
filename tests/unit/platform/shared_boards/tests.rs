use super::*;

#[test]
fn an_answer_without_its_parts_is_read_as_none() {
    assert_eq!(taken(&Value::Null), Taken::default());
    let said = serde_json::json!({ "missing": ["ab", 3], "bytes": 10, "limit": 20 });
    assert_eq!(taken(&said), Taken { missing: vec!["ab".into()], bytes: 10, limit: 20 });
}

#[test]
fn a_link_is_on_the_server() {
    assert_eq!(link("abc"), format!("https://{}/b/abc", server_name()));
}
