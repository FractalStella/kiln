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
fn requests() {
    request_tab("zzz");
    assert_eq!(take_tab_request().as_deref(), Some("zzz"));
    mailbox::post("t", "k", "p".into());
    assert_eq!(mailbox::take("t"), vec![("k".to_string(), "p".to_string())]);
    assert!(mailbox::take("t").is_empty());
}

#[test]
fn work_shows_while_it_runs_and_goes_when_it_ends() {
    let first = working("Exporting for the test");
    let second = std::thread::spawn(|| {
        let _job = working("Importing for the test");
        std::thread::sleep(std::time::Duration::from_millis(50));
    });
    std::thread::sleep(std::time::Duration::from_millis(10));
    assert!(work_now().iter().any(|w| w == "Importing for the test") && work_now().iter().any(|w| w == "Exporting for the test"));
    second.join().unwrap();
    assert!(!work_now().iter().any(|w| w == "Importing for the test"));
    drop(first);
    assert!(!work_now().iter().any(|w| w == "Exporting for the test"));
}

#[test]
fn shared_keep_files() {
    let mut sh = Shared::default();
    let a = sh.keep("boom", "wav", vec![1], None);
    let b = sh.keep("boom", "wav", vec![2], None);
    assert_ne!(a, b);
    assert_eq!(sh.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["boom", "boom_2"]);
    assert_eq!(sh.keep("boom", "wav", vec![3, 3], Some(a)), a);
    let f = sh.files.iter().find(|f| f.id == a).unwrap();
    assert_eq!((f.bytes.len(), f.rev), (2, 2));
    sh.reset();
    assert!(sh.files.is_empty());
    assert_eq!(sh.add_file("x", "txt", vec![]), 1);
}
