use super::*;

#[test]
fn the_delete_question_names_only_what_goes() {
    assert_eq!(delete_title(1, 0), "Delete 1 layer?");
    assert_eq!(delete_title(0, 2), "Delete 2 bones?");
    assert_eq!(delete_title(3, 1), "Delete 3 layers and 1 bone?");
}
