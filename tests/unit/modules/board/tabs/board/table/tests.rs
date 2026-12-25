use super::*;

#[test]
fn tables_of_other_programs_are_read() {
    let mut b = Board::fresh();
    let text = "Task;Status;Due\n\"Draw; ink\";Idea;24.12.2026\nCode;Cancelled;3/4/2026\n";
    assert_eq!((separator(text), separator("a,b\n"), separator("one")), (';', ',', ','));
    assert!(b.import_csv(text, ';', "Plan"));
    let bd = &b.doc.boards[1];
    let states: Vec<u8> = bd.columns.iter().map(|c| c.state).collect();
    assert_eq!(states, [0, 4]);
    let cards: Vec<(&str, &str, &str)> = bd.cards().map(|c| (c.title.as_str(), c.due.as_str(), c.text.as_str())).collect();
    // The date of the first card shows that the day comes first.
    assert_eq!(cards, [("Draw; ink", "2026-12-24", ""), ("Code", "2026-04-03", "")]);
}

#[test]
fn a_date_that_can_mean_two_days_is_not_guessed() {
    assert_eq!(read_date("3/4/2026", None), None);
    assert_eq!(read_date("3/4/2026", Some(false)).as_deref(), Some("2026-03-04"));
    assert_eq!(read_date("2026-12-24T10:00", None).as_deref(), Some("2026-12-24"));
    assert_eq!((read_date("soon", None), read_date("31.2.2026", None)), (None, None));
    let mut b = Board::fresh();
    assert!(b.import_csv("Task,Due\nCode,3/4/2026\n", ',', "Plan"));
    let c = b.doc.boards[1].cards().next().unwrap();
    assert_eq!((c.due.as_str(), c.text.as_str()), ("", "Due: 3/4/2026"));
}

#[test]
fn other_encodings_keep_their_letters() {
    assert_eq!(text_of(b"\xef\xbb\xbfcaf\xc3\xa9"), "caf\u{e9}");
    assert_eq!(text_of(b"caf\xe9"), "caf\u{e9}");
    assert_eq!(text_of(b"\xff\xfec\x00\xe9\x00"), "c\u{e9}");
}
