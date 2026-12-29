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
