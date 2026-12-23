use super::*;
#[test]
fn one_module_can_be_switched_on_while_its_group_is_off() {
    let ids = ["paint", "vector", "font"];
    let mut off = vec!["art".to_string()];
    assert!(!shown(&off, "art", "vector"));
    set_shown(&mut off, "art", &ids, "vector", true);
    assert!(shown(&off, "art", "vector") && !shown(&off, "art", "paint") && !shown(&off, "art", "font"));
    set_shown(&mut off, "art", &ids, "paint", true);
    set_shown(&mut off, "art", &ids, "vector", false);
    assert!(shown(&off, "art", "paint") && !shown(&off, "art", "vector"));
}
