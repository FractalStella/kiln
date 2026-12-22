use super::*;

#[test]
fn every_use_of_a_name_changes_but_not_names_that_contain_it() {
    let file = Path::new("a.gd");
    let text = "var hp = 1\nvar hp_max = 2\nfunc a():\n\thp = hp + hp_max\n";
    assert_eq!(renamed(file, text, "hp", "health", None), "var health = 1\nvar hp_max = 2\nfunc a():\n\thealth = health + hp_max\n");
}

#[test]
fn a_local_name_changes_only_in_its_function() {
    let file = Path::new("a.gd");
    let text = "func a():\n\tvar x = 1\n\treturn x\n\nfunc b():\n\tvar x = 2\n\treturn x\n";
    let range = ide::function_range(text, project::style_of(file, text), 1);
    assert!(range.is_some());
    let done = renamed(file, text, "x", "y", range);
    assert_eq!(done, "func a():\n\tvar y = 1\n\treturn y\n\nfunc b():\n\tvar x = 2\n\treturn x\n");
}

#[test]
fn only_names_a_script_can_use_are_allowed() {
    assert!(is_name("speed_2") && is_name("_x"));
    assert!(!is_name("") && !is_name("2x") && !is_name("a b") && !is_name("a-b"));
}
