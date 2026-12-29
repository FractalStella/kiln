use super::*;

fn note(level: Level, msg: &str, detail: Option<&str>) -> Notice {
    Notice { level, msg: msg.into(), detail: detail.map(String::from), undo: None }
}

#[test]
fn a_repeated_message_is_one_row_on_top_with_the_newest_text() {
    let mut list = vec![];
    record(&mut list, note(Level::Warn, "The engine stopped", Some("first log")), 10);
    record(&mut list, note(Level::Info, "Saved", None), 11);
    record(&mut list, note(Level::Warn, "The engine stopped", Some("second log")), 12);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].msg, "The engine stopped");
    assert_eq!(list[0].detail.as_deref(), Some("second log"));
    assert_eq!(list[0].at, 12);
}

#[test]
fn old_messages_fall_off_the_end() {
    let mut list = vec![];
    for i in 0..KEPT + 20 {
        record(&mut list, note(Level::Info, &format!("m{i}"), None), i as i64);
    }
    assert_eq!(list.len(), KEPT);
    assert_eq!(list[0].msg, format!("m{}", KEPT + 19));
}

#[test]
fn copied_text_has_the_level_message_and_full_detail() {
    let m = Message { level: Level::Error, msg: "It stopped".into(), detail: Some("line 1\nline 2".into()), at: 0 };
    assert_eq!(copy_text(&m), "Error: It stopped\nline 1\nline 2");
    let plain = Message { level: Level::Info, msg: "Saved".into(), detail: None, at: 0 };
    assert_eq!(copy_text(&plain), "Info: Saved");
}
