    use super::*;

    fn temp(label: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-prefs-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn prefs_persist_and_reload() {
        let dir: PathBuf = temp("persist");
        let path: PathBuf = dir.join("editor_prefs.json");
        let mut prefs: EditorPrefs = EditorPrefs::default();
        prefs.ui_scale = 1.25;
        prefs.tab_size = 2;
        prefs.external_editor = "code {file}".into();
        prefs.invert_y = true;
        prefs.save_to(&path);
        assert_eq!(EditorPrefs::load_from(&path), prefs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_broken_files_give_defaults_and_partial_files_fill_in() {
        let dir: PathBuf = temp("broken");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(EditorPrefs::load_from(&dir.join("none.json")), EditorPrefs::default());
        std::fs::write(dir.join("bad.json"), "{nope").unwrap();
        assert_eq!(EditorPrefs::load_from(&dir.join("bad.json")), EditorPrefs::default());
        std::fs::write(dir.join("part.json"), "{\"tab_size\": 99, \"ui_scale\": 9.0}").unwrap();
        let part: EditorPrefs = EditorPrefs::load_from(&dir.join("part.json"));
        assert_eq!((part.tab_size, part.ui_scale, part.code_font), (12, 2.5, 13.5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inverted_axes_flip_the_look_gain() {
        let mut prefs: EditorPrefs = EditorPrefs::default();
        prefs.look_sensitivity = 2.0;
        prefs.invert_x = true;
        assert_eq!(prefs.look_gain(), (-2.0, 2.0));
    }

    #[test]
    fn every_setting_row_belongs_to_a_category() {
        for (cat, _, _, _) in ITEMS {
            assert!(cat < CATS.len());
        }
        for cat in 0..SHORTCUTS_CATEGORY {
            assert!(ITEMS.iter().any(|item| item.0 == cat), "category {} has no settings", CATS[cat]);
        }
        assert_eq!(CATS[SHORTCUTS_CATEGORY], "Shortcuts");
        assert_eq!(CATS.len(), SHORTCUTS_CATEGORY + 1);
    }

    #[test]
    fn every_setting_can_be_reset_and_new_ones_persist() {
        let defaults: EditorPrefs = EditorPrefs::default();
        let mut prefs: EditorPrefs = EditorPrefs { ui_scale: 2.0, compact: true, accent: 2, tooltip_delay: 1.5, code_font: 20.0, tab_size: 2, line_numbers: false, minimap: true, auto_indent: false, trim_whitespace: true, autosave_minutes: 9, external_editor: "x".into(), grid_size: 4.0, snap_step: 3.0, look_sensitivity: 2.0, invert_x: true, invert_y: true, freelook_keys: 1, show_hidden: true, new_file_dir: "a".into(), confirm_discard: false, show_known_godot_messages: true, wrap_lines: true, external_on_open: true, clear_output_on_play: false, restore_scenes: false };
        for (_, id, _, _) in ITEMS {
            reset_item(&mut prefs, &defaults, id);
        }
        assert_eq!(prefs, defaults);
        let dir: PathBuf = temp("new-prefs");
        let file: PathBuf = dir.join("p.json");
        EditorPrefs { tooltip_delay: 1.2, confirm_discard: false, ..EditorPrefs::default() }.save_to(&file);
        let back: EditorPrefs = EditorPrefs::load_from(&file);
        assert_eq!((back.tooltip_delay, back.confirm_discard), (1.2, false));
        assert_eq!(EditorPrefs { tooltip_delay: 99.0, ..EditorPrefs::default() }.clamped().tooltip_delay, 3.0);
    }

    #[test]
    fn known_godot_messages_are_hidden_by_default_and_the_choice_persists() {
        assert!(!EditorPrefs::default().show_known_godot_messages);
        let dir: PathBuf = temp("known-messages");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.json"), "{\"tab_size\": 2}").unwrap();
        assert!(!EditorPrefs::load_from(&dir.join("old.json")).show_known_godot_messages);
        let file: PathBuf = dir.join("p.json");
        EditorPrefs { show_known_godot_messages: true, ..EditorPrefs::default() }.save_to(&file);
        assert!(EditorPrefs::load_from(&file).show_known_godot_messages);
        let mut prefs: EditorPrefs = EditorPrefs { show_known_godot_messages: true, ..EditorPrefs::default() };
        reset_item(&mut prefs, &EditorPrefs::default(), "show_known_godot_messages");
        assert!(!prefs.show_known_godot_messages);
        let row: Option<&(usize, &str, &str, &str)> = ITEMS.iter().find(|item| item.1 == "show_known_godot_messages");
        assert_eq!(row.map(|item| CATS[item.0]), Some("Output"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn report_text_names_the_version_and_project() {
        let text: String = report_text("1.2.3", "/games/x", "Running", true);
        assert!(text.contains("Kiln 1.2.3") && text.contains("/games/x"));
    }
