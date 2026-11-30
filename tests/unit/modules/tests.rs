use super::*;
#[test]
fn shared_events_track_direct_mutation() {
    let mut sh = Shared::default();
    let mut cur = sh.cursor();
    sh.sync_events();
    sh.poll(&mut cur);
    let id = sh.add_texture("a", 1, 1, vec![0; 4]);
    sh.sync_events();
    assert!(sh.poll(&mut cur).contains(&SharedEvent::Added(id)));
    sh.rename_texture(id, "b");
    sh.update_texture(id, 1, 1, vec![1; 4]);
    sh.sync_events();
    let ev = sh.poll(&mut cur);
    assert!(ev.contains(&SharedEvent::Renamed(id)) && ev.contains(&SharedEvent::Updated(id)));
    sh.textures.retain(|t| t.id != id);
    sh.sync_events();
    assert!(sh.poll(&mut cur).contains(&SharedEvent::Removed(id)));
    assert!(sh.poll(&mut cur).is_empty());
}
#[test]
fn downcast_and_requests() {
    let mut tabs: Vec<Box<dyn Tab>> = vec![Box::new(Placeholder { id: "x", title: "X" })];
    assert!(tab_mut::<Placeholder>(&mut tabs).is_some());
    assert!(tab_mut::<paint::Paint>(&mut tabs).is_none());
    request_tab("zzz");
    assert_eq!(take_tab_request().as_deref(), Some("zzz"));
    mailbox::post("t", "k", "p".into());
    assert_eq!(mailbox::take("t"), vec![("k".to_string(), "p".to_string())]);
    assert!(mailbox::take("t").is_empty());
}
