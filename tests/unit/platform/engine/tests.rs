use super::*;

#[test]
fn an_engine_built_from_other_patches_is_stale() {
    assert!(stamp_differs("abc", "def\n"));
}

#[test]
fn an_engine_with_no_patches_id_is_stale() {
    assert!(stamp_differs("abc", ""));
}

#[test]
fn an_engine_built_from_the_same_patches_is_ready() {
    assert!(!stamp_differs("abc", "abc\n"));
}

#[test]
fn a_kiln_built_outside_git_accepts_any_engine() {
    assert!(!stamp_differs("", "def"));
}
