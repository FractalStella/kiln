    use super::*;

    fn engine_reply() -> Value {
        json!([
            {"kind": "error", "path": "res://a.gd", "line": 3, "column": 19, "end_line": 3, "end_column": 22, "message": "Cannot assign a value of type String to variable \"wrong\" with specified type int."},
            {"kind": "error", "path": "res://other.gd", "line": 1, "column": 1, "message": "Error in another script."},
            {"kind": "dependency_error", "path": "res://a.gd", "line": 1, "column": 1, "message": "Error in a dependency."},
            {"kind": "warning", "line": 2, "column": 2, "end_line": 2, "end_column": 17, "code": "UNUSED_VARIABLE", "message": "The local variable \"unused\" is declared but never used in the block. If this is intended, prefix it with an underscore: \"_unused\"."},
            {"kind": "warning", "line": 4, "column": 2, "end_line": 4, "end_column": 10, "code": "UNREACHABLE_CODE", "message": "Unreachable code (statement after return) in function \"f()\"."}
        ])
    }

    const SOURCE: &str = "func f():\n\tvar unused = 1\n\tvar wrong: int = \"x\"\n\tprint(1)\n";

    #[test]
    fn engine_positions_are_used_exactly() {
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&engine_reply(), SOURCE, "res://a.gd", None);
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
        let unused: &Diag = &diagnostics[0];
        assert_eq!((unused.line, unused.col, unused.end, unused.warn), (1, 1, 16, true));
        assert!(unused.msg.ends_with("(UNUSED_VARIABLE)"), "{}", unused.msg);
        let wrong: &Diag = &diagnostics[1];
        assert_eq!((wrong.line, wrong.col, wrong.end, wrong.warn), (2, 18, 21, false));
        let unreachable: &Diag = &diagnostics[2];
        assert_eq!((unreachable.line, unreachable.col, unreachable.end), (3, 1, 9));
    }

    #[test]
    fn a_multi_line_range_is_cut_at_the_end_of_its_first_line() {
        let reply: Value = json!([{"kind": "warning", "line": 2, "column": 2, "end_line": 5, "end_column": 3, "code": "X", "message": "m"}]);
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, "func f():\n\tvar x = [\n\t\t1\n\t]\n", "res://a.gd", None);
        assert_eq!((diagnostics[0].col, diagnostics[0].end), (1, 10));
    }

    #[test]
    fn older_engines_without_columns_still_get_a_sensible_mark() {
        let reply: Value = json!([
            {"kind": "warning", "line": 2, "code": "UNUSED_VARIABLE", "message": "The local variable \"unused\" is declared but never used in the block."},
            {"kind": "error", "path": "", "line": 3, "column": 9, "message": "late"}
        ]);
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, SOURCE, "res://a.gd", None);
        assert_eq!((diagnostics[0].col, diagnostics[0].end), (5, 11));
        assert_eq!(diagnostics[1].col, 8);
    }

    #[test]
    fn errors_that_belong_to_another_script_are_left_out() {
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&engine_reply(), SOURCE, "res://a.gd", None);
        assert!(!diagnostics.iter().any(|diagnostic| diagnostic.msg.contains("dependency") || diagnostic.msg.contains("another script")));
    }

    #[test]
    fn ember_lines_come_back_through_the_source_map_and_names_are_found() {
        let reply: Value = json!([{"kind": "warning", "line": 3, "column": 2, "end_line": 3, "end_column": 12, "code": "UNUSED_VARIABLE", "message": "The local variable \"max_hp\" is declared but never used in the block."}]);
        let source: &str = "class A\n{\n    int MaxHp;\n    void Run() { }\n}\n";
        let diagnostics: Vec<Diag> = diagnostics_from_engine(&reply, source, "res://a.gd", Some(&[0, 1, 2, 3, 4]));
        assert_eq!(diagnostics.len(), 1);
        assert_eq!((diagnostics[0].line, diagnostics[0].col, diagnostics[0].end), (2, 8, 13));
        let shifted: Vec<Diag> = diagnostics_from_engine(&reply, source, "res://a.gd", Some(&[0, 0, 3]));
        assert_eq!(shifted[0].line, 3);
        let unnamed: Value = json!([{"kind": "error", "path": "", "line": 1, "column": 1, "message": "Something without a name."}]);
        let whole: Vec<Diag> = diagnostics_from_engine(&unnamed, source, "res://a.gd", Some(&[3]));
        assert_eq!((whole[0].line, whole[0].col, whole[0].end), (3, 4, 18));
    }

    #[test]
    fn duplicates_and_odd_replies_are_harmless() {
        let twice: Value = json!([{"kind": "warning", "line": 1, "code": "A", "message": "m"}, {"kind": "warning", "line": 1, "code": "A", "message": "m"}]);
        assert_eq!(diagnostics_from_engine(&twice, "x\n", "res://a.gd", None).len(), 1);
        assert!(diagnostics_from_engine(&json!(null), "", "res://a.gd", None).is_empty());
        assert!(diagnostics_from_engine(&json!([]), "", "res://a.gd", None).is_empty());
        let beyond: Value = json!([{"kind": "error", "path": "", "line": 99, "column": 5, "message": "late"}]);
        assert_eq!(diagnostics_from_engine(&beyond, "one line\n", "res://a.gd", None).len(), 1);
    }

    #[test]
    fn the_word_under_the_pointer_is_found() {
        assert_eq!(word_at("var speed = 1", 6), "speed");
        assert_eq!(word_at("var speed = 1", 4), "speed");
        assert_eq!(word_at("var speed = 1", 9), "speed");
        assert_eq!(word_at("a  b", 2), "");
        assert_eq!(word_at("", 0), "");
        assert_eq!(word_at("x", 99), "x");
    }

    #[test]
    fn lookup_results_are_described_the_way_godot_names_them() {
        assert_eq!(lookup_summary(&json!({"type": 4, "class_name": "Node", "class_member": "add_child"})).as_deref(), Some("method Node.add_child()"));
        assert_eq!(lookup_summary(&json!({"type": 1, "class_name": "Sprite2D"})).as_deref(), Some("class Sprite2D"));
        assert_eq!(lookup_summary(&json!({"type": 10, "doc_type": "int", "value": "3"})).as_deref(), Some("local variable: int = 3"));
        assert_eq!(lookup_summary(&json!({"type": 0, "path": "res://a.gd", "location": 7})).as_deref(), Some("defined in res://a.gd:7"));
        assert_eq!(lookup_summary(&json!({"type": 0, "path": ""})), None);
        assert!(lookup_summary(&json!({"type": 3, "class_name": "Node2D", "class_member": "position", "is_deprecated": true})).unwrap().ends_with("Deprecated"));
    }
