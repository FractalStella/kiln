use super::*;
#[test]
fn enter_carries_a_list_on() {
    let go = |t: &str| continue_list(t, t.chars().count()).map(|r| r.0);
    assert_eq!(go("- one\n").as_deref(), Some("- one\n- "));
    assert_eq!(go("  2. two\n").as_deref(), Some("  2. two\n  3. "));
    assert_eq!(go("- [x] done\n").as_deref(), Some("- [x] done\n- [ ] "));
    assert_eq!(go("- one\n- \n").as_deref(), Some("- one\n"));
    assert_eq!(go("plain\n"), None);
    assert_eq!(go("é- é\n"), None);
}
#[test]
fn links_tags_and_backlinks() {
    assert_eq!(links("see [[Town]] and [[ the inn ]], again [[town]] [[]] [[open"), vec!["Town", "the inn"]);
    assert_eq!(tags("# Heading\n#lore and #Quest-1, not #123 or a#b (#lore)"), vec!["lore", "quest-1"]);
    let mut n = Notes::fresh();
    n.run("new");
    n.run("new");
    assert_eq!(n.doc.notes[1].title, "New note 2");
    n.doc.notes[0].text = "go to [[Town]] #lore".into();
    n.cur = 0;
    n.open("town");
    assert_eq!((n.doc.notes.len(), n.cur), (3, 2));
    assert_eq!(n.backlinks(2), vec![0]);
    n.open("TOWN");
    assert_eq!(n.doc.notes.len(), 3);
    n.tag = Some("lore".into());
    assert_eq!(n.shown(), vec![0]);
    n.tag = None;
    n.search = "town".into();
    assert_eq!(n.shown().len(), 2);
}
