use super::*;

#[test]
fn a_stash_is_shown_without_its_place() {
    assert_eq!(stash_parts("2: On main: half: done"), (2, "On main: half: done"));
    assert_eq!(stash_parts("odd"), (0, "odd"));
}

#[test]
fn the_current_branch_says_what_waits() {
    let mut p = core::in_workspace(&std::env::temp_dir().join("kiln_no_such_project"));
    (p.ahead, p.behind) = (0, 0);
    assert_eq!(standing(&p), "current");
    (p.ahead, p.behind) = (2, 1);
    assert_eq!(standing(&p), "2 to push, 1 to pull");
}
