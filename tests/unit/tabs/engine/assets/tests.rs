    use super::*;

    fn temp(label: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-assets-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn each_kind_of_file_has_its_settings() {
        assert_eq!(params_for(Path::new("a.PNG")).len(), 10);
        assert!(params_for(Path::new("a.glb")).len() > 10 && params_for(Path::new("a.wav")).len() > 5);
        assert_eq!(params_for(Path::new("a.csv")).len(), 2);
        assert!(is_model(Path::new("a.glb")) && is_image(Path::new("a.png")) && !is_image(Path::new("a.wav")));
        assert!(params_for(Path::new("a.json")).is_empty());
        assert_eq!(sidecar(Path::new("art/a.png")), PathBuf::from("art/a.png.import"));
    }

    #[test]
    fn import_settings_edit_only_their_line() {
        let text: &str = "[remap]\n\nimporter=\"texture\"\n\n[params]\n\ncompress/mode=0\nmipmaps/generate=false\n";
        let edited: String = write_value(text, "mipmaps/generate", "true");
        assert_eq!(read_value(&edited, "mipmaps/generate").as_deref(), Some("true"));
        assert_eq!(read_value(&edited, "compress/mode").as_deref(), Some("0"));
        assert!(edited.contains("importer=\"texture\""));
        let added: String = write_value(text, "process/fix_alpha_border", "true");
        assert_eq!(read_value(&added, "process/fix_alpha_border").as_deref(), Some("true"));
    }

    #[test]
    fn defaults_go_into_importer_defaults_and_loops_name_every_animation() {
        let sidecar: &str = "[remap]\n\nimporter=\"texture\"\n\n[params]\n\ncompress/mode=0\nmipmaps/generate=true\n";
        let project: String = set_import_default("[application]\n\nconfig/name=\"X\"\n", sidecar, IMAGE).unwrap();
        assert_eq!(ini_get(&project, "importer_defaults", "texture").unwrap(), "{\"compress/mode\": 0, \"mipmaps/generate\": true}");
        assert!(set_import_default("", "[remap]\n", IMAGE).is_none());
        assert_eq!(loop_subresources(&["Walk".into(), "Run".into()]), "{\"animations\": {\"Walk\": {\"settings/loop_mode\": 1}, \"Run\": {\"settings/loop_mode\": 1}}}");
        let dir: PathBuf = temp("gltf");
        let file: PathBuf = dir.join("a.gltf");
        std::fs::write(&file, "{\"animations\": [{\"name\": \"Idle\"}, {}]}").unwrap();
        assert_eq!(animation_names(&file), vec!["Idle".to_string(), "animation_1".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_advanced_and_default_pages_read_and_write_dicts() {
        assert!(!advanced_for(Path::new("a.glb")).is_empty() && advanced_for(Path::new("a.png")).is_empty() && advanced_for(Path::new("a.fbx")).is_empty());
        let dict: Vec<(String, String)> = parse_dict("{\"compress/mode\": 0, \"mipmaps/generate\": false, \"_subresources\": {\"a\": {\"x\": 1, \"y\": 2}}}");
        assert_eq!(dict.len(), 3); assert_eq!(dict[2].0, "_subresources"); assert_eq!(parse_dict(&format_dict(&dict)), dict);
        let project: String = apply_preset_defaults("config_version=5\n", "2D pixel art").unwrap();
        assert!(project.contains("importer_defaults") && project.contains("default_texture_filter"));
        let read: Vec<(String, Vec<(String, String)>)> = importer_defaults(&project); assert_eq!(read[0].0, "texture"); assert!(read[0].1.iter().any(|e| e.0 == "mipmaps/generate" && e.1 == "false"));
        let again: String = apply_preset_defaults(&project, "UI").unwrap(); let back = importer_defaults(&again); assert!(back[0].1.iter().any(|e| e.0 == "process/fix_alpha_border" && e.1 == "true"));
        let cleared: String = write_importer_defaults(&again, "texture", &[]); assert!(importer_defaults(&cleared).is_empty());
        assert!(apply_preset_defaults("", "nope").is_none());
    }

    #[test]
    fn variants_inherit_and_never_overwrite() {
        let dir: PathBuf = temp("variant");
        let base: PathBuf = dir.join("enemy.tscn");
        std::fs::write(&base, "[gd_scene format=3]\n\n[node name=\"Enemy\" type=\"Node2D\"]\n").unwrap();
        let first: PathBuf = create_variant(&dir, &base).unwrap();
        let second: PathBuf = create_variant(&dir, &base).unwrap();
        assert_ne!(first, second);
        let text: String = std::fs::read_to_string(&first).unwrap();
        assert!(text.contains("instance=ExtResource") && text.contains("res://enemy.tscn"));
        assert!(create_variant(&dir, &dir.join("missing.tscn")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dropped_files_are_copied_without_clobbering() {
        let dir: PathBuf = temp("drop");
        let source: PathBuf = dir.join("hero.png");
        std::fs::write(&source, b"x").unwrap();
        let target: PathBuf = dir.join("assets");
        assert_eq!(copy_into_project(&[source.clone()], &target).len(), 1);
        let again: Vec<PathBuf> = copy_into_project(&[source.clone()], &target);
        assert_eq!(again.len(), 1);
        assert!(again[0].file_name().unwrap().to_string_lossy().contains("hero_2"));
        assert!(copy_into_project(&[dir.join("nothing.png")], &target).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
