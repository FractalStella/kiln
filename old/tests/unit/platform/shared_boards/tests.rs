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

#[test]
fn only_the_server_itself_says_that_a_page_is_gone() {
    let own = serde_json::json!({ "error": "There is no such board" });
    assert_eq!(read(404, own.clone()), Err(Refusal::Gone));
    assert_eq!(read(410, own.clone()), Err(Refusal::TakenDown));
    for (status, said) in [(404, Value::Null), (410, Value::Null), (200, Value::Null), (401, own.clone()), (502, own)] {
        assert!(matches!(read(status, said), Err(Refusal::Later(_))), "{status}");
    }
}

#[test]
fn every_page_has_a_name_and_key_of_its_own() {
    let (a, b) = (Page::new().unwrap(), Page::new().unwrap());
    assert!(a.id.len() == 24 && a.key.len() == 64 && a.id != b.id && a.key != b.key);
}
