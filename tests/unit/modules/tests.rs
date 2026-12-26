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
fn typed_messages_reach_only_their_own_type() {
    #[derive(Debug, PartialEq)]
    struct Hello(u32);
    #[derive(Debug, PartialEq)]
    struct Bye(&'static str);
    mailbox::send(Hello(1));
    mailbox::send(Bye("now"));
    mailbox::send(Hello(2));
    assert_eq!(mailbox::receive::<Hello>(), vec![Hello(1), Hello(2)]);
    assert!(mailbox::receive::<Hello>().is_empty());
    assert_eq!(mailbox::receive::<Bye>(), vec![Bye("now")]);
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
    first.say("Exporting for the test, half");
    assert!(work_now().iter().any(|w| w == "Exporting for the test, half"), "the same work in other words");
    first.say("Exporting for the test");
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

#[test]
fn shared_files_save_and_load() {
    let mut sh = Shared::default();
    sh.add_file("boom", "wav", vec![1, 2]);
    sh.add_file("hero", "glb", vec![3]);
    let all: HashMap<String, Vec<u8>> = sh.file_entries().into_iter().collect();
    let mut back = Shared::default();
    back.load_file_entries(&all);
    assert_eq!(back.files.iter().map(|f| (f.id, f.name.as_str(), f.bytes.len())).collect::<Vec<_>>(), [(1, "boom", 2), (2, "hero", 1)]);
    assert_eq!(back.add_file("next", "txt", vec![]), 3);
    // Projects saved before the move kept the files in the Library tab's entries.
    let old: HashMap<String, Vec<u8>> = [
        ("library/library.json".to_string(), br#"{"files":[{"id":4,"name":"theme","ext":"mid"}],"next":5}"#.to_vec()),
        ("library/file/4".to_string(), vec![9]),
    ]
    .into_iter()
    .collect();
    let mut from_old = Shared::default();
    from_old.load_file_entries(&old);
    assert_eq!((from_old.files[0].id, from_old.files[0].name.as_str(), from_old.next_file), (4, "theme", 5));
}
