use super::*;

#[test]
fn the_pull_message_names_the_newest_commit_and_how_many_more() {
    let one = arrived_text(1, &["Ana".to_string()], "Fix jump");
    assert_eq!(one, "1 commit from Ana: \"Fix jump\"");
    let three = arrived_text(3, &["Ana".to_string(), "you".to_string()], "Add menu");
    assert_eq!(three, "3 commits from Ana, you: \"Add menu\" (+2 more)");
}
