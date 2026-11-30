    use super::*;
    #[test] fn editors_are_found_by_name_including_windows_scripts() {
        let d = std::env::temp_dir().join(format!("kiln-ide-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("code.cmd"), "").unwrap();
        assert_eq!(find_in(std::slice::from_ref(&d), "code", true), Some(d.join("code.cmd"))); assert!(find_in(std::slice::from_ref(&d), "code", false).is_none());
        assert_eq!(chosen_name("code --goto {file}:{line}"), "Visual Studio Code"); assert_eq!(chosen_name(""), "Kiln's own editor"); assert_eq!(chosen_name("x {file}"), "Custom command");
        let _ = std::fs::remove_dir_all(d);
    }
