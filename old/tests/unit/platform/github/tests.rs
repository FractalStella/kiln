use super::*;
#[test]
fn requests_are_built_and_validated() {
    let (u, b) = issue_request("a/b", " Bug ", "text", &["bug".into()]).unwrap();
    assert_eq!(u, "https://api.github.com/repos/a/b/issues");
    assert_eq!(b["title"], "Bug");
    assert!(issue_request("", "x", "", &[]).is_err());
    assert!(issue_request("a/b", "  ", "", &[]).is_err());
    assert!(comment_request("a/b", 3, "ok").unwrap().0.ends_with("/issues/3/comments"));
    assert!(comment_request("a/b", 3, " ").is_err());
    assert!(pr_request("a/b", "T", "", "feat", "main").unwrap().1["head"] == "feat");
    assert!(pr_request("a/b", "T", "", "main", "main").is_err());
    assert_eq!(review_request("a/b", 1, "approve", "").unwrap().1["event"], "APPROVE");
    assert!(review_request("a/b", 1, "changes", "").is_err());
    assert_eq!(review_request("a/b", 1, "changes", "fix").unwrap().1["event"], "REQUEST_CHANGES");
    assert_eq!(close_request("a/b", 4).unwrap().1["state"], "closed");
}
#[test]
fn a_refusal_says_what_github_said() {
    let said = serde_json::json!({"message": "Validation Failed", "errors": [{"message": "No commits between main and feat"}]});
    assert_eq!(refusal(422, &said), "GitHub said: Validation Failed. No commits between main and feat");
    assert_eq!(refusal(502, &Value::Null), "GitHub error 502");
}
