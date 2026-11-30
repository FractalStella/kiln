    use super::*;

    #[test]
    fn the_annotation_goes_above_the_statement_with_the_same_indent() {
        let edited: String = add_warning_ignore("func a():\n\tvar x = 1\n\treturn 2\n", 1, "UNUSED_VARIABLE");
        assert_eq!(edited, "func a():\n\t@warning_ignore(\"unused_variable\")\n\tvar x = 1\n\treturn 2\n");
    }

    #[test]
    fn an_existing_annotation_gets_the_code_added_once() {
        let source: &str = "func a():\n\t@warning_ignore(\"unused_variable\")\n\tvar x = 1\n";
        let edited: String = add_warning_ignore(source, 2, "SHADOWED_VARIABLE");
        assert_eq!(edited, "func a():\n\t@warning_ignore(\"unused_variable\", \"shadowed_variable\")\n\tvar x = 1\n");
        assert_eq!(add_warning_ignore(&edited, 2, "SHADOWED_VARIABLE"), edited);
    }

    #[test]
    fn a_warning_on_a_continuation_line_goes_above_the_whole_statement() {
        let edited: String = add_warning_ignore("func a():\n\tvar x = [\n\t\t1,\n\t\t2\n\t]\n", 3, "UNUSED_VARIABLE");
        assert_eq!(edited, "func a():\n\t@warning_ignore(\"unused_variable\")\n\tvar x = [\n\t\t1,\n\t\t2\n\t]\n");
    }

    #[test]
    fn the_edit_makes_godot_ignore_the_warning() {
        let edited: String = add_warning_ignore("func a():\n\tvar x = 1\n", 1, "UNUSED_VARIABLE");
        let ranges: Vec<super::super::warnings::IgnoreRange> = super::super::warnings::ignore_ranges(&edited);
        assert!(ranges.iter().any(|range| range.covers(2, super::super::warnings::Code::UnusedVariable)));
    }

    #[test]
    fn positions_outside_the_text_change_nothing() {
        assert_eq!(add_warning_ignore("a\n", 9, "X_Y"), "a\n");
        assert_eq!(add_warning_ignore("a\n", 0, ""), "a\n");
    }
