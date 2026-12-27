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
    assert_eq!((size_text(12).as_str(), size_text(3 << 30).as_str()), ("12 bytes", "3.0 GB"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn kilns_own_notes_are_not_offered_for_removal() {
    let d = std::env::temp_dir().join(format!("kiln-storage-notes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("wallpaper")).unwrap();
    std::fs::write(d.join("wallpaper/config.json"), "{}").unwrap();
    std::fs::write(d.join("wallpaper/mine.png"), [0u8; 10]).unwrap();
    let pictures = shelves(&d).into_iter().map(measure).find(|s| s.title == "Wallpapers").unwrap();
    assert_eq!(pictures.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["mine.png"]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_bar_is_shared_out_by_size_and_leaves_out_what_is_too_thin() {
    let got = bar_parts(&[750, 0, 250, 1], 100.0);
    assert_eq!(got.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 2]);
    assert!(got[0].1 == 0.0 && got[0].2 < got[1].1 && got[1].2 <= 100.0);
    assert!(bar_parts(&[], 100.0).is_empty() && bar_parts(&[0, 0], 100.0).is_empty());
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_remove_windows() {
    crate::test_support::shots::window("settings_remove_csharp", |_, _| {
        let mut storage = Storage::default();
        storage.remove_csharp = true;
        move |ui, _, _| storage.csharp_confirm(ui.ctx())
    });
    crate::test_support::shots::window("settings_remove_item", |_, _| {
        let mut storage = Storage::default();
        storage.asked = Some(Item { path: std::env::temp_dir().join("x"), name: "Godot 4.3 (C#)".into(), bytes: 512_000_000 });
        move |ui, _, _| storage.ui(ui)
    });
}
