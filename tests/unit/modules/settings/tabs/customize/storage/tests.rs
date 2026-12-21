use super::*;
#[test]
fn sizes_add_up_per_shelf_and_missing_folders_count_as_nothing() {
    let d = std::env::temp_dir().join(format!("kiln-storage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("brushes/pack")).unwrap();
    std::fs::write(d.join("brushes/pack/a"), [0u8; 1500]).unwrap();
    std::fs::write(d.join("brushes/b"), [0u8; 10]).unwrap();
    let all: Vec<Shelf> = shelves(&d).into_iter().map(measure).collect();
    let brushes = all.iter().find(|s| s.title == "Brushes").unwrap();
    assert_eq!(brushes.bytes, 1510);
    assert_eq!(brushes.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["pack", "b"]);
    assert!(all.iter().filter(|s| s.title != "Brushes").all(|s| s.bytes == 0 && s.paths.is_empty()));
    assert!(
        all.iter().filter(|s| matches!(s.title, "Recovery copies" | "Game engine" | "Game jams")).all(|s| !s.removable),
        "things Kiln needs cannot be removed here"
    );
    assert_eq!((human(12).as_str(), human(2_500_000).as_str()), ("12 bytes", "2.5 MB"));
    let _ = std::fs::remove_dir_all(d);
}
