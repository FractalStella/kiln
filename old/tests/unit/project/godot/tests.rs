use super::*;

#[test]
fn the_godot_version_gives_its_minor_and_numbers() {
    assert_eq!(minor_of("4.8"), "4.8");
    assert_eq!(minor_of("4.8.1"), "4.8");
    assert_eq!(minor_of("4.10.2"), "4.10");
    assert_eq!(numbers_of("4.10"), (4, 10));
    assert_eq!(templates_name(), format!("{VERSION}.stable"));
    assert!(VERSION.starts_with(minor()));
}
