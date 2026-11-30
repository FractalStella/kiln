    use super::*;

    #[test]
    fn plugin_scripts_are_read_for_types_and_autoloads() {
        let source: &str = "@tool\nextends EditorPlugin\nconst NAME = \"Talk\"\nfunc _enter_tree():\n\tadd_custom_type(\"Door\", \"Area2D\", preload(\"door.gd\"), preload(\"icon.png\"))\n\tadd_autoload_singleton(NAME, \"res://addons/talk/talk.gd\")\n\tadd_control_to_dock(0, dock)\n";
        let report: Report = analyse("talk", source);
        assert_eq!(report.types, vec![CustomType { name: "Door".into(), base: "Area2D".into(), script: "res://addons/talk/door.gd".into() }]);
        assert_eq!(report.autoloads, vec![("Talk".to_string(), "res://addons/talk/talk.gd".to_string())]);
        assert_eq!(report.missing, vec!["its dock panels"]);
        let on: String = apply_autoloads("config_version=5\n", &report, true);
        assert!(on.contains("Talk=\"*res://addons/talk/talk.gd\""));
        assert!(!apply_autoloads(&on, &report, false).contains("Talk="));
    }

    #[test]
    fn editor_scripts_get_a_stand_in_base() {
        let out: String = editor_script("@tool\nextends EditorScript\n\nfunc _run():\n\tprint(get_scene())\n").unwrap();
        assert!(out.starts_with("extends RefCounted") && out.contains("func _run()"));
        assert!(editor_script("extends Node\n").is_none());
    }
