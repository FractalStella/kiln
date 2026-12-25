use super::*;

#[test]
fn push_and_pull_count_their_commits() {
    assert_eq!(counted("Push", 0), "Push");
    assert_eq!(counted("Push", 1), "Push 1 commit");
    assert_eq!(counted("Pull", 3), "Pull 3 commits");
}

#[test]
fn the_status_bar_counts_the_changed_files() {
    assert_eq!(changes(0), "No changes");
    assert_eq!(changes(1), "1 change");
    assert_eq!(changes(4), "4 changes");
}

#[test]
fn a_long_name_is_cut_for_the_row() {
    assert_eq!(short("main"), "main");
    let long = short(&"é".repeat(NAME_CHARS + 5));
    assert_eq!(long.chars().count(), NAME_CHARS);
    assert!(long.ends_with('…'));
}

#[test]
fn opening_a_project_is_named_for_what_it_opens() {
    let mut p = folder::in_workspace(&std::env::temp_dir().join("kiln_no_such_project"));
    p.kind = Kind::Web;
    assert_eq!(open_words(&p, "").0, "Open folder");
    assert_eq!(open_words(&p, "code").0, "Open in editor");
    p.kind = Kind::Godot;
    assert_eq!(open_words(&p, " ").0, "Open in Godot");
}
