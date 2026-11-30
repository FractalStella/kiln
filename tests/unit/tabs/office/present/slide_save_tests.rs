    #[test] fn a_failed_slide_picture_is_reported_not_counted() {
        let dir = std::env::temp_dir().join(format!("kiln-slides-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(dir.join("slide-02.png")).unwrap();
        let error = super::save_slide_pictures(3, &dir, |_| vec![1]).unwrap_err();
        assert!(error.starts_with("Only 1 of 3"), "{error}");
        std::fs::remove_dir(dir.join("slide-02.png")).unwrap();
        assert_eq!(super::save_slide_pictures(3, &dir, |_| vec![1]), Ok(3));
        let _ = std::fs::remove_dir_all(&dir);
    }
