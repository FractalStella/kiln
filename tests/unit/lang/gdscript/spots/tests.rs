use super::*;
use crate::gdscript::ide;
use crate::ui::code::text::{completed, empty_pair};
#[test]
fn brackets_stay_in_pairs() {
    assert_eq!(completed("print(", None), ("print()".to_string(), 6));
    assert_eq!(completed("print(", Some('(')), ("print".to_string(), 5));
    assert_eq!(completed("print(", Some('x')), ("print(".to_string(), 6));
    assert_eq!(completed("speed", None), ("speed".to_string(), 5));
    assert!(empty_pair("f()", 2) && empty_pair("a[]", 2) && !empty_pair("f(x)", 2) && !empty_pair("()", 0));
}
#[test]
fn names_are_suggested_inside_a_function() {
    let db = ide::Db::new();
    let src = "extends Node2D\nvar speed := 2\nfunc f():\n\tspe\n";
    let (start, items) = ide::complete(src, 3, 4, &db, &[]);
    assert_eq!(start, 1);
    assert!(items.iter().any(|i| i.label == "speed"), "{:?}", items.iter().map(|i| &i.label).collect::<Vec<_>>());
}

#[test]
fn no_completion_while_naming_something_new() {
    for line in ["var spe", "const MA", "func jum", "func f(a, cou", "for i"] {
        assert!(naming_spot(line), "should be quiet: {line}");
    }
    for line in ["\tvar x = spe", "\tprint(valu", "func f(a: Vec"] {
        assert!(!naming_spot(line), "should complete: {line}");
    }
}
