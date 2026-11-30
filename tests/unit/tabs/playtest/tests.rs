use super::*;
#[test]
fn quick_capture_parses_tokens_and_keeps_last_used() {
    let mut p = Playtest::fresh();
    p.quick = "Menu music cuts out !high #ui #crash @Rae v0.4.2".into();
    let a = p.quick_add().unwrap();
    let r = p.doc.reports[0].clone();
    assert_eq!(
        (r.id, r.title.as_str(), r.severity, r.kind, r.tester.as_str(), r.build.as_str(), r.status),
        (a, "Menu music cuts out", 2, 3, "Rae", "0.4.2", 0)
    );
    assert_eq!(r.tags, vec!["ui".to_string()]);
    p.quick_shots.push((1, 1, vec![1, 2, 3, 255]));
    p.quick = "Second one #idea".into();
    p.quick_add();
    let r = &p.doc.reports[0];
    assert_eq!((r.kind, r.severity, r.tester.as_str(), r.build.as_str(), r.shots.len()), (2, 2, "Rae", "0.4.2", 1));
    assert!(p.sel.is_none() && p.quick.is_empty() && p.quick_shots.is_empty());
    p.quick = "   ".into();
    assert!(p.quick_add().is_none());
    assert_eq!(quick_parse("!b crash", None).severity, 3);
}
#[test]
fn pictures_go_with_their_section_and_fields_export() {
    let mut p = Playtest::fresh();
    p.run("new");
    p.sel = Some(p.doc.reports[0].id);
    p.into = 2;
    p.add_shot(1, 1, vec![1, 1, 1, 255]);
    p.into = 0;
    p.add_shot(1, 1, vec![2, 2, 2, 255]);
    {
        let r = p.cur().unwrap();
        r.expected = "Door opens".into();
        r.system = this_computer();
        assert_eq!((r.expected_shots.len(), r.shots.len(), r.all_pictures().count()), (1, 1, 2));
    }
    assert!(p.markdown().contains("Expected:\n\nDoor opens") && p.markdown().contains("System:\n\nOS: "));
    assert!(p.csv().lines().next().unwrap().ends_with("Expected,System"));
    p.run("delete");
    assert!(p.shots.is_empty());
}
#[test]
fn reports_filter_export_and_reach_the_board() {
    let mut p = Playtest::fresh();
    p.run("new");
    p.run("new");
    let a = p.doc.reports[0].id;
    p.sel = Some(a);
    {
        let r = p.cur().unwrap();
        r.title = "Crash in shop".into();
        r.kind = 3;
        r.severity = 3;
        r.steps = "Open shop".into();
    }
    p.add_shot(1, 1, vec![9, 9, 9, 255]);
    assert_eq!(p.doc.reports[0].shots.len(), 1);
    p.kind_f = Some(3);
    assert_eq!(p.shown(), vec![0]);
    p.kind_f = None;
    p.filter = "shop".into();
    assert_eq!(p.shown().len(), 1);
    assert!(p.markdown().contains("## Crash in shop") && p.markdown().contains("Steps to reproduce:\n\nOpen shop"));
    assert!(p.csv().starts_with("Title,Kind"));
    let _ = mailbox::take("board");
    p.run("send");
    let m = mailbox::take("board");
    assert_eq!(m.len(), 1);
    let v: serde_json::Value = serde_json::from_str(&m[0].1).unwrap();
    assert_eq!((v["title"].as_str(), v["label"].as_str(), v["priority"].as_u64()), (Some("Crash in shop"), Some("Bug"), Some(2)));
    assert!(p.doc.reports[0].sent);
    p.run("delete");
    assert_eq!(p.doc.reports.len(), 1);
    assert!(p.shots.is_empty());
}
