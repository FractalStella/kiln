use super::*;
use serde_json::json;

#[test]
fn undo_and_redo_walk_through_command_changes() {
    let mut history = EventHistory::default();
    history.follow(Some(Path::new("a.json")));
    let start = json!({"commands": []});
    let one = json!({"commands": [{"c": "text", "text": ""}]});
    let two = json!({"commands": [{"c": "text", "text": ""}, {"c": "warp"}]});
    let now = Instant::now();
    history.note(&start, &one, now);
    history.note(&one, &two, now);
    let mut value = two.clone();
    assert!(history.undo(&mut value));
    assert_eq!(value, one);
    assert!(history.undo(&mut value));
    assert_eq!(value, start);
    assert!(!history.undo(&mut value));
    assert!(history.redo(&mut value));
    assert_eq!(value, one);
}

#[test]
fn typing_in_one_burst_is_one_step_and_a_new_edit_drops_redo() {
    let mut history = EventHistory::default();
    let typed = |text: &str| json!({"commands": [{"c": "text", "text": text}]});
    let now = Instant::now();
    history.note(&typed(""), &typed("h"), now);
    history.note(&typed("h"), &typed("hi"), now + Duration::from_millis(100));
    let mut value = typed("hi");
    assert!(history.undo(&mut value));
    assert_eq!(value, typed(""));
    assert!(history.can_redo());
    history.note(&typed(""), &typed("yo"), now + Duration::from_secs(9));
    assert!(!history.can_redo() && history.can_undo());
}

#[test]
fn another_event_file_starts_with_an_empty_history() {
    let mut history = EventHistory::default();
    history.follow(Some(Path::new("a.json")));
    history.note(&json!(1), &json!(true), Instant::now());
    history.follow(Some(Path::new("a.json")));
    assert!(history.can_undo());
    history.follow(Some(Path::new("b.json")));
    assert!(!history.can_undo());
}
