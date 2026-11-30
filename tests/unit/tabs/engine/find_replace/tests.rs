    use super::*;

    #[test]
    fn csharp_scripts_are_searched_but_build_folders_are_not() {
        let dir = std::env::temp_dir().join(format!("kiln-find-cs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("obj")).unwrap();
        std::fs::write(dir.join("A.cs"), "class A {}").unwrap();
        std::fs::write(dir.join("obj/B.cs"), "class B {}").unwrap();
        let mut found = vec![];
        text_files(&dir, &mut found);
        assert_eq!(found, vec![dir.join("A.cs")]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn replaces_whole_words_and_keeps_case_rules() {
        let (out, n) = replace_in("speed = speed_max + Speed\nspeed\n", "speed", "pace", false, true);
        assert_eq!(out, "pace = speed_max + pace\npace\n");
        assert_eq!(n, 3);
        let (out2, n2) = replace_in("a Speed speed", "speed", "x", true, false);
        assert_eq!((out2.as_str(), n2), ("a Speed x", 1));
    }
