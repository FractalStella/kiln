    use super::*;
    #[test] fn paint_graph_message_decodes() {
        let q = serde_json::json!({"kind": "scroll", "speed": 1.0, "strength": 0.5, "dir_x": 1, "dir_y": 0, "cols": 4, "rows": 4, "fps": 8.0, "spin": 1});
        let m = serde_json::json!({"texture": 7, "graph": {"nodes": [], "quick": q}}).to_string(); let (id, g) = parse_graph_msg(&m).unwrap(); assert_eq!(id, 7); assert!(g.compile().is_some());
        assert!(parse_graph_msg("{}").is_none());
    }
