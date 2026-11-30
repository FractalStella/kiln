    use super::*;
    #[test] fn every_module_with_its_own_files_has_an_example_that_reads() {
        for m in crate::suite::MODULES.iter().filter(|m| !m.ext.is_empty()) {
            let e = entry(m.id).unwrap_or_else(|| panic!("{} has no example", m.id)); assert_eq!(e.1, m.ext, "{}", m.id);
            let path = std::env::temp_dir().join(format!("kiln-example-{}-{}.{}", std::process::id(), m.id, m.ext)); std::fs::write(&path, e.2).unwrap();
            let parts = crate::project::read_zip(&path).unwrap_or_else(|err| panic!("{}: {err}", m.id)); let _ = std::fs::remove_file(&path);
            assert!(parts.keys().any(|k| k.contains('/') && !k.starts_with("shared/")), "{} example is empty", m.id);
        }
        assert!(total_bytes() < 4_000_000, "examples grew to {} bytes", total_bytes());
    }
    #[test] fn erasing_removes_untouched_examples_and_keeps_changed_ones() {
        let d = std::env::temp_dir().join(format!("kiln-examples-{}", std::process::id())).join("Examples"); let _ = std::fs::remove_dir_all(&d);
        assert_eq!(write_all(&d).unwrap(), ALL.len()); assert_eq!(present(&d).len(), ALL.len()); assert_eq!(write_all(&d).unwrap(), 0);
        let mine = file_in(&d, "paint").unwrap(); std::fs::write(&mine, b"my own work").unwrap();
        std::fs::write(d.join("holiday.kpaint"), b"another file of mine").unwrap();
        let gone = erase_all(&d);
        assert_eq!(gone.files, ALL.len() - 1); assert_eq!(gone.kept, vec!["Paint example.kpaint".to_string()]); assert!(gone.bytes > 0);
        assert_eq!(std::fs::read(&mine).unwrap(), b"my own work"); assert!(d.join("holiday.kpaint").exists());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
