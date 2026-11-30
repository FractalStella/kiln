    use super::*;
    #[test] fn a_windows_editor_that_is_a_cmd_file_is_found_on_the_path() {
        let dir = std::env::temp_dir().join(format!("kiln-editor-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("code.cmd"), "").unwrap();
        let search = Some(dir.clone().into_os_string());
        assert_eq!(program_path("code", search.clone(), true), dir.join("code.cmd"));
        assert_eq!(program_path("code", search.clone(), false), PathBuf::from("code"));
        assert_eq!(program_path("missing", search, true), PathBuf::from("missing"));
        let _ = std::fs::remove_dir_all(&dir);
    }
