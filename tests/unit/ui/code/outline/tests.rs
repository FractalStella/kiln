use super::*;

fn names(text: &str) -> Vec<String> {
    symbols_of(text, Lang::CLike).members.into_iter().map(|member| member.name).collect()
}

#[test]
fn only_files_built_around_a_class_are_read_like_csharp() {
    assert!(names("public class Player {\n    void jump() {}\n}\n").contains(&"Player".to_string()));
    assert!(names("fn first() {}\nimpl<'a> Player<'a> {\n    fn jump(&self) {}\n}\n").is_empty());
    assert!(names("enum class Side { Left, Right };\n").is_empty());
}

#[test]
fn a_line_belongs_to_the_function_around_it_and_to_nothing_after_its_end() {
    let text =
        "class Hero : Node\n\nsignal died();\n\nint health = 3;\n\nvoid hit() {\n    health -= 1;\n    died.emit();\n}\n\nint left = 0;\n";
    let marks = marks_from(&symbols_of(text, Lang::Ember));
    let over = |line: usize| scope_over(&marks, text, line).map(|mark| mark.name.as_str());
    assert_eq!(over(4), None);
    assert_eq!(over(8), Some("hit"));
    assert_eq!(over(11), None);
}
