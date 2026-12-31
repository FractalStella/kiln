use super::new_name;

#[test]
fn a_pattern_numbers_and_keeps_the_old_name() {
    assert_eq!(new_name("Layer 4", 3, "Arm ##", "", ""), "Arm 03");
    assert_eq!(new_name("Hand", 1, "* left", "", ""), "Hand left");
}

#[test]
fn find_and_replace_works_alone_and_never_leaves_a_name_empty() {
    assert_eq!(new_name("Layer 4", 1, "", "Layer", "Leaf"), "Leaf 4");
    assert_eq!(new_name("Hand", 1, "", "Hand", " "), "Hand");
}
