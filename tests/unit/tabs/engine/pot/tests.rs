    use super::*;

    #[test]
    fn finds_tr_calls_and_scene_text() {
        let gd: Vec<(String, usize)> = script_strings("var a = tr(\"Start game\")\nprint(str(3))\nlabel.text = tr('It\\'s here')\nvar x = enter(\"no\")");
        assert_eq!(gd, vec![("Start game".to_string(), 1), ("It's here".to_string(), 3)]);
        let tscn: Vec<(String, usize)> = scene_strings("[node name=\"A\" type=\"Label\"]\ntext = \"Hello\\nthere\"\nvisible = true\nitem_0/text = \"Open\"\ntext = \"123\"");
        assert_eq!(tscn, vec![("Hello\nthere".to_string(), 2), ("Open".to_string(), 4)]);
    }

    #[test]
    fn writes_a_valid_template() {
        let mut entries: BTreeMap<String, Vec<String>> = BTreeMap::new();
        entries.entry("Hello\nthere".into()).or_default().push("res://a.tscn:2".into());
        let text: String = render(&entries, "demo");
        assert!(text.contains("#: res://a.tscn:2\nmsgid \"\"\n\"Hello\\n\"\n\"there\"\nmsgstr \"\""));
        assert!(text.starts_with("# Translation template for demo\nmsgid \"\"\nmsgstr \"\""));
    }
