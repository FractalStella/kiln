use super::*;

#[test]
fn exported_variables_are_found() {
    assert!(exports_var("@export var speed := 3.0\n", "speed"));
    assert!(exports_var("@export_range(0, 10)\nvar speed := 3\n", "speed"));
    assert!(!exports_var("var speed := 3\n", "speed"));
    assert!(!exports_var("@export var speedy := 3\n", "speed"));
}
