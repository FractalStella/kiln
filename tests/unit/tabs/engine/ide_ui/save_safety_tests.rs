    #[test] fn an_outside_edit_is_copied_before_it_is_overwritten() {
        let dir = std::env::temp_dir().join(format!("kiln-conflict-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.gd"); std::fs::write(&file, "old").unwrap();
        assert!(super::keep_outside_copy(Some(&dir), &file, "old", "mine").unwrap().is_none());
        std::fs::write(&file, "outside").unwrap();
        let copy = super::keep_outside_copy(Some(&dir), &file, "old", "mine").unwrap().expect("no copy");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "outside");
        let _ = std::fs::remove_dir_all(&dir);
    }
