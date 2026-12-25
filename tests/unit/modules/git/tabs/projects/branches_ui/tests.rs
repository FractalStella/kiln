use super::*;

#[test]
fn the_current_branch_says_what_waits() {
    let mut p = folder::in_workspace(&std::env::temp_dir().join("kiln_no_such_project"));
    (p.ahead, p.behind) = (0, 0);
    assert_eq!(standing(&p), "current");
    (p.ahead, p.behind) = (2, 1);
    assert_eq!(standing(&p), "2 to push, 1 to pull");
}
