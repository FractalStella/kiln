    use super::*;

    #[test]
    fn paths_are_rewritten_on_whole_names_only() {
        let text: &str = "path=\"res://art/hero.png\"\nother=\"res://art/hero.png.import\"\nlike=\"res://art/hero.png2\"";
        let out: String = replace_path_in_text(text, "res://art/hero.png", "res://chars/hero.png");
        assert!(out.contains("path=\"res://chars/hero.png\""));
        assert!(out.contains("res://art/hero.png2"));
        assert!(out.contains("res://chars/hero.png.import"));
    }

    #[test]
    fn replacing_is_case_insensitive_and_keeps_the_rest() {
        assert_eq!(replace_all_ci("Hero hero HERO", "hero", "ally"), "ally ally ally");
        assert_eq!(replace_in_line("a\nfoo Foo\nc", 1, "foo", "x").unwrap(), "a\nx x\nc");
        assert!(replace_in_line("a\nb", 0, "zzz", "x").is_none());
        assert!(replace_in_line("a\nb", 9, "a", "x").is_none());
    }

    #[test]
    fn project_files_follow_a_rename_on_disk() {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-refs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scenes")).unwrap();
        std::fs::write(dir.join("scenes/a.tscn"), "[ext_resource path=\"res://old.gd\"]\n[connection signal=\"x\" method=\"on_hit\"]\n").unwrap();
        assert_eq!(move_references(&dir, "res://old.gd", "res://new.gd"), 1);
        assert_eq!(rename_method_in_scenes(&dir, "on_hit", "on_damage"), 1);
        let text: String = std::fs::read_to_string(dir.join("scenes/a.tscn")).unwrap();
        assert!(text.contains("res://new.gd") && text.contains("method=\"on_damage\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ini_values_are_read_and_written() {
        let text: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[rendering]\n\ntextures/streaming/enabled=false\n";
        assert_eq!(ini_get(text, "rendering", "textures/streaming/enabled").as_deref(), Some("false"));
        let changed: String = ini_set(text, "rendering", "textures/streaming/enabled", "true");
        assert_eq!(ini_get(&changed, "rendering", "textures/streaming/enabled").as_deref(), Some("true"));
        let added: String = ini_set(text, "rendering", "lights_and_shadows/contact_shadow/enabled", "true");
        assert!(ini_get(&added, "rendering", "lights_and_shadows/contact_shadow/enabled").is_some());
        let fresh: String = ini_set("config_version=5\n", "display", "window/size/viewport_width", "1920");
        assert_eq!(ini_get(&fresh, "display", "window/size/viewport_width").as_deref(), Some("1920"));
    }

    #[test]
    fn picks_are_applied_per_line() {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-picks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file: PathBuf = dir.join("a.gd");
        std::fs::write(&file, "var speed = 1\nvar speed2 = speed\n").unwrap();
        let (files, lines) = replace_picks(&[(file.clone(), 1)], "speed", "pace");
        assert_eq!((files, lines), (1, 1));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "var speed = 1\nvar pace2 = pace\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
