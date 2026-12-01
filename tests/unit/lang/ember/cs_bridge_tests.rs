use super::*;

const SOURCE: &str =
    "public partial class Hero : Node2D\n{\n    public void Walk()\n    {\n        var speed = 2;\n        Position.\n    }\n}\n";

#[test]
fn a_half_typed_line_still_gives_a_gdscript_cursor_after_the_dot() {
    let point = cursor_in_gdscript(SOURCE, 5, 17).unwrap();
    let line = point.source.split('\n').nth(point.line).unwrap();
    assert!(line.chars().take(point.column).collect::<String>().ends_with("position."), "{line:?}");
}

#[test]
fn a_symbol_is_found_on_the_generated_line_it_came_from() {
    let source =
        "public partial class Hero : Node2D\n{\n    public void Walk()\n    {\n        var speed = 2;\n        QueueRedraw();\n    }\n}\n";
    let (point, symbol) = symbol_in_gdscript(source, 5, 10).unwrap();
    assert_eq!(symbol, "queue_redraw");
    assert!(point.source.split('\n').nth(point.line).unwrap().contains("queue_redraw()"));
}

#[test]
fn columns_map_to_the_same_occurrence_of_the_same_name() {
    assert_eq!(matching_word("\ta_b = a_b + other_one", 7, "    AB = AB + OtherOne;"), Some((9, 11)));
    assert_eq!(index_of_visual_column("\t\tfoo", 8, 4), 2);
}
