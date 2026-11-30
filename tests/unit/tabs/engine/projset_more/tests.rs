    use super::*;

    #[test]
    fn remaps_round_trip() {
        let list: Vec<Remap> = vec![Remap { from: "res://a.png".into(), to: vec![("res://a_es.png".into(), "es".into()), ("res://a_fr.png".into(), "fr".into())] }];
        let text: String = write_remaps("config_version=5\n", &list);
        assert_eq!(read_remaps(&text), list);
        assert!(read_remaps(&write_remaps(&text, &[])).is_empty());
    }

    #[test]
    fn shader_globals_round_trip() {
        let list: Vec<(String, String, String)> = vec![("wind".into(), "vec2".into(), "Vector2(1, 0)".into())];
        let text: String = write_globals("config_version=5\n", &list);
        assert_eq!(read_globals(&text), list);
    }

    #[test]
    fn overrides_are_the_dotted_names() {
        let text: &str = "[rendering]\n\nrenderer/rendering_method.mobile=\"mobile\"\nrenderer/rendering_method=\"forward_plus\"\n";
        assert_eq!(read_overrides(text), vec![("rendering/renderer/rendering_method.mobile".to_string(), "\"mobile\"".to_string())]);
    }
